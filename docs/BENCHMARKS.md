# Performance measurements

These measurements describe one local Linux development host and small, synthetic workloads.
They do not establish an equivalent-feature performance win over T3 Code, nor predict Mac,
Windows, remote-network, large-history or agent/model execution performance.

## Results

<!-- results:start -->
### Native optimized capture build

| Scene | n | First pixels median / P95 | GPU init median | First CPU frame median | Process wall median | Peak client RSS median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| connect | 20 | 296.0 / 313.6 ms | 234.8 ms | 12.83 ms | 312.9 ms | 133.3 MiB |
| thread | 20 | 318.5 / 333.7 ms | 238.5 ms | 26.63 ms | 333.3 ms | 133.8 MiB |
| model-picker | 20 | 329.8 / 361.8 ms | 242.3 ms | 31.49 ms | 348.3 ms | 134.1 MiB |

### Desktop first-content control

| App / scope | n | Median | Min–max | PSS at +5 s, median | Process count, median |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rust client / connect | 10 | 0.116 s | 0.105–0.138 s | 129.3 MiB | 1 |
| T3 desktop / bundled server | 10 | 3.518 s | 3.184–3.741 s | 661.4 MiB | 8 |

Different scopes/backends: these rows are not a feature-equivalent speedup or steady-idle memory result.

Normal release executable: 68,615,672 bytes. Instrumented capture executable: 75,257,736 bytes. Neither includes the external server or system shared libraries.

### Scripted native frame preparation

Five measured runs plus one discarded warmup, each forcing 1,200 frames on a virtual 60 Hz clock. Median of per-run animated-frame CPU P50: **0.805 ms**; median of per-run P95: **1.824 ms**. No pooled-percentile, sustained-FPS or input-latency claim.

[Raw interaction samples](benchmarks/interaction-linux-x86_64.json) · [Interaction script](../scripts/bench_interaction.py)

Native startup source commit `d48ae6aba3b0` (2026-12-10). Desktop launch source commit `e11506957003` (2026-12-10). Scripted interaction source commit `d48ae6aba3b0` (2026-12-10). The raw reports record binary hashes and source identities.

![Measured native and desktop launch scenarios](benchmarks/performance.svg)
<!-- results:end -->

## Long-conversation renderer

<!-- timeline-results:start -->
Compared Rune Client commits `c01367ed4dc2` and `d48ae6aba3b0`.

| Metric | Before, median | After, median |
| --- | ---: | ---: |
| First-frame CPU | 432.3 ms | 28.7 ms |
| First GPU-readable pixels | 712.0 ms | 336.1 ms |
| Peak RSS | 215.5 MiB | 137.3 MiB |

[Raw baseline](benchmarks/long-thread-before-linux-x86_64.json) · [Raw optimized run](benchmarks/long-thread-after-linux-x86_64.json)
<!-- timeline-results:end -->

The scene loads 1,200 fictional turns (2,400 messages and 2,400 linked timeline items). Each user
message is followed by an assistant reply with Markdown, a list and a syntax-highlighted code block.
Both builds render the same scene at 1280×840, scale 1, and start at the latest messages. The two
batches use fresh processes, warm caches, two discarded warmups and 12 measured launches each.
The reported peak RSS covers the client process. The CPU figure covers preparation of the first
frame. The first-pixels figure includes GPU startup and readback.

The optimized timeline indexes linked messages and uses Rune's keyed virtual rows. It mounts the
rows around the viewport as the user scrolls. The initial long-thread, regular-thread, diff and
picker frames match the corresponding baseline images pixel for pixel. In a scripted check, an
upward scroll moved the latest message outside the viewport, a downward scroll returned to the
original position, and the composer could still open its picker.

To reproduce, check out each measured commit, build with `cargo build --locked --release -p t3code-rune --features capture`,
then run:

```sh
python3 scripts/bench_native.py --scene long-thread --runs 12 --warmups 2 \
  --output /tmp/rune-long-thread.json
```

## Host and builds

- Intel Core i5-10300H, four cores / eight logical CPUs; approximately 14 GiB system RAM.
- Linux x86_64, kernel 7.0.0-48-generic. The machine is a shared development host, not a controlled lab.
- Host graphics devices: Intel UHD (Comet Lake-H) and NVIDIA GTX 1650 Mobile. Adapter selection is automatic;
  the offscreen experiment does not identify or normalize the selected GPU.
- Rust 1.100.1; optimized Cargo release builds; pinned Rune revision recorded in Cargo.
- Native rendering experiment: `capture` feature enabled, 1280×840 logical pixels, scale 1, dark theme.
- Desktop control: official **T3 Code v0.1.15 Linux amd64 Debian package**, extracted without installing it.
  Its asset URL and hash are retained in the measurement metadata.

No builds or video encodes run alongside the final samples. Other activity on the host was not stopped.

## Native renderer experiment

[Script](../scripts/bench_native.py) · [Raw data](benchmarks/native-linux-x86_64.json)

```sh
cargo build --release -p t3code-rune --features capture
python3 scripts/bench_native.py --runs 20 --warmups 2 \
  --output docs/benchmarks/native-linux-x86_64.json
```

Each sample starts a new process and asks Rune for `--first-pixels`. Rune's marker ends when the
first GPU-complete offscreen frame is available for readback. The outer process timer also includes
process startup, readback and shutdown. These are different measurements; neither is a measurement
of a window becoming interactive.

