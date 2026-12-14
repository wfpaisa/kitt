# Plan: ocho componentes nuevos en la galería

Lo implementa Codex en una sola fase; Claude revisa el resultado y pide
correcciones. La fase termina con `just check` en verde: build en release,
`cargo clippy --release --offline --all-targets` sin errores ni advertencias y
`cargo test --release --offline`.

Componentes: **selector de fecha**, **área de texto**, **slider**,
**valoración**, **indicadores** (punto de estado), **breadcrumbs**, **menú de
acciones** y **cargando**.

## Reglas

- Las de `docs/PLAN.md` y `CLAUDE.md`: paleta intacta, comentarios y textos en
  español, `ui/` sin depender de `pages/`, `selectable` para el texto de solo
  lectura, nada de `use gpui::*` dentro de `mod tests`, sin `unwrap()` sobre
  datos del usuario, sin dependencias nuevas (se compila con `--offline`; nada
  de `chrono` ni `time`).
- Toda medida con `u()`. El texto corrido usa `.body(...)` y las etiquetas y
  títulos `.heading(...)` (`src/theme/typography.rs`), para que sigan los
  ajustes de tipografía.
- Colores solo de `cx.theme().tokens`. Los tonos de estado se sacan de
  `ui::alert::Tone` (hazlo `pub fn style` si hace falta; no dupliques colores).
- Un `svg()` no hereda color: siempre `.text_color(...)` propio.
- Movimiento con `ui::motion` (`enter`, `firm`, `pop`). GPUI apaga las
  animaciones si el sistema pide reducir el movimiento: no hace falta nada más.
- Los popups (fecha y menú) siguen el patrón de `src/ui/select.rs`:
  `deferred(anchored()...)`, entrada con `motion::enter(180)`, cierre con
  clic fuera (`on_mouse_down_out`) y con Escape, foco con `FocusHandle`.
- Los textos nuevos van en las cinco tablas `src/i18n/{es,en,zh,hi,fr}.rs`
  (`translations_are_complete` lo exige). Nada en `src/i18n/app.rs`.
- Íconos nuevos: cópialos de `/home/projects/ia/icons/svg` a `assets/icons/`
  con su nombre original y decláralos en `icons!` de `src/ui/icon.rs`.
  Hacen falta `arrow-left-01` (`ArrowLeft`) y `loading-03` (`Spinner`).
- No hagas commit. No toques `README.md` ni `CHANGELOG.md`: los actualiza
  Claude.
- Cada componente en su archivo de `src/ui/`, con un comentario `//!` de una
  línea, y registrado en `src/ui/mod.rs`.

## Dónde van en la galería

`src/pages/components/index.rs`: anclas nuevas, con título, ayuda y palabras
clave de búsqueda (`search.keywords.<clave>`, como las demás).

| Grupo | Ancla | Título (es) | Ayuda (es) | Clave |
|---|---|---|---|---|
| Formulario | `Date` | Fecha | Un día del calendario. Ej.: la fecha de entrega | `form.date` |
| Formulario | `Notes` | Área de texto | Texto de varias líneas. Ej.: una nota para el pedido | `form.notes` |
| Formulario | `Slider` | Slider | Un número dentro de un rango. Ej.: el tamaño de letra | `form.slider` |
| Formulario | `Rating` | Valoración | Estrellas. Ej.: la opinión sobre un pedido | `form.rating` |
| Varios | `Loading` | Cargando | Actividad en curso. Ej.: mientras llega una tabla | `misc.loading` |
| Varios | `Dots` | Indicadores | Aviso sobre un elemento. Ej.: un archivo en el chat | `misc.dots` |
| Varios | `Breadcrumbs` | Ruta | Dónde estás y cómo volver. Ej.: carpetas anidadas | `misc.breadcrumbs` |
| Varios | `Actions` | Menú de acciones | Acciones sobre un elemento. Ej.: una fila de la tabla | `misc.actions` |

En `form.rs`, después de las tarjetas que ya existen: `pair(Date, Notes)` y
`pair(Slider, Rating)`. En `misc.rs`, antes de Faq: `pair(Loading, Dots)` y
`pair(Breadcrumbs, Actions)`. El estado de cada demo vive en `ComponentsPage`
(entidades creadas una vez en `ComponentsPage::new`).

