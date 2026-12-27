# Mic Processor (`mic_filter`)

Real-time microphone conditioner for Windows and macOS. Captures your physical mic, runs a configurable DSP chain, and sends the result to your selected output. Route that output through a separate virtual audio device so Discord / Zoom / browsers can use the cleaned signal as their microphone.

## Processing chain

The default chain preserves the original processing order:

1. **High-pass** (~80 Hz Butterworth) — optional rumble filter  
2. **RNNoise** (`nnnoiseless`) — neural noise suppression at 48 kHz / 480-sample frames  
3. **Downward expander** — quiets residual noise in pauses  
4. **Soft-knee compressor** — evening out speech dynamics  
5. **Gain** — output trim

A separate optional **final-stage peak limiter** runs after every filter and
before mute. It is disabled by default to preserve existing setups.

In **Filter chain**, use **Add filter** to append a processor. Drag the dotted
grip on a filter card to reorder it; a colored line shows the insertion point.
The list scrolls when you hold a dragged filter near the viewport's top or bottom
edge. Release to apply the new order, or press **Escape** to cancel. You can also
use **Up** / **Down** to reorder and **Remove** to delete a filter.
Uncheck **Enabled** to bypass an instance
without losing its settings. Multiple instances of the same type are supported;
each has independent settings and DSP state. An empty chain passes audio through
unless the final limiter or mute is enabled.

Edits apply at the next available audio block without restarting devices. Surviving
instances retain their state when reordered or adjusted. Click **Save** to persist
the chain. Mute always runs after the entire chain; monitor volume is separate.
Changes are not crossfaded, so abrupt gain/order/profile changes can be audible.

### Parametric EQ

Choose **Add filter → Parametric EQ** for three independent bell-shaped bands.
Each band has:

- **Frequency**: 20–20,000 Hz, with a logarithmic slider.
- **Gain**: −18 to +18 dB; 0 dB is flat.
- **Q**: 0.1–12; lower values affect a broader range, higher values a narrower range.
- Its own **Enabled** checkbox, in addition to the whole filter's bypass.

Band centers initially sit at 150 Hz, 1 kHz, and 5 kHz, all at 0 dB with Q = 1,
so adding an EQ initially leaves your audio unchanged. Try a modest low-mid cut
to reduce muddiness or a gentle upper-mid boost for clarity. Boosting multiple
bands can exceed full scale; leave headroom and consider enabling the final limiter.
The EQ does not hard-clip its output.

### Graphic EQ

Choose **Add filter → Graphic EQ** for ten vertical gain faders at **31.5, 63,
125, 250, 500 Hz, 1, 2, 4, 8, and 16 kHz**. Each fader adjusts −12 to +12 dB;
drag or type the numeric value below it for precise adjustment. Scroll
horizontally when the window is too narrow to show all bands.

- **Preamp**: −24 to +12 dB, applied before the bands without hard clipping.
  Use negative trim to leave headroom for boosts.
- **Flat**: resets every fader and preamp to 0 dB without changing filter bypass.
- Bands use overlapping, fixed-Q bell filters (Q ≈ 1.414). Adjusting neighboring
  faders combines their responses; this is not an ideal brick-wall filter bank.

New instances start flat and do not change the signal. The graphic EQ supports
live edits, drag-reordering, independent instances, profile import/export, and
processed headphone replay. It is not added to default or existing chains.
There is no added buffering, lookahead, or automatic gain compensation. Boosts
can exceed full scale; use preamp trim and consider the final limiter.

### De-esser

Choose **Add filter → De-esser** to soften harsh "s" / "sh" sounds. It detects a
band-pass signal and subtracts only that band's attenuated portion from the dry
audio, rather than compressing the whole voice.

| Control | Range | Initial value |
|---------|-------|---------------|
| Center | 2–12 kHz | 6 kHz |
| Q | 0.5–8 | 2 |
| Threshold | −60–0 dBFS | −24 dBFS |
| Ratio | 1–20 | 4 |
| Attack | 0.1–20 ms | 2 ms |
| Release | 10–300 ms | 80 ms |
| Maximum reduction | 0–18 dB | 9 dB |

