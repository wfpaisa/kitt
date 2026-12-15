#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${COHERE_MODEL:?Indica el directorio de Cohere Nano GGUF Q8_0 en COHERE_MODEL}"
export COHERE_MODEL="$(realpath "$COHERE_MODEL")"
hub=${PHONON_HUB:-$HOME/.cache/huggingface/hub}
phonon=${PHONON_MODEL:-$hub/models--gradium--phonon-40m-es/snapshots/e5e052b26e31abd5918ade71d3135e69d51a66f8}
voices=${PHONON_VOICES:-$hub/models--gradium--phonon-voices/snapshots/da6c9ec0d47be8df5c87c730a3aa97187f3229c3}
mkdir -p target
fetch() {
    if [[ ! -s $1 ]]; then curl -fsSL "$2" -o "$1"; fi
    echo "$3  $1" | sha256sum -c -
}
fetch target/runtime-x86_64 https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46
cargo build --release --locked --offline
scripts/build-dictation.sh
stage=$(mktemp -d "$PWD/target/kitt-image.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
root=$stage/AppDir
bin=$root/usr/libexec/kitt
data=$root/usr/share/kitt
mkdir -p "$root/usr/bin" "$bin/transcribe" "$data/cohere" "$data/licenses"
install -m755 target/release/kitt "$root/usr/bin/"
install -m755 target/release/{kitt-cohere,kitt-dictation} "$bin/"
cp target/release/{arrow-down-a-z,arrow-down-one-0,copy-01}.svg "$bin/"
mkdir -p "$bin/fonts"
cp target/release/fonts/{Inter-Regular.ttf,Inter-SemiBold.ttf,OFL.txt} "$bin/fonts/"
install -m755 "$(command -v parec)" "$bin/parec"
install -m755 "$(command -v pactl)" "$bin/pactl"
cp -a target/release/transcribe/. "$bin/transcribe/"
cp -RL "$phonon" "$data/phonon-40m-es"
cp -RL "$voices" "$data/phonon-voices"
while read -r hash file; do
    install -Dm644 "$COHERE_MODEL/$file" "$data/cohere/$file"
done < dictation/nano.sha256
manifest=$PWD/dictation/nano.sha256
(cd "$data/cohere" && sha256sum -c "$manifest")
ln -s ../../share/kitt/cohere "$bin/cohere"
cp LICENSE /usr/share/licenses/spdx/{Apache-2.0,GPL-3.0-only,LGPL-2.1-or-later}.txt "$data/licenses/"
native=("${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/transcribe-cpp-sys-0.6.0)
cp "${native[0]}/LICENSE" "$data/licenses/transcribe.cpp-LICENSE"
cp "${native[0]}/THIRD-PARTY-LICENSES.md" "$data/licenses/"
printf '%s\n' 'Cohere Transcribe 2 Nano, GGUF Q8_0 (Apache-2.0)' \
  'https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf' > "$data/licenses/cohere-nano.txt"
printf '%s\n' 'Phonon 40m español y voces de Gradium' \
  'Phonon: CC BY-NC 4.0, solo uso no comercial. Cada voz tiene sus propios términos.' \
  'https://huggingface.co/gradium/phonon-40m-es' > "$data/licenses/phonon.txt"
cp assets/kitt-512.png "$root/kitt.png"
ln -s kitt.png "$root/.DirIcon"
cat > "$root/dev.kitt.Kitt.desktop" <<'DESKTOP'
[Desktop Entry]
Name=Kitt
Exec=kitt
Icon=kitt
Type=Application
Categories=AudioVideo;Accessibility;
DESKTOP
cat > "$root/AppRun" <<'LAUNCH'
#!/bin/sh
export APPDIR="$(dirname "$(readlink -f "$0")")"
export PATH="$APPDIR/usr/libexec/kitt:$PATH"
exec "$APPDIR/usr/bin/kitt" "$@"
LAUNCH
chmod +x "$root/AppRun"
mksquashfs "$root" "$stage/data.squashfs" -noappend -all-root -comp zstd -b 1M -no-progress
cat target/runtime-x86_64 "$stage/data.squashfs" > "$stage/Kitt.AppImage"
chmod +x "$stage/Kitt.AppImage"
mv "$stage/Kitt.AppImage" target/Kitt-dictado-x86_64.AppImage
ls -lh target/Kitt-dictado-x86_64.AppImage
