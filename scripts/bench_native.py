#!/usr/bin/env python3
"""Measure GPU-readable first pixels in new Rune processes; no server or provider calls."""
import argparse
import datetime
import hashlib
import json
import os
import pathlib
import platform
import re
import statistics
import subprocess
import tempfile
import time


def summarize(values):
    values = sorted(values)
    return {"n": len(values), "median": statistics.median(values),
            "p95": values[max(0, __import__("math").ceil(len(values) * .95) - 1)],
            "min": values[0], "max": values[-1]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=pathlib.Path("target/release/t3code-rune"))
    parser.add_argument("--scene", action="append", help="Repeat to select scenes; defaults to the startup suite")
    parser.add_argument("--runs", type=int, default=20)
    parser.add_argument("--warmups", type=int, default=2)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    args = parser.parse_args()
    scenes = args.scene or ("connect", "thread", "model-picker")
    binary = args.binary.resolve()
    if args.runs < 2 or args.warmups < 0:
        parser.error("use at least two measured runs and nonnegative warmups")
    env = {key: value for key, value in os.environ.items() if key not in ("T3_URL", "T3_TOKEN", "T3_DEBUG")}
    rows = []
    with tempfile.TemporaryDirectory(prefix="rune-bench-") as directory:
        for scene in scenes:
            for run in range(args.warmups + args.runs):
                rss_file = pathlib.Path(directory) / "rss.txt"
                cmd = ["/usr/bin/time", "-f", "%M", "-o", str(rss_file), str(binary),
                       "--scene", scene, "--size", "1280x840", "--scale", "1", "--theme", "dark", "--first-pixels"]
                start = time.perf_counter_ns()
                result = subprocess.run(cmd, env=env, text=True, capture_output=True, check=True, timeout=60)
                wall_ms = (time.perf_counter_ns() - start) / 1e6
                match = re.search(r"rune-first-pixels (\{.*\})", result.stdout)
                if not match:
                    raise RuntimeError("Rune did not emit its first-pixels marker: " + result.stderr)
                row = json.loads(match.group(1))
                row.update(scene=scene, run=run, warmup=run < args.warmups,
                           process_wall_ms=wall_ms, peak_rss_kib=int(rss_file.read_text().strip()))
                rows.append(row)
                print(f"{scene}: {run + 1}/{args.runs + args.warmups}: {row['headless_ms']:.1f} ms", flush=True)
    summary = {}
    for scene in scenes:
        measured = [row for row in rows if row["scene"] == scene and not row["warmup"]]
        summary[scene] = {key: summarize([row[key] for row in measured])
                          for key in ("headless_ms", "gpu_init_ms", "frame_cpu_ms", "process_wall_ms", "peak_rss_kib")}
    cpu = next((line.split(":", 1)[1].strip() for line in pathlib.Path("/proc/cpuinfo").read_text().splitlines()
                if line.startswith("model name")), "unknown")
    report = {"schema_version": 1, "recorded_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
              "source_commit": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
              "code_worktree_clean": subprocess.run(["git","diff","--quiet","HEAD","--","Cargo.toml","Cargo.lock","apps","crates"]).returncode == 0,
              "measurement_script_sha256": hashlib.sha256(pathlib.Path(__file__).read_bytes()).hexdigest(),
              "working_tree_dirty": bool(subprocess.check_output(["git", "status", "--porcelain"], text=True).strip()),
              "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(), "binary_bytes": binary.stat().st_size,
              "system": {"os": platform.system(), "release": platform.release(), "arch": platform.machine(), "cpu": cpu},
              "build": "optimized release with capture feature", "viewport": [1280, 840], "scale": 1, "warmups_per_scene": args.warmups,
              "notes": ["Fresh process for each sample; OS and GPU caches are warm. This is not a reboot-cold measurement.",
                        "headless_ms ends when GPU-complete offscreen pixels are readable, not when an OS window is interactive.",
                        "process_wall_ms includes process startup, GPU readback and shutdown; it is not first-paint latency.",
                        "peak_rss_kib is a client-process high-water mark and excludes the separately running T3 server.",
                        "Conversation and picker scenes use synthetic fixtures. No network or provider time is included."],
              "summary": summary, "samples": rows}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
