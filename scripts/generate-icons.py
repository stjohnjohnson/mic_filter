#!/usr/bin/env python3
"""Regenerate committed icons from editable SVG masters; never run by Cargo."""
from pathlib import Path
import io
import struct

import cairosvg
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
ICONS = ROOT / "assets/icons"
STATES = ("stopped", "muted", "running", "active")
TRAY_SIZES = (16, 20, 24, 32, 48)
APP_SIZES = (16, 20, 24, 32, 48, 64, 128, 256, 512, 1024)


def render(name, size):
    return Image.open(io.BytesIO(cairosvg.svg2png(
        url=str(ICONS / "source" / f"{name}.svg"),
        output_width=size, output_height=size,
    ))).convert("RGBA")


def main():
    for state in STATES:
        for size in TRAY_SIZES:
            render(state, size).save(ICONS / "tray" / f"{state}-{size}.png")
    for size in APP_SIZES:
        render("app", size).save(ICONS / "app" / f"app-{size}.png")
    app = render("app", 1024)
    app.save(ICONS / "app/mic-processor.ico", sizes=[(s, s) for s in APP_SIZES if s <= 256])
    # Pillow's ICNS writer omits the 16px 1x representation. Package PNG
    # representations explicitly, including both 1x and Retina identifiers.
    frames = {b"icp4": 16, b"icp5": 32, b"icp6": 64, b"ic07": 128,
              b"ic08": 256, b"ic09": 512, b"ic10": 1024,
              b"ic11": 32, b"ic12": 64, b"ic13": 256, b"ic14": 512}
    chunks = []
    for kind, size in frames.items():
        png = (ICONS / "app" / f"app-{size}.png").read_bytes()
        chunks.append(kind + struct.pack(">I", len(png) + 8) + png)
    payload = b"".join(chunks)
    (ICONS / "app/mic-processor.icns").write_bytes(
        b"icns" + struct.pack(">I", len(payload) + 8) + payload)

    # Preview actual exported pixels, at native scale and enlarged for inspection.
    sheet = Image.new("RGB", (640, 320), "#f3f2ee")
    draw = ImageDraw.Draw(sheet)
    for col, state in enumerate(STATES):
        draw.text((col * 160 + 12, 8), state, fill="#242424")
        for row, size in enumerate((16, 20, 24, 32)):
            y = 34 + row * 68
            for theme, bg in enumerate(("#242424", "#eeeeee")):
                x = col * 160 + 8 + theme * 76
                draw.rectangle((x, y, x + 66, y + 58), fill=bg)
                icon = Image.open(ICONS / "tray" / f"{state}-{size}.png").convert("RGBA")
                sheet.paste(icon, (x + (66-size)//2, y + (58-size)//2), icon)
    sheet.save(ICONS / "preview.png")
    print("Exported tray PNGs, app PNGs, ICO, ICNS and preview.png")


if __name__ == "__main__":
    main()
