#!/usr/bin/env python3
"""Validate app identity packaging without launching the app or capturing audio."""
import argparse
import ctypes
from pathlib import Path
import plistlib
import struct
import sys

ROOT = Path(__file__).resolve().parents[1]


def check_bundle(plist_path, resources):
    with plist_path.open("rb") as source:
        plist = plistlib.load(source)
    assert plist["CFBundleIconFile"] == "mic-processor.icns", "missing app icon metadata"
    assert plist["CFBundleIdentifier"] == "com.mic-processor.mic-processor"
    icon = resources / plist["CFBundleIconFile"]
    assert icon.is_file(), "missing bundle icon"
    data = icon.read_bytes()
    assert data[:4] == b"icns" and struct.unpack_from(">I", data, 4)[0] == len(data)
    assert data == (ROOT / "assets/icons/app/mic-processor.icns").read_bytes(), "bundle icon differs from validated artwork"


def check_exe(path):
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
        # winresource assigns the primary icon group resource ID 1 (RT_GROUP_ICON=14).
        resource = kernel.FindResourceW(module, 1, 14)
        assert resource, "EXE has no application icon group"
        data = ctypes.string_at(kernel.LockResource(kernel.LoadResource(module, resource)),
                                kernel.SizeofResource(module, resource))
        reserved, kind, count = struct.unpack_from("<HHH", data)
        assert (reserved, kind) == (0, 1)
        sizes = set()
        for index in range(count):
            w, h, _, _, _, _, _, icon_id = struct.unpack_from("<BBBBHHIH", data, 6 + index * 14)
            sizes.add((w or 256, h or 256))
            assert kernel.FindResourceW(module, icon_id, 3), "missing embedded RT_ICON image"
        assert {(s, s) for s in (16, 20, 24, 32, 48, 64, 128, 256)} <= sizes
    finally:
        kernel.FreeLibrary(module)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bundle", type=Path)
    parser.add_argument("--exe", type=Path)
    args = parser.parse_args()
    check_bundle(ROOT / "packaging/macos/Info.plist", ROOT / "assets/icons/app")
    if args.bundle:
        check_bundle(args.bundle / "Contents/Info.plist", args.bundle / "Contents/Resources")
    if args.exe:
        check_exe(args.exe)
    print("Application icon metadata and requested package resources validated")


if __name__ == "__main__":
    main()
