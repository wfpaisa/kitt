# gui-bench

Linux con sesión gráfica y Rust 1.100.1 (GPUI usa `std::mem::DropGuard`). Instala las dependencias de desarrollo de Wayland/X11 y WebKitGTK 4.1. Desde la raíz:

```sh
cargo build --release --workspace
(cd bench-gpui && cargo build --release)
(cd bench-dioxus-native && cargo build --release)
```

Los tres workspaces comparten `target/` y la biblioteca `common`. GPUI se separa porque el selector oficial `gpui_platform` exige otra versión de `unicode-properties` mediante su backend web. Blitz fija `image` a 0.25.6, incompatible con eframe. Cada workspace conserva su propio Cargo.lock.

Ejecuta una aplicación por vez:

```sh
./target/release/bench-egui
./target/release/bench-gpui
./target/release/bench-dioxus-desktop
./target/release/bench-dioxus-native
```

Para probar el desplazamiento, antepón `BENCH_AUTOSCROLL=1` al comando. Tras 1,5 s de espera se recorren 10 s a 4000 px/s. Cada ejecución reemplaza `results/scroll-<variante>.json`. Los FPS se calculan entre la primera y la última muestra. Los contadores acumulativos `over_25_ms` y `over_50_ms` cuentan intervalos estrictamente superiores a 25 y 50 ms. Los JSON del sandbox solo verifican el funcionamiento. Repite la medición con GPU en el equipo de destino.

## Diferencias entre implementaciones

- eframe 0.38 usa `App::ui` en lugar de `update`. La marca de inicio se emite al entrar en esa función.
- GPUI 0.3 usa `gpui_platform::application()` como en su ejemplo `uniform_list`, con las opciones `wayland` y `x11` habilitadas explícitamente. El desplazamiento en píxeles se aplica con `base_handle.set_offset` del `UniformListScrollHandle`.
- Dioxus Desktop monta las 10.000 filas y mide en WebKitGTK con `requestAnimationFrame`. El JS devuelve los intervalos en ms a Rust.
- Dioxus Native monta la misma vista. En `dioxus-native-dom-0.7.10/src/events.rs`, `convert_mounted_data` está sin implementar. Se usa `BlitzApplication` con `DioxusDocument` y el renderer de Dioxus Native para acceder al DOM. La marca se emite tras el primer `RedrawRequested`. El temporizador solo activa el primer redibujado tras la espera. Se busca `#rows` una vez. Después de cada redibujado de Blitz se registra el instante, se corrige la posición con `scroll_node_by` y se solicita el siguiente redibujado. Si el nodo no alcanza la posición se informa `unsupported: true`.

### Diagnóstico de Dioxus Native

Con `BENCH_DEBUG=1 BENCH_AUTOSCROLL=1 ./target/release/bench-dioxus-native`, stderr muestra el tiempo de cada redibujado y cada ajuste de scroll. En una prueba del sandbox con las 10.000 filas, el reporte registró 35 frames en 9,95 s (3,42 FPS). La mediana del intervalo fue 291,70 ms. Durante el autoscroll, la mediana de `shell.window_event(RedrawRequested)` fue 291,64 ms y la de `scroll_node_by` fue 0,000591 ms (0,59 µs).

El tiempo se concentra en el redibujado de Blitz. En `blitz-shell-0.2.3/src/window.rs`, `View::redraw` llama a `doc.resolve` y a `renderer.render` con `paint_scene`. El cronómetro cubre ambas fases juntas y termina al volver al manejador de la app. No distingue el costo de estilos, layout y pintado ni mide la presentación en pantalla.

## gpui-plane

Variante visual independiente de `bench-gpui`. Desde la raíz:

```sh
(cd gpui-plane && cargo build --release)
./target/release/gpui-plane
PLANE_BLUR=0 ./target/release/gpui-plane
BENCH_AUTOSCROLL=1 timeout 40 ./target/release/gpui-plane
```

Arranca en tema oscuro. El sol y la luna alternan el tema. Un clic en una fila cambia su selección. La tarjeta lateral muestra el intervalo entre los dos últimos renders, que incluye el tiempo en reposo. El autoscroll usa la misma espera, velocidad y duración que `bench-gpui` y escribe `results/scroll-gpui-plane.json`.

GPUI 0.3 ofrece todas las APIs de ventana y fuentes pedidas. El desenfoque depende del compositor y puede no ser visible aunque la app solicite `Blurred`. Con `PLANE_BLUR=0` los fondos son opacos. Las fuentes Inter 18pt, IBM Plex Mono y Hugeicons Stroke Rounded se incluyen en el binario.
