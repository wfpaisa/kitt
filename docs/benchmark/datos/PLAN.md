# gui-bench: egui vs GPUI vs Dioxus

Objetivo: comparar RAM, VRAM, CPU, tiempo de arranque y comportamiento del scroll
de la misma app hecha en cuatro variantes, en Linux (GNOME, Wayland, monitor de 60 Hz).

## Estructura

Un workspace de Cargo en esta carpeta, con un `target/` compartido:

```
gui-bench/
  Cargo.toml            # [workspace] con los 4 miembros, resolver = "3"
  common/               # crate lib sin dependencias de GUI (ver abajo)
  bench-egui/           # eframe 0.38 (renderer por defecto de eframe)
  bench-gpui/           # gpui 0.3 (crates.io)
  bench-dioxus-desktop/ # dioxus 0.7.10, feature "desktop" (webview WebKitGTK)
  bench-dioxus-native/  # dioxus 0.7.10, feature "native" (Blitz)
```

Perfil release en el Cargo.toml raíz: `opt-level = 3`, `lto = "thin"`, `codegen-units = 16`,
sin `strip` (lo mido aparte).

## Crate `common`

- `pub const ROWS: usize = 10_000;`
- `pub const ROW_HEIGHT: f32 = 32.0;`
- `pub fn row_text(i: usize) -> String`: texto determinista de unas 60 letras,
  por ejemplo `format!("Fila {i:05} · {}", PALABRAS[...])` armando 6 a 8 palabras
  elegidas con `i` (sin rand).
- `pub fn row_color(i: usize) -> [u8; 3]`: uno de 8 colores fijos según `i % 8`.
- `pub enum Mode { Normal, Autoscroll }` y `pub fn mode() -> Mode`:
  `Autoscroll` si existe la variable de entorno `BENCH_AUTOSCROLL=1`.
- `pub fn mark_first_frame()`: la primera vez que se llama imprime por stdout
  `FIRST_FRAME <ms_unix_epoch>` y hace flush. Las siguientes llamadas no hacen nada.
- `pub struct FrameStats` que acumula timestamps (`Instant`) de cada frame y al final
  calcula: frames, duración, fps promedio, p50/p95/p99/max del intervalo entre frames
  en ms, cuántos intervalos superan 16.7 ms y cuántos 33.4 ms.
  Además `pub fn write_report(&self, app: &str)` que escribe ese resumen como JSON
  (usar serde_json) en `results/scroll-<app>.json` (relativo al directorio del workspace,
  usar `env!("CARGO_MANIFEST_DIR")/../results`) y lo imprime por stdout.

## La vista (igual en las cuatro)

Ventana de 900 × 700 px lógicos, título `bench-<variante>`. Fondo claro neutro.

1. **Barra superior** (alto ~48 px), en fila:
   - Texto "bench-<variante>" en negrita.
   - Un botón "Clics: N" que suma 1 al hacer clic (prueba de estado/reactividad).
   - Un texto a la derecha con el frame time del último frame en ms, o "—" si
     el framework no repinta continuamente (no forzar repintado continuo por esto).
2. **Lista con scroll** que ocupa el resto de la ventana, con `ROWS` filas de
   `ROW_HEIGHT` px de alto fijo. Cada fila: un cuadrado de 16 × 16 px con `row_color(i)`,
   el número de fila alineado a la izquierda con ancho fijo, y `row_text(i)`.
   Filas pares con fondo levemente distinto (cebra).

Cada variante usa la forma idiomática de su framework para listas largas:

- egui: `ScrollArea::vertical().show_rows(...)` (virtualizada).
- GPUI: `uniform_list` con un `UniformListScrollHandle` (virtualizada).
- Dioxus desktop y native: las 10.000 filas como `div` reales en el DOM, **sin**
  virtualizar (así lo hace una app web normal; esto es parte de lo que se mide).

Sin dependencias extra de componentes (nada de gpui-kit, ni librerías de UI para Dioxus).

## Modo normal

Solo muestra la vista. En reposo no debe repintar: nada de `request_repaint()` en
bucle, ni timers, ni animaciones. Llama a `common::mark_first_frame()` en el primer
frame dibujado (o lo más cerca posible: primer `update` en egui, primer `render` en
GPUI, `onmounted` del contenedor en Dioxus).

## Modo autoscroll (`BENCH_AUTOSCROLL=1`)

1. Espera 1,5 s después del primer frame.
2. Durante 10 s mueve el scroll de forma programática a velocidad constante de
   **4000 px/s** hacia abajo; si llega al final, rebota y sigue hacia arriba.
   La posición se calcula con el tiempo transcurrido (no sumar un delta fijo por frame),
   para que un frame lento se note como salto y no como cámara lenta.
3. Registra el timestamp de cada frame en `FrameStats` mientras dura el scroll.
4. Al terminar escribe el reporte con `write_report("<variante>")` y cierra la app
   con código 0.

Cómo hacerlo en cada uno:

- egui: `ScrollArea::vertical_scroll_offset(y)` cada frame y `ctx.request_repaint()`
  solo mientras dura el autoscroll.
- GPUI: fijar el offset del `UniformListScrollHandle` (o `scroll_to_item` con el
  índice calculado si no hay setter de offset en píxeles) en cada frame y pedir
  el siguiente frame con `window.request_animation_frame()` / `cx.notify()`.
- Dioxus desktop: el bucle de scroll y la medición se hacen en JavaScript con
  `requestAnimationFrame` y `el.scrollTop = y` (lanzado con `document::eval`), porque
  ahí es donde ocurren los frames reales del webview. El JS devuelve el arreglo de
  intervalos a Rust con `dioxus.send(...)`, y Rust arma `FrameStats` y escribe el reporte.
- Dioxus native: no hay JS. Usar la API de scroll que exponga `MountedData`
  (`scroll`/`scroll_to` con coordenadas) llamada desde una tarea async que avanza
  cada ~16 ms, y medir el intervalo entre llamadas efectivas. Si Blitz no soporta
  scroll programático, dejar el modo autoscroll de esta variante escribiendo un
  reporte con `"unsupported": true` y explicarlo en el README.

## Entregables

- Las cuatro apps compilan con `cargo build --release --workspace` sin warnings nuevos
  importantes, y cada una abre su ventana en modo normal.
- Cada una completa el modo autoscroll y deja su JSON en `results/`.
- `README.md` corto: cómo correr cada app y en qué partes cada framework se desvió
  del plan y por qué.
- No escribir el script de medición de RAM/VRAM/CPU: eso lo hace el supervisor.
