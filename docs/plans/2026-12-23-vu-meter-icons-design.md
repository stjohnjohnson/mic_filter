# VU meter identity and output activity

## Approved visual direction

The tray currently ships a static teal circle. The user selected a distinctive
studio VU meter rather than a microphone resembling Windows' privacy indicator.
The approved state treatments are shown in the saved reference below.

![Approved VU meter reference](assets/vu-meter-approved-reference.png)

| Tray state | Appearance |
| --- | --- |
| Stopped | Gray hollow semicircular gauge, left needle, small square stop badge |
| Muted | Red hollow gauge, left needle, diagonal mute slash |
| Running quietly | Green hollow gauge, left needle |
| Output active | Solid green half-disk, white needle pointing up and right |

Keep the broad baseline and two tick marks, adapting stroke widths for small
sizes. Use emerald `#18B66A`, gray `#9098A0`, red `#E04545`, and white. The reference
defines the visual direction; redraw the geometry cleanly rather than cropping
icons out of the generated comparison image. Tray assets have transparent outer
backgrounds; hollow interiors remain transparent. Check gray on both taskbar
themes before finalizing contrast. No blinking or continuously moving needle.

The latest user request also includes an application icon and macOS Dock icon.
Use the solid green gauge with white right needle as the stable app identity,
centered with padding in a square transparent canvas, without tray status badges.
The app/Dock icon stays fixed; the tray alone reports live state. Retain the
existing display name **Mic Processor** and bundle identifier. Renaming is outside
this change.

## Proposed activity behavior

These engineering defaults implement the selected activity-indicator approach:

- Measure finite samples in the live main output block after all filters,
  final limiter, and global mute, at the existing `meters.push_output(&work)`
  call in `src/audio/processing.rs`.
- Detect sample peaks at or above **−50 dBFS** (linear amplitude approximately
  `0.0031622777`). This signals output energy, not speech recognition. Exact
  nonzero detection would leave the icon active on negligible residual noise.
- Latch qualifying blocks atomically so a short burst between UI frames is not
  missed. After the UI sees activity, hold Active for **300 ms** from the most
  recent observation. Use elapsed time, not frame counts.
- Poll at most every **100 ms** while the settings window is hidden. Visible
  settings may retain their current 33 ms repaint cadence. Normal activation
  latency is at most one poll; quiet follows within about 400 ms after the final
  qualifying block, allowing for poll phase and ordinary event-loop scheduling.
- Priority: **Stopped → Muted → Active → Running quietly**. Stop or mute
  overrides activity immediately on the next UI update and resets its hold.
  Clear pending activity on engine stop/restart and mute transitions.
- Input audio alone cannot activate the icon. Monitor-only replay cannot
  activate it. Mic Test settings do not change the glyph; show enabled/disabled
  in the tooltip without confusing that setting with detected output.
- The signal is measured before output resampling and device delivery. It means
  the filter chain produced audio, not that another application received it or
  a physical playback device is working.

Activity is transient and is not persisted. Do not add threshold settings,
voice detection, per-level needle animation, or a new error glyph in this change.
The existing detailed error status remains in settings; failed startup selects
Stopped using actual engine state, not the startup preference.

## Implementation boundaries

Add an independent activity latch to `LevelMeters`; do not read its decaying
`output_peak` for tray activity. Today meter decay occurs only in the visible
settings view. The new latch plus elapsed-time hold works with settings hidden,
silence, or a stalled source, without changing existing level-meter behavior.
The DSP worker only performs an atomic publish for qualifying output; native
tray work stays on the UI thread.

Separate the four-state selector, time-based activity hold, and cached icon
loading. Synchronize after tray actions and window controls, including hidden
settings. Native setters run only when their corresponding image or tooltip
changes. A failed native update must not be cached as successfully applied;
retry after a bounded delay rather than logging every frame. Preserve tray
unavailable/window accessibility and Windows hidden-window wakeup behavior.

Create editable SVG masters and checked-in PNG exports. Exporting assets is a
developer operation; normal Cargo builds consume committed files and need no
Python or graphics tooling. Supply tray PNGs at 16, 20, 24, 32, and 48 px, a
1024 px app PNG and standard downscaled app sizes, a multi-resolution Windows
ICO, and macOS ICNS. Use the 32 px tray raster in the existing tray API and check
its system scaling at 100%, 125%, 150%, and 200% on Windows.

Wire the app PNG to eframe's viewport icon. Embed the ICO in the Windows EXE
using a Windows-only `winresource` build dependency and build script. Put the
ICNS in the macOS bundle's `Contents/Resources`, add `CFBundleIconFile`, and copy
it before the launcher's existing signing step. Do not install an app or launch
audio merely to validate packaging.

## Verification and acceptance

Automated tests cover activity threshold boundaries, short bursts, time-based
expiry, stop/mute priority, source absence, startup failure, distinct decoded
icon states, and main-output versus monitor-replay activity. Tests use supplied
`Instant` values for the hold; they do not sleep to verify timing. Existing
audio-processing, window wakeup, profile, and DSP tests must still pass.

Inspect actual exported artwork at 16–32 px on light and dark backgrounds.
Verify icon PNG dimensions/alpha and ICO/ICNS contents, the macOS plist and
resource location, and the Windows executable resource in a native Windows
build. Native tray/Dock rendering and audio behavior need explicit platform
checks; record any that cannot be performed on the available machine.

## Current workspace and execution boundary

Before planning was requested, a provisional state-icon change was made in
`src/main.rs`, `src/ui.rs`, `src/ui/tray.rs`, and new
`src/ui/tray/status.rs`. It uses circles/squares and a Mic Test badge; that artwork
is superseded. Its state synchronization wiring can be reused after review.
One mute-image regression test passed, but this prototype has not had full
suite validation. Do not mistake it for the approved implementation or include
it in a documentation-only commit.

This design and the associated implementation plan are the current deliverable.
Implementation remains paused pending plan review.

## Tooling references

- [eframe icon loading](https://docs.rs/eframe/0.29.1/eframe/icon_data/fn.from_png_bytes.html)
- [Windows resource build helper](https://docs.rs/winresource/0.1.34/winresource/)
- [CairoSVG developer asset export](https://cairosvg.org/documentation/)
- [Pillow PNG, ICO and ICNS handling](https://pillow.readthedocs.io/en/stable/handbook/image-file-formats.html)
