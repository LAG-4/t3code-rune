# Contributing

This is an unofficial Rust/Rune client for T3 Code. The target is the existing T3 workflow,
including its UI behavior. Keep changes small enough to compare against the upstream source.

## Before changing code

- Read [the parity tracker](docs/PARITY.md); an implemented RPC is not proof of a finished surface.
- Open an issue for a large feature or protocol change. For bugs, include a minimal reproduction.
- Keep the server authoritative. Preserve unknown option values when they are not being changed.
- Avoid polling loops, continuous idle animations, and rebuilding unrelated UI during streaming.
- Keep real credentials, database copies, local logs, and generated build directories out of commits.

## Build and check

Use a recent stable Rust toolchain. The published local measurements use Rust 1.100.1.
Linux packages are listed in the [README](README.md#build-from-source).

```sh
cargo check --locked -p t3code-rune --features capture
cargo test --locked -p t3-contracts -p t3-client
cargo run -p t3code-rune -- --scene thread --snap /tmp/thread.png --theme dark
```

Use `rustfmt --edition 2024` on changed Rust files. Test the affected native interaction,
including keyboard use, dismissal, reconnect or error states, and light/dark appearances.
A screenshot fixture proves rendering; it does not prove a server mutation.

For repeatable native recordings and performance measurements, see [media](docs/MEDIA.md)
and [benchmarks](docs/BENCHMARKS.md). Keep a new test only when it guards meaningful behavior.

## Pull requests

Explain the user-visible problem, the final change, and the proof. For UI changes, include
before/after captures at the same size. State what remains unverified. Do not include private
provider output or imply that an unfinished surface has full upstream parity.

Code is MIT-licensed. Preserve upstream notices and consult [third-party notices](THIRD_PARTY.md)
for copied assets. T3 Code's marks are separate from its source license.
