#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
# shellcheck source=scripts/install-common.sh
. "$ROOT/scripts/install-common.sh"
purge=false
case ${1:-} in
    '') ;;
    --purge) purge=true ;;
    *) echo 'Uso: ./uninstall.sh [--purge]' >&2; exit 1 ;;
esac
[ "$#" -le 1 ] || { echo 'Demasiados argumentos.' >&2; exit 1; }
prefs=$CONFIG/$APP_ID/prefs.json
if "$purge"; then
    printf 'Se borrarán audios, voces, historial y ajustes en %s, %s y %s. Escribe BORRAR: ' "$DATA/kitt" "$CONFIG/kitt" "$prefs"
    read -r answer || exit 1
    [ "$answer" = BORRAR ] || { echo 'Cancelado.'; exit 1; }
fi
stop_app
rm -f "$BIN"
rm -rf "$LIBEXEC"
if [ -f "$DESKTOP" ] && {
    grep -qx 'X-Kitt-Installed=true' "$DESKTOP" ||
    grep -qx 'X-Kitt-Identity=true' "$DESKTOP" ||
    is_legacy_identity "$DESKTOP"
}; then
    rm -f "$DESKTOP"
fi
autostart=$CONFIG/autostart/kitt.desktop
if [ -f "$autostart" ] && grep -qx 'X-Kitt-Managed=true' "$autostart"; then
    rm -f "$autostart"
fi
rm -f "$THEME/scalable/apps/$APP_ID.svg" "$THEME/scalable/apps/kitt-symbolic.svg" "$THEME/scalable/apps/kitt-dictation-symbolic.svg" "$THEME"/scalable/apps/kitt-bar-*.svg
for size in 16 24 32 48 64 128 256 512; do
    rm -f "$THEME/${size}x${size}/apps/$APP_ID.png"
done
refresh_cache
if "$purge"; then
    rm -f -- "$prefs"
    rm -rf -- "$DATA/kitt" "$CONFIG/kitt"
    echo 'Kitt y sus datos se han borrado.'
else
    printf 'Kitt desinstalado. Se conservan los datos en %s, %s y %s.\nPara borrarlos: ./uninstall.sh --purge\n' "$DATA/kitt" "$CONFIG/kitt" "$prefs"
fi
