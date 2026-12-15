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
cp target/release/{kitt-dictation,type-cursor.svg} "$tmp/"
export PATH="$tmp:$PATH"
cat > "$tmp/parec" <<'MOCK'
#!/bin/sh
exec sleep 10
MOCK
cat > "$tmp/kitt-cohere" <<'MOCK'
#!/bin/sh
echo ready
echo 'partial Una pru'
sleep .5
echo 'final Una prueba.'
sleep .2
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
for mode in auto manual moved; do
    /usr/bin/python3 "$tmp/entry.py" >"$tmp/result" &
    pid=$!
    sleep .6
    xdotool search --name 'Kitt QA' windowfocus
    sleep .3
    args=()
    if [[ $mode != manual ]]; then args+=(--auto); fi
    "$tmp/kitt-dictation" "${args[@]}" < <(sleep .62; printf s; sleep 3) &
    job=$!
    if [[ $mode == moved ]]; then
        sleep .3
        xdotool key Left
    elif [[ $mode == manual ]]; then
        sleep 1.5
        id=$(xdotool search --name 'Dictado de Kitt' | head -1)
        xdotool mousemove --window "$id" 230 32
        sleep .3
        xdotool mousemove --window "$id" 422 32 click 1
    elif [[ $mode == auto ]]; then
        sleep .35
        if xdotool search --onlyvisible --name 'Dictado de Kitt'; then exit 1; fi
    fi
    wait "$job"
    kill "$pid"
    if [[ $mode == moved ]]; then
        test ! -s "$tmp/result"
    else
        test "$(tail -1 "$tmp/result")" = "ABUna prueba. Sí, sí."
    fi
    echo "$mode OK"
done
