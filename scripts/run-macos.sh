#!/bin/bash
set -euo pipefail

launch_app=true
if [[ "${1:-}" == "--no-open" && "$#" == 1 ]]; then
    launch_app=false
elif [[ "$#" != 0 ]]; then
    echo "Usage: $0 [--no-open]" >&2
    exit 2
fi

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "This launcher requires macOS." >&2
    exit 1
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
app_path="$repo_root/target/release/Mic Processor.app"
binary_path="$repo_root/target/release/mic_filter"
if [[ -n "${CARGO_BUILD_TARGET:-}" ]]; then
    binary_path="$repo_root/target/$CARGO_BUILD_TARGET/release/mic_filter"
fi

if ! command -v cargo >/dev/null 2>&1; then
    echo 'Cargo was not found. Install Rust, then open a new terminal or run: source "$HOME/.cargo/env"' >&2
    exit 1
fi

if ! command -v python3 >/dev/null 2>&1; then
    echo 'Python 3 is required to locate Cargo artifacts for Mac app packaging.' >&2
    exit 1
fi

mkdir -p "$repo_root/target"
build_log="$repo_root/target/macos-build.jsonl"
cargo build --release --locked --manifest-path "$repo_root/Cargo.toml" --target-dir "$repo_root/target" \
    --message-format=json-render-diagnostics > "$build_log"
icons_dir="$(python3 "$repo_root/scripts/icon_paths.py" --build-log "$build_log")"
bash "$repo_root/scripts/compile-macos-icons.sh" "$icons_dir"
mkdir -p "$app_path/Contents/MacOS"
mkdir -p "$app_path/Contents/Resources"
cp "$repo_root/packaging/macos/Info.plist" "$app_path/Contents/Info.plist"
cp "$icons_dir/app/mic-processor.icns" "$app_path/Contents/Resources/"
cp "$icons_dir/macos/catalog/Assets.car" "$app_path/Contents/Resources/"
install -m 755 "$binary_path" "$app_path/Contents/MacOS/mic_filter"

# A local ad-hoc signature gives macOS an app identity for microphone permission.
# This is a development bundle, not a notarized distribution build.
codesign --force --sign - "$app_path"
if [[ "$launch_app" == true ]]; then
    open "$app_path"
    printf 'Opened %s\n' "$app_path"
else
    printf 'Built %s (not opened)\n' "$app_path"
fi
