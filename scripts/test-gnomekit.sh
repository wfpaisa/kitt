#!/usr/bin/env bash
# Run from the Kitt repository root with a GnomeKit source checkout.
set -euo pipefail
export GNOMEKIT_ROOT="${1:?Pass the path to the GnomeKit checkout}"
test -f "$GNOMEKIT_ROOT/shell/mock/provider.js"
cargo test --locked --offline --bin kitt --no-run
data=$(mktemp -d)
trap 'rm -rf -- "$data"' EXIT
GIO_USE_VFS=local XDG_DATA_HOME="$data" dbus-run-session -- bash -eu -c '
    gjs -m "$GNOMEKIT_ROOT/shell/mock/provider.js" --xml "$GNOMEKIT_ROOT/api/dev.wfelipe.GnomeKit1.xml" &
    provider=$!
    trap "kill $provider 2>/dev/null || true" EXIT
    gdbus wait --session --timeout 5 dev.wfelipe.GnomeKit1
    cargo test --locked --offline --bin kitt kitt::gnomekit::tests::mock_panel -- --ignored --exact
'
