# Recetas del proyecto. `just` sin argumentos muestra la lista.

bin := "target/release/plane-rust-base"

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
    cargo uninstall plane-rust-base

# Borra la carpeta target/
clean:
    cargo clean
