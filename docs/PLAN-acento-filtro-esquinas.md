# Plan: color de acento propio, selector con filtro y esquinas de la barra

Lo implementa Codex; Claude revisa el diff y la app con pantallazos. Cada parte
termina con `just check` en verde (build, clippy sin advertencias y pruebas).

## Reglas

- Mismas reglas de `docs/PLAN.md`: comentarios en español, `ui/` sin depender de
  páginas, `selectable` para texto de solo lectura, nada de `use gpui::*` dentro
  de `mod tests`, sin `unwrap()` sobre datos del usuario.
- Sin dependencias nuevas: se compila con `--offline`.
- Hay cambios sin commit (selector de tipografía, `justfile`, README). Se
  construye encima; no se revierten.
- No hagas commit.
- Toda clave de texto nueva va en los cinco idiomas (`src/i18n/*.rs`).

## Parte 1: esquinas de la barra lateral

**Qué se ve mal:** en las esquinas superior e inferior izquierda, el fondo gris
de la barra lateral se pinta en cuadrado y asoma por fuera del borde redondeado
de la ventana.

**Causa:** `window::frame` pone `rounded_tl/rounded_bl` al contenedor que
devuelve `Shell::sidebar`, pero ese contenedor no tiene fondo. El fondo está en
el `div` interno `side` de `src/app/sidebar.rs` (con `.bg(theme.glass(t.sidebar))`),
que no tiene radio.

**Arreglo:**

- En `src/app/sidebar.rs`, mueve `.bg(theme.glass(t.sidebar))` de `side` al
  `div().flex_none().h_full()` exterior, el que recibe el radio en `frame`.
  `side` conserva `overflow_hidden` y el borde derecho.
- En `src/window/frame.rs`, el panel tiene `border_1()`. Los hijos van por dentro
  del borde, así que su radio debe ser el de la esquina menos 1 px (sin bajar de
  0). Aplícalo a la barra (`tl`, `bl`) y al contenido (`tr`, `br`).
- Revisa también que el contenido (`main`) tenga el fondo en el mismo elemento
  que recibe el radio. Si no, corrígelo igual.

## Parte 2: color de acento propio

**Qué ve el usuario:** en **Ajustes → Color de acento**, después de los ocho
colores hay un noveno círculo, **Personalizado**. Muestra el color propio con el
ícono `color-picker` encima, en blanco. Al hacer clic se elige ese acento y se
abre un panel flotante debajo del círculo:

```text
            ( ● )  ← círculo personalizado
┌──────────────────────────────┐
│ ┌──────────────────────────┐ │
│ │   cuadro saturación /    │ │  arrastrar: S (x) y brillo (y)
│ │        brillo         ○  │ │
│ └──────────────────────────┘ │
│ [====== barra de tono ===○=] │  arrastrar: tono
│ (■)  #3A7BFF                 │  muestra + campo hexadecimal
└──────────────────────────────┘
```

- El panel se cierra con Escape o con clic fuera, como la lista de `Select`.
- Cada cambio se aplica al momento a toda la ventana y se guarda.
- El tooltip del círculo dice "Personalizado".

### Modelo

- `src/theme/palette.rs`:
  - `AccentId::Custom` nuevo, después de `Graphite`. No entra en
    `AccentId::OPTIONS` (los ocho fijos siguen igual).
  - `Accent::derive(base: u32) -> Accent`, mezclando en sRGB:
    `dark_hover` = 15 % hacia blanco, `dark_ink` = 35 % hacia blanco,
    `light_hover` = 12 % hacia negro, `light_ink` = 22 % hacia negro.
    Con esa regla el violeta da valores casi iguales a los de la tabla:
    agrega una prueba que lo compare con tolerancia de ±3 por canal.
  - `Tokens::new(appearance, accent, custom: u32)`: con `Custom` usa
    `Accent::derive(custom)`; con los demás, la tabla `ACCENTS`.
    `AccentId::color(self)` no sirve para `Custom`: agrega
    `AccentId::color_with(self, custom: u32) -> Rgba` o resuélvelo en `Theme`.
- `src/theme/mod.rs`: campo `pub custom_accent: u32` en `Theme`, parámetro nuevo
  en `Theme::init`, y `Theme::set_custom_accent(cx, rgb: u32)`, que también pone
  `accent = Custom` y recalcula `tokens`.
- `src/app/prefs.rs`: `pub custom_accent: String` en formato `"#RRGGBB"`, por
  defecto `"#006CFF"`. Si no se puede leer, se usa el defecto. Actualiza las
  pruebas de ida y vuelta y de claves faltantes.
- `src/app/shell.rs` y `src/app/mod.rs`: pásalo a `Theme::init` (al arrancar y
  al restablecer) y guárdalo en el observador del tema.
- `theme_tile` en `appearance.rs` llama a `Tokens::new`: pásale el color propio.

### Componente `src/ui/color.rs`

- `pub struct ColorPicker` (entidad) que emite `ColorChanged(pub u32)`.
- Estado en HSV (`h` 0–360, `s` y `v` 0–1); conversión `hsv_to_rgb` y
  `rgb_to_hsv` como funciones puras con pruebas (ida y vuelta de varios colores
  con tolerancia de 1 por canal).
- Funciones `parse_hex(&str) -> Option<u32>` (acepta `#RRGGBB` y `RRGGBB`, sin
  importar mayúsculas) y `format_hex(u32) -> String` (`#RRGGBB` en mayúsculas),
  con pruebas.
- Cuadro de saturación y brillo de `u(220.)` × `u(140.)`, radio `RADIUS_MD`:
  fondo con el tono puro; encima un `div` con `linear_gradient` horizontal de
  blanco a transparente y otro vertical de transparente a negro. Un círculo de
  `u(14.)` con borde blanco de 2 px marca la posición.
