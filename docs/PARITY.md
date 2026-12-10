# Parity tracker

The goal is feature parity with T3 Code's desktop client (`apps/desktop` + `apps/web` in the T3
Code repository), with the client written in Rust on Rune. The T3 Code server stays as it is: this
project is a native client for the same wire protocol.

Status: `done`, `partial`, `planned`. A surface is only `done` when it works against a real
server, not just a fixture.

## Milestone 1 — a working conversation

| Surface | Status | Notes |
| --- | --- | --- |
| Direct connection + bearer auth | done | `Authorization: Bearer`, `/ws` handshake, query parameters |
| RPC envelope | done | Request/Chunk/Exit/Ack/Interrupt/Ping, authorization failures |
| Shell subscription | done | Snapshot, thread/project updates, removals, enrichment snapshot |
| Sidebar | partial | Grouped by project (including empty ones), pinned first, live updates, per-project new thread; native sizing, search row, and folder collapse now follow the web. Footer, scope menus, drag/reorder and resize remain |
| Thread projection | done | Initial `subscribeThread` snapshot + debounced refetch on domain events |
| Timeline | partial | Virtualized messages and turn-item rows for reasoning, commands/output, file changes, errors, notices, plans, and subagents. Full tool bodies and per-turn diffs remain |
| Composer (send) | done | `message.dispatch`, Enter to send, Shift+Enter newline |
| Stop a run | done | `thread.stop` |
| Reconnect | done | Backoff, resubscribe shell and open thread, auth stops retrying |

## Milestone 2 — timeline parity

| Surface | Status | Notes |
| --- | --- | --- |
| Domain-event reducer | partial | `message.updated` and `turn-item.updated` upsert; runs, plans, and requests still unapplied |
| Streaming text deltas | partial | `text-delta` on `message` targets (UTF-16 offsets, `done`); turn-item and plan targets pending |
| Markdown rendering | done | `rune-kit` Markdown: headings, lists, tables, links, syntax-highlighted fences |
| Reasoning + plan artifacts | planned | Collapsible rows |
| Tool calls / command output | partial | Turn-item rows with collapsible output; live streaming output via `subscribeCommandOutput` pending |
| Permission + question cards | partial | Approvals and option-based questions answered via `runtime-request.respond`; approvals verified live, custom question answers pending |
| Diffs + checkpoints | partial | Full-thread diff panel (`getFullThreadDiff`) with parsed file hunks; per-turn ranges, comments, and rollback pending |
| Message actions | planned | Copy, edit, fork, rewind, quote |

## Milestone 3 — workspace parity

| Surface | Status | Notes |
| --- | --- | --- |
| New thread | partial | `launchThread` with project, provider/model, first message; root checkout only, no worktree/modifier options yet |
| Provider catalog | partial | Native three-column picker: provider rail, search, favorites, reasoning, model-specific options, speed and permissions. Descriptors and capability profiles come from the server; selections preserve options. Scripted native UI coverage; latest mutations await live-server verification. Native provider setup, custom instance icon badges, sub-provider groups and several keyboard details remain. Add provider currently opens the server settings page. |
| Projects | partial | Add an existing folder (title defaults to its name); remove/rename, icons, scripts, tracked folders pending |
| File tree + viewer | planned | `projects.listEntries`, search, write, previews |
| Terminals | planned | `terminal.open/attach/write/resize`, VT emulation |
| VCS + pull requests | planned | Status, branch switching, worktrees, PR links |
| Search | partial | Sidebar thread search with snippets (`searchThreads`); project content search pending |
| Command palette | partial | Ctrl/Cmd+K over actions, threads, and projects; file search and keybinding hints pending |
| Settings | planned | Server settings, provider auth, appearance, keybindings |
| Notifications | planned | Running/settled/failed threads, actionable requests |
| Themes | planned | T3 dark/light, custom themes |
| i18n | planned | T3's locales and RTL |
| Mobile surfaces | out of scope | Web + desktop clients only |

## Desktop shell

| Surface | Status | Notes |
| --- | --- | --- |
| Native window + resizing | done | Rune window, min size, safe areas |
| Menus + shortcuts | partial | Escape navigation; native menu planned |
| Auto-update | planned | Rune has updater primitives; needs T3 release feeds |
| SSH environments | planned | T3's `@t3tools/ssh` equivalent |
| Remote / relay / T3 Connect | planned | Pairing, tickets, DPoP, relay protocol |
| Preview browser | planned | CEF sidecar (Rune browser pane) |
| Deep links | planned | `t3code://` activation |
