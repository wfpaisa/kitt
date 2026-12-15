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
cp target/release/{kitt-dictation,arrow-down-a-z.svg,arrow-down-one-0.svg,copy-01.svg} "$tmp/"
export PATH="$tmp:$PATH"
cat > "$tmp/parec" <<'MOCK'
#!/bin/sh
echo audio
exec sleep 10
MOCK
cat > "$tmp/kitt-cohere" <<'MOCK'
#!/bin/sh
# El micrófono debe suministrar datos antes de que el modelo esté listo.
read -r first && test "$first" = audio || exit 1
echo 'level 0.04'
if [ "$TEST_MODE" = early ]; then
    cat >/dev/null
    sleep .15
fi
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
import gi, sys
gi.require_version("Gtk","3.0")
from gi.repository import Gtk
w = Gtk.Window(title="Kitt QA")
if sys.argv[1].startswith("bridge"):
    w.add(Gtk.DrawingArea())
    w.show_all()
    Gtk.main()
    sys.exit()
e = Gtk.Entry()
e.set_text("AB")
w.add(e)
w.show_all()
e.grab_focus()
e.set_position(2)
e.connect("changed", lambda e: print(e.get_text(), flush=True))
Gtk.main()
PY
for mode in bridge bridge-hidden reposition auto manual shortcut reading early moved copy; do
    /usr/bin/python3 "$tmp/entry.py" "$mode" >"$tmp/result" &
    pid=$!
    sleep .6
    xdotool search --name 'Kitt QA' windowfocus
    sleep .3
    args=()
    if [[ $mode == auto || $mode == moved || $mode == bridge-hidden ]]; then args+=(--auto); fi
    mkfifo "$tmp/input-$mode"
    exec 3<>"$tmp/input-$mode"
    TEST_MODE="$mode" KITT_EDITOR_BRIDGE=1 KITT_PORT_SIGNAL=1 "$tmp/kitt-dictation" "${args[@]}" <&3 3>&- >"$tmp/events" &
    job=$!
    if [[ $mode == early ]]; then
        sleep .5
        printf s >&3
        sleep .4
    elif [[ $mode == reposition ]]; then
        sleep .7
        xdotool key Left
        sleep .1
        printf s >&3
    elif [[ $mode == reading ]]; then
        sleep .35
        printf r >&3
        sleep .1
        if xdotool search --onlyvisible --name 'Dictado de Kitt'; then exit 1; fi
    elif [[ $mode == moved ]]; then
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
    elif [[ $mode == auto ]]; then
        sleep .35
        if xdotool search --onlyvisible --name 'Dictado de Kitt'; then exit 1; fi
    fi
    if [[ $mode == auto || $mode == shortcut || $mode == bridge* ]]; then sleep .8; printf s >&3; fi
    sleep .8
    if [[ $mode == copy ]]; then
        grep -Fxq 'copy Una prueba. Sí, sí.' "$tmp/events"
        if kill -0 "$job" 2>/dev/null; then exit 1; fi
    fi
    exec 3>&-
    wait "$job"
    kill "$pid"
    if [[ $mode == bridge* ]]; then
        test "$(grep -Ec '^(insert|last|copy) ' "$tmp/events")" = 1
        grep -Fxq 'insert Una prueba. Sí, sí.' "$tmp/events"
    elif [[ $mode == moved || $mode == copy ]]; then
        test ! -s "$tmp/result"
        if [[ $mode == moved ]]; then
            grep -Fxq 'last Una prueba. Sí, sí.' "$tmp/events"
        fi
    else
        grep -Fxq 'last Una prueba. Sí, sí.' "$tmp/events"
        expected="ABUna prueba. Sí, sí."
        if [[ $mode == reposition ]]; then expected="AUna prueba. Sí, sí.B"; fi
        test "$(tail -1 "$tmp/result")" = "$expected"
    fi
    echo "$mode OK"
done
