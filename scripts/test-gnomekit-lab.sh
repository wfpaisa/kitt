#!/usr/bin/env bash
# Use a disposable copy of the GnomeKit lab so neither checkout is modified.
set -euo pipefail
cd "$(dirname "$0")/.."
repo=${1:?Pass the path to the GnomeKit repository}
ref=${2:-12b1cebfb29038bc7cb748a8e7dc09029bc08129}
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
git -C "$repo" archive "$ref" | tar -x -C "$tmp"
runner="$tmp/tests/lab/run.sh"
grep -q 'export DBUS_SYSTEM_BUS_ADDRESS=' "$runner"
cargo build --locked --bin kitt
cp scripts/gnomekit_cards.py "$tmp/tests/lab/"
# The lab intentionally clears the environment. Pass only the binary path.
sed -i 's/env -i PATH/env -i KITT_BIN="$KITT_BIN" PATH/' "$runner"
KITT_BIN="$(realpath "${CARGO_TARGET_DIR:-target}/debug/kitt")" "$runner" gnomekit_cards