The threshold refers to the detected band's smoothed envelope, not the full
microphone level. Lower it until sibilants soften; raise it if speech becomes
dull. Higher Q narrows the affected band. Maximum reduction bounds attenuation
at the band center; ratio 1 or maximum reduction 0 gives unattenuated audio.
Attack/release smooth both the detector and attenuation; there is no lookahead,
so the beginning of a fast transient may pass before reduction engages.

Try placing EQ before the compressor, and the de-esser after EQ/compression if
they emphasize sibilance. Use record-and-replay with headphones to tune against
the same speech. Both filters run at 48 kHz without adding buffering, support
multiple independent instances, retain state during edits/reordering, and are
included in saved chains and profiles. Neither is added to default/legacy chains.

### Final-stage peak limiter

Enable **Final-stage peak limiter** below the filter chain to contain sample
peaks, including sudden shouts and compressor makeup gain. Set:

- **Ceiling**: −24 to 0 dBFS (initial value −1 dBFS).
- **Release**: 10–1000 ms (initial value 100 ms).
- **Gain reduction**: live attenuation is displayed in dB with a meter; replay
  has an independent attenuation readout and DSP state.

The limiter uses instantaneous attack and smoothed recovery, with no lookahead
or added buffering. It always runs last, cannot be reordered, and is saved
with the chain. Click **Save** to persist edits, or store them in a named profile.

This is **48 kHz sample-peak limiting, not true-peak limiting**. It cannot undo
clipping in the mic or earlier filters (including the Gain filter's existing
full-scale clamp). Later resampling or positive monitor gain can produce peaks
above the ceiling. Original replay comparison bypasses all DSP, including the
limiter; processed replay includes it.

### Named profiles

Use **Named profiles** to keep setups such as Meetings, Gaming, or Streaming:

- Enter a name and **Save as new** to snapshot the working chain.
- Select a saved profile and **Load selected** to apply it live, without
  restarting devices. Fresh processor state is used on load.
- **Overwrite selected** explicitly replaces its snapshot with current settings.
- **Rename** / **Duplicate** use the name entered in the text box. Duplicate
  copies the selected saved snapshot, not any unsaved working edits.
- **Delete…** requires confirmation and leaves the working chain unchanged.
- The tray's **Profiles (replaces current settings)** submenu loads saved
  profiles directly.

Profiles store filter order, parameters, bypass states, and the final limiter.
They do not change devices, monitor settings, mute, or tuning recordings.
Loading from the window or tray replaces working edits; save a new profile first
if you want to retain them. The panel indicates whether the selected saved profile
matches the current settings. Toolbar **Save** persists working settings but does
not overwrite named snapshots. Profile management and loads save automatically
to the same `config.toml`; any disk-write error is displayed in the status area.

For sharing, expand **Import / export profile TOML**, select a saved profile,
click **Export selected**, then **Copy TOML**. Paste that document into another
instance and **Import as new**. Import does not automatically load the profile.
Imports use a versioned TOML document and reject invalid DSP ranges, non-finite
values, duplicate names (case-insensitive), and documents over 1 MiB. Names are
limited to 80 characters, with up to 128 profiles and 64 filters per profile.

Audio I/O uses **cpal** (WASAPI on Windows) with lock-free **ringbuf** queues and a dedicated DSP thread.

## Prerequisites

For building from source:

