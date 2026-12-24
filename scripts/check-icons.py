#!/usr/bin/env python3
"""Validate generated PNG/ICO/ICNS exports. Requires optional developer Pillow."""
import argparse
from PIL import Image
from icon_paths import add_arguments, resolve


def check_icons(root):
    for state in ("stopped", "muted", "running", "active"):
        for size in (16, 20, 24, 32, 48):
            image = Image.open(root / "tray" / f"{state}-{size}.png").convert("RGBA")
            assert image.size == (size, size)
            assert image.getpixel((0, 0))[3] == 0
            assert image.getextrema()[3][1] >= 250
    for theme in ("light", "dark"):
        for size in (16, 20, 24, 32, 48, 64, 128, 256, 512, 1024):
            image = Image.open(root / "app" / f"app-{theme}-{size}.png").convert("RGBA")
            assert image.size == (size, size)
            assert image.getpixel((0, 0))[3] == 0
        suffix = "" if theme == "light" else "-dark"
        ico = Image.open(root / f"app/mic-processor{suffix}.ico")
        assert ico.ico.sizes() == {(s, s) for s in (16, 20, 24, 32, 48, 64, 128, 256)}
        for size in ico.ico.sizes():
            assert ico.ico.getimage(size).size == size
        icns = Image.open(root / f"app/mic-processor{suffix}.icns")
        sizes = {(w * scale, h * scale) for w, h, scale in icns.info["sizes"]}
        assert {(s, s) for s in (16, 32, 64, 128, 256, 512, 1024)} <= sizes
        for size in icns.info["sizes"]:
            frame = icns.icns.getimage(size)
            frame.load()
            assert frame.size == (size[0] * size[2], size[1] * size[2])
        source = Image.open(root / f"app/app-{theme}-1024.png").convert("RGBA")
        composer = Image.open(root / f"macos/MicProcessor.icon/Assets/{theme}.png").convert("RGBA")
        assert source.tobytes() == composer.tobytes()
    print("Generated PNG, ICO, ICNS and Icon Composer artwork validated")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    add_arguments(parser)
    check_icons(resolve(parser.parse_args()))
