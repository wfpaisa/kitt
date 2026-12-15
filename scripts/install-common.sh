# Funciones compartidas para la instalación por usuario.
PREFIX=${PREFIX:-"$HOME/.local"}
DATA=${XDG_DATA_HOME:-"$HOME/.local/share"}
CONFIG=${XDG_CONFIG_HOME:-"$HOME/.config"}
cr=$(printf '\r')
# Las rutas absolutas también permiten instalar desde otra carpeta.
for location in "$PREFIX" "$DATA" "$CONFIG"; do
    case "$location" in
        *'
'*|*"$cr"*) echo 'Error: las rutas no pueden contener saltos de línea.' >&2; exit 1 ;;
    esac
    case "$location" in
        /*) ;;
        *) echo 'Error: PREFIX y las rutas XDG deben ser absolutas.' >&2; exit 1 ;;
    esac
done
BIN=$PREFIX/bin/kitt
# Auxiliares del dictado; Kitt los busca en ../libexec/kitt junto a su ejecutable.
LIBEXEC=$PREFIX/libexec/kitt
APP_ID=dev.kitt.Kitt
THEME=$DATA/icons/hicolor
DESKTOP=$DATA/applications/$APP_ID.desktop
warn() { echo "Aviso: $*" >&2; }
stop_app() {
    lock=${XDG_RUNTIME_DIR:-"$DATA/kitt"}/kitt.lock
    [ -f "$lock" ] || return 0
    if ! command -v flock >/dev/null 2>&1; then
        echo 'No se puede comprobar el candado: falta flock (util-linux).' >&2
        exit 1
    fi
    if flock -n "$lock" true; then return 0; fi
    executable=$BIN
    if [ ! -x "$executable" ]; then executable=$ROOT/target/release/kitt; fi
    if [ ! -x "$executable" ]; then
        echo 'No se encontró un binario para solicitar el cierre de Kitt.' >&2
        exit 1
    fi
    # El cliente y la espera comparten el límite; solo se termina este cliente si se atasca.
    "$executable" salir >/dev/null 2>&1 &
    control_pid=$!
    stopped=true
    flock -w 5 "$lock" true || stopped=false
    kill "$control_pid" 2>/dev/null || true
    wait "$control_pid" 2>/dev/null || true
    if ! "$stopped"; then
        echo 'Kitt sigue activo tras cinco segundos; no se modificó la instalación.' >&2
        exit 1
    fi
}
refresh_cache() {
    if [ -f "$THEME/icon-theme.cache" ]; then
        for tool in gtk-update-icon-cache gtk4-update-icon-cache; do
            if command -v "$tool" >/dev/null 2>&1; then
                "$tool" -f -t "$THEME" || warn 'No se pudo actualizar la caché de iconos.'
                break
            fi
        done
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$DATA/applications" || warn 'No se pudo actualizar la base de aplicaciones.'
    fi
}
# El formato desktop tiene dos niveles de escape; % introduce códigos de campo.
exec_argument() {
    printf '%s\n' "$1" | sed 's/\\/\\\\\\\\/g; s/["`$]/\\\\&/g; s/%/%%/g; s/^/"/; s/$/"/'
}

# Reconoce el formato exacto anterior a la marca explícita de identidad.
is_legacy_identity() {
    awk '
        NR == 1 && $0 != "[Desktop Entry]" { exit 1 }
        NR == 2 && $0 != "Type=Application" { exit 1 }
        NR == 3 && $0 != "Name=Kitt" { exit 1 }
        NR == 4 && $0 != "Comment=Lee en voz alta el texto seleccionado" { exit 1 }
        NR == 5 && $0 !~ /^Exec=".+" app$/ { exit 1 }
        NR > 5 {
            if ($0 ~ /^Icon=/ && !icon) { icon = 1; next }
            if ($0 == "Terminal=false" && !terminal) { terminal = 1; next }
            if ($0 == "NoDisplay=true" && !hidden) { hidden = 1; next }
            if ($0 == "StartupWMClass=dev.kitt.Kitt" && !wmclass) { wmclass = 1; next }
            exit 1
        }
        END { if (NR < 8 || NR > 9 || !terminal || !hidden || !wmclass) exit 1 }
    ' "$1"
}
