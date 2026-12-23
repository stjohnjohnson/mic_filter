# VU Meter Icons and Output Activity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Execute in this session unless the user chooses delegation.

**Goal:** Give Mic Processor a consistent VU meter identity for its tray, app,
and Dock, with the tray showing real processed-output activity.

**Architecture:** Checked-in SVG/PNG assets define four tray states and one
stable app identity. The DSP worker publishes a thresholded output-activity
latch; a UI-owned elapsed-time tracker selects the tray state and updates native
resources only on changes. Platform packaging consumes the same app artwork.

**Tech Stack:** Rust 2024, existing eframe/egui 0.29, tray-icon 0.19 and image
0.25; Windows-only winresource 0.1.34 build dependency; developer-only CairoSVG
and Pillow for asset exports.

**Spec:** [VU meter design](../../plans/2026-12-23-vu-meter-icons-design.md)

## Global Constraints

- Rust minimum remains 1.88; preserve `Cargo.lock` and use `--locked` for checks.
- Retain **Mic Processor** and `com.mic-processor.mic-processor`.
- Green `#18B66A`, gray `#9098A0`, red `#E04545`, white; transparent tray backgrounds.
- Threshold **−50 dBFS**, linear amplitude approximately `0.0031622777`;
  activity hold **300 ms**; hidden repaint interval **100 ms**.
- Priority: **Stopped → Muted → Active → Running quietly**.
- Observe live main output after filters, limiter and mute; exclude replay.
- No new runtime dependencies, persisted settings, voice detection or blinking.
- No native UI calls, locks or allocations added to the audio activity publish.
- Normal builds consume committed assets; asset export tools are developer-only.
- Preserve minimize-to-tray, missing-tray fallback, and Windows menu wakeups.
- Adapt the existing provisional edits; do not revert unrelated workspace work.

## Review Focus

- Hidden settings or stalled input must not leave Active stuck: Tasks 2 and 3.
- Startup failure and stopped/muted precedence must override held output: Task 3.
- A brief burst must survive between polls; subthreshold noise must stay quiet: Task 2.
- Monitor replay must not imply live processed main output: Task 2.
- Native resource failures, high DPI, and bundled app resources must work outside
  the repository's current working directory: Tasks 1, 3 and 4.

## Task 1: Produce and verify the approved icon family

**Files:**
- Reference: `docs/plans/assets/vu-meter-approved-reference.png`.
- Create: `assets/icons/source/{stopped,muted,running,active,app}.svg`.
- Create: `assets/icons/tray/{stopped,muted,running,active}-{16,20,24,32,48}.png`.
- Create: `assets/icons/app/app-{16,20,24,32,48,64,128,256,512,1024}.png`.
- Create: `assets/icons/app/mic-processor.ico`, `assets/icons/app/mic-processor.icns`.
- Create: `scripts/generate-icons.py`, `scripts/check-icons.py`, `assets/icons/README.md`.
- Create: `src/icons.rs`; register `mod icons;` in `src/main.rs`.

**Interfaces:**
- Produce `pub(crate) enum TrayVisual { Stopped, Muted, Running, Active }`,
  deriving `Clone, Copy, Debug, PartialEq, Eq`.
- Produce `pub(crate) fn tray_png(visual: TrayVisual) -> &'static [u8]`
  selecting an embedded 32 px PNG.
- Produce `pub(crate) const APP_PNG: &[u8]` embedding `app-256.png`.

- [ ] **1. Write asset-contract tests in `src/icons.rs`.** Decode each returned
  PNG using the existing image crate. Assert width and height equal 32, a
  transparent corner, and pairwise-distinct pixel buffers. Check a hand-selected
  interior pixel is transparent in Running and opaque green in Active, and
  a right-needle pixel is white in Active. Decode `APP_PNG` as 256×256 RGBA.
- [ ] **2. Run `cargo test --locked icons::tests`.** Confirm failure because the
  assets/interfaces do not exist yet; do not accept a passing placeholder.
- [ ] **3. Draw SVG masters using the approved reference.** Stopped and Muted
  keep their approved badges/slash. Running is entirely green and hollow with
  the needle left; Active is green filled with a white right needle. App uses
  the Active mark, centered with roughly 10% square-canvas padding and no badges.
  Keep small-size strokes and tick marks legible; do not crop the reference PNG.
- [ ] **4. Implement `scripts/generate-icons.py`.** Render SVGs to the specified
  sizes with CairoSVG; package app frames using Pillow. ICO includes 16, 20,
  24, 32, 48, 64, 128, 256 px frames. ICNS includes 16, 32, 64, 128, 256, 512,
  1024 px representations. Commit exports so Cargo never invokes this script.
  Record tested tool versions and regeneration commands in `assets/icons/README.md`.