## 1. Selector de fecha — `src/ui/date.rs`

Lógica pura en el mismo archivo, con pruebas, sin dependencias:

- `#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)] pub struct Date { pub year: i32, pub month: u8, pub day: u8 }`.
- `Date::today()`: desde `SystemTime::now()` en UTC (algoritmo
  `civil_from_days` de Howard Hinnant). Comentario: «UTC: sin zona horaria
  para no sumar dependencias».
- `days_in_month(year, month)`, con bisiestos.
- `weekday(self) -> u8`: 0 = lunes … 6 = domingo.
- `add_days(self, n: i32)`, `add_months(self, n: i32)` (recorta el día: 31 de
  enero + 1 mes = 28 o 29 de febrero).
- `month_grid(year, month) -> [Date; 42]`: 6 semanas desde el lunes de la
  primera semana.
- Pruebas: bisiestos (2000 sí, 1900 no, 2024 sí), `weekday` de 2026-12-14 es
  lunes, `add_months` recorta, `month_grid` de febrero 2026 empieza el
  lunes 26 de enero, `today()` no entra en pánico.

Entidad `DatePicker`:

- `DatePicker::new(value: Option<Date>, cx)`, `value()`, evento
  `DateChanged(Date)`.
- **Campo** cerrado: mismo alto, borde, radio y foco que `TextInput`
  (`u(CONTROL)`, `RADIUS_MD`). Texto con la fecha `14 dic 2026` (día, mes corto
  traducido, año); vacío muestra el placeholder `Elegir fecha` en
  `text_faint`. Ícono `Calendar` de 16 px a la derecha, en `text_dim`. Clic,
  Enter o Espacio abren.
- **Calendario** (popup debajo, alineado a la izquierda, ancho `u(280.)`,
  `bg(surface)`, borde, `RADIUS_LG`, `shadow_lg`, padding `u(12.)`):
  - Cabecera: `diciembre 2026` (`heading(FONT_BODY, 18.)`) a la izquierda;
    a la derecha `icon_button` con `ArrowLeft` y `ArrowRight` para el mes
    anterior y el siguiente.
  - Fila de días de la semana `L M X J V S D` (traducidos, `FONT_XS`,
    `text_faint`, centrados).
  - Rejilla 7 × 6 de celdas cuadradas `u(34.)`, redondas
    (`rounded_full`). Días de otros meses en `text_faint`. Hover `bg(hover)`.
    Hoy: borde 1 px `accent`. Elegido: `bg(accent)` y texto blanco
    `SEMIBOLD`. Día resaltado por teclado: `bg(hover)` y borde
    `border_strong`.
  - Pie: botón pequeño `ghost` «Hoy» a la derecha; elige hoy y cierra.
  - Teclado con el calendario abierto: flechas mueven el día resaltado (±1,
    ±7, cambia de mes si sale), `PageUp`/`PageDown` mes anterior/siguiente,
    Enter elige, Escape cierra y devuelve el foco al campo.
  - Al abrir, el mes mostrado es el de la fecha elegida (o el de hoy).
- Textos nuevos: `date.placeholder`, `date.today`, `date.prev`, `date.next`
  (tooltips de las flechas), `date.month.1` … `date.month.12` (nombre
  completo), `date.month_short.1` … `date.month_short.12` y `date.weekday.1`
  … `date.weekday.7` (inicial; empieza en lunes), y `date.format` con los
  huecos `{d}`, `{m}` (mes corto) y `{y}` en el orden de cada idioma, que se
  llenan con `replace`: es `{d} {m} {y}`, en `{m} {d}, {y}`, fr `{d} {m} {y}`,
  zh `{y}年{m}{d}日`, hi `{d} {m} {y}`. La cabecera del calendario usa
  `date.month_year` con `{m}` (mes completo) y `{y}`.
- Demo: campo de ancho `u(220.)` con 18 de diciembre de 2026 y debajo
  `selectable` con «Entrega: …» que se actualiza con `DateChanged`.

## 2. Área de texto — `src/ui/textarea.rs`

Entidad `TextArea`, hermana de `TextInput`: misma apariencia (borde, radio,
fondo, anillo de foco, estados `error` y `disabled`) y mismo manejo de IME con
`EntityInputHandler`.

