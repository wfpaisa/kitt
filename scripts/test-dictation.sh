#!/usr/bin/env bash
# Solo en Xvfb y un bus privado. No abre el micrófono del usuario.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} != --isolated ]]; then
    exec env GDK_BACKEND=x11 GIO_USE_VFS=local xvfb-run -a dbus-run-session -- bash "$0" --isolated
fi
export GTK_A11Y=atspi AT_SPI_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" NO_AT_BRIDGE=0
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
if [ "$TEST_MODE" = long ]; then
    python3 -c 'print("partial " + "áéíóú 🎤 " * 1000); print("checkpoint " + "áéíóú 🎤 " * 1000 + "fin"); print("final " + "áéíóú 🎤 " * 1000 + "fin")'
else
    echo 'final Una prueba.'
fi
cat >/dev/null
echo 'final Sí, sí.'
echo done
MOCK
chmod +x "$tmp/parec" "$tmp/kitt-cohere"
cat > "$tmp/entry.py" <<'PY'
import gi, sys
if sys.argv[1] == "multiline":
    gi.require_version("Gtk", "4.0")
    from gi.repository import Gtk, GLib
    w = Gtk.Window(title="Kitt QA")
    view = Gtk.TextView()
    w.set_child(view)
    w.present()
    view.grab_focus()
    buf = view.get_buffer()
    buf.set_text("Árbol\nB")
    buf.select_range(buf.get_start_iter(), buf.get_end_iter())
    buf.connect("changed", lambda b: print(b.get_text(*b.get_bounds(), True), flush=True))
    GLib.MainLoop().run()
    sys.exit()
gi.require_version("Gtk","3.0")
from gi.repository import Gtk
if sys.argv[1] in ("switched", "closed"):
    other = Gtk.Window(title="Other editor")
    second = Gtk.Entry()
    other.add(second)
    other.show_all()
    second.connect("changed", lambda e: print("unexpected insertion", flush=True))
w = Gtk.Window(title="Kitt QA")
if sys.argv[1] == "closed":
    import signal
    from gi.repository import GLib, GLibUnix
    GLibUnix.signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR1, w.destroy)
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
if sys.argv[1] == "selection":
    e.select_region(1, 0)
if sys.argv[1] in ("selected-all", "copy"):
    e.select_region(0, 2)
e.connect("changed", lambda e: print(e.get_text(), flush=True))
Gtk.main()
PY
for mode in switched closed long multiline selection selected-all bridge bridge-hidden reposition auto manual shortcut reading early moved copy; do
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
    if [[ $mode == switched || $mode == closed ]]; then
        sleep .8
        xdotool search --name 'Other editor' windowfocus
        if [[ $mode == closed ]]; then kill -USR1 "$pid"; fi
        sleep .2
        printf s >&3
    elif [[ $mode == early ]]; then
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
    elif [[ $mode == manual || $mode == selection || $mode == copy ]]; then
        sleep 1
        id=$(xdotool search --name 'Dictado de Kitt' | head -1)
        xdotool mousemove --window "$id" 278 32
        sleep .3
        width=$(xdotool getwindowgeometry --shell "$id" | sed -n 's/^WIDTH=//p')
        # GTK theme and font metrics vary slightly across desktops.
        ((width >= 550 && width <= 565))
        offset=38
        if [[ $mode == copy ]]; then offset=73; fi
        xdotool mousemove --window "$id" "$((width-offset))" 32 click 1
    elif [[ $mode == auto ]]; then
        sleep .35
        if xdotool search --onlyvisible --name 'Dictado de Kitt'; then exit 1; fi
    fi
    if [[ $mode == auto || $mode == shortcut || $mode == long || $mode == selected-all || $mode == multiline || $mode == bridge* ]]; then sleep .8; printf s >&3; fi
    sleep .8
    if [[ $mode == closed ]]; then
        grep -Fxq 'copy Una prueba. Sí, sí.' "$tmp/events"
        test "$(grep -Ec '^(insert|last|copy) ' "$tmp/events")" = 1
        test ! -s "$tmp/result"
        if kill -0 "$job" 2>/dev/null; then
            echo "Dictation bar remained open after focus loss" >&2
            exit 1
        fi
    fi
    if [[ $mode == copy ]]; then
        grep -Fxq 'copy Una prueba. Sí, sí.' "$tmp/events"
        if kill -0 "$job" 2>/dev/null; then exit 1; fi
    fi
    if [[ $mode == switched ]]; then
        test "$(cat "$tmp/result")" = "ABUna prueba. Sí, sí."
        test "$(grep -Ec '^(insert|last|copy) ' "$tmp/events")" = 1
        xdotool getwindowfocus getwindowname | grep -Fxq 'Other editor'
    fi
    exec 3>&-
    wait "$job"
    kill "$pid"
    if [[ $mode == long ]]; then
        python3 - "$tmp/events" "$tmp/result" <<'PYTEST'
import pathlib, sys
events = pathlib.Path(sys.argv[1]).read_text().splitlines()
text = "áéíóú 🎤 " * 1000 + "fin"
assert "checkpoint " + text in events
assert "last " + text + " Sí, sí." in events
assert pathlib.Path(sys.argv[2]).read_text().splitlines()[-1] == "AB" + text + " Sí, sí."
PYTEST
    elif [[ $mode == bridge* ]]; then
        test "$(grep -Ec '^(insert|last|copy) ' "$tmp/events")" = 1
        grep -Fxq 'insert Una prueba. Sí, sí.' "$tmp/events"
    elif [[ $mode == moved || $mode == copy || $mode == closed ]]; then
        test ! -s "$tmp/result"
        if [[ $mode == moved ]]; then
            grep -Fxq 'last Una prueba. Sí, sí.' "$tmp/events"
        fi
    else
        grep -Fxq 'last Una prueba. Sí, sí.' "$tmp/events"
        expected="ABUna prueba. Sí, sí."
        if [[ $mode == reposition || $mode == selection ]]; then expected="AUna prueba. Sí, sí.B"; fi
        if [[ $mode == multiline ]]; then grep -Fxq 'Árbol' "$tmp/result"; expected="BUna prueba. Sí, sí."; fi
        test "$(tail -1 "$tmp/result")" = "$expected"
    fi
    echo "$mode OK"
done
