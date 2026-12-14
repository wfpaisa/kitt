# gpui-plane: la lista de bench-gpui con el aspecto de plane-llama

App nueva en `gpui-plane/`, aparte de `bench-gpui` (no tocar bench-gpui: es la que se mide).
Misma estructura que bench-gpui: crate fuera del workspace raíz (agregarla a `exclude`),
tabla `[workspace]` propia, mismo `[profile.release]`, `.cargo/config.toml` con
`target-dir = "../target"`, copia de `rust-toolchain.toml`, dependencias `gpui = "0.3"`,
`gpui_platform = { version = "0.3", features = ["wayland", "x11"] }` y `common`.

Referencia visual: `gpui-plane/assets/historial.png` (oscuro) y `historial-claro.png`.
Código de referencia (egui, solo para copiar medidas y colores, no para compilar):
`assets/theme-ref.rs`, `titlebar-ref.rs`, `sidebar-ref.rs`, `widgets-ref.rs`,
`icons-plane-llama.rs`.

## Tokens

Copiar en un módulo `theme.rs` los valores de `Tokens::dark()` y `Tokens::light()` de
`theme-ref.rs` (bg, sidebar, surface, surface_alt, sunken, border, border_strong, hover,
text, text_dim, text_faint, accent, accent_hover, accent_soft, accent_ink, ok, warning,
error, error_soft, shadow, window_border) y las medidas: WINDOW_SHADOW 14, WINDOW_RADIUS 12,
GLASS_ALPHA 0.76, RADIUS_SM 6 / MD 8 / LG 12, FONT_XS 11 / SM 12 / BODY 13.5 / MD 15 /
LG 18, CONTROL 30, ICON 16, SIDEBAR 232, NAV_ITEM 36, TOPBAR 56, CAPTION_DOT 24,
RESIZE 6, RESIZE_CORNER 18, TABLE_HEADER 34, LOGO 28.
Tema oscuro por defecto; un botón sol/luna en la barra de título cambia a claro.

## Fuentes e iconos

Cargar con `cx.text_system().add_fonts(...)` e `include_bytes!` las fuentes de
`assets/fonts`: Inter (Regular, Medium, SemiBold) como fuente de toda la interfaz,
IBM Plex Mono para números (columna #, valores) y `hugeicons-subset.ttf` para iconos.
Los iconos son glifos de esa fuente: usar los codepoints de `icons-plane-llama.rs`
(por ejemplo SUN, MOON, MINUS, SQUARE, CORNERS_IN, X, GEAR_SIX, y los que use la
barra lateral en `sidebar-ref.rs`). Averiguar el nombre de familia real de cada .ttf
(no adivinarlo) y usarlo en `.font_family(...)`.

## Ventana

- `WindowOptions`: `window_decorations: Some(WindowDecorations::Client)`,
  `window_background: WindowBackgroundAppearance::Blurred` (o `Opaque` si existe
  la variable `PLANE_BLUR=0`), tamaño 1200 × 760, mínimo 880 × 560, título `gpui-plane`.
- Decoración propia, siguiendo `titlebar-ref.rs`:
  - `window.set_client_inset(px(WINDOW_SHADOW))` y un margen transparente de 14 px
    alrededor con sombra suave (`shadow`), rectángulo interior con radio 12 y borde
    de 1 px `window_border`.
  - Si `window.window_decorations()` dice que la ventana está maximizada o en mosaico
    (`Decorations::Client { tiling }`), sin margen, sin sombra y sin radio en los
    lados que toquen borde.
  - Zonas de redimensionado: 6 px en los lados y 18 px en las esquinas, por dentro del
    margen de la sombra, con el cursor correcto al pasar y `window.start_window_resize(ResizeEdge::…)`
    al presionar. Desactivadas si está maximizada.
- Con blur: los fondos `bg` y `sidebar` se pintan con alfa GLASS_ALPHA para que se
  vea el desenfoque; sin blur, opacos.

## Layout (igual a la captura)

1. Barra lateral de 232 px con fondo `sidebar`:
   - Arriba: logo cuadrado de 28 px, radio 8, fondo `accent` con el icono AIRPLANE_TILT
     en blanco; al lado "GPUI bench" (FONT_MD, semibold) y debajo "lista de 10.000 filas"
     (FONT_XS, text_faint).
   - Sección "NAVEGACIÓN" (FONT_XS, mayúsculas, text_faint, tracking leve) con 3 ítems
     de 36 px de alto, radio 8: "Lista" (activo: fondo `accent_soft`, texto `accent_ink`,
     badge con "10k"), "Medición", "Ajustes". Icono a la izquierda. Los inactivos tienen
     hover con `hover`. Solo "Lista" hace algo; los otros cambian el ítem activo y la
     vista muestra un texto vacío centrado "Sin contenido" (no inventar pantallas).
   - Abajo una tarjeta (surface, borde, radio 12) con "Frame time" y el último valor
     en ms en mono, y "Filas seleccionadas: N".
2. Barra superior de 56 px:
   - Izquierda: "Lista" (FONT_LG semibold) y debajo "10.000 filas" (FONT_SM, text_dim).
   - Derecha: botón icono sol/luna (cambia tema), separador vertical de 1 px, y los
     tres botones de ventana como círculos de 24 px (MINUS, SQUARE o CORNERS_IN si
     está maximizada, X). Fondo `surface_alt`, hover `hover`; el de cerrar con hover
     `error_soft` e icono `error`. Acciones: `window.minimize_window()`,
     `window.zoom_window()`, cerrar la ventana.
   - El espacio vacío de la barra arrastra la ventana (`window.start_window_move()`) y
     el doble clic maximiza/restaura.
3. Barra de herramientas (alto CONTROL 30, separación 8): botón con borde "Clics: N"
   (radio 8, fondo surface_alt, texto semibold) y chips de leyenda con los 8 colores
   de `row_color` (cuadradito de 12 px radio 3 + nombre del color en FONT_SM).
4. Tarjeta de tabla (fondo `surface`, borde `border`, radio 12, recorta su contenido):
   - Cabecera de 34 px, fondo `surface_alt`, textos FONT_XS mayúsculas text_dim:
     "", "#", "COLOR", "FILA", "PALABRAS".
   - `uniform_list` con las `ROWS` filas de `ROW_HEIGHT` (de common): círculo de
     selección de 16 px (vacío con borde, o relleno `accent` con CHECK si está
     seleccionada), número en IBM Plex Mono text_faint, cuadradito del color con radio 4,
     "Fila 00012" en text_dim y las palabras de `row_text(i)` (lo que va después del
     "·") en `text` con la primera palabra como chip (fondo surface_alt, radio 6, FONT_XS).
   - Separador de 1 px `border` entre filas; hover de fila `hover`; clic alterna la
     selección (guardar índices en un `HashSet`); filas seleccionadas con `accent_soft`.
   - Pie de 40 px: "Mostrando 1–10.000 de 10.000" en FONT_SM text_dim.

## Autoscroll

Mantener el modo `BENCH_AUTOSCROLL=1` igual que en bench-gpui (misma espera, misma
velocidad, mismo `FrameStats`), escribiendo `write_report("gpui-plane")`, para comparar
cuánto cuesta este estilo frente a la lista simple. `mark_first_frame()` en el primer render.

## Entregables

- `cd gpui-plane && cargo build --release` sin errores.
- La app abre en modo normal y el autoscroll termina con código 0 y deja
  `results/scroll-gpui-plane.json`.
- Una sección "gpui-plane" en README.md con cómo correrla y lo que no se pudo replicar.