- `TextArea::new(value: &'static str, placeholder: &'static str, cx)`,
  `.rows(min: usize, max: usize)` (por defecto 3 y 8), `.limit(n: usize)`,
  `value()`, `set_value()`, evento `InputChanged` (reusa el de `input.rs`).
- Ajuste de línea al ancho con `window.text_system().shape_text(...,
  Some(ancho))` → `WrappedLine`. Usa `position_for_index` /
  `index_for_position` de `WrappedLine` para cursor, selección y clic.
- Crece de `min` a `max` filas; al pasar `max`, desplazamiento vertical
  interno que mantiene el cursor a la vista (y rueda del ratón).
- Teclas en un contexto de teclado propio `TextArea` (no reutilices
  `TextInput` para no romper sus atajos): las de `TextInput` más `up`,
  `down`, `shift-up`, `shift-down`, `enter` (salto de línea), `shift-enter`
  (salto de línea). `home`/`end` van al inicio/fin de la línea visual.
- Mueve a un módulo compartido (`src/ui/input/edit_ops.rs` o similar) las
  funciones de texto que ya existen en `input.rs`/`editing.rs` y que necesiten
  los dos (offsets UTF-16, grafemas anterior/siguiente). `TextInput` debe
  seguir igual hacia fuera: mismas funciones públicas, mismos atajos.
- Con `limit`, no deja pasar de `n` caracteres (grafemas) al escribir o
  pegar, y muestra abajo a la derecha el contador `120 / 500` en `FONT_XS`,
  `text_faint`; en `warning` desde el 90 % y en `error` al llegar al límite.
- Demo: `field(...)` con etiqueta «Nota para el pedido», `rows(3, 6)`,
  `limit(280)`, placeholder «Escribe instrucciones de entrega…».

## 3. Slider — `src/ui/slider.rs`

Entidad `Slider`: `Slider::new(min: f32, max: f32, step: f32, value: f32, cx)`,
`.label(&'static str)`, `.format(fn(f32) -> String)`, `value()`, evento
`SliderChanged(f32)`.

- Cabecera: etiqueta a la izquierda (`heading(FONT_SM, 18.)` en `text_dim`) y
  valor formateado a la derecha (`SEMIBOLD`, color `accent_ink`).
- Pista `h(u(6.))`, `rounded_full`, `bg(surface_alt)`, borde 1 px `border`. La
  parte llena hasta el valor en `accent`.
- Perilla de `u(20.)`, `rounded_full`, `bg(accent)`, con un halo de
  `u(4.)` en `accent` al 25 % (`opacity(0.25)`); al arrastrar o con foco el
  halo pasa a `u(6.)`.
- Clic en la pista salta al valor; arrastrar mueve (guarda los límites de la
  pista en el prepaint, como `select.rs` guarda `bounds`); el valor se ajusta
  a `step` y se limita a `[min, max]`. El arrastre sigue aunque el puntero
  salga de la pista hasta soltar.
- Teclado con foco: flechas ±`step`, `PageUp`/`PageDown` ±10 `step`,
  `Home`/`End` a `min`/`max`. Anillo de foco como los demás controles.
- Demo: «Importe máximo», 0 a 2000, paso 50, valor 1200, formato `$1.200`
  (separador de miles con punto; función pura con prueba).

## 4. Valoración — `src/ui/rating.rs`

Entidad `Rating`: `Rating::new(value: u8, max: u8, cx)`, `value()`, evento
`RatingChanged(u8)`.

- Fila de `max` estrellas (`Icon::Star`, 22 px, separadas `u(4.)`).
  Elegidas en `accent`, el resto en `border_strong`.
- Hover: vista previa, las estrellas hasta la del puntero se pintan en
  `accent` al 60 %; al salir vuelve al valor.
- Clic elige; clic sobre la estrella ya elegida como última pone 0.
- Al elegir, la estrella pulsada hace un rebote corto con `motion::pop()`
  (escala 0.8 → 1).
- Teclado con foco: flechas ±1, `Home` 0, `End` `max`.
- Demo: valor 4 y debajo «Tu valoración: 4 de 5 estrellas» (texto
  `rating.summary` con `{}`), que cambia con el evento; con 0, «Sin
  valorar».