There are two discarded warmups followed by 20 measured samples **per scene**. Caches are warm;
this is not an OS-reboot-cold experiment. Medians use Python's `statistics.median`. P95 uses the
nearest-rank definition (`ceil(0.95 × n)`); min/max and every sample are available in JSON.

| Scene | Workload |
| --- | --- |
| `connect` | Native URL/token connect screen; no network connection |
| `thread` | Synthetic shell with three projects, five active threads plus one archived thread; four messages and ten turn items |
| `model-picker` | Thread fixture plus the picker; two provider entries and eight catalog models, including one legacy model |

`frame_cpu_ms` is CPU preparation for that first frame. It is not GPU frame time, input latency,
sustained scrolling throughput, or a frames-per-second result. `peak_rss_kib` comes from GNU
`/usr/bin/time` and covers the one client process. It excludes the required external T3 server.
The script needs Linux, Python 3 and GNU time; a Vulkan-capable graphics stack is still required
for an offscreen render. The JSON separately records whether Rust/Cargo source files were clean
at measurement time; documentation may still be uncommitted. The source commit and binary hash
identify the measured build, and the measurement-script hash identifies the collector.

## Isolated desktop control

[Script](../scripts/bench_desktop.py) · [Raw data](benchmarks/desktop-linux-x86_64.json)

```sh
# First build the ordinary production binary, without capture tooling.
cargo build --release -p t3code-rune

# Download/extract the official v0.1.15 amd64 .deb separately. Pass its real executable.
dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1000x24' \
  python3 scripts/bench_desktop.py \
  --rune target/release/t3code-rune --electron '/path/to/extracted/T3 Code (Beta)/t3code' \
  --reference-package /path/to/T3-Code-0.1.15-amd64.deb \
  --reference-url https://github.com/pingdotgg/t3code/releases/download/v0.1.15/T3-Code-0.1.15-amd64.deb \
  --runs 10 --output docs/benchmarks/desktop-linux-x86_64.json --evidence /tmp/rune-desktop-evidence
```

This experiment uses Pillow screen captures to detect the first nonuniform content in the Xvfb
root window. Sampling waits 10 ms between captures; capture and pixel detection add their own
latency. A border/cursor or uniform blank fill is not considered content. The detector is a
practical first-painted-content proxy, **not time-to-interactive**. A loading/splash screen can qualify.
The warmup's first and five-second frames were inspected to confirm that real application UI,
not an error dialog, was captured.

There is one discarded warmup per application and ten measured launches each. The process order
alternates. Each app uses its own temporary home/profile; that profile is retained across its
launches. No real T3 database, credentials, project or provider account is used.

The stock app requires special flags in this headless environment:

```text
--no-sandbox --disable-gpu --no-first-run --password-store=basic
XDG_CURRENT_DESKTOP=GNOME
```

Those flags belong to the temporary benchmark. They are not recommended installation defaults.
A diagnostic pilot with default secret storage stalled for roughly 28 seconds before rendering;
that delay was traced to headless secret-service initialization and is **excluded** from the final
samples. The final control removes that artifact with the explicit basic password-store flag.

Five seconds after first content, the script sums **PSS** from `/proc/<pid>/smaps_rollup` for the
spawned application's process tree. PSS apportions shared pages rather than counting them fully
in every process. It is a fixed observation point, not proof of a stable idle memory level. Readable and exited
process counts are recorded; an unreadable living process aborts the measurement instead of
silently lowering the total. Cleanup targets only the captured process tree, checks process
identities, and confirms children have exited before the next launch.

### Why this is not an apples-to-apples speedup

- Rune shows a connect screen; stock T3 reaches its initial project/agent onboarding UI.
- Windows use application defaults, not a normalized content viewport; Xvfb supplies a shared display size.
- The Rust client implements fewer features and needs a separately running server.
- The stock desktop process tree includes its bundled server and Chromium processes.
- Electron uses software rendering in the control; Rune selects its available graphics backend.
- The unconfigured profiles, Xvfb session and secret-storage flags differ from a normal desktop.
- A first-paint observation says nothing about opening a large thread, terminal behavior, edits,
  remote latency or agent execution speed.

The table is useful for understanding this launch scenario and architecture costs. It must not
be summarized as a general “X times faster” or “Y% less memory” product claim.

## Scripted native interaction CPU cost

[Script](../scripts/bench_interaction.py) · [Raw data](benchmarks/interaction-linux-x86_64.json)

```sh
cargo build --release -p t3code-rune --features capture
python3 scripts/bench_interaction.py --binary target/release/t3code-rune --runs 5 \
  --output docs/benchmarks/interaction-linux-x86_64.json
```

One warmup and five measured runs each force 1,200 frames on a virtual 60 Hz clock while replaying
`scripts/demo-input.json`. Rune reports CPU preparation percentiles for animated frames. The
published aggregate is the median of the five per-run percentile summaries, not a percentile
computed from all frames pooled together. Source, binary and input-script identities are recorded.
Forced headless frames at rest do not imply that a normal window continuously repaints.

## Reproducing and extending

Record the binary hash, source commit, platform, versions, sample count, feature flags and scope.
Do not compare debug and optimized builds as though both were release builds. Keep raw samples,
including warmups; explain exclusions before drawing a conclusion. Source changes that affect the
workload require a fresh run.

A stronger future comparison would use the same server, same populated project/thread, equivalent
features, identical normal display conditions and a shared time-to-interactive definition. It should
also measure typing/scrolling latency, long histories, idle CPU, network bytes and Mac/Windows
startup. Those results do not exist yet.
