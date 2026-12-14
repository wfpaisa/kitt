# Etapa 5 · Indicador flotante en GPUI

## Implementación

- El HUD, la vista previa de Indicador y la ayuda comparten el mismo dibujo. `src/hud/draw.rs` genera las primitivas y las pinta con el canvas de GPUI. `waves.rs` muestrea Anillo, Cinta y Espejo. Kitt conserva las 23 barras y Puntos usa la rejilla de 55 × 10 del modelo. Los degradados, halos y sombras aproximan los de los shaders mediante tramos y capas.
- `src/hud/window.rs` conecta los eventos del servicio, el nivel suavizado, la transición entre reposo y habla, la prueba de seis segundos y los gestos. El centro pausa o reanuda, la X y el deslizamiento hacia el borde detienen. Durante la prueba las acciones afectan solo a la muestra. La preferencia de animaciones de GNOME se consulta al arrancar.
- La ventana normal transparente usa `focus: false` y el título `kitt-hud`. El runtime Tokio del servicio verifica que Shell Bridge tenga dueño en D-Bus antes de abrirla. El dibujo aparece tras confirmar `PlaceMine`. Al cambiar los ajustes se descartan aperturas anteriores. Oculto y la ausencia de la extensión dejan continuar la lectura.
- `src/hud/region.rs` identifica la superficie Wayland por el handle de GPUI. La API de GPUI 0.3 ya llama a `wl_surface.set_input_region` en su propia conexión. Se envían las franjas redondeadas de Kit y, mientras aparece la X, su círculo de entrada.
- Sin cambios en Kit, dependencias nuevas ni commit.

## Verificación

- Pasaron `cargo build --release --offline`, `cargo clippy --release --offline --all-targets -- -D warnings`, `cargo test --release --offline`, `cargo fmt --check` y `git diff --check`. Pasaron 227 pruebas y quedaron seis opcionales omitidas.
- Las pruebas sin ventana cubren las cajas a nivel 0 y 1, los tres tamaños, la rejilla, los doce contornos cerrados, la región redondeada, los gestos y el cambio de dimensiones por configuración.
- Promedio de 60 cuadros en release, con nivel máximo y tamaño grande, en microsegundos por cuadro. Kitt 1,2 · Puntos 20,6 · Anillo 545,8 · Cinta 292,6 · Espejo 44,0. Incluye las primitivas y la construcción de paths. Excluye la presentación en pantalla y la GPU.
- Falta verificar en GNOME la apariencia, el foco, la ubicación y el paso de clics. El chequeo aislado encontró a kitt en la lista de permitidos, pero no pudo contactar con la API. La revisión automática rechazó repetir la consulta de solo lectura en la sesión real sin indicar el motivo.