## 5. Indicadores — `src/ui/dot.rs`

Función `with_dot(content: impl IntoElement, tone: Tone, cx: &App) -> Div`:
envuelve el contenido en un `div().relative()` y pone en la esquina superior
derecha (`absolute`, `top(u(-3.))`, `right(u(-3.))`) un punto de `u(8.)` del
color del tono, sobre un halo de `u(16.)` del mismo color al 20 %. Tono `Ok`
→ `ok`, `Warning` → `warning`, `Error` → `error`, `Info` → `accent`.

- Demo: tres botones secundarios redondeados, «Sincronizado» (`Ok`),
  «Atención» (`Warning`) y «Error» (`Error`), cada uno con su punto.

## 6. Ruta (breadcrumbs) — `src/ui/breadcrumbs.rs`

Función `breadcrumbs(id, items: &[&'static str], on_select: impl Fn(usize,
&mut Window, &mut App) + 'static, cx) -> Div`:

- Elementos en fila, separados por `ArrowRight` de 12 px en `text_faint`.
- Los anteriores: `text_dim`, cursor de mano, hover `text` con fondo
  `hover` y `rounded(u(RADIUS_SM))`, `px(u(6.))`. Clic llama a
  `on_select(i)`.
- El último: `text` y `heading(FONT_BODY, 18.)`, sin clic.
- Si no cabe, los del medio se reemplazan por `…` (el primero y los dos
  últimos se ven siempre). Basta con aplicarlo desde 5 elementos.
- Demo: «Inicio › Datos › Informes › Ventas de marzo». Clic en uno recorta la
  ruta hasta ahí; un `icon_button` con `Refresh` a la derecha la restablece.

## 7. Menú de acciones — `src/ui/menu.rs`

`pub struct MenuItem { pub label: &'static str, pub icon: Icon, pub danger: bool, pub separator: bool }`
(`separator` = línea antes de este elemento). Entidad `ActionMenu`:
`ActionMenu::new(label: &'static str, items: &'static [MenuItem], cx)`,
evento `MenuAction(usize)`.

- Botón como el de la captura: «Acciones» + `ArrowDown` de 14 px, pastilla
  `rounded_full`, `h(u(36.))`, `px(u(16.))`, `bg(surface_alt)`, borde
  `border`, texto `SEMIBOLD`. Abierto: la flecha gira 180°.
- Lista: popup debajo alineado a la izquierda, `min_w(u(220.))`,
  `bg(surface)`, borde, `RADIUS_LG`, `shadow_lg`, padding `u(6.)`. Filas de
  `u(40.)`, ícono 18 px + texto, `rounded(u(RADIUS_MD))`, hover y resaltado
  de teclado en `hover`. Elementos `danger` en `error` (ícono y texto).
  Separador: `h(px(1.))` en `border`, margen vertical `u(6.)`.
- Teclado: Enter/Espacio/flecha abajo abren; arriba/abajo resaltan (salta
  separadores), Enter activa, Escape cierra y devuelve el foco al botón.
- Al activar: cierra y emite `MenuAction(i)`.
- Demo: Editar (`Edit`), Duplicar (`Copy`), Exportar (`Download`) y, tras un
  separador, Eliminar (`Delete`, `danger`). Las tres primeras muestran un
  toast `Info`; Eliminar abre el diálogo `Dialog::Delete` que ya existe.

## 8. Cargando — `src/ui/loading.rs`

- `spinner(size: f32, cx) -> impl IntoElement`: `Icon::Spinner` en `accent`
  girando una vuelta por segundo con `with_animation(...repeat())` y
  `Transformation::rotate(percentage(delta))`.
- `dots(cx) -> impl IntoElement`: tres puntos de `u(7.)` en `accent`,
  separados `u(5.)`; cada uno sube su opacidad de 0.3 a 1 y vuelve, con
  desfase de un tercio de ciclo (ciclo 1,2 s, animación repetida).
- Demo: spinner de 28 px, los puntos y «Cargando…» en `text_dim`, en fila con
  `gap(u(16.))`.

## Revisión de Claude

1. `just check` en verde.
2. `git diff` contra este plan, archivo por archivo.
3. Que `TextInput` siga igual hacia fuera y que los textos nuevos estén en los
   cinco idiomas.
