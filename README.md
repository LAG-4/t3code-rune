# T3 Code Rune

A native Rust client for [T3 Code](https://github.com/pingdotgg/t3code), built on the
[Rune](https://github.com/anomalyco/rune) GPU UI engine. No Electron, no Chromium, no DOM.

This is a port of the T3 Code desktop client: the same server, the same wire protocol, a native
client written from scratch in Rust. The server stays on Node; this repository is the client.

![T3 Code Rune thread view](docs/assets/thread.png)

![Native model picker with reasoning and speed controls](docs/assets/model-picker.png)

## Status

Partial port. The transport and original conversation features have been exercised against a real server. The latest picker controls have native scripted UI coverage; their server writes still need an end-to-end pass. Full desktop feature and visual parity is not complete.

Implemented so far:

- [x] Effect RPC wire protocol (JSON frames over WebSocket)
- [x] Bearer-token connection to a direct server
- [x] `orchestration.subscribeShell` — projects and threads, live
- [x] Sidebar grouped by project, with live status
- [x] Thread timeline (`orchestration.subscribeThread` + projection refetch)
- [x] Composer (`orchestration.dispatchCommand`, `message.dispatch`)
- [x] Stop a run, reconnect with backoff
- [x] Incremental timeline reducer (`message.updated`) and message text deltas
- [x] Markdown with syntax-highlighted code blocks (rune-kit)
- [x] New threads: provider/model picker (`server.getConfig`), `launchThread`, first message
- [x] Native picker composition: provider rail, model search, reasoning/options column, speed and permissions footer
- [x] Server-backed model selections, option preservation, and favorite updates
- [x] Turn items: reasoning, command rows, file changes, notices, plans, subagents
- [x] Permission approvals answered from the timeline (verified live)
- [x] Add existing folders as projects (`projects.mutate`)
- [x] Sidebar thread search with snippets (`orchestration.searchThreads`)
- [x] Changes panel with a parsed, syntax-colored full-thread diff
- [x] Command palette (Ctrl/Cmd+K) over commands, threads, and projects
- [ ] Question cards, diffs, terminals, files, settings

See [docs/PARITY.md](docs/PARITY.md) for the full tracker and milestones.

## Workspace

| Crate | Purpose |
| --- | --- |
| `crates/t3-contracts` | T3 Code wire types and the Effect RPC envelope |
| `crates/t3-client` | WebSocket transport, subscriptions, reconnect, and typed events |
| `apps/desktop` | The Rune app |

## Run

Start a T3 Code server and mint a token:

```sh
t3 serve --port 4377 --base-dir /tmp/t3-dev
t3 auth session issue --base-dir /tmp/t3-dev --token-only
```

Then launch the client:

```sh
T3_URL=http://127.0.0.1:4377 T3_TOKEN=<token> cargo run -p t3code-rune
```

The connect card also accepts the URL and token directly.

### Probe

```sh
cargo run -p t3-client --bin t3probe -- --url http://127.0.0.1:4377 --token <token>
cargo run -p t3-client --bin t3probe -- --url http://127.0.0.1:4377 --token <token> \
  --thread <thread-id> --send "Hello from Rust"
```

### macOS DMG

On a Mac with Xcode command line tools:

```sh
apps/desktop/scripts/package-macos.sh
# -> dist/T3CodeRune.dmg
```

The app is ad-hoc signed, not notarized: if Gatekeeper quarantines a downloaded copy, right-click
Open once, or `xattr -dr com.apple.quarantine "/Applications/T3 Code Rune.app"`.

### Headless snapshots

The app renders without a display, which is how the UI is reviewed in CI and by agents:

```sh
cargo run -p t3code-rune -- --scene thread --snap /tmp/thread.png --theme dark
cargo run -p t3code-rune -- --scene home --snap /tmp/home.png
cargo run -p t3code-rune -- --scene connect --snap /tmp/connect.png
```

## License

MIT. T3 Code and Rune are MIT-licensed projects by their respective authors. T3 Code's
trademarks and branding are not covered by its source license; this project is an independent
client and uses its own name.
