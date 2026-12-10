#!/usr/bin/env python3
"""Record the real Rune UI with fictional data; compose captions and a three-second outro."""
import argparse
import json
import pathlib
import subprocess
import tempfile
from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parents[1]
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"


def font(size, bold=False):
    return ImageFont.truetype(BOLD if bold else FONT, size)


def centered(draw, y, text, size, color, bold=False):
    face = font(size, bold)
    box = draw.textbbox((0, 0), text, font=face)
    draw.text(((1920 - (box[2] - box[0])) / 2, y), text, font=face, fill=color)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=pathlib.Path, default=ROOT / "target/release/t3code-rune")
    parser.add_argument("--out", type=pathlib.Path, default=ROOT / "docs/media")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="rune-launch-video-") as directory:
        work = pathlib.Path(directory)
        source = work / "native.mp4"
        subprocess.run([str(args.binary.resolve()), "--scene", "launch-demo", "--script", str(ROOT / "scripts/demo-input.json"),
                        "--video", str(source), "--duration", "20", "--fps", "30", "--size", "1600x800",
                        "--scale", "1", "--theme", "dark", "--pointer"], check=True, timeout=300)
        if not source.exists():
            raise RuntimeError("Capture requires cargo build --release -p t3code-rune --features capture")
        # Only the framing/captions are composited. Every app pixel comes from Rune.
        header = Image.new("RGBA", (1920, 1080), (0, 0, 0, 0))
        d = ImageDraw.Draw(header)
        centered(d, 14, "UNOFFICIAL DEVELOPER PREVIEW  /  SCRIPTED DEMO DATA  /  NO PROVIDER CALLS", 20, "#8e8e93")
        header.save(work / "header.png")
        captions = ["A native Rust client for the T3 Code server.", "Choose a model. Tune reasoning and speed.", "Review the patch beside the conversation."]
        for index, caption in enumerate(captions):
            image = Image.new("RGBA", (1920, 1080), (0, 0, 0, 0))
            centered(ImageDraw.Draw(image), 995, caption, 36, "#f1f3f7", True)
            image.save(work / f"caption-{index}.png")
        outro = Image.new("RGB", (1920, 1080), "#08090b")
        d = ImageDraw.Draw(outro)
        d.rounded_rectangle((874, 240, 1046, 244), radius=2, fill="#346bf1")
        centered(d, 315, "Rune Client", 88, "#f1f3f7", True)
        centered(d, 445, "Rust client. Familiar workflow.", 46, "#a3a3a3")
        centered(d, 565, "Unofficial developer preview · Feature parity in progress", 28, "#8e8e93")
        centered(d, 690, "github.com/LAG-4/t3code-rune", 34, "#6e9bfb")
        outro.save(args.out / "outro.png")
        inputs = ["ffmpeg", "-y", "-hide_banner", "-loglevel", "warning", "-i", str(source)]
        for filename in ["header.png", "caption-0.png", "caption-1.png", "caption-2.png"]:
            inputs.extend(["-loop", "1", "-framerate", "30", "-t", "20", "-i", str(work / filename)])
        inputs.extend(["-loop", "1", "-framerate", "30", "-t", "3", "-i", str(args.out / "outro.png")])
        filters = (
            "[0:v]split=3[wide][detail][diffdetail];"
            "[wide]scale=1792:896,pad=1920:1080:64:54:color=0x08090b[base];"
            "[detail]crop=1000:500:340:290,scale=1792:896,pad=1920:1080:64:54:color=0x08090b,"
            "format=yuva420p,fade=t=in:st=2.3:d=0.3:alpha=1,fade=t=out:st=9.2:d=0.3:alpha=1[zoom];"
            "[base][zoom]overlay=0:0[zoomed];"
            "[diffdetail]crop=1000:500:600:0,scale=1792:896,pad=1920:1080:64:54:color=0x08090b,"
            "format=yuva420p,fade=t=in:st=12.7:d=0.3:alpha=1,fade=t=out:st=19.4:d=0.3:alpha=1[diffzoom];"
            "[zoomed][diffzoom]overlay=0:0[framed];"
            "[framed][1:v]overlay=0:0[h];"
            "[h][2:v]overlay=0:0:enable='between(t,0,2.2)'[c0];"
            "[c0][3:v]overlay=0:0:enable='between(t,2.5,9.5)'[c1];"
            "[c1][4:v]overlay=0:0:enable='between(t,10,20)',trim=duration=20,setpts=PTS-STARTPTS,format=yuv420p[main];"
            "[5:v]trim=duration=3,setpts=PTS-STARTPTS,format=yuv420p[end];"
            "[main][end]concat=n=2:v=1:a=0[out]"
        )
        subprocess.run(inputs + ["-filter_complex_threads", "2", "-filter_complex", filters, "-map", "[out]", "-t", "23", "-r", "30",
                                "-c:v", "libx264", "-preset", "medium", "-crf", "20", "-pix_fmt", "yuv420p",
                                "-threads", "4", "-movflags", "+faststart", str(args.out / "demo.mp4")], check=True, timeout=120)
        subprocess.run(["ffmpeg", "-y", "-hide_banner", "-loglevel", "error", "-ss", "9", "-i", str(args.out / "demo.mp4"),
                        "-frames:v", "1", str(args.out / "demo-poster.png")], check=True)
        frames = []
        for index, at in enumerate([1, 3, 5, 7, 9, 13, 18, 21]):
            path = work / f"probe-{index}.png"
            subprocess.run(["ffmpeg", "-y", "-hide_banner", "-loglevel", "error", "-ss", str(at),
                            "-i", str(args.out / "demo.mp4"), "-frames:v", "1", str(path)], check=True)
            frame = Image.open(path).resize((480, 270))
            ImageDraw.Draw(frame).text((8, 8), f"{at}s", font=font(20, True), fill="white", stroke_width=2, stroke_fill="black")
            frames.append(frame)
        sheet = Image.new("RGB", (1920, 540), "#08090b")
        for index, frame in enumerate(frames):
            sheet.paste(frame, ((index % 4) * 480, (index // 4) * 270))
        sheet.save(args.out / "demo-contact-sheet.png")
        metadata = json.loads(subprocess.check_output(["ffprobe", "-v", "quiet", "-show_format", "-show_streams", "-of", "json", str(args.out / "demo.mp4")], text=True))
        clean = {"duration_seconds":float(metadata["format"]["duration"]), "bytes":int(metadata["format"]["size"]),
                 "width":metadata["streams"][0]["width"], "height":metadata["streams"][0]["height"],
                 "fps":metadata["streams"][0]["r_frame_rate"], "audio":"none",
                 "source":"Real Rune-rendered UI; fictional acme/activity-feed fixtures; no live provider run.",
                 "edits":"Framing, camera crop, pointer ripples, captions and outro only. No UI text or controls replaced."}
        (args.out / "demo.json").write_text(json.dumps(clean, indent=2) + "\n")
        print(json.dumps(clean, indent=2))


if __name__ == "__main__":
    main()
