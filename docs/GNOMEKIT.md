# Experimental GnomeKit1 panel

Start a fresh Kitt process on GNOME Wayland with the GnomeKit provider running.
An existing Kitt process keeps its original environment.

```sh
KITT_GNOMEKIT=1 cargo run --locked --bin kitt -- app
```

Kitt checks for `panel.indicators` and `windows.own` and requests consent once
per connection. The reader and dictation icons open separate cards. Each
opening creates a new GPUI window. Kitt reserves the next top-level window
before creating it and skips Shell Bridge placement for that click. Closing a
card needs no reservation. Other windows created concurrently by the same
process can interfere with this API. Check the first frame on a real desktop.

The experimental icons are static. This mode does not reproduce the legacy
tray menus or change clipboard, shortcuts, selection or HUD behavior.
If the provider is absent, consent is denied or revoked, the provider changes
or placement times out, Kitt returns to Shell Bridge or StatusNotifierItem.
A timeout can indicate missing pidfd support. Check the Kitt log. Restart
without the environment variable to use the normal tray from startup.

## Private bus test

With the Rust dependencies cached, GJS and D-Bus installed, run from Kitt's root.

```sh
bash scripts/test-gnomekit.sh /path/to/GnomeKit
```

The checkout must include the mock provider and API XML. The test checks
denial, both clicks, simulated window placement and revocation. It replaces
GPUI with a test receiver. On a patched desktop also verify opening, closing,
rapid clicks, mixed monitor scales and recovery after disabling the provider.