1. Current stable [Rust](https://rustup.rs/). The locked dependencies require at
   least Rust 1.88.
2. On Windows, Microsoft's **Desktop development with C++** workload, including
   MSVC and the Windows SDK. Rustup can offer to install these prerequisites.
3. On macOS, Xcode or its command-line tools (`xcode-select --install`).

Rustup installs `cargo`, which downloads and compiles the dependencies listed in
`Cargo.toml`. Keep `Cargo.lock` and use `--locked` to preserve their versions.
There is no separate RNNoise library or model download.

For sending processed audio to other apps on Windows, also install
[VB-Audio Virtual Cable](https://vb-audio.com/Cable/) (donationware). The driver
is not needed to compile the app. A downloaded Windows executable does not
require Rust or the C++ build tools.

### Windows audio routing

1. Install VB-Cable and reboot if prompted.
2. Run this app and set **Output** to **CABLE Input** (auto-selected when detected).
3. In Windows Sound settings, set **CABLE Output** as the default *communication* device, **or** pick **CABLE Output** as the mic inside Discord/Zoom/etc.
4. Set **Input** in this app to your physical microphone.

> Do **not** set CABLE Output as the Windows default *playback* device, or you may get a feedback loop.

## Build & run

### macOS development

Building the app bundle with its native light/dark icon catalog requires
Xcode 26 or newer. The launcher compiles that catalog before signing.

Install stable Rust with `rustup` by following the
[official Rust installation instructions](https://rust-lang.org/tools/install/).
Rustup installs both the compiler (`rustc`) and Cargo. Open a new terminal after
installation, then verify they are available:

```sh
rustc --version
cargo --version
```

The Mac app launcher also uses Python 3's standard library to locate Cargo's
generated packaging resources. Plain Cargo builds generate icons entirely with
Rust build dependencies.

From this repository, run the checks and launch the development app:

```sh
cargo test --locked
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
./scripts/run-macos.sh
```

The launcher builds an optimized executable and packages it as
`target/release/Mic Processor.app`, including a microphone permission description
and a local ad-hoc signature. It opens the bundle, which can also be launched
from Finder. Allow microphone access when macOS asks. Close the app before
rebuilding it. This is a local development bundle, not a notarized distribution.

For the first audio test, connect headphones, choose your physical mic as
**Input**, and choose the headphone device as **Output**. The main output always
receives processed audio; it does not require **Mic Test**. When output and
monitor are the same device, the separate monitor stream is disabled, so
record-and-replay is unavailable on that route. Keep auto-start disabled until
the correct devices are selected. Avoid routing the mic into nearby speakers.

This direct headphone test does not create a virtual microphone for other Mac
apps. That requires a separately installed virtual audio device and routing it
as the main output, with headphones as the monitor.

macOS settings are stored in:

`~/Library/Application Support/com.mic-processor.mic-processor/config.toml`

### Windows from source

Copy or clone the repository onto Windows, install the prerequisites above,
then run these commands in PowerShell from the directory containing `Cargo.toml`:

```powershell
rustc --version
cargo --version
cargo test --locked
cargo build --release --locked
.\target\release\mic_filter.exe
```

The optimized executable is `target\release\mic_filter.exe`. These commands
build for the Windows machine's native architecture. The GitHub Actions build
below explicitly targets Intel/AMD x64.

A settings window and system-tray icon appear. Tray actions: Open settings,
Start/Stop, Toggle mute, Toggle mic test, Profiles, Quit.

### Tray status and output activity

The tray uses a studio VU meter to distinguish Mic Processor from Windows'
microphone privacy indicator:

| Icon | Meaning |
|------|---------|
| Gray hollow gauge with stop badge | Processing stopped |
| Red gauge with horizontal mute badge | Processing running, output muted |
| Green hollow gauge, needle left | Processing running quietly |
| Green filled gauge, white needle right | Processed output activity |

Activity follows the live main output **after all filters, limiter, and mute**.
Peaks at or above −50 dBFS activate it; a 300 ms hold prevents speech from
flickering. Settings can remain hidden: the tray polls every 100 ms and returns
to quiet within about 400 ms after the last qualifying block. Input sound alone
and monitor-only replay do not activate it. This indicates audio produced by
the processing chain, not confirmation that another app received it.

Stopped takes priority over mute; mute takes priority over activity. The tooltip
also shows mute and Mic Test enabled/disabled, including when processing stops.
Mic Test does not change the gauge. The application uses a studio-instrument
icon: **silver in light mode, graphite in dark mode**, with a cream dial and
green needle. The running Windows taskbar/window icons follow the Windows
system color mode. The running Mac Dock icon follows the application's effective
light/dark appearance directly, including when macOS **Icon & widget style** is
set to **Default**. Finder and non-running Mac icons use the native catalog and
follow that separate system icon-style setting.
Windows EXE/desktop and pinned shortcut icons use a static silver fallback;
the embedded graphite icon is available as an alternate shortcut icon.
Live audio state belongs to the unchanged tray icons.

Editable SVGs and PNG masters live in `assets/icons/source/`; Cargo generates
PNG/ICO/ICNS exports under `target/` before compilation. See
[icon build and validation instructions](assets/icons/README.md). Normal builds
do not need the developer image-export tools. On macOS, use
`scripts/run-macos.sh --no-open` to build/sign the icon-bearing app bundle without
opening it or starting audio.

### Minimize to the tray

On Windows and macOS, the title-bar **Minimize** and **Close** buttons hide the
settings window while audio processing continues. The app disappears from the
Windows taskbar or macOS Dock, leaving only its tray/menu-bar icon. Choose
**Open settings** from that icon's menu to restore the window. Choose **Quit**
in the app or tray menu to stop processing and exit.

To launch with only the tray icon, enable **Startup → Start minimized to tray**,
click **Save**, then restart the app. If the tray icon cannot be created,
tray-only hiding is disabled so the app remains accessible.

### Launch automatically at login

Enable **Startup → Launch at login** to open Mic Processor whenever you sign in
after starting or restarting your computer. It is off by default and applies
immediately; no **Save** is needed. Uncheck it to remove the startup registration.
Any registration error appears beside the checkbox. This starts the app in your
desktop session, after sign-in.

Combine it with **Start processing on launch** to start the audio engine, and
**Start minimized to tray** to keep settings hidden. Click **Save** after changing
those two options so they apply on the next launch. Verify your selected devices
before enabling automatic audio processing.

If automatic processing cannot open its devices, settings stays visible even
when **Start minimized to tray** is enabled. Once your devices are ready, click
**Start** to retry. Device startup is attempted once; there is no automatic retry.

On Windows, registration uses only your account's startup entry and needs no
administrator access. Windows can independently disable it in **Settings → Apps
→ Startup** or Task Manager; re-enable **Mic Processor** there if necessary.
Keep the executable in a stable location. If you move it, open the new copy and
toggle **Launch at login** off and on to update the registered path.
The panel warns when the registered command differs from the currently open
copy and reminds you to check Windows' separate startup permission. The app never
overrides a Windows startup disable.

On macOS 13 or later, open the packaged **Mic Processor.app** (for local builds,
use `scripts/run-macos.sh`). Bare `cargo run` executables cannot register as a
login item. If approval is required, the panel directs you to **System Settings
→ General → Login Items**. The checkbox refreshes the OS registration status
while the Startup panel is visible; ordinary launches and saving settings do not
register or re-enable the login item. Disable the option before removing the app.

### Download a Windows build from GitHub Actions

The **Windows build** workflow runs on pushes to `main`, pull requests,
and manual dispatch after the workflow is on the default branch. It
checks formatting, runs Clippy and the hardware-independent tests, then builds
an optimized `x86_64-pc-windows-msvc` executable on a Windows runner with MSVC
and the Windows SDK installed.

1. Open the repository's **Actions** tab on GitHub.
2. Select **Windows build**, then a successful run for the commit you want.
3. Download **mic-filter-windows-x64** from the run's **Artifacts** section
   while signed into GitHub. Artifacts are retained for 30 days.
4. Extract the archive on an Intel/AMD Windows 10 or 11 PC and launch
   `mic_filter.exe`.
5. Install VB-CABLE separately and follow **Windows audio routing** above:
   physical mic → app → **CABLE Input**, then select **CABLE Output** as the
   microphone in Discord/Zoom.

The artifact contains the executable and this README. It is an unsigned app,
not an installer, and does not install drivers or configure audio devices.
CI validates the build and tests; it does not test a real microphone, tray, or
VB-CABLE route. Those still need a Windows hardware check.

### Download a Mac build from GitHub Actions

For **Apple silicon Macs**; no Rust or build tools are needed. Main pushes and
manual runs publish downloads for 30 days. PR Mac checks are advisory and do not
publish downloads or gate merging.

1. In GitHub **Actions → macOS build**, open a successful main or manual run
   and download **mic-filter-macos-arm64** while signed in.
2. Extract the download, then the `mic-filter-macos-arm64.zip` inside it.
3. Before launching, connect headphones and select them as your Mac's sound
   output. Processing can start automatically; check any saved output route too.
4. Move **Mic Processor.app** to **Applications**, open it, and allow microphone
   access. The app is ad-hoc signed and unnotarized. If macOS blocks a build you
   trust, use **System Settings → Privacy & Security → Open Anyway** after trying
   to open it ([Apple's instructions](https://support.apple.com/en-us/102445)).
5. Select your microphone as **Input** and headphones as **Output**, then click
   **Apply devices (restart)** if running or **Start** if stopped.

To send processed audio to Discord/Zoom/etc., install a virtual audio device
separately, select it as this app's output, apply the device change, and select
its input in the other app. No driver is bundled. Opening the downloaded app,
microphone permission, and audio routing still need a tester check.

### Mic test (monitor)

Use **Mic Test** to play the *filtered* signal to headphones/speakers so you can verify RNNoise and dynamics without opening Discord:

1. Start processing.
2. Choose a **monitor playback device** (headphones preferred — avoid speakers next to the mic).
3. Click **Apply monitor device** if you changed it.
4. Toggle **Mic Test ON** (toolbar, tray, or the Mic Test section).
5. Watch the **green / yellow / red** level bars while speaking.

| Zone | Range |
|------|--------|
| Green | below −12 dBFS |
| Yellow | −12 to −6 dBFS |
| Red | above −6 dBFS |

Monitor volume is independent of the VB-Cable output gain.

### Record-and-replay tuning

Use **Record & replay tuning** to adjust filters against the same speech:

1. Start processing and select/apply a headphone monitor device.
2. Click **Record dry mic**, speak normally, then **Stop recording / replay**.
   Recording stops automatically at 30 seconds. It captures 48 kHz mono audio
   before all filters and mute; muting the output does not stop recording.
3. Click **Loop in headphones**. This enables Mic Test and loops the clip through
   a separate copy of the current filter chain. Edit filters as usual to hear
   their effect without speaking again.
4. Switch **Original** / **Processed** to compare. Optional approximate RMS
   matching attenuates the louder signal with roughly 500 ms smoothing; it does
   not boost quiet audio, measure perceptual loudness, or prevent clipping.
5. Stop replay to return to live monitoring. **Record new clip** replaces the
   previous recording; **Clear clip** discards it.

**Replay is monitor-only and is never sent to the virtual cable. The cable keeps
transmitting your live, filtered microphone during tuning.** Global mute silences
both outputs, and monitor volume remains independent. Use headphones, not speakers.
The level meters continue to show the live input/cable signal, not replay.

Clips are held only in memory (about 5.8 MB maximum), not saved or exported.
Stopping/restarting devices stops recording/replay but retains the clip until you
clear it or quit. Replay is paced by incoming mic blocks, so capture must remain
active. Filter state persists across loop boundaries; edits and loop seams are
not crossfaded and can be audible.

## Configuration

Persisted to:

`%APPDATA%\mic-processor\mic-processor\config.toml`

(via the `directories` crate project path)

| Setting | Meaning |
|--------|---------|
| `input_device` / `output_device` | Friendly device names |
| `filters` | Ordered list of independent filter instances |
| `limiter` | Final-stage `enabled`, `ceiling_db`, and `release_ms` |
| `profiles` | Named snapshots containing `name`, `filters`, and `limiter` |
| `filters[].id` | Stable instance identity (assigned automatically if omitted) |
| `filters[].type` | `high_pass`, `rnnoise`, `expander`, `compressor`, `gain`, `parametric_eq`, `graphic_eq`, or `de_esser` |
| `filters[].enabled` | Bypass toggle for this instance |
| `parametric_eq` fields | Exactly three `bands`, each with `enabled`, `frequency_hz`, `gain_db`, and `q` |
| `graphic_eq` fields | `preamp_db` and exactly ten `gains_db` values in ascending band-frequency order |
| `de_esser` fields | `frequency_hz`, `q`, `threshold_db`, `ratio`, `attack_ms`, `release_ms`, and `max_reduction_db` |
| Other filter fields | `cutoff_hz`, `gain_db`, or dynamics parameters as appropriate |
| `start_processing` | Auto-start engine on launch |

Legacy configs are migrated automatically, preserving filter values, bypass flags,
and the original order. An explicit `filters = []` means no filters, not defaults.
Older configs without limiter/profile settings load with the limiter disabled
and no saved profiles. New saves use the ordered format. For example:

```toml
[[filters]]
id = 1
type = "high_pass"
enabled = true
cutoff_hz = 80.0

[[filters]]
id = 2
type = "gain"
enabled = true
gain_db = -3.0
```

The UI publishes filters and limiter together as complete chain snapshots. DSP uses a non-blocking mutex read at
block boundaries; device callbacks do not access it. Filter construction and
reconfiguration happen on the dedicated DSP thread only when settings change.
Device changes need **Apply devices (restart)**.

## Latency & performance

- Target path: shared-mode WASAPI via cpal, 10 ms RNNoise frames, small ring priming (~20 ms).
- Expect roughly **30–50 ms** perceived latency depending on device buffer sizes.
- Underrun/overrun counters are shown in the UI for debugging.

## Project layout

```
src/
  main.rs          # startup + egui event loop
  ui.rs            # application/layout coordinator
  ui/
    state.rs       # shared application actions and settings state
    panels.rs      # toolbar, levels, monitor, devices, startup
    profiles.rs    # named profile management and TOML exchange
    tuning.rs      # dry recording and headphone replay controls
    devices.rs     # reusable device selectors
    filters.rs     # ordered filter editor
    graphic_eq.rs  # ten-band vertical faders, preamp, and flat reset
    widgets.rs     # meters and atomic sliders
    tray.rs        # tray ownership, events, and icon
    tests.rs       # hardware-independent UI smoke tests
  config.rs        # app config and TOML persistence
  config/
    filters.rs     # typed filter settings and defaults
    legacy.rs      # backward-compatible loading and ID normalization
    live.rs        # shared DSP snapshots and global atomics
    profiles.rs    # profile validation, snapshots, and versioned TOML exchange
    tests.rs       # serialization and migration regression tests
  audio/
    devices.rs     # enumeration and device routing policy
    engine.rs      # stream lifecycle and worker ownership
    streams.rs     # format/config selection and callback construction
    samples.rs     # allocation-free PCM conversion and ring I/O
    processing.rs  # DSP worker, output sinks, buffered resampling
    meters.rs      # shared peak meters
    tuning.rs      # bounded in-memory recording and monitor-only looping
  dsp/             # processors, common math, filter factory, ordered chain
    biquad.rs      # stable bell/band-pass building block
    parametric_eq.rs # three independent parametric bell bands
    graphic_eq.rs  # ten fixed-Q bands and preamp trim
    de_esser.rs    # band-selective sibilance reduction
plan.md
```

## Non-goals (v1)

- Acoustic echo cancellation
- VST hosting
- Full cross-platform polish (Windows-first; macOS has a local development
  launcher and supports direct headphone testing)
- Automatic VB-Cable install

## Adding a new built-in filter

1. Add typed settings and a `FilterSettings` / `FilterKind` variant in `src/config/filters.rs`,
   including its label and defaults in `FilterKind::ALL`.
2. Implement `AudioFilter` (`configure` and in-place `process`, mono 48 kHz) and
   register construction in `src/dsp/filter.rs`. Processor state belongs to each
   instance. The chain handles ordering and bypass without filter-specific code.
3. Add parameter widgets to `src/ui/filters.rs` and DSP/config regression tests.

Run `cargo test` and `cargo clippy --all-targets` to validate changes.

## License

MIT
