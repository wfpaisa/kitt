# Experimental GnomeKit1 panel

Start a fresh Kitt process on GNOME Wayland with the GnomeKit provider running.
An existing Kitt process keeps its original environment.

```sh
KITT_GNOMEKIT=1 cargo run --locked --bin kitt -- app
```

Kitt checks for `panel.indicators` and `windows.own` and requests consent once
per provider session. The reader and dictation icons open separate cards. Each
opening creates a new GPUI window. Kitt reserves the next top-level window
before creating it and skips Shell Bridge placement for that click. Closing a
card needs no reservation. Other windows created concurrently by the same
process can interfere with this API. Check the first frame on a real desktop.

The reader and dictation icons follow playback and recording state. The idle
dictation icon uses Kitt's text-square artwork. With the optional
`indicator-actions` feature, secondary click opens the application's menu
above Shell's revocation item. Middle click toggles pause on the reader or
dictation on the dictation indicator. Scrolling over the reader moves one
sentence back or forward during playback. With `dismiss-outside`, clicking
the wallpaper closes the current popup. Older providers keep primary clicks
and focus-loss dismissal.

When the provider disappears, Kitt uses Shell Bridge or StatusNotifierItem.
On a new owner it checks permissions again, shows a fresh prompt if needed,
then retires the fallback. Denial, revocation and placement timeout stop
automatic retries for this process. Restart without the environment variable
to use the normal tray from startup. Clipboard, shortcuts and selection remain independent.

## Floating indicator

When offered, Kitt requests `windows.overlay` on the panel connection.
The HUD reserves its top or bottom anchor on the selected monitor before
opening the GPUI window. For an explicit monitor, Kitt reapplies the anchor
once after the first frames to recover from an initial position reset. The
frame wait is bounded to 500 ms. The active-monitor option skips this step
so moving the pointer cannot redirect the window during startup.
While the window is open, an explicit anchor follows changes in logical
work areas, including changes in origin only. Closing the surface or
revoking overlay access retires that anchor. Monitor numbers are session
indices and can change when outputs are unplugged.
The monitor picker receives logical work areas and
updates. A disconnected monitor falls back to the active display on the next
placement. Stacking is released when the provider goes away. The HUD keeps
its native Wayland input region so transparent padding passes clicks through.
On Wayland, enable **Pass clicks through the indicator** in the indicator
settings to leave the entire surface input region empty. This disables
hover, drag and playback buttons on the HUD. The panel menus and shortcuts
remain available. Turn the switch off to restore the interactive surface.
This preference defaults to off and does not change keyboard focus policy.

Older providers retain the Shell Bridge path, or compositor placement when
Shell Bridge is absent.

With Kitt running and idle, run `./target/debug/kitt indicador` to preview
the configured HUD for six seconds without starting speech or recording.
The preview respects the hidden setting.

## Private bus test

With the Rust dependencies cached, GJS and D-Bus installed, run from Kitt's root.

```sh
bash scripts/test-gnomekit.sh /path/to/GnomeKit
```

The checkout must include the mock provider and API XML. The test checks
denial, both clicks, simulated window placement and revocation. It replaces
GPUI with a test receiver. On a patched desktop also verify opening, closing,
rapid clicks, mixed monitor scales and recovery after disabling the provider.

## Headless GPUI integration

On GNOME Shell 51 with the GnomeKit lab dependencies, a working GPU and the
pinned GnomeKit revision available locally, run from the Kitt root:

```sh
bash scripts/test-gnomekit-lab.sh /path/to/GnomeKit
```

The optional second argument overrides the pinned Git revision. Use only a
trusted revision with the isolated system bus. The test runs the actual Kitt
binary with silent ALSA output, approves the prompt, clicks both indicators,
checks first-frame coordinates, menu activation and wallpaper dismissal,
checks HUD placement, stacking and input regions, then restarts the provider.
Set `KITT_LAB_SECONDARY=1` to shift a secondary 1280×720 display while
the HUD is visible and check that the same window follows it.
Set `KITT_LAB_PASSIVE=1` to verify that an underlying GTK window receives
exactly one click through the HUD center. Both options can be combined.
After revocation the test restarts the provider again
and verifies that Kitt stays alive without a new prompt. It does not exercise speech or mixed-scale displays.
