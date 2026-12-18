#!/usr/bin/env bash
# Use a disposable copy of the GnomeKit lab so neither checkout is modified.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=${1:?Pass the path to the GnomeKit repository}
ref=${2:-c069872f3a700bade422f59fa8bcf039ce6e4307}
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
git -C "$repo" archive "$ref" | tar -x -C "$tmp"
runner="$tmp/tests/lab/run.sh"
grep -q 'export DBUS_SYSTEM_BUS_ADDRESS=' "$runner"
cargo build --locked --bin kitt
cp scripts/gnomekit_cards.py "$tmp/tests/lab/"
# The lab intentionally clears the environment. Pass only the binary path.
sed -i 's/env -i PATH/env -i KITT_BIN="$KITT_BIN" PATH/' "$runner"
if [[ ${KITT_LAB_PASSIVE:-0} == 1 ]]; then
    sed -i 's/env -i KITT_BIN/env -i KITT_LAB_PASSIVE=1 KITT_BIN/' "$runner"
fi
if [[ ${KITT_LAB_RESET:-0} == 1 ]]; then
    # Simulate a one-time frame reset in the disposable compositor only.
    lab="$tmp/tests/lab/gnomekit-lab@test/extension.js"
    sed -i '/record.firstShown = {x/a\            if (win.get_title()?.startsWith("kitt-hud-")) win.move_frame(false, 0, 32);' "$lab"
    sed -i 's/env -i /env -i KITT_LAB_RESET=1 /' "$runner"
fi
if [[ ${KITT_LAB_SECONDARY:-0} == 1 ]]; then
    sed -i 's/--virtual-monitor 1920x1080/--virtual-monitor 1920x1080 --virtual-monitor 1280x720/' "$runner"
fi
KITT_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/debug/kitt")" "$runner" gnomekit_cards