- Barra de tono de `u(12.)` de alto: seis tramos seguidos, cada uno con
  `linear_gradient` de dos colores (rojo→amarillo→verde→cian→azul→magenta→rojo),
  con el mismo tipo de marcador.
- Arrastre: `on_mouse_down` empieza, `on_mouse_move` con el botón apretado
  actualiza, `on_mouse_up` (también fuera) termina. La posición se calcula con
  los `bounds` del cuadro o la barra, guardados como en `Select`
  (`on_children_prepainted` o `canvas`).
- Fila inferior: muestra redonda de `u(24.)` con el color y un `TextInput` para
  el hexadecimal. Al escribir un valor válido actualiza el color; si no es
  válido, el campo se marca con error y el color no cambia. Al mover el cuadro o
  la barra, el campo muestra el nuevo valor.
- Se dibuja con `deferred(anchored())` debajo del círculo, con el mismo fondo,
  borde, sombra y animación de entrada de la lista de `Select`.

### `src/pages/settings/`

- `SettingsPage` crea el `ColorPicker`, guarda si está abierto y, con cada
  `ColorChanged`, llama a `Theme::set_custom_accent`.
- `swatches` agrega el noveno círculo con la misma forma y el mismo marcado de
  selección (borde `t.text`) que los demás.
- i18n: `accent.custom` = "Personalizado" / "Custom", más el texto del campo
  hexadecimal si hace falta.

## Parte 3: selector con filtro

**Qué ve el usuario:** al abrir el selector de tipografía, arriba de la lista hay
un campo **Filtrar** con el foco puesto. Al escribir, la lista muestra solo las
opciones cuyo nombre contiene el texto, sin distinguir mayúsculas ni tildes.

- `src/ui/select.rs`:
  - `pub fn filterable(mut self, cx) -> Self`: crea un `TextInput` con el ícono
    `Search` y el placeholder `common.filter` ("Filtrar").
  - Con filtro, la lista guarda los índices visibles (`Vec<usize>`) y
    `uniform_list` recorre esos índices. Al elegir se emite el índice original.
  - Al abrir: limpia el filtro, enfoca el campo y desplaza al elegido (centrado).
    Al cerrar: devuelve el foco al botón.
  - Teclado, en **todos** los `Select` (con filtro o sin él):
    - Con el botón enfocado y la lista cerrada: Enter, Espacio, ↓ o ↑ la abren.
      El botón se puede enfocar con Tab y muestra un anillo de foco con
      `t.accent` cuando tiene el foco.
    - Con la lista abierta: ↓ y ↑ mueven una opción resaltada (empieza en la
      elegida o en la primera visible) y saltan las deshabilitadas; Inicio y Fin
      van a la primera y la última; Enter elige la resaltada; Escape cierra sin
      cambiar nada. Con filtro, las teclas funcionan mientras se escribe en el
      campo.
    - La resaltada se ve con `t.hover` y queda a la vista al moverla
      (`scroll_to_item` con `Nearest`). Pasar el mouse por una opción la
      resalta también, para que mouse y teclado no muestren dos opciones.
  - Sin resultados: una fila con `common.no_results` ("Sin resultados") en
    `text_dim`.
  - El alto de la lista sigue limitado a `u(320.)` contando el campo.
  - Para comparar sin tildes, una función pura `normalize(&str) -> String` que
    pasa a minúsculas y quita las marcas diacríticas comunes (á é í ó ú ü ñ→n,
    à è ì ò ù, â ê î ô û, ç); con prueba.
- `Select::fonts` usa `filterable`.
- Galería de componentes (`src/pages/components/`): en Formularios, debajo de
  **Estado**, un campo **País** con un `Select` filtrable de unos 20 países con
  su nombre en su idioma (Argentina, Brasil, Canada, Chile, Colombia,
  Deutschland, España, France, India, Italia, 日本, México, Nederland, Perú,
  Portugal, Schweiz, United Kingdom, United States, Uruguay, 中国). Usa
  `Options::Native` y agrega `Select::native(options, selected, cx)` si hace
  falta. Ancla nueva `Country` en `index.rs` con su clave i18n.

## Parte 4: barra de desplazamiento en la lista del selector

**Qué ve el usuario:** cuando la lista de un `Select` no cabe en su alto máximo,
a la derecha aparece una barra fina que muestra en qué parte de la lista está.

- Solo se dibuja si el contenido es más alto que la vista.
- Riel de `u(4.)` de ancho, a `u(3.)` del borde derecho, de arriba a abajo de la
  zona que se desplaza (sin el campo de filtro). El riel es transparente; el
  pulgar es redondo (`rounded_full`) con `t.text_faint`, y `t.text_dim` al pasar
  el mouse sobre la lista.
- Alto del pulgar = alto visible × visible ÷ total, con un mínimo de `u(24.)`.
  Posición proporcional al desplazamiento, leída del
  `UniformListScrollHandle` (`base_handle.offset()` y el alto total de la
  lista). Se actualiza al girar la rueda, al mover la resaltada con el teclado y
  al abrir centrado en la elegida.
- Arrastrar el pulgar desplaza la lista; hacer clic en el riel salta a esa
  posición.
- Las filas dejan `u(8.)` libres a la derecha para que la barra no tape la
  marca ✓.
- El cálculo del pulgar (alto y posición a partir de visible, total y
  desplazamiento) va en una función pura con pruebas: lista que cabe (sin
  barra), arriba del todo, al final y en el medio.

## Revisión de Claude

1. `just check` en verde.
2. `git diff` contra este plan.
3. Pantallazos con Shell Bridge: esquinas de la barra en tema oscuro y claro,
   panel de color abierto, selector de tipografía filtrado y selector de países.
