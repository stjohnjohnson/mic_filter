# Mic Processor icons

The SVG files in `source/` are editable masters of the approved VU gauge.
Running is green and hollow; Active is green and filled with a white right
needle. Stopped is gray with a stop badge; Muted is red with a diagonal slash.
The app/Dock identity is the stable Active mark with square-canvas padding.

Committed exports are consumed by Cargo and platform packaging. Python and
asset export tools are not needed to build or run Mic Processor.

To regenerate from the repository root (tested with CairoSVG 2.9.1 and Pillow
13.0.0; CairoSVG also needs the system Cairo library):

```sh
uv venv target/icon-tools
uv pip install --python target/icon-tools/bin/python cairosvg==2.9.1 pillow==13.0.0
target/icon-tools/bin/python scripts/generate-icons.py
target/icon-tools/bin/python scripts/check-icons.py
```

On Apple Silicon with Homebrew Cairo, prefix the generation command with
`DYLD_FALLBACK_LIBRARY_PATH=/opt/homebrew/lib` if Cairo cannot be located.

The scripts resolve inputs relative to their own paths, so they also work from
another directory. Inspect `preview.png` at its native scale on both themes
when changing geometry. `app/` contains PNG sizes, a Windows ICO and macOS ICNS;
`tray/` contains transparent 16, 20, 24, 32 and 48 px variants. The tray API
currently uses 32 px sources, leaving scaling to the OS.
