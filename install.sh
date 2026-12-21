#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
# shellcheck source=scripts/install-common.sh
. "$ROOT/scripts/install-common.sh"
start=true
# --dev compila sin optimizar (unos segundos) para probar cambios rápido.
profile=release
case ${1:-} in
    '') ;;
    --no-start) start=false ;;
    --dev) profile=dev ;;
    *) echo 'Uso: ./install.sh [--no-start | --dev]' >&2; exit 1 ;;
esac
[ "$#" -le 1 ] || { echo 'Demasiados argumentos.' >&2; exit 1; }
command -v cargo >/dev/null 2>&1 || { echo 'Falta cargo; instala Rust antes de continuar.' >&2; exit 1; }
command -v wl-paste >/dev/null 2>&1 || warn 'Falta wl-paste (wl-clipboard).'
command -v dconf >/dev/null 2>&1 || warn 'Falta dconf.'
if ! command -v gtk-update-icon-cache >/dev/null 2>&1 && ! command -v gtk4-update-icon-cache >/dev/null 2>&1; then
    warn 'Falta gtk-update-icon-cache o gtk4-update-icon-cache.'
fi
# En GNOME, Kitt trae su propia extensión: iconos en la barra, widget bajo el icono
# e indicador flotante. En KDE y otros escritorios usa la bandeja SNI y layer-shell.
case ${XDG_CURRENT_DESKTOP:-} in
    *GNOME*|*gnome*)
        ext_dir="${XDG_DATA_HOME:-$HOME/.local/share}/gnome-shell/extensions/kitt@wfelipe.com"
        mkdir -p "$ext_dir"
        cp "$ROOT"/extension/kitt@wfelipe.com/* "$ext_dir"/
        if ! gnome-extensions enable kitt@wfelipe.com 2>/dev/null; then
            warn 'Extensión de Kitt copiada. Cierra sesión, vuelve a entrar y actívala en Ajustes de Kitt.'
        fi ;;
esac
# Sin COHERE_MODEL ni modelo en target/, usa el que dejó la instalación anterior.
# build-dictation.sh lo enlaza en target/release/cohere y así queda para las siguientes.
model=cohere/cohere-transcribe-2.0-nano-Q8_0.gguf
if [ -z "${COHERE_MODEL:-}" ] && [ ! -f "$ROOT/target/release/$model" ] && [ -f "$LIBEXEC/$model" ]; then
    COHERE_MODEL=$LIBEXEC/cohere
    export COHERE_MODEL
fi
if [ "$profile" = dev ]; then
    (cd "$ROOT" && cargo build --offline)
    built="$ROOT/target/debug/kitt"
    if [ -f "$ROOT/target/release/cohere/cohere-transcribe-2.0-nano-Q8_0.gguf" ] || [ -n "${COHERE_MODEL:-}" ]; then
        "$ROOT/scripts/build-dictation.sh" --dev
    else
        warn 'Dictado sin preparar. Indica COHERE_MODEL con la carpeta del GGUF Q8_0.'
    fi
else
    (cd "$ROOT" && cargo build --release --offline)
    built="$ROOT/target/release/kitt"
    # KITT_DICTATION=0 instala sin dictado; KITT_DICTATION_FROM indica auxiliares ya preparados.
    dictation=${KITT_DICTATION_FROM:-}
    if [ "${KITT_DICTATION:-1}" = 0 ]; then
        dictation=
    elif [ -z "$dictation" ]; then
        if [ -f "$ROOT/target/release/cohere/cohere-transcribe-2.0-nano-Q8_0.gguf" ] || [ -n "${COHERE_MODEL:-}" ]; then
            "$ROOT/scripts/build-dictation.sh" --dev
            dictation=$ROOT/target/release
        else
            warn 'Se instala sin dictado. Indica COHERE_MODEL con la carpeta del GGUF Q8_0.'
        fi
    fi
fi
# Copia un archivo del dictado; si no cambió, lo enlaza desde la instalación anterior.
put() {
    if [ -f "$LIBEXEC/$2" ] && cmp -s "$1" "$LIBEXEC/$2"; then
        ln "$LIBEXEC/$2" "$stage/$2"
    else
        cp -L "$1" "$stage/$2"
    fi
}
install_dictation() {
    mkdir -p "$PREFIX/libexec"
    stage=$(mktemp -d "$PREFIX/libexec/.kitt.XXXXXX")
    chmod 755 "$stage"
    trap 'rm -f "$tmp"; rm -rf "$stage"' EXIT HUP INT TERM
    mkdir -p "$stage/transcribe" "$stage/fonts" "$stage/cohere"
    for file in kitt-cohere kitt-dictation arrow-down-a-z.svg arrow-down-one-0.svg copy-01.svg \
        fonts/Inter-Regular.ttf fonts/Inter-SemiBold.ttf fonts/OFL.txt; do
        put "$1/$file" "$file"
    done
    while read -r _ file; do
        put "$1/cohere/$file" "cohere/$file"
    done < "$ROOT/dictation/nano.sha256"
    for lib in "$1"/transcribe/*.so*; do
        put "$lib" "transcribe/${lib##*/}"
    done
    rm -rf "$LIBEXEC.old"
    if [ -e "$LIBEXEC" ]; then mv "$LIBEXEC" "$LIBEXEC.old"; fi
    mv "$stage" "$LIBEXEC"
    rm -rf "$LIBEXEC.old"
}
stop_app
# El modelo residente sigue vivo tras cerrar Kitt; el próximo dictado lo
# arranca de nuevo con los archivos instalados.
pkill -f "^$LIBEXEC/kitt-cohere --serve" 2>/dev/null || true
mkdir -p "$PREFIX/bin" "$THEME/scalable/apps" "$THEME/512x512/apps" "$DATA/applications"
tmp=$(mktemp "$PREFIX/bin/.kitt.XXXXXX")
trap 'rm -f "$tmp"' EXIT HUP INT TERM
cp "$built" "$tmp"
chmod 755 "$tmp"
mv -f "$tmp" "$BIN"
if [ -n "${dictation:-}" ]; then
    install_dictation "$dictation"
