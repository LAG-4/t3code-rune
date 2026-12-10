#!/usr/bin/env python3
"""Linux/Xvfb first-painted-content experiment, not time-to-interactive or feature-equivalent speedup."""
import argparse
import ctypes
import datetime
import hashlib
import json
import os
import pathlib
import signal
import statistics
import subprocess
import tempfile
import time
from PIL import ImageGrab


def descendants(pid):
    result = []
    try:
        children = pathlib.Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
    except OSError:
        return result
    for child in children:
        child = int(child)
        result.append(child)
        result.extend(descendants(child))
    return result


def identity(pid):
    try:
        return pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[19]
    except (OSError, IndexError):
        return None


def alive(pid, started):
    if not started or identity(pid) != started:
        return False
    try:
        return pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
    except OSError:
        return False


def stop(process):
    owned = {pid: identity(pid) for pid in [process.pid, *descendants(process.pid)]}
    if process.poll() is None:
        process.terminate()
    try:
        process.wait(timeout=5)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()
    for sig in (signal.SIGTERM, signal.SIGKILL):
        for pid, started in owned.items():
            if alive(pid, started):
                try:
                    os.kill(pid, sig)
                except ProcessLookupError:
                    pass
        deadline = time.monotonic() + 3
        while time.monotonic() < deadline and any(alive(pid, started) for pid, started in owned.items()):
            time.sleep(.02)
    if any(alive(pid, started) for pid, started in owned.items()):
        raise RuntimeError("A captured benchmark child did not exit; refusing overlapping samples")


