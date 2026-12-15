#!/usr/bin/env bash
# Solo en Xvfb y un bus privado. No abre el micrófono del usuario.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} != --isolated ]]; then
    exec env GDK_BACKEND=x11 GIO_USE_VFS=local xvfb-run -a dbus-run-session -- bash "$0" --isolated
fi
export AT_SPI_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" NO_AT_BRIDGE=0
/usr/lib/at-spi2-registryd &
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp target/release/{kitt-dictation,type-cursor.svg,copy-01.svg} "$tmp/"
export PATH="$tmp:$PATH"
cat > "$tmp/parec" <<'MOCK'
#!/bin/sh
exec sleep 10
MOCK
cat > "$tmp/kitt-cohere" <<'MOCK'
#!/bin/sh
echo ready
echo 'partial Una prueba de texto suficientemente larga para alcanzar el ancho máximo de la barra sin recortar los botones.'
sleep .5
echo 'final Una prueba.'
cat >/dev/null
echo 'final Sí, sí.'
echo done
MOCK
chmod +x "$tmp/parec" "$tmp/kitt-cohere"
cat > "$tmp/entry.py" <<'PY'
import gi
gi.require_version("Gtk","3.0")
from gi.repository import Gtk
w = Gtk.Window(title="Kitt QA")
e = Gtk.Entry()
e.set_text("AB")
w.add(e)
w.show_all()
e.grab_focus()
e.set_position(2)
e.connect("changed", lambda e: print(e.get_text(), flush=True))
Gtk.main()
PY
for mode in auto manual shortcut moved copy; do
    /usr/bin/python3 "$tmp/entry.py" >"$tmp/result" &
    pid=$!
    sleep .6
    xdotool search --name 'Kitt QA' windowfocus
    sleep .3
    args=()
    if [[ $mode == auto || $mode == moved ]]; then args+=(--auto); fi
    mkfifo "$tmp/input-$mode"
    exec 3<>"$tmp/input-$mode"
    "$tmp/kitt-dictation" "${args[@]}" <&3 3>&- &
    job=$!
    if [[ $mode == moved ]]; then
        sleep .3
        xdotool key Left
    elif [[ $mode == manual || $mode == copy ]]; then
        sleep 1
        id=$(xdotool search --name 'Dictado de Kitt' | head -1)
        xdotool mousemove --window "$id" 278 32
        sleep .3
        width=$(xdotool getwindowgeometry --shell "$id" | sed -n 's/^WIDTH=//p')
        ((width == 557))
        offset=38
        if [[ $mode == copy ]]; then offset=73; fi
        xdotool mousemove --window "$id" "$((width-offset))" 32 click 1
        if [[ $mode == copy ]]; then
            sleep .5
            /usr/bin/python3 - <<'CHECK'
import gi
gi.require_version("Gtk","3.0")
from gi.repository import Gtk,Gdk
assert Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text()=="Una prueba. Sí, sí."
CHECK
        fi
    elif [[ $mode == auto ]]; then
        sleep .35
        if xdotool search --onlyvisible --name 'Dictado de Kitt'; then exit 1; fi
    fi
    if [[ $mode != manual ]]; then sleep .8; printf s >&3; fi
    sleep .5
    exec 3>&-
    wait "$job"
    kill "$pid"
    if [[ $mode == moved || $mode == copy ]]; then
        test ! -s "$tmp/result"
    else
        test "$(tail -1 "$tmp/result")" = "ABUna prueba. Sí, sí."
    fi
    echo "$mode OK"
done