- [ ] **5. Implement the Rust interfaces and `scripts/check-icons.py`.** The
  latter checks dimensions, transparency, ICO frame sizes and ICNS contents,
  exiting nonzero for missing/invalid frames. It may use the developer Pillow
  dependency. Document setup without changing the user's global Python install.
- [ ] **6. Run `python3 scripts/check-icons.py` and
  `cargo test --locked icons::tests`.** Expect exit 0. Generate a contact sheet
  from actual exports at 16, 20, 24 and 32 px against dark and light backgrounds;
  inspect it and correct unreadable geometry before integration.
- [ ] **7. Commit only this task's assets, helpers and Rust module** using a
  Conventional Commit with explanatory body paragraphs. Do not accidentally
  commit the provisional tray wiring in the same change.

## Task 2: Publish fresh processed-output activity

**Files:** Modify `src/audio/meters.rs`, `src/audio/engine.rs`,
`src/audio/processing.rs` (tests), `src/ui/state.rs`.

**Interfaces:**
- Add private `output_activity_pending: AtomicBool` to `LevelMeters`.
- Add `pub(crate) fn take_output_activity(&self) -> bool`, atomically swapping
  pending to false, and `pub(crate) fn clear_output_activity(&self)`.
- Existing `push_output(&self, samples: &[f32])` publishes pending=true when
  any finite sample's absolute value meets the threshold. Silence never clears
  a pending event before consumption. Preserve existing peak-meter behavior.

- [ ] **1. Add meter tests** asserting a sample of `0.001` does not publish,
  `0.004` and `-0.004` do, and the exact linear threshold qualifies. A burst
  followed by silence before consumption still returns true once, then false.
  NaN/infinite-only samples and empty blocks do not publish. Clearing discards
  a pending event without altering existing peak values.
- [ ] **2. Run `cargo test --locked audio::meters::tests`.** Verify the new
  assertions fail before implementation; existing meter behavior must survive.
- [ ] **3. Implement the latch and lifecycle resets.** Use relaxed atomics:
  the flag communicates an event, not access to other memory. Publish from
  existing `push_output` after DSP/mute. Clear after the worker has joined in
  `AudioEngine::stop`, covering both explicit stop and start's initial stop.
  Clear on both mute transitions in `AppState::toggle_mute`.
- [ ] **4. Add worker integration coverage.** Extend the existing ring-buffer
  fixture in `src/audio/processing.rs`: nonzero input filtered to silence does
  not publish; an above-threshold live cable block does; global mute suppresses
  new events after old ones are consumed; replay of a nonzero recording while
  the live main path is silent does not publish. Assert actual cable/monitor
  samples as well as activity, using existing synchronization rather than
  sleeping for the 300 ms UI hold. Test engine-stop and mute actions discard
  already pending events using hardware-independent state fixtures.
- [ ] **5. Run `cargo test --locked audio::` and the affected UI action tests.**
  Expect no regressions in resampling, replay routing, limiter or PCM behavior.
- [ ] **6. Commit the detector and lifecycle resets** with a Conventional
  Commit and explanatory body paragraphs.

## Task 3: Select and synchronize the live tray state

**Files:** Modify `src/ui/tray/status.rs`, `src/ui/tray.rs`, `src/ui.rs`,
`src/main.rs`, `src/ui/tests.rs`; add `src/ui/tray/status/tests.rs` as needed.

**Interfaces:**
- In `status.rs`, define `OutputActivityTracker` with
  `pub(super) fn update(&mut self, now: Instant, running: bool, muted: bool,
  detected: bool) -> TrayVisual`. Give it `Default` and a 300 ms hold.
- Replace provisional `TrayStatus` fields/rendering with a snapshot containing
  `visual: TrayVisual`, `muted: bool` and `monitor_enabled: bool` and a
  `tooltip(&self) -> String` method. Snapshot uses actual engine state.
- Retain `TrayController::new(cc, &state)` and
  `sync_status(&mut self, state: &AppState)`; the controller owns the tracker,
  consumes the latch once per update, and caches four decoded native icons.

- [ ] **1. Write deterministic status tests.** At a supplied `t0`, an event
  while running selects Active; no event at `t0+299 ms` remains Active; no
  event at `t0+300 ms` selects Running. An event at `t0+250 ms` extends the
  hold until `t0+550 ms`. Stopped beats mute/activity; mute beats held activity;
  resuming after an observed stop/mute without fresh activity selects Running.
  The same elapsed timestamps produce the same result at 33 and 100 ms polling.
- [ ] **2. Add snapshot/action tests.** Startup preference true with no running
  engine selects Stopped. Mute changes tooltip information even while stopped.
  Mic Test toggles tooltip enabled/disabled without changing `TrayVisual`.
  Tooltip names Stopped, Muted, Running (quiet), or Output active explicitly.
