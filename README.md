<div align="center">

# Rune Client

**A native Rust client for the T3 Code server, built with Rune.**

[![CI](https://github.com/LAG-4/t3code-rune/actions/workflows/ci.yml/badge.svg)](https://github.com/LAG-4/t3code-rune/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Status: Developer preview](https://img.shields.io/badge/status-developer%20preview-orange.svg)](docs/PARITY.md)

[Demo](#demo) · [Get started](#get-started) · [Performance](#performance) · [Feature status](#feature-status) · [Contributing](CONTRIBUTING.md)

</div>

> **Unofficial community project.** Not affiliated with, endorsed by, or maintained by T3 Tools, Inc.
> This is an early developer preview. Full T3 Code desktop feature and visual parity is the target;
> it is **not complete**. The client is Rust; the existing T3 server still runs separately on Node.

## Demo

[![Watch the native UI demo](docs/media/demo-poster.png)](docs/media/demo.mp4)

**[Watch / download the 1080p MP4](docs/media/demo.mp4)** · [Model picker screenshot](docs/assets/model-picker.png) · [Thread screenshot](docs/assets/thread.png)

The demo records the actual Rune renderer: choose a model, change reasoning and speed, then review a patch.
It uses fictional `acme/activity-feed` data and makes no provider calls. Captions and camera framing are
added in editing; UI text and controls are not replaced. [Reproduce the recording](docs/MEDIA.md).

## Why a native client?

T3 Code already provides the server, agent adapters and remote orchestration. This project explores
rebuilding its desktop client in Rust while retaining the server protocol and familiar workflow.

- **Native UI:** Rune draws the application with GPU rendering, native text and layout. The client has no Electron shell, Chromium runtime or DOM.
- **Existing server:** projects, threads, providers and access control stay on your T3 server.
- **Source-guided UI:** layout, control icons and provider assets follow upstream T3 components; the goal is fidelity rather than a redesign.
- **Inspectable protocol:** small Rust crates separate wire types, the WebSocket client and desktop UI.
- **Measurable work:** benchmark scripts, raw samples and recording inputs live alongside the code.

Native rendering alone does not prove a faster application. Read the measurements and their limits below.

## Get started

### What you need

- A running, compatible **T3 Code server** and an access token issued by that server.
- A recent stable Rust toolchain; the local measurements use **Rust 1.100.1**.
- Platform build libraries listed below. The first build downloads and compiles Rune/wgpu and can take several minutes.

The currently published source is the supported installation path for this preview. An older ad-hoc Mac
installer was used during development; it does not contain the current UI and is not advertised as a current release.

### Build from source

```sh
git clone https://github.com/LAG-4/t3code-rune.git
cd t3code-rune
cargo run --release -p t3code-rune
```

**Linux / Ubuntu or Debian** — install the compiler and native libraries first:

```sh
sudo apt-get update
sudo apt-get install build-essential pkg-config libx11-dev libxkbcommon-dev \
  libfontconfig1-dev libdbus-1-dev libwayland-dev libvulkan1 mesa-vulkan-drivers
```

**macOS** — install Xcode command line tools (`xcode-select --install`) and Rust.
The Mac target uses Rune's Metal backend. The packaging script declares macOS 13+; the newest UI
still needs a fresh Mac build and verification.

**Windows** — use Rust's MSVC toolchain and Visual Studio Build Tools with the C++ workload.
The Windows target is configured in Cargo; local Windows UI verification remains outstanding.
See the CI checks for build coverage, not a claim of completed platform QA.

### Connect

1. Keep your T3 server running. Use its connection URL; for a local desktop server it is often `http://127.0.0.1:3773`.
2. Create a credential in the server's sharing/access settings, or use that server version's CLI.
3. Enter the URL and token in the native connect screen.

For an isolated test server, using an installed `t3` CLI:

```sh
# Terminal 1: a new test home, separate from your real T3 data.
t3 serve --base-dir /tmp/rune-t3-demo --port 4377

# Terminal 2: issue a token against the same test home.
t3 auth session issue --base-dir /tmp/rune-t3-demo --token-only
```

Then enter `http://127.0.0.1:4377` and the issued token in the client. Environment variables are also supported:

```sh
T3_URL=http://127.0.0.1:4377 T3_TOKEN='<issued token>' cargo run --release -p t3code-rune
```

The client mints a short-lived WebSocket ticket from the bearer token when connecting and reconnecting.
A token must belong to the server and data home you are connecting to. The client does not install
provider CLIs or replace server-side sign-in/setup.

## Feature status

| Area | Implemented | Still incomplete |
| --- | --- | --- |
| Connection | Effect RPC, bearer/ticket auth, subscriptions, reconnect/backoff | Relay/T3 Connect, SSH environment management, deep links |
| Conversations | Timeline, markdown/code, command/reasoning/file rows, incremental text, send/stop | Full event reduction, live command-output attachment, message editing/fork/rewind |
| Model picker | Provider rail, search, favorites, shortcuts, reasoning/options column, speed and permissions | Some provider/group behavior, custom instance badges, complete keyboard/platform coverage |
| Projects & threads | Add existing folders, project groups, collapse, search, pin/archive, new threads | Project editing, sidebar resize/reorder/scope menus and full worktree controls |
| Requests | Approval responses and option question cards | Full custom-answer question workflow |
| Review | Parsed cumulative file diff, refresh and close | Per-turn ranges, comments and rollback |
| Desktop | Native window, command palette, source build, Mac packaging script | Terminal/file surfaces, settings, notifications, updater, preview browser and i18n |

The transport and original conversation features have been exercised against a real server.
The latest picker controls have native scripted interaction coverage; their newest server writes
still need a live end-to-end pass. **A rendering fixture is not evidence of a working server mutation.**

The detailed, maintained breakdown is in **[docs/PARITY.md](docs/PARITY.md)**.

## Performance

<!-- timeline-summary:start -->
**Long conversations.** On a 2,400-message fixture, rendering rows near the viewport reduced the median first-frame CPU time from **432.3 ms to 28.7 ms** (93.4% less CPU time). This compares two Rune Client builds on the same workload. [Long-conversation benchmark](docs/BENCHMARKS.md#long-conversation-renderer).
<!-- timeline-summary:end -->

<!-- benchmark-summary:start -->
**Measured on one Linux x86_64 host; optimized builds and synthetic data.**

| Native offscreen scene | GPU-readable first frame, median | P95 | First-frame CPU, median |
| --- | ---: | ---: | ---: |
| Connect | 296.0 ms | 313.6 ms | 12.83 ms |
| Conversation | 318.5 ms | 333.7 ms | 26.63 ms |
| Model picker | 329.8 ms | 361.8 ms | 31.49 ms |

20 measured fresh processes per scene after two warmups. These are GPU-readback timings, not window time-to-interactive.

| Isolated Xvfb desktop launch | First content, median | Observed PSS at +5 s |
| --- | ---: | ---: |
| Rust client — connect screen; separate server excluded | 0.116 s | 129.3 MiB |
| T3 Code 0.1.15 — bundled server included | 3.518 s | 661.4 MiB |

Ten launches per app after a warmup. Different workloads, features and rendering backends; **not an apples-to-apples speedup**. No general speed or memory-reduction ratio is claimed.

The normal Linux release executable is **65.4 MiB**, excluding system libraries and the T3 server. The capture-enabled benchmark executable is 71.8 MiB.

In five scripted native runs, the median of per-run animated-frame CPU summaries was **0.805 ms P50 / 1.824 ms P95**. This measures CPU preparation on a virtual clock, not FPS, GPU completion or input latency.

![Local Linux measurement chart; experiment scopes differ](docs/benchmarks/performance.svg)
<!-- benchmark-summary:end -->

These are local experiments, not a universal “X times faster” claim. The Rust client implements
less functionality and runs against a separate server; the stock desktop control includes its
server. An isolated Xvfb launch is not a normal Mac, Windows or Linux desktop session.

**[Full method, exact conditions and raw data](docs/BENCHMARKS.md)** · [Native benchmark script](scripts/bench_native.py) · [Desktop control script](scripts/bench_desktop.py)

## Architecture

```mermaid
flowchart LR
  UI["Rune desktop UI · Rust"] --> Client["t3-client · RPC, subscriptions, reconnect"]
  Types["t3-contracts · wire types"] --- Client
  Client <-->|"HTTP auth ticket + WebSocket Effect RPC"| Server["Existing T3 Code server · Node"]
  Server --> Agents["Provider CLIs and agents"]
  Server --> State["Server-owned projects, threads and checkpoints"]
```

| Path | Responsibility |
| --- | --- |
| `apps/desktop` | Rune UI, application state, model picker, native packaging and deterministic scenes |
| `crates/t3-client` | Transport actor, request/stream framing, acknowledgements, reconnect and events |
| `crates/t3-contracts` | Lenient wire decoding, typed selections, command builders and diff parsing |
| `scripts` | Repeatable native measurements and demo capture |
| `docs` | Parity status, methods, media and measured results |

Rune and its patched dependencies are pinned to one Git revision in Cargo. Keep those revisions together
when upgrading. This is a native client for an existing service, not a Rust rewrite of the server.

## Development

```sh
cargo check --locked -p t3code-rune --features capture
cargo test --locked -p t3-contracts -p t3-client

# Debug builds include Rune's capture tools.
cargo run -p t3code-rune -- --scene model-picker --snap /tmp/picker.png --theme dark

# Optimized capture build; normal release builds omit the tooling CLI.
cargo build --release -p t3code-rune --features capture
```

For the wire-level diagnostic client:

```sh
cargo run -p t3-client --bin t3probe -- --url http://127.0.0.1:4377 --token '<issued token>'
```

Do not publish a literal token in logs or issues. [Contributing](CONTRIBUTING.md) covers focused checks
and evidence. CI checks the client and transport/contracts on Linux, macOS and Windows; its live badge
reflects the actual workflow state.

### Package a Mac app

On a Mac, after testing the source build:

```sh
apps/desktop/scripts/package-macos.sh
# dist/RuneClient.dmg
```

The script produces an **ad-hoc signed, unnotarized** app. A public signed/notarized release and an
updater are not implemented. Do not mistake a successful bundle build for complete Mac UI verification.

## Troubleshooting

- **Cannot connect:** confirm the server URL, token issuer, server version and data home. Use the matching server CLI to mint a fresh token.
- **Remote machine:** `127.0.0.1` refers to the machine running this client. Use the server's reachable address; direct connections are implemented, full relay/tunnel setup is not.
- **Linux graphics failure:** check Vulkan/Mesa drivers and access to a graphical session. Headless captures still initialize a graphics device.
- **Capture flags open a window instead:** rebuild with `--features capture`, or use a debug build. Normal optimized releases deliberately omit Rune's capture CLI.
- **A missing workflow:** check the parity tracker before assuming a server regression. This preview has substantial gaps.

## Contribute and report issues

[Open an issue](https://github.com/LAG-4/t3code-rune/issues) with your OS, client commit, server version,
reproduction and a redacted capture. See [CONTRIBUTING.md](CONTRIBUTING.md), [SECURITY.md](SECURITY.md)
and [CHANGELOG.md](CHANGELOG.md). Improvements should move toward upstream behavior, with evidence.

## License and acknowledgements

[MIT](LICENSE), with [third-party notices](THIRD_PARTY.md). Built on [Rune](https://github.com/anomalyco/rune)
and the [T3 Code](https://github.com/pingdotgg/t3code) protocol and UI reference. Copied provider/control assets
retain their upstream notices. T3 Code's trademarks and branding are separate from its source license.
This remains an unofficial community project.
