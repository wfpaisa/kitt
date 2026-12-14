# Etapa 5: indicador flotante (HUD) en GPUI

Trabajas en `/home/projects/kitt`. Lee `PLAN.md` («Indicador flotante (HUD)» y «Indicador»), `CLAUDE.md` y los
resúmenes de las etapas 1–4. Referencia (no la modifiques): `/home/projects/kit/src/hud/` (`mod.rs`, `painter.rs`,
`hud.wgsl`, `styles.wgsl`, `interaction.rs`, `dot_scope.rs`, `spring.rs`, `hud_placement.rs`, `model.rs`),
`kit/tareas/indicador-maqueta.html` (maqueta con las fórmulas de cada estilo), `kit/tareas/indicador-estilos.md`.

GPUI no permite shaders propios: cada estilo se **redibuja** con `canvas(...)` y `window.paint_path` /
`paint_quad` (`PathBuilder` para curvas y rellenos). La meta es que se vea lo más parecido posible a kit,
usando las mismas fórmulas (están en los `.wgsl`), evaluadas en CPU por muestreo, no por píxel.

## Dibujo (`src/hud/draw.rs`, un módulo por estilo si crece)
Una función pura por estilo que, con (estilo, paleta, tamaño, tiempo, nivel de audio, mezcla habla/reposo,
estado de hover/pausa), devuelve una lista de primitivas (rects redondeados, polilíneas/polígonos con color y alfa).
Así se prueba sin ventana. El `canvas` solo las pinta.
- **Kitt** (style 0 en `styles.wgsl`): píldora 240×48, fondo al ~78 %, 23 barras con `rest`, `band`, `env`,
  `core_boost`, altura 3,2–36, ancho 4–5, color del degradado de la paleta, resplandor central con la energía.
- **Puntos**: píldora 240×48, 55 columnas × 10 filas, paso 4,4; columnas encendidas según `dot_scope.rs` (ya portado),
  color con `tint` de `hud.wgsl` (degradado de los 3 colores de la paleta).
- **Anillo**: 120 px, 3 trazos concéntricos (`k` 0..2) + 3 ecos; radio `34 + blob*(1-s) + wave*s` muestreado en
  ~180 ángulos → polilínea cerrada con grosor; color por ángulo entre los 3 colores; sombra suave. Sin fondo.
- **Cinta**: píldora 290×58 escalada a 240×48; 3 capas con `sig`, envolvente `sin(πx)^1.6`, relleno degradado y
  borde brillante; extremos que se desvanecen.
- **Espejo**: barra simétrica con `envl`, color del degradado y brillo blanco arriba.
- Fondo de la píldora con `pill_bg` (oscuro ~78 %, borde suave). 7 paletas (`IndicatorColor`) y 3 tamaños
  (`IndicatorSize`, escala de todo el dibujo).
- Controles al pasar el ratón (como `controls()` en `styles.wgsl` e `interaction.rs`): fondo oscuro (menos en
  Anillo), botón central play/pausa, botón de cerrar arriba a la derecha (círculo negro con X blanca, rojo con hover).
- Movimiento reducido (si el sistema lo pide, como kit): sin animación de tiempo.

## Ventana
- `src/hud/window.rs`: al recibir eventos del servicio (`UiEvent::Hud(HudEvent)`), el modelo (`IndicatorModel`)
  decide si se ve. Al hacerse visible se abre una ventana GPUI transparente, sin decoraciones, sin fondo
  (`WindowBackgroundAppearance::Transparent`), `focus: false`, `kind` normal o `PopUp` (lo que en Wayland/GNOME no
  robe el foco), título único `kitt-hud`, del tamaño del estilo y tamaño elegidos (+ margen para la sombra).
  Después se llama a Shell Bridge `PlaceMine({title: "kitt-hud"}, {anchor: "top"|"bottom", margin: 24, above: true,
  sticky: true, skipSwitcher: true, focus: false}, 2000)` desde el hilo del servicio o una tarea tokio (usa el código
  de `kitt::shell_bridge`). Posición Oculto o sin Shell Bridge → no se abre (la lectura sigue).
- Al terminar de hablar (el modelo se apaga), se cierra la ventana.
- Mientras está visible, anima con `window.request_animation_frame()`; el nivel llega por `HudEvent` (feeder ~60 Hz).
- Región de entrada (Wayland `wl_surface.set_input_region`): solo la píldora/anillo, para que el resto deje pasar
  los clicks. Toma el `wl_surface` como lo hace `src/input/tablet.rs` del base (raw window handle) y porta
  `rounded_region` de `kit/src/window_effects.rs` con sus pruebas.
- Interacción (porta `interaction.rs`): hover muestra los controles; click en el centro → `HudAction::TogglePause`;
  deslizar hacia el borde → `HudAction::Stop`; click en la X → `HudAction::Stop`. Las acciones van al servicio por el
  canal `hud_tx` que kit ya usaba.
- `HudEvent::Preview` (botón Probar): se ve 6 s con animación de ejemplo sin audio.
- `HudSender::configure` (cambio de estilo/tamaño/color/posición): si la ventana está abierta, se cierra y se abre de
  nuevo con el tamaño nuevo y se vuelve a ubicar.

## Vista previa en la página Indicador
Reemplaza el recuadro reservado de `src/pages/indicator/` por el mismo `canvas` del HUD, con el estilo, paleta y
tamaño elegidos, animado (nivel de ejemplo que sube y baja como el Preview de kit) mientras la página está visible.
La ayuda animada del diálogo «Cómo usar el indicador» muestra también el dibujo con los controles de hover.

## Criterios
- `cargo build --release --offline`, `cargo clippy --release --offline --all-targets -- -D warnings`,
  `cargo test --release --offline` en verde.
- Pruebas sin ventana: cada estilo produce primitivas dentro de su caja para nivel 0 y 1; el Anillo cierra su
  contorno; Puntos usa 55×10; la región de entrada redondeada sin huecos ni solapes; interacción (centro → pausa,
  deslizar → detener, X → detener); `configure` cambia el tamaño de la ventana.
- Rendimiento: el dibujo de un cuadro debe costar < 2 ms en release (prueba con `Instant`, márgen holgado).
- Sin commit. Resumen en `tareas/etapa-5-resumen.md`.
