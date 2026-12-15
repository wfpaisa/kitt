#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/release
if [[ ${1:-} == --dev && -x $out/kitt-cohere && -f $out/lib/libtorch_cpu.so ]] &&
    [[ -z $(find dictation/src dictation/Cargo.{toml,lock} -newer "$out/kitt-cohere" -print -quit) ]]; then
    echo "Reutilizando el motor local de dictado"
else
    scripts/build-cohere.sh
    mkdir -p "$out"
    cp target/cohere-build/release/kitt-cohere "$out/"
fi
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
ln -sfnT "${LIBTORCH:-$PWD/target/libtorch}/lib" "$out/lib"
if [[ -n "${COHERE_MODEL:-}" ]]; then
    ln -sfnT "$(realpath "$COHERE_MODEL")" "$out/cohere"
fi
