#!/usr/bin/env python3
"""CPU frame preparation for the scripted native demo; not FPS, GPU time or input latency."""
import argparse
import datetime
import hashlib
import json
import pathlib
import re
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--runs", type=int, default=5)
    args = parser.parse_args()
    rows = []
    with tempfile.TemporaryDirectory(prefix="rune-frame-bench-") as directory:
        for run in range(args.runs + 1):
            result = subprocess.run([str(args.binary.resolve()), "--scene", "launch-demo", "--script", "scripts/demo-input.json",
                                     "--frames", "1200", "--fps", "60", "--trace", str(pathlib.Path(directory) / "frames.jsonl"),
                                     "--size", "1280x840", "--scale", "1", "--theme", "dark"],
                                    text=True, capture_output=True, check=True, timeout=90)
            match = re.search(r"animating frames (\d+) \(cpu p50 ([\d.]+) p95 ([\d.]+) ms\)", result.stderr)
            if not match:
                raise RuntimeError("Missing Rune animated-frame timing summary: " + result.stderr)
            row = {"run":run, "warmup":run == 0, "animated_frames":int(match.group(1)),
                   "animated_frame_cpu_p50_ms":float(match.group(2)), "animated_frame_cpu_p95_ms":float(match.group(3))}
            rows.append(row)
            print(row, flush=True)
    import statistics
    measured = [row for row in rows if not row["warmup"]]
    report = {"recorded_at":datetime.datetime.now(datetime.timezone.utc).isoformat(),
              "binary_sha256": hashlib.sha256(args.binary.read_bytes()).hexdigest(),
              "input_script_sha256": hashlib.sha256(pathlib.Path("scripts/demo-input.json").read_bytes()).hexdigest(),
              "viewport": [1280,840], "scale":1, "build":"optimized release with capture feature",
              "code_worktree_clean": subprocess.run(["git","diff","--quiet","HEAD","--","Cargo.toml","Cargo.lock","apps","crates"]).returncode == 0,
              "source_commit":subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip(),
              "notes":["1200 forced frames at a virtual 60 Hz clock; no real-time FPS claim.",
                       "Animated-frame CPU preparation only, not GPU completion or input-to-photon latency.",
                       "Scene and model choices are local fixtures; there are no provider/network calls.",
                       "Per-run percentile summaries are kept; reported aggregate is their median, not a pooled frame percentile."],
              "summary":{key:statistics.median(row[key] for row in measured) for key in ("animated_frame_cpu_p50_ms","animated_frame_cpu_p95_ms")},
              "samples":rows}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report,indent=2)+"\n")


if __name__ == "__main__":
    main()
