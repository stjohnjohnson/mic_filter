#!/usr/bin/env python3
"""Validate generated app icons and their native package resources."""
import argparse
import ctypes
import json
from pathlib import Path
import plistlib
import struct
import subprocess
import sys
from icon_paths import add_arguments, resolve

ROOT = Path(__file__).resolve().parents[1]
REQUIRE_APPEARANCES = False


def check_bundle(plist_path, resources, generated, packaged=False):
    with plist_path.open("rb") as source:
        plist = plistlib.load(source)
    assert plist["CFBundleIconFile"] == "mic-processor.icns", "missing app icon metadata"
    assert plist["CFBundleIdentifier"] == "com.mic-processor.mic-processor"
    icon = resources / plist["CFBundleIconFile"]
    data = icon.read_bytes()
    assert data[:4] == b"icns" and struct.unpack_from(">I", data, 4)[0] == len(data)
    assert data == (generated / "app/mic-processor.icns").read_bytes(), "bundle icon differs from this build"
    if REQUIRE_APPEARANCES:
        assert plist["CFBundleIconName"] == "MicProcessor"
        if packaged:
            catalog = resources / "Assets.car"
            assert catalog.read_bytes() == (generated / "macos/catalog/Assets.car").read_bytes()
            contents = json.loads(subprocess.check_output(["xcrun", "assetutil", "--info", str(catalog)]))
            appearances = {entry.get("Appearance") for entry in contents
                           if entry.get("AssetType") == "IconImageStack" and entry.get("Name") == "MicProcessor"}
            assert {"NSAppearanceNameAqua", "NSAppearanceNameDarkAqua"} <= appearances


def check_exe(path, generated):
    if sys.platform != "win32":
        raise RuntimeError("--exe resource inspection requires Windows")
    from ctypes import wintypes
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.LoadLibraryExW.argtypes = [wintypes.LPCWSTR, wintypes.HANDLE, wintypes.DWORD]
    kernel.LoadLibraryExW.restype = wintypes.HMODULE
    kernel.FindResourceW.argtypes = [wintypes.HMODULE, ctypes.c_void_p, ctypes.c_void_p]
    kernel.FindResourceW.restype = wintypes.HANDLE
    kernel.LoadResource.argtypes = [wintypes.HMODULE, wintypes.HANDLE]
    kernel.LoadResource.restype = wintypes.HANDLE
    kernel.SizeofResource.argtypes = [wintypes.HMODULE, wintypes.HANDLE]
    kernel.SizeofResource.restype = wintypes.DWORD
    kernel.LockResource.argtypes = [wintypes.HANDLE]
    kernel.LockResource.restype = ctypes.c_void_p
    kernel.FreeLibrary.argtypes = [wintypes.HMODULE]
    module = kernel.LoadLibraryExW(str(path.resolve()), None, 0x22)
    if not module:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        payloads = []
        for group_id in ((1, 2) if REQUIRE_APPEARANCES else (1,)):
            resource = kernel.FindResourceW(module, group_id, 14)
            assert resource, f"EXE has no icon group {group_id}"
            data = ctypes.string_at(kernel.LockResource(kernel.LoadResource(module, resource)),
                                    kernel.SizeofResource(module, resource))
            reserved, kind, count = struct.unpack_from("<HHH", data)
            assert (reserved, kind) == (0, 1)
            sizes = set()
            for index in range(count):
                w, h, _, _, _, _, _, icon_id = struct.unpack_from("<BBBBHHIH", data, 6 + index * 14)
                size = (w or 256, h or 256)
                sizes.add(size)
                image = kernel.FindResourceW(module, icon_id, 3)
                assert image, "missing embedded RT_ICON image"
                if size == (256, 256):
                    payload = ctypes.string_at(kernel.LockResource(kernel.LoadResource(module, image)),
                                               kernel.SizeofResource(module, image))
                    theme = "light" if group_id == 1 else "dark"
                    assert payload == (generated / f"app/app-{theme}-256.png").read_bytes(), "EXE icon differs from this build"
                    payloads.append(payload)
            assert {(s, s) for s in (16, 20, 24, 32, 48, 64, 128, 256)} <= sizes
        if REQUIRE_APPEARANCES:
            assert len(payloads) == 2 and payloads[0] != payloads[1]
    finally:
        kernel.FreeLibrary(module)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    add_arguments(parser)
    parser.add_argument("--bundle", type=Path)
    parser.add_argument("--exe", type=Path)
    args = parser.parse_args()
    generated = resolve(args)
    check_bundle(ROOT / "packaging/macos/Info.plist", generated / "app", generated)
    if args.bundle:
        check_bundle(args.bundle / "Contents/Info.plist", args.bundle / "Contents/Resources", generated, True)
    if args.exe:
        check_exe(args.exe, generated)
    print("Application icon metadata and requested package resources validated")
