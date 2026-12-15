#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/build-cohere.sh
out=target/release
mkdir -p "$out"
mkdir -p "$out/fonts"
cp assets/fonts/inter/{Inter-Regular.ttf,Inter-SemiBold.ttf,OFL.txt} "$out/fonts/"
cc -D_GNU_SOURCE -O2 -Wall -Werror dictation/bar.c dictation/destination.c -o "$out/kitt-dictation" $(pkg-config --cflags --libs gtk+-3.0 atspi-2 fontconfig) -lm
cp target/cohere-build/release/kitt-cohere "$out/"
ln -sfnT "${LIBTORCH:-$PWD/target/libtorch}/lib" "$out/lib"
if [[ -n "${COHERE_MODEL:-}" ]]; then
    ln -sfnT "$(realpath "$COHERE_MODEL")" "$out/cohere"
fi
