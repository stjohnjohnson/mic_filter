#!/usr/bin/env python3
"""Validate all committed icon exports. Requires developer-only Pillow."""
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parents[1] / "assets/icons"


def check_icons():
    for state in ("stopped", "muted", "running", "active"):
        for size in (16, 20, 24, 32, 48):
            image = Image.open(ROOT / "tray" / f"{state}-{size}.png").convert("RGBA")
            assert image.size == (size, size)
            assert image.getpixel((0, 0))[3] == 0
            assert image.getextrema()[3][1] >= 250  # Thin strokes are antialiased.
    for size in (16, 20, 24, 32, 48, 64, 128, 256, 512, 1024):
        image = Image.open(ROOT / "app" / f"app-{size}.png").convert("RGBA")
        assert image.size == (size, size)
        assert image.getpixel((0, 0))[3] == 0
    ico = Image.open(ROOT / "app/mic-processor.ico")
    assert ico.ico.sizes() == {(s, s) for s in (16, 20, 24, 32, 48, 64, 128, 256)}
    for size in ico.ico.sizes():
        assert ico.ico.getimage(size).size == size
    icns = Image.open(ROOT / "app/mic-processor.icns")
    sizes = {(w * scale, h * scale) for w, h, scale in icns.info["sizes"]}
    assert {(s, s) for s in (16, 32, 64, 128, 256, 512, 1024)} <= sizes
    for size in icns.info["sizes"]:
        frame = icns.icns.getimage(size)
        frame.load()
        assert frame.size == (size[0] * size[2], size[1] * size[2])
    print("All PNG, ICO and ICNS dimensions, alpha and representations validated")


if __name__ == "__main__":
    check_icons()
