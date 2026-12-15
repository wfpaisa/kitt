#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/release
if [[ -n ${COHERE_MODEL:-} ]]; then
    model=$(realpath "$COHERE_MODEL")
    manifest=$PWD/dictation/nano.sha256
    (cd "$model" && sha256sum -c "$manifest")
    mkdir -p "$out"
    ln -sfnT "$model" "$out/cohere"
fi
scripts/build-cohere.sh
mkdir -p "$out/fonts"
for icon in arrow-down-a-z arrow-down-one-0 copy-01; do
    sed 's/currentColor/#ffffff/g' "assets/icons/$icon.svg" > "$out/$icon.svg"
done
cp assets/fonts/inter/{Inter-Regular.ttf,Inter-SemiBold.ttf,OFL.txt} "$out/fonts/"
if [[ ${1:-} != --dev || ! -x $out/kitt-dictation ||
      dictation/bar.c -nt $out/kitt-dictation || dictation/destination.c -nt $out/kitt-dictation ||
      dictation/destination.h -nt $out/kitt-dictation ]]; then
    cc -D_GNU_SOURCE -O2 -Wall -Werror dictation/bar.c dictation/destination.c -o "$out/kitt-dictation" $(pkg-config --cflags --libs gtk+-3.0 atspi-2 fontconfig) -lm
fi
