#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export LIBTORCH="${LIBTORCH:-$PWD/target/libtorch}"
export CARGO_TARGET_DIR="$PWD/target/cohere-build"
export LIBTORCH_BYPASS_VERSION_CHECK=1
export LD_LIBRARY_PATH="$LIBTORCH/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
if [[ ! -f "$LIBTORCH/lib/libtorch_cpu.so" ]]; then
    mkdir -p target
    curl -fL -o target/libtorch.zip 'https://download.pytorch.org/libtorch/cpu/libtorch-cxx11-abi-shared-with-deps-2.7.0%2Bcpu.zip'
    echo '76c93177bb7715024cc3f563778e3aa627b159f685d0cad1d54e334be8c188b4  target/libtorch.zip' | sha256sum -c -
    unzip -qo target/libtorch.zip -d target
fi
cargo build --locked --release --manifest-path dictation/Cargo.toml
cargo test --locked --release --manifest-path dictation/Cargo.toml
