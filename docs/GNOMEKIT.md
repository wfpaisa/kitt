# GnomeKit integration

[GnomeKit](https://github.com/wfpaisa/GnomeKit) is a GNOME Shell extension shared by several apps. When it runs, Kitt uses it before its own Shell Bridge extension. Nothing is required: without GnomeKit, Kitt works exactly as before.

## What Kitt uses

| Feature | GnomeKit capability (permission group) | Without it |
| --- | --- | --- |
| Top bar icons for reading and dictation, with their menus, middle click and a state colour (speaking, paused, recording, loading) | `panel.indicators` (desktop) | Shell Bridge indicator, or the StatusNotifierItem tray on KDE and other desktops |
| Widget opened right below the icon that opened it, closed when the user clicks outside | `windows.own` (windows) | Shell Bridge placement |
| Reading HUD at the top or bottom of the chosen monitor, above other windows, on every workspace, without taking focus and without open or close animations | `windows.overlay` (windows) | Shell Bridge placement |
| Reading HUD next to the pointer (indicator position **Cursor**) | `windows.pointer-anchor` (windows) | HUD at the top |
| Dictation inserts text only if the window where it started still has focus; otherwise the text stays in the widget and on the clipboard | `windows.focused` (windows) | Only Shell Bridge's own window check |
| Short notices (voice changed, focus changed) | `shell.osd` (screen) | Desktop notification |

Typing the dictated text, reading the selection and the clipboard still go through Shell Bridge, AT-SPI and the clipboard tools, because GnomeKit does not offer them.

Outside GNOME (KDE and other wlroots desktops) none of this applies: the widget and the HUD use Wayland layer-shell, the selection goes through ext-data-control and dictation pastes with Shift+Insert after KWin confirms the original window. **Pass clicks through the indicator** in the indicator settings empties the HUD's input region on any Wayland desktop.

Each group is independent. If the user revokes one group (for example `screen`), only the features of that group fall back; the others keep using GnomeKit. If GNOME Shell or GnomeKit restarts, Kitt reconnects, reads the remembered permissions again and re-creates its icons. While GnomeKit is not running, Kitt uses Shell Bridge or the tray, so there is never more than one Kitt icon.

## Permissions

Kitt never shows GnomeKit's consent dialog on its own at startup. It asks:

- after the first Kitt command of each GnomeKit start (reading, dictation, the widget, a tray click), for what is still undecided, unless `"gnomekit": false` is set in `settings.json`;
- when the user presses **Allow** in **Settings → Desktop integration → GnomeKit**.

A denial is never asked again on the same connection. GnomeKit remembers decisions for apps it can verify (Flatpak or installed by the system package manager). A local build installed in `~/.local` is "not verified": its decisions last until Kitt or GNOME Shell restarts, unless the user marks it as trusted in GNOME Settings. **Manage permissions** opens that page when GNOME Settings has GnomeKit support.

## Manual test

1. Install GnomeKit and Kitt, log out and back in.
2. Press the reading shortcut: the consent dialog appears once. Allow everything. The Kitt icon moves from Shell Bridge to GnomeKit without a duplicate.
3. Read a text: the HUD appears without animation, does not take focus, and follows you to other workspaces.
4. Open the widget from the icon menu: it opens below the icon; click outside to close it.
5. Start dictation, switch to another window, stop dictation: a notice says the text stayed in the widget.
6. Revoke only the `screen` group from GNOME Settings (or the icon's secondary menu): notices fall back to desktop notifications; the icon and HUD keep working.
7. Restart GNOME Shell (log out and in) or disable and enable GnomeKit: Kitt goes back to Shell Bridge while it is off and returns to GnomeKit when it is on.
8. Set `"gnomekit": false`: no dialog appears on commands; what was allowed before keeps working.
9. On KDE: the tray icon and everything else work as before.
