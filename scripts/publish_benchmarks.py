#!/usr/bin/env python3
"""Build the public tables and chart from raw JSON. Requires matplotlib; never invents missing values."""
import json
import pathlib
import re
import textwrap
import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

ROOT = pathlib.Path(__file__).resolve().parents[1]


def replace_block(path, marker, text):
    source = path.read_text()
    pattern = rf"<!-- {marker}:start -->.*?<!-- {marker}:end -->"
    updated, count = re.subn(pattern, f"<!-- {marker}:start -->\n{text}\n<!-- {marker}:end -->", source, flags=re.S)
    if count != 1:
        raise RuntimeError(f"Expected one {marker} block in {path}")
    path.write_text(updated)


def main():
    native = json.loads((ROOT / "docs/benchmarks/native-linux-x86_64.json").read_text())
    desktop = json.loads((ROOT / "docs/benchmarks/desktop-linux-x86_64.json").read_text())
    interaction = json.loads((ROOT / "docs/benchmarks/interaction-linux-x86_64.json").read_text())
    for report in (native, desktop, interaction):
        if report.get("code_worktree_clean") is not True:
            raise RuntimeError("Refusing to publish measurements from dirty or unidentified Rust source")
    if any(row.get("memory_sampling", {}).get("unreadable_live_processes") != 0 for row in desktop["samples"]):
        raise RuntimeError("Incomplete memory samples")
    summary = native["summary"]
    lines = ["**Measured on one Linux x86_64 host; optimized builds and synthetic data.**", "",
             "| Native offscreen scene | GPU-readable first frame, median | P95 | First-frame CPU, median |", "| --- | ---: | ---: | ---: |"]
    for scene, title in [("connect","Connect"),("thread","Conversation"),("model-picker","Model picker")]:
        values = summary[scene]
        lines.append(f"| {title} | {values['headless_ms']['median']:.1f} ms | {values['headless_ms']['p95']:.1f} ms | {values['frame_cpu_ms']['median']:.2f} ms |")
    lines.extend(["", "20 measured fresh processes per scene after two warmups. These are GPU-readback timings, not window time-to-interactive.", "",
                  "| Isolated Xvfb desktop launch | First content, median | Observed PSS at +5 s |", "| --- | ---: | ---: |"])
    for app, title in [("rune","Rust client — connect screen; separate server excluded"),("t3-electron","T3 Code 0.1.15 — bundled server included")]:
        values = desktop["summary"][app]
        lines.append(f"| {title} | {values['first_nonuniform_content_ms']['median']/1000:.3f} s | {values['pss_5s_after_paint_kib']['median']/1024:.1f} MiB |")
    lines.extend(["", "Ten launches per app after a warmup. Different workloads, features and rendering backends; **not an apples-to-apples speedup**. No general speed or memory-reduction ratio is claimed.", "",
                  f"The normal Linux release executable is **{desktop['rune_binary_bytes']/1024**2:.1f} MiB**, excluding system libraries and the T3 server. The capture-enabled benchmark executable is {native['binary_bytes']/1024**2:.1f} MiB.", "",
                  f"In five scripted native runs, the median of per-run animated-frame CPU summaries was **{interaction['summary']['animated_frame_cpu_p50_ms']:.3f} ms P50 / {interaction['summary']['animated_frame_cpu_p95_ms']:.3f} ms P95**. This measures CPU preparation on a virtual clock, not FPS, GPU completion or input latency.", "",
                  "![Local Linux measurement chart; experiment scopes differ](docs/benchmarks/performance.svg)"])
    replace_block(ROOT / "README.md", "benchmark-summary", "\n".join(lines))
    detailed = ["### Native optimized capture build", "",
                "| Scene | n | First pixels median / P95 | GPU init median | First CPU frame median | Process wall median | Peak client RSS median |",
                "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
    for scene, values in summary.items():
        detailed.append(f"| {scene} | {values['headless_ms']['n']} | {values['headless_ms']['median']:.1f} / {values['headless_ms']['p95']:.1f} ms | {values['gpu_init_ms']['median']:.1f} ms | {values['frame_cpu_ms']['median']:.2f} ms | {values['process_wall_ms']['median']:.1f} ms | {values['peak_rss_kib']['median']/1024:.1f} MiB |")
    detailed.extend(["", "### Desktop first-content control", "",
                     "| App / scope | n | Median | Min–max | PSS at +5 s, median | Process count, median |", "| --- | ---: | ---: | ---: | ---: | ---: |"])
    for app, title in [("rune","Rust client / connect"),("t3-electron","T3 desktop / bundled server")]:
        values = desktop["summary"][app]; timing = values["first_nonuniform_content_ms"]
        detailed.append(f"| {title} | {timing['n']} | {timing['median']/1000:.3f} s | {timing['min']/1000:.3f}–{timing['max']/1000:.3f} s | {values['pss_5s_after_paint_kib']['median']/1024:.1f} MiB | {values['process_count']['median']:.0f} |")
    detailed.extend(["", "Different scopes/backends: these rows are not a feature-equivalent speedup or steady-idle memory result.", "",
                     f"Normal release executable: {desktop['rune_binary_bytes']:,} bytes. Instrumented capture executable: {native['binary_bytes']:,} bytes. Neither includes the external server or system shared libraries.", "",
                     "### Scripted native frame preparation", "",
                     f"Five measured runs plus one discarded warmup, each forcing 1,200 frames on a virtual 60 Hz clock. Median of per-run animated-frame CPU P50: **{interaction['summary']['animated_frame_cpu_p50_ms']:.3f} ms**; median of per-run P95: **{interaction['summary']['animated_frame_cpu_p95_ms']:.3f} ms**. No pooled-percentile, sustained-FPS or input-latency claim.", "",
                     "[Raw interaction samples](benchmarks/interaction-linux-x86_64.json) · [Interaction script](../scripts/bench_interaction.py)", "",
                     f"Native startup source commit `{native['source_commit'][:12]}` ({native['recorded_at'][:10]}). Desktop launch source commit `{desktop['source_commit'][:12]}` ({desktop['recorded_at'][:10]}). Scripted interaction source commit `{interaction['source_commit'][:12]}` ({interaction['recorded_at'][:10]}). The raw reports record binary hashes and source identities.", "",
                     "![Measured native and desktop launch scenarios](benchmarks/performance.svg)"])
    replace_block(ROOT / "docs/BENCHMARKS.md", "results", "\n".join(detailed))
    before = json.loads((ROOT / "docs/benchmarks/long-thread-before-linux-x86_64.json").read_text())
    after = json.loads((ROOT / "docs/benchmarks/long-thread-after-linux-x86_64.json").read_text())
    for report in (before, after):
        if report.get("code_worktree_clean") is not True:
            raise RuntimeError("Long-conversation measurements require clean source")
    for key in ("measurement_script_sha256", "system", "viewport", "scale", "warmups_per_scene"):
        if before[key] != after[key]:
            raise RuntimeError(f"Long-conversation benchmark inputs differ on {key}")
    timings = [report["summary"]["long-thread"] for report in (before, after)]
    before_cpu, after_cpu = (sample["frame_cpu_ms"]["median"] for sample in timings)
    replace_block(
        ROOT / "README.md",
        "timeline-summary",
        "**Long conversations.** On a 2,400-message fixture, rendering rows near the viewport reduced "
        f"the median first-frame CPU time from **{before_cpu:.1f} ms to {after_cpu:.1f} ms** "
        f"({(1 - after_cpu / before_cpu) * 100:.1f}% less CPU time). This compares two Rune Client builds on the same "
        "workload. [Long-conversation benchmark](docs/BENCHMARKS.md#long-conversation-renderer).",
    )
    timeline_results = [
        f"Compared Rune Client commits `{before['source_commit'][:12]}` and `{after['source_commit'][:12]}`.",
        "",
        "| Metric | Before, median | After, median |",
        "| --- | ---: | ---: |",
    ]
    for label, key, scale, unit in [
        ("First-frame CPU", "frame_cpu_ms", 1, "ms"),
        ("First GPU-readable pixels", "headless_ms", 1, "ms"),
        ("Peak RSS", "peak_rss_kib", 1024, "MiB"),
    ]:
        earlier, later = (sample[key]["median"] / scale for sample in timings)
        timeline_results.append(f"| {label} | {earlier:.1f} {unit} | {later:.1f} {unit} |")
    timeline_results.extend([
        "",
        "[Raw baseline](benchmarks/long-thread-before-linux-x86_64.json) · "
        "[Raw optimized run](benchmarks/long-thread-after-linux-x86_64.json)",
    ])
    replace_block(ROOT / "docs/BENCHMARKS.md", "timeline-results", "\n".join(timeline_results))
    plt.rcParams.update({"font.family":"DejaVu Sans", "font.size":11, "svg.fonttype":"path", "svg.hashsalt":"rune-benchmarks"})
    fig, axes = plt.subplots(1, 2, figsize=(12.6, 5.5), gridspec_kw={"width_ratios":[1,1.25]})
    fig.patch.set_facecolor("#0d1117")
    for ax in axes:
        ax.set_facecolor("#0d1117")
        ax.tick_params(colors="#b9c3cf")
        for spine in ax.spines.values(): spine.set_color("#30363d")
        ax.xaxis.label.set_color("#b9c3cf"); ax.yaxis.label.set_color("#b9c3cf")
        ax.grid(axis="x",color="#30363d",alpha=.65); ax.set_axisbelow(True)
    labels = ["Connect", "Conversation", "Model picker"]
    values = [summary[key]["headless_ms"]["median"] for key in ("connect","thread","model-picker")]
    p95 = [summary[key]["headless_ms"]["p95"] for key in ("connect","thread","model-picker")]
    axes[0].barh(labels,values,color="#6e9bfb",height=.5)
    axes[0].errorbar(values,range(3),xerr=[[0]*3,[high-mid for high,mid in zip(p95,values)]],fmt="none",ecolor="#e5e7eb",capsize=4)
    axes[0].invert_yaxis(); axes[0].set_xlim(0,max(p95)*1.35)
    for i,value in enumerate(values): axes[0].text(p95[i]+7,i,f"{value:.0f} ms",color="#f1f3f7",va="center")
    axes[0].set_title("Native offscreen first pixels\n20 samples / scene · median + P95",color="#f1f3f7",loc="left",fontsize=12)
    axes[0].set_xlabel("Milliseconds to GPU-readable pixels")
    values = [desktop["summary"][key]["first_nonuniform_content_ms"]["median"]/1000 for key in ("rune","t3-electron")]
    axes[1].barh(["Rust client\nConnect screen", "T3 desktop\nBundled server"],values,color=["#6e9bfb","#8793a3"],height=.45)
    axes[1].invert_yaxis(); axes[1].set_xlim(0,max(values)*1.28)
    for i,value in enumerate(values): axes[1].text(value+.05,i,f"{value:.3f} s",color="#f1f3f7",va="center")
    axes[1].set_title("Isolated desktop first content\n10 launches / app · different scopes",color="#f1f3f7",loc="left",fontsize=12)
    axes[1].set_xlabel("Seconds · Xvfb; not time-to-interactive")
    fig.suptitle("Local Linux experiments — not an equivalent-workload speedup",color="#f1f3f7",fontsize=14,y=.98)
    note = "Different features, server scope and rendering backends. Electron: software rendering and lab-only startup flags. Warm caches. No general speedup ratio."
    fig.text(.04,.025,"\n".join(textwrap.wrap(note,140)),color="#8e9baa",fontsize=9)
    fig.tight_layout(rect=[0,.13,1,.9],w_pad=3)
    destination = ROOT / "docs/benchmarks/performance.svg"
    fig.savefig(destination, facecolor=fig.get_facecolor(), metadata={"Date": None})
    destination.write_text("\n".join(line.rstrip() for line in destination.read_text().splitlines()) + "\n")
    fig.savefig(destination.with_suffix(".png"),dpi=150,facecolor=fig.get_facecolor())
    print(destination)


if __name__ == "__main__":
    main()
