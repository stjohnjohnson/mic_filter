# Mic Processor icons

Only artwork sources are versioned: the four tray SVGs and silver/graphite PNG
masters in `source/`, plus `packaging/macos/MicProcessor.icon/icon.json`.
The app masters are AI-generated studio-instrument artwork. Keep their geometry
consistent; the light and dark variants differ in housing color.

`cargo build`, `cargo test` and `cargo clippy` automatically render the SVGs,
resize the PNG masters, and encode Windows ICO and Mac ICNS files before Rust
embeds them. `build.rs` and `build/icons.rs` use locked Rust build dependencies;
Python, Pillow and Cairo are not needed for generation.

All derived files live in [Cargo's `OUT_DIR`](https://doc.rust-lang.org/cargo/reference/build-scripts.html#outputs-of-the-build-script) under `icons/`, under the selected target
directory and profile. Artwork sources are never rewritten. Changing a source
master or the Icon Composer configuration triggers regeneration.

## Locate and validate a build

Cargo's JSON output identifies the exact generated directory, including custom
target directories and cross-compilation targets. Packaging and validation use
that output rather than guessing a build hash or choosing an old export.

After an ordinary build has created `target/`, capture its artifact information:

```sh
cargo build --locked --message-format=json-render-diagnostics > target/icon-build.jsonl
python3 scripts/icon_paths.py --build-log target/icon-build.jsonl
python3 scripts/check-app-icons.py --build-log target/icon-build.jsonl
```

`scripts/run-macos.sh` captures `target/macos-build.jsonl` automatically; the
Windows workflow captures `target/windows-build.jsonl`. Add `--bundle PATH` or
`--exe PATH` to the package checker to inspect the actual distributable.
These scripts use only Python's standard library.

For full image representation checks, optionally install Pillow in a local
environment (Windows uses `Scripts/python.exe` instead of `bin/python`):

```sh
python3 -m venv target/icon-tools
target/icon-tools/bin/python -m pip install pillow==13.0.0
target/icon-tools/bin/python scripts/check-icons.py --build-log target/icon-build.jsonl
```

## Native Mac catalog

The build also assembles an Icon Composer package in the generated directory.
Compile its native catalog with Xcode 26+:

```sh
bash scripts/compile-macos-icons.sh "$(python3 scripts/icon_paths.py --build-log target/icon-build.jsonl)"
```

Its `macos/catalog/Assets.car` output remains under the same generated directory.
Mac bundling and the native appearance integration test compile this catalog
automatically and require Xcode 26+. The ICNS remains the silver compatibility
fallback; ordinary Cargo builds do not invoke the asset compiler.