- [ ] **3. Run `cargo test --locked ui::tray::`.** Verify failures against the
  provisional square/circle implementation, then implement selector/snapshot.
  Remove the superseded blue Mic Test badge and runtime pixel generator.
- [ ] **4. Wire the real assets and polling.** Initialize from actual state;
  consume `take_output_activity()` after processing tray and settings actions,
  including when hidden. Keep visible 33 ms refresh; replace hidden 250 ms with
  100 ms. Native icon updates depend on `visual`, not tooltip-only fields.
  No drawing, decoding or filesystem reads per frame. Activity expires even
  when no new output blocks arrive, independently of `LevelMeters::decay`.
- [ ] **5. Handle native update failures.** Track successfully applied icon
  and tooltip separately; retain dirty state on failure, retry no more often
  than once a second, and log once per failure episode. Keep missing-tray
  fallback intact. Verify retry timing/dirty-state transitions in a small pure
  bookkeeping test rather than mocking the OS icon API.
- [ ] **6. Verify transitions on the native tray when available.** Test Start,
  Stop and Mute from both tray and toolbar; hide settings and speak, go quiet,
  mute/unmute and stop/restart. Active appears on output and clears after quiet;
  Mic Test/replay alone cannot light it. Check icon stability and tooltip text.
  Recheck Windows hidden-window menu wakeup; label unavailable Windows checks
  as pending rather than assuming a local macOS test proves them.
- [ ] **7. Run `cargo test --locked ui::`**, then commit the approved tray
  integration with a Conventional Commit and explanatory body paragraphs.

## Task 4: Apply the identity to the app, Dock and executable

**Files:** Modify `src/main.rs`, `Cargo.toml`, `Cargo.lock`,
`packaging/macos/Info.plist`, `scripts/run-macos.sh`, `README.md`;
create `build.rs` and `scripts/check-app-icons.py`.

**Interfaces:**
- Use `icons::APP_PNG` with `eframe::icon_data::from_png_bytes` and
  `ViewportBuilder::with_icon` for the native window/taskbar icon.
- Windows build script embeds `assets/icons/app/mic-processor.ico` using
  `winresource::WindowsResource::new().set_icon(...).compile()`; fail clearly
  when resource compilation fails. Add target-Windows build dependency
  `winresource = "0.1.34"`, update the lockfile intentionally, and guard both
  reference and dependency appropriately so normal macOS builds succeed.
- Set `CFBundleIconFile` to `mic-processor.icns`; launcher copies it into
  `Contents/Resources/mic-processor.icns` before its existing codesign command.

- [ ] **1. Add package assertions in `scripts/check-app-icons.py`.** Always
  check source plist's icon basename matches the checked-in ICNS. Optional
  `--bundle PATH` validates the actual bundle plist, resource file and icon
  representations without starting the app. Optional `--exe PATH` on Windows
  checks executable icon resources using Win32 resource APIs via Python ctypes.
  Run against the current packaging and confirm the missing icon metadata fails.
- [ ] **2. Wire viewport, Windows resource build and macOS packaging** using
  the interfaces above. Emit Cargo rerun directives for the ICO and build script.
  Bundle only the committed ICNS; no graphics export tools run during packaging.
  Preserve bundle identifier, microphone permission text and signing behavior.
- [ ] **3. Update README.** Explain the four tray meanings, main-output
  measurement, −50 dBFS threshold/300 ms hold, fixed app/Dock identity, and icon
  regeneration instructions. Replace the existing static teal-icon description.
- [ ] **4. Run the full checks:** `python3 scripts/check-icons.py`,
  `python3 scripts/check-app-icons.py`, `cargo fmt --all -- --check`,
  `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`,
  and `cargo build --release --locked`. All must exit 0 before completion.
- [ ] **5. Validate platform packaging.** On macOS stage a bundle with the
  updated plist/resources without launching it; run `plutil -lint` on its plist,
  `python3 scripts/check-app-icons.py --bundle PATH`, and codesign verification
  after signing. Inspect Finder/Dock artwork if launching is authorized.
  On Windows run the repository's existing native x64 workflow commands and
  `python scripts/check-app-icons.py --exe target/x86_64-pc-windows-msvc/release/mic_filter.exe`;
  inspect Explorer, taskbar and tray at 100%, 125%, 150%, 200% scaling. Record
  checks requiring an unavailable platform or real microphone as outstanding.
- [ ] **6. Commit the app packaging integration** with a Conventional Commit
  and explanatory body paragraphs; summarize automated and native results.

## Execution boundary

This is a plan, not authorization to resume implementation. Review the spec and
engineering defaults before execution. The early provisional code remains
uncommitted and will be replaced/adapted in Tasks 1 and 3. Do not ship it as-is.
