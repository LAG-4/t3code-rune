# Demo recording

The README video is a 23-second, 1920×1080, 30 fps native UI preview. It uses the application's real
Rune renderer with fictional `acme/activity-feed` fixtures. It does not show a live provider run,
network performance, completed work from a real agent, or the full upstream feature set.

The recording follows one task: inspect an accessibility change, choose a model and reasoning/speed
settings, then review its patch. Fixtures supply the task and diff; normal UI handlers make the local
choices. The demo scene keeps those choices in memory and never dispatches provider work.

## Reproduce

Install FFmpeg and Python with Pillow (`python3 -m pip install pillow` in your preferred virtual environment). The composition script's default font paths target Linux
DejaVu Sans. The capture needs a graphical session. On headless Linux, run the recording command through `xvfb-run -a -s '-screen 0 1920x1080x24'`.

```sh
cargo build --release -p t3code-rune --features capture
python3 scripts/make_demo.py
```

The `capture` feature enables Rune's tooling and pointer overlay in an optimized build. It is not
enabled in the normal production release binary. Inputs and timing are in `scripts/demo-input.json`;
the scenario data is in `apps/desktop/src/fixtures.rs`.

Outputs under `docs/media/`:

- `demo.mp4`: H.264/yuv420p with fast-start metadata, silent, 23 seconds.
- `demo-poster.png`: the README's clickable preview.
- `outro.png`: the closing card.
- `demo-contact-sheet.png`: eight frames for checking the story and timing.
- `demo.json`: ffprobe-derived dimensions, duration, frame rate and size.

Only framing, a camera crop, click ripples, captions and an outro are composited. The native app is
not redrawn in HTML, and its UI controls/text are not substituted. The video is labeled as an
unofficial developer preview with scripted demo data. No real project, credentials, hostname or
conversation is used.

The README links the actual MP4 behind a poster because GitHub does not reliably allow arbitrary
`<video>` elements in repository Markdown. Downloading the MP4 also works without GitHub's preview.
