# T3 Code Rune

A native Rust client for [T3 Code](https://github.com/pingdotgg/t3code), built on the
[Rune](https://github.com/anomalyco/rune) GPU UI engine. No Electron, no Chromium, no DOM.

This is a port of the T3 Code desktop client: the same server, the same wire protocol, a native
client written from scratch in Rust.

## Status

Early. The first milestone is a working vertical slice against a real T3 Code server:

- [x] Effect RPC wire protocol (JSON frames over WebSocket)
- [x] Bearer-token connection to a direct server
- [x] `orchestration.subscribeShell` — projects and threads, live
- [ ] Project/thread sidebar
- [ ] Thread timeline (`orchestration.subscribeThread`)
- [ ] Composer (`orchestration.dispatchCommand` / `message.dispatch`)
- [ ] Streaming assistant text
- [ ] Terminals, diffs, files, settings, and the rest of T3 Code's surfaces

## Workspace

| Crate | Purpose |
| --- | --- |
| `crates/t3-contracts` | T3 Code wire types and the Effect RPC envelope |
| `crates/t3-client` | WebSocket transport, subscriptions, reconnect, and typed events |
| `apps/desktop` | The Rune app (in progress) |

## Run

```sh
cargo run -p t3-client --bin t3probe -- --url ws://127.0.0.1:3773 --token <bearer-token>
```
