# Recetas del proyecto. `just` sin argumentos muestra la lista.

# Id de la app: `name` en Cargo.toml. Un proyecto derivado no edita este archivo.
app := `sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -n1`
bin := "target/release/" + app
# Repositorio del base del que salen los proyectos derivados.
base_url := "git@github.com:wfpaisa/plane-rust-base.git"

# Lista las recetas disponibles
default:
    @just --list --unsorted

# Compila el ejecutable optimizado en target/release/
build:
    cargo build --release --offline

# Compila en release y abre la aplicación
run *args: build
    ./{{bin}} {{args}}

# Compila en modo dev, más rápido de recompilar al editar, y abre la aplicación
dev *args:
    cargo run --offline -- {{args}}

# Revisa el código con Clippy, incluidos tests y ejemplos
lint:
    cargo clippy --release --offline --all-targets

# Ejecuta las pruebas
test:
    cargo test --release --offline

# Da formato al código
fmt:
    cargo fmt

# Compila, revisa y prueba, en ese orden
check: build lint test

# Instala el ejecutable en ~/.cargo/bin con las versiones de Cargo.lock
install:
    cargo install --path . --offline --locked

# Quita el ejecutable de ~/.cargo/bin
uninstall:
    cargo uninstall {{app}}

# Borra la carpeta target/
clean:
    cargo clean

# ── Base compartida ─────────────────────────────────────────────────────────
# Ver docs/BASE.md: cómo nace un proyecto derivado y cómo viajan los cambios.

# Crea un proyecto a partir del base, con su historia: just new-project ../text-to-speech text-to-speech "Text to speech"
new-project dir id name origin="":
    #!/usr/bin/env bash
    set -euo pipefail
    git clone --origin base "{{base_url}}" "{{dir}}"
    cd "{{dir}}"
    sed -i '0,/^name = ".*"/s//name = "{{id}}"/' Cargo.toml
    sed -i 's/^pub const APP_NAME: &str = ".*";/pub const APP_NAME: \&str = "{{name}}";/' src/identity.rs
    cargo update --workspace --offline
    git add -A
    git commit -q -m "chore: iniciar {{id}} desde plane-rust-base"
    if [ -n "{{origin}}" ]; then git remote add origin "{{origin}}"; fi
    echo "Listo en {{dir}}. El base quedó como remoto «base»."
    [ -n "{{origin}}" ] || echo "Agrega tu repo: git remote add origin <url>"

# (Derivado) Lista los commits del base que este proyecto aún no tiene
base-status: _base-remote
    git fetch --quiet --tags base
    git log --oneline --no-merges HEAD..base/main

# (Derivado) Trae el base con un merge y corre las pruebas; ref puede ser una etiqueta como v0.2.0
base-update ref="base/main": _base-remote
    #!/usr/bin/env bash
    set -euo pipefail
    if ! git diff --quiet || ! git diff --cached --quiet; then
        echo "Hay cambios sin commit: haz commit o guárdalos antes de actualizar." >&2
        exit 1
    fi
    git fetch --quiet --tags base
    git merge --no-ff --log -m "chore(base): actualizar desde plane-rust-base ({{ref}})" "{{ref}}"
    just check

# (Base) Copia commits de un proyecto derivado: just pick ../text-to-speech abc123 def456
pick repo +commits:
    git fetch --quiet "{{repo}}" 'refs/heads/*'
    git cherry-pick -x {{commits}}

_base-remote:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "{{app}}" = "plane-rust-base" ]; then
        echo "Este es el repo base: no tiene un base del que actualizarse." >&2
        exit 1
    fi
    git remote get-url base >/dev/null 2>&1 || git remote add base "{{base_url}}"

# --- Kitt ---

# Reemplaza la instalación del usuario y arranca Kitt
install-app:
    ./install.sh

# Instala un binario dev (~10 s) para ver cambios rápido; `just install-app` deja el optimizado
install-app-dev:
    ./install.sh --dev

# Desinstala Kitt y conserva los datos
uninstall-app:
    ./uninstall.sh

# Revisa y prueba en modo dev: ~10 s después de un cambio, contra ~1 min en release
quick: lint-dev test-dev

# Clippy en modo dev; reutiliza lo que ya compiló `just dev`
lint-dev:
    cargo clippy --offline --all-targets -- -D warnings

# Pruebas en modo dev
test-dev:
    cargo test --offline

# Empaqueta Kitt, Phonon y el dictado local. Requiere COHERE_MODEL.
appimage:
    scripts/appimage.sh