def pss_snapshot(pid):
    total, readable, exited = 0, 0, 0
    for owned in [pid, *descendants(pid)]:
        started = identity(owned)
        try:
            lines = pathlib.Path(f"/proc/{owned}/smaps_rollup").read_text().splitlines()
            value = next(int(line.split()[1]) for line in lines if line.startswith("Pss:"))
            total += value
            readable += 1
        except (OSError, StopIteration):
            if alive(owned, started):
                raise RuntimeError("Cannot read PSS for a living benchmark child; memory sample is incomplete")
            exited += 1
    return {"kib": total, "readable_processes": readable, "exited_during_sample": exited, "unreadable_live_processes": 0}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rune", type=pathlib.Path, required=True)
    parser.add_argument("--electron", type=pathlib.Path, required=True)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--evidence", type=pathlib.Path, required=True)
    parser.add_argument("--runs", type=int, default=10)
    parser.add_argument("--reference-package", type=pathlib.Path, required=True)
    parser.add_argument("--reference-url", required=True)
    args = parser.parse_args()
    if not os.environ.get("DISPLAY"):
        parser.error("run under xvfb-run -a -s '-screen 0 1600x1000x24'")
    args.evidence.mkdir(parents=True, exist_ok=True)
    x11 = ctypes.CDLL("libX11.so.6")
    x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
    x11.XOpenDisplay.restype = ctypes.c_void_p
    x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
    x11.XDefaultRootWindow.restype = ctypes.c_ulong
    x11.XClearWindow.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
    x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
    display = x11.XOpenDisplay(None)
    root = x11.XDefaultRootWindow(display)
    rows = []
    with tempfile.TemporaryDirectory(prefix="rune-desktop-bench-") as directory:
        base = pathlib.Path(directory)
        for run in range(args.runs + 1):
            # Alternate order to reduce drift; each application keeps its own isolated warm profile.
            for name in (["rune", "t3-electron"] if run % 2 == 0 else ["t3-electron", "rune"]):
                home = base / name
                home.mkdir(exist_ok=True)
                env = {k: v for k, v in os.environ.items() if k not in ("T3_URL", "T3_TOKEN", "ELECTRON_RUN_AS_NODE", "WAYLAND_DISPLAY")}
                env.update(HOME=str(home), XDG_CONFIG_HOME=str(home / "config"),
                           XDG_DATA_HOME=str(home / "data"), T3CODE_HOME=str(home / "t3"),
                           T3CODE_DISABLE_AUTO_UPDATE="1", WINIT_UNIX_BACKEND="x11", XDG_CURRENT_DESKTOP="GNOME")
                cmd = ([str(args.rune.resolve()), "--scene", "connect", "--size", "1280x840"] if name == "rune" else
                       [str(args.electron.resolve()), "--no-sandbox", "--disable-gpu", "--no-first-run", "--password-store=basic"])
                x11.XClearWindow(display, root)
                x11.XSync(display, 0)
                log = args.evidence / f"{name}-{run}.log"
                start = time.perf_counter()
                with log.open("w") as sink:
                    process = subprocess.Popen(cmd, env=env, stdout=sink, stderr=subprocess.STDOUT)
                    first = None
                    try:
                        while time.perf_counter() - start < 45:
                            if process.poll() is not None:
                                raise RuntimeError(f"{name} exited before painting; inspect {log}")
                            image = ImageGrab.grab(xdisplay=os.environ["DISPLAY"])
                            colors = image.resize((160, 100)).convert("RGB").getcolors(16000) or []
                            # A uniform background, a border, or a root cursor is not content.
                            if len(colors) >= 40 and sum(count for count, color in colors if max(color) - min(color) > 12 or max(color) > 100) > 60:
                                first = (time.perf_counter() - start) * 1000
                                if run == 0:
                                    image.save(args.evidence / f"{name}-first.png")
                                break
                            time.sleep(.01)
                        if first is None:
                            raise RuntimeError(f"{name} did not paint within 45 s; inspect {log}")
                        # A fixed observation, not a claim that startup/background work has settled.
                        deadline = time.perf_counter() + 5
                        while time.perf_counter() < deadline:
                            if process.poll() is not None:
                                raise RuntimeError(f"{name} exited during observation; inspect {log}")
                            time.sleep(.1)
                        memory = pss_snapshot(process.pid)
                        row = {"app": name, "run": run, "warmup": run == 0,
                               "first_nonuniform_content_ms": first, "pss_5s_after_paint_kib": memory["kib"],
                               "process_count": memory["readable_processes"], "memory_sampling": memory}
                        if run == 0:
                            ImageGrab.grab(xdisplay=os.environ["DISPLAY"]).save(args.evidence / f"{name}-after-5s.png")
                        rows.append(row)
                        print(json.dumps(row), flush=True)
                    finally:
                        stop(process)
    def summary(name, metric):
        values = sorted(row[metric] for row in rows if row["app"] == name and not row["warmup"])
        return {"n": len(values), "median": statistics.median(values), "min": min(values), "max": max(values)}
    output = {"schema_version":1,"recorded_at":datetime.datetime.now(datetime.timezone.utc).isoformat(),
              "display":"Xvfb 1600x1000x24", "reference":"Official T3 Code v0.1.15 Linux amd64 Debian package",
              "rune_binary_sha256": hashlib.sha256(args.rune.read_bytes()).hexdigest(),
              "rune_binary_bytes": args.rune.stat().st_size,
              "source_commit": subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip(),
              "reference_url": args.reference_url,
              "reference_package_sha256": hashlib.sha256(args.reference_package.read_bytes()).hexdigest(),
              "reference_executable_sha256": hashlib.sha256(args.electron.read_bytes()).hexdigest(),
              "code_worktree_clean": subprocess.run(["git","diff","--quiet","HEAD","--","Cargo.toml","Cargo.lock","apps","crates"]).returncode == 0,
              "reference_flags":["--no-sandbox","--disable-gpu","--no-first-run","--password-store=basic"],
              "notes":["First nonuniform content may be a splash/loading screen. It is NOT time-to-interactive.",
                       "Fresh processes, warm filesystem caches and persistent temporary profiles after one discarded warmup.",
                       "Original T3 includes its bundled server; Rune is a client and does not include a server. Feature sets differ.",
                       "Electron uses software rendering under Xvfb; Rune uses the graphics backend it selects. Not a controlled renderer comparison.",
                       "PSS sums private and proportionally shared pages across the spawned app process tree 5 s after first paint.",
                       "No live profile, database or credentials are used. Do not derive a general speedup ratio from this experiment."],
              "summary":{name:{metric:summary(name,metric) for metric in ("first_nonuniform_content_ms","pss_5s_after_paint_kib","process_count")}
                         for name in ("rune","t3-electron")},"samples":rows}
    args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_text(json.dumps(output,indent=2)+"\n")


if __name__ == "__main__":
    main()
