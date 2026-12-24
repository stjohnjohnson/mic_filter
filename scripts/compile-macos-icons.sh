#!/bin/bash
# Compile the generated Icon Composer package into a native catalog (Xcode 26+).
set -euo pipefail
if [[ "$#" != 1 ]]; then
    echo "Usage: $0 GENERATED_ICONS_DIRECTORY" >&2
    exit 2
fi
icons_dir="$1"
input="$icons_dir/macos/MicProcessor.icon"
output="$icons_dir/macos/catalog"
if [[ ! -f "$input/icon.json" || ! -f "$input/Assets/light.png" || ! -f "$input/Assets/dark.png" ]]; then
    echo "Generated Icon Composer inputs are missing; build the application first." >&2
    exit 1
fi
if [[ -f "$output/Assets.car" ]] && ! find "$input" -type f -newer "$output/Assets.car" -print -quit | grep -q .; then
    exit 0
fi
mkdir -p "$output"
scratch="$(mktemp -d "$icons_dir/macos/catalog.XXXXXX")"
trap 'rm -rf "$scratch"' EXIT
xcrun actool "$input" \
    --compile "$scratch" --platform macosx --minimum-deployment-target 10.14 \
    --app-icon MicProcessor --optimization space \
    --output-partial-info-plist "$scratch/partial.plist"
mv -f "$scratch/Assets.car" "$output/Assets.car"
