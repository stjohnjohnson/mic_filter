#!/bin/bash
set -euo pipefail

if [[ "$(uname -s)" != "Darwin" ]]; then
    echo "This launcher requires macOS." >&2
    exit 1
fi

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
app_path="$repo_root/target/release/Mic Processor.app"

if ! command -v cargo >/dev/null 2>&1; then
    echo 'Cargo was not found. Install Rust, then open a new terminal or run: source "$HOME/.cargo/env"' >&2
    exit 1
fi

cargo build --release --locked --manifest-path "$repo_root/Cargo.toml" --target-dir "$repo_root/target"
mkdir -p "$app_path/Contents/MacOS"
cp "$repo_root/packaging/macos/Info.plist" "$app_path/Contents/Info.plist"
install -m 755 "$repo_root/target/release/mic_filter" "$app_path/Contents/MacOS/mic_filter"

# A local ad-hoc signature gives macOS an app identity for microphone permission.
# This is a development bundle, not a notarized distribution build.
codesign --force --sign - "$app_path"
open "$app_path"
printf 'Opened %s\n' "$app_path"
