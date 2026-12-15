#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target/transcribe-build"
export KITT_RUNTIME_MANIFEST="$CARGO_TARGET_DIR/runtime.paths"
export TRANSCRIBE_CMAKE_ARGS="${TRANSCRIBE_CMAKE_ARGS:-} -DCMAKE_PROJECT_INCLUDE=$PWD/dictation/scratch.cmake -DKITT_SCRATCH_REV=$(cksum <dictation/scratch.cmake | cut -d' ' -f1)"
cargo build --locked --release --manifest-path dictation/Cargo.toml
cargo test --locked --release --manifest-path dictation/Cargo.toml
out=target/release
mkdir -p "$out"
stage=$(mktemp -d "$PWD/target/runtime.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
# Copiar cada SONAME una sola vez y los módulos de CPU y Vulkan.
mapfile -t dirs < "$KITT_RUNTIME_MANIFEST"
for lib in "${dirs[0]}"/lib{transcribe,ggml,ggml-base}.so; do
    name=$(patchelf --print-soname "$lib")
    install -m755 "$lib" "$stage/$name"
done
install -m755 "${dirs[1]}"/libggml-{cpu-*,vulkan}.so "$stage/"
# El modelo residente puede estar usando estos archivos: cerrarlo y
# reemplazar el ejecutable en lugar de escribir encima.
pkill -f "^$PWD/$out/kitt-cohere --serve" || true
cp "$CARGO_TARGET_DIR/release/kitt-cohere" "$out/.kitt-cohere.new"
mv -f "$out/.kitt-cohere.new" "$out/kitt-cohere"
mkdir -p "$out/transcribe"
cp -a "$stage/." "$out/transcribe/"