fi
rm -f "$THEME/scalable/apps/$APP_ID.svg"
cp "$ROOT/assets/kitt-symbolic.svg" "$THEME/scalable/apps/kitt-symbolic.svg"
cp "$ROOT/assets/kitt-512.png" "$THEME/512x512/apps/$APP_ID.png"
if command -v magick >/dev/null 2>&1; then
    for size in 16 24 32 48 64 128 256; do
        mkdir -p "$THEME/${size}x${size}/apps"
        magick "$ROOT/assets/kitt.png" -resize "${size}x${size}" -strip "$THEME/${size}x${size}/apps/$APP_ID.png"
    done
else
    warn 'Falta magick (ImageMagick); se instala solo el icono de 512x512.'
fi
argument=$(exec_argument "$BIN")
cat > "$DESKTOP" <<ENTRY
[Desktop Entry]
Type=Application
Name=Kitt
GenericName=Lector de texto en voz alta
GenericName[es]=Lector de texto en voz alta
GenericName[en]=Text to speech reader
Comment=Lee en voz alta el texto seleccionado
Comment[es]=Lee en voz alta el texto seleccionado
Comment[en]=Read selected text aloud
Exec=$argument app
Icon=$THEME/512x512/apps/$APP_ID.png
Terminal=false
Categories=Utility;Accessibility;AudioVideo;
Keywords=voz;tts;leer;speech;read;
StartupWMClass=$APP_ID
StartupNotify=false
X-Kitt-Installed=true
ENTRY
refresh_cache
if "$start"; then
    setsid "$BIN" app >/dev/null 2>&1 &
fi
if [ -n "${dictation:-}" ]; then printf 'Dictado: %s\n' "$LIBEXEC"; fi
printf 'Instalado: %s\nIconos: %s\nLanzador: %s\nDesinstalar: %s/uninstall.sh (con las mismas rutas PREFIX/XDG).\n' "$BIN" "$THEME" "$DESKTOP" "$ROOT"
