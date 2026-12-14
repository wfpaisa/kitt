# Plan: componentes, ajustes, preferencias e ícono

Este es el plan de la siguiente versión de la base. Lo implementa Codex por fases y
Claude revisa cada fase antes de seguir. Cada fase debe terminar con
`cargo build --release --offline` y `cargo clippy --release --offline --all-targets`
sin errores ni advertencias.

## Reglas para todo el trabajo

- La paleta de `src/theme/palette.rs` no cambia, salvo lo que dice la fase 1
  (el acento elegible y dos tonos suaves nuevos).
- Los comentarios y textos de la interfaz van en español.
- Los componentes reutilizables van en `src/ui/`. No dependen de ninguna página:
  leen el tema con `cx.theme()` y reciben lo demás por argumentos.
- Los textos de solo lectura usan `ui::text::selectable` para que se puedan copiar,
  como el resto de la app.
- En los archivos con `#[cfg(test)]` no se puede usar `use gpui::*` en el módulo de
  tests, porque importa un atributo `test` que choca con `#[test]`.
- Un `svg()` de GPUI no hereda el color del padre: lleva su propio
  `.text_color(...)`, y el hover se hace con `.group(...)` + `.group_hover(...)`.
- Nada de `unwrap()` en código que toca archivos del usuario: los errores se
  muestran en la interfaz o se ignoran con un comentario que diga por qué.

## Fase 1: íconos, limpieza y preferencias

### 1.1 Íconos SVG de la librería propia

- Fuente: `/home/projects/ia/icons/svg` (HugeIcons en SVG, 24 × 24, `fill="currentColor"`).
- Copiar a `assets/icons/` solo los que se usen, con su nombre original.
- Borrar `assets/fonts/hugeicons/`, `src/ui/icons.rs`, `FONT_ICONS`, la carga de esa
  fuente en `assets.rs` y los SVG hechos a mano (`close`, `chevron-*`, `logout`).
- `src/ui/icon.rs` pasa a tener un solo enum `Icon` generado con un macro que, desde una
  única lista `Variante => "nombre-del-archivo"`, produce:
  - `enum Icon`,
  - `Icon::path(self) -> &'static str` (`"icons/<nombre>.svg"`),
  - la tabla `ICON_FILES: &[(&str, &[u8])]` con `include_bytes!` que usa `assets.rs`.
- `pub fn icon(icon: Icon, size: f32, color: Rgba) -> Svg`.
- `CaptionGlyph` desaparece: `caption_button` recibe un `Icon`.

Íconos de partida (sumar los que hagan falta en las fases 2 y 3):

| Uso | Archivo |
| --- | --- |
| Buscar | `search-01` |
| Plegar barra | `sidebar-left` |
| Resumen | `dashboard-square-01` |
| Componentes | `cube` |
| Datos (grupo) | `pie-chart` |
| Informes | `left-to-right-list-bullet` |
| Medición | `dashboard-speed-01` |
| Mensajes | `message-01` |
| Ajustes | `settings-02` |
| Documentación | `book-open-01` |
| Salir | `logout-03` |
| Chevrones | `arrow-down-01`, `arrow-up-01`, `arrow-right-01` |
| Cerrar | `cancel-01` |
| Minimizar | `minus-sign` |
| Maximizar / restaurar | `square`, `minimize-screen` |
| Tema | `sun-01`, `moon-02` |
| Avisos | `information-circle`, `checkmark-circle-02`, `alert-02`, `cancel-circle`, `alert-circle` |
| Varios | `tick-02`, `copy-01`, `add-01`, `delete-02`, `edit-02`, `paint-board`, `blur`, `rocket-01`, `star`, `notification-03`, `filter`, `user`, `mail-01`, `calendar-03`, `download-04` |

### 1.2 Quitar la lista de 10.000 filas y la medición de fps

- Borrar `src/pages/list/`, `src/bench/`, `results/` y `docs/benchmark/`.
- Quitar `Page::List`, `BENCH_AUTOSCROLL`, `mark_first_frame`, el autoscroll del
  `Shell`, `TABLE_HEADER` y cualquier medida que solo usaba la lista.
- La navegación (`src/app/nav.rs`) queda así:
  - MENÚ PRINCIPAL: Resumen, Componentes, grupo «Datos» (Informes, Medición),
    Mensajes (con el contador rojo de ejemplo).
  - AJUSTES: Ajustes.
  - Pie: Documentación y Salir.
- `Page::Reports` («Informes») es nueva y usa el `placeholder` como Resumen,
  Medición, Mensajes y Documentación.
- La página inicial por defecto es Componentes.

### 1.3 Acento elegible

`palette.rs` gana `pub struct Accent` con estos ocho valores fijos (no se calculan en
tiempo de ejecución, para que el azul quede idéntico al actual):

| Nombre | Base | Oscuro hover | Oscuro ink | Claro hover | Claro ink |
| --- | --- | --- | --- | --- | --- |
| Azul (por defecto) | 007DFF | 2B93FF | 5CAAFF | 006AE0 | 0062C8 |
| Violeta | 8B5CF6 | 9F78F8 | B597F9 | 7A51D8 | 6C48C0 |
| Rosa | EC4899 | EF67AA | F38ABE | D03F87 | B83877 |
| Rojo | EF4444 | F26464 | F58787 | D23C3C | BA3535 |
| Naranja | F97316 | FA8B3E | FBA56A | DB6513 | C25A11 |
| Verde | 10B981 | 39C596 | 66D2AE | 0EA372 | 0C9065 |
| Turquesa | 06B6D4 | 30C2DB | 60D0E3 | 05A0BB | 058EA5 |
| Grafito | 64748B | 7E8C9F | 9CA6B5 | 58667A | 4E5A6C |

- `Tokens::new(appearance, accent)` arma los tokens. `accent_soft` y `selection`
  usan la base con el mismo alfa que hoy (oscuro `2e` y `66`, claro `1f` y `47`).
- Tokens nuevos: `ok_soft` y `warning_soft`, con el alfa de `error_soft` en cada modo.
- `Theme` guarda `accent: AccentId` (enum o índice) y tiene `set_accent`,
  `set_appearance` y `set_blur`.

### 1.4 Blur en caliente

- `Theme::set_blur(cx, on)` cambia el token y quien llama hace
  `window.set_background_appearance(Blurred | Opaque)` y `window.refresh()`.
- `PLANE_BLUR=0` sigue forzando el modo opaco al arrancar, por encima de la preferencia.

### 1.5 Preferencias del usuario

- Módulo `src/app/prefs.rs` con `#[derive(Serialize, Deserialize, Default)] struct Prefs`:
  `appearance`, `accent`, `blur`, `sidebar_collapsed`, `page`, `open_groups`.
  Usar `#[serde(default)]` para que un archivo viejo o incompleto no falle.
- Se guardan en `$XDG_CONFIG_HOME/plane-rust-base/prefs.json`
  (o `~/.config/plane-rust-base/prefs.json`). Sin crates nuevos salvo `serde` con `derive`.
- Escritura atómica: archivo temporal en la misma carpeta y `rename`.
- Se cargan antes de abrir la ventana. Si el archivo no existe o está roto, se usan los
  valores por defecto sin avisar.
- Se guardan cada vez que cambia una de ellas: tema (botón sol/luna), acento, blur,
  plegar la barra, abrir o cerrar un grupo, cambiar de página.
- `prefs::path()` es público para mostrarlo en Ajustes.
- Tests: ida y vuelta por JSON, y que un JSON con claves de menos o de más carga bien.

## Fase 2: página de componentes

Referencia visual: `/home/projects/planer/web/src/components/demo/` y
`/home/projects/planer/web/src/styles/components.css` (solo lo básico).

### Medidas (tomadas de la referencia)

- Botón: alto 38, padding horizontal 14, radio completo (píldora), texto 12.5 semibold,
  gap 8 con ícono. Variante `sm`: alto 32, padding 10, texto 11.5.
- Campo: alto 38, padding 12, radio `RADIUS_MD`, borde `border`, fondo `sunken`.
  Con foco: borde `accent` y anillo de 3 px en `accent_soft`.
  Etiqueta encima en 11 bold `text_dim`, ayuda debajo en 11 `text_faint`, gap 7.
  Con error: etiqueta, borde y ayuda en `error`, con `alert-circle` delante de la ayuda.
- Chip: alto 28, padding 10, radio completo, 11.5 semibold.
- Switch: 46 × 26, perilla de 18.
- Aviso: padding 12, radio `RADIUS_LG`, fondo `*_soft`, ícono de 18 en el color del tono,
  título en semibold y texto normal en la misma línea.

### Componentes en `src/ui/`

| Archivo | Qué expone |
| --- | --- |
| `button.rs` | `Button` con builder: `primary`, `secondary` (por defecto), `ghost`, `danger`, `warning` (solo borde y texto), `.small()`, `.icon(Icon)`, `.disabled()`, `.on_click(...)`. Más `icon_button` y `caption_button` que ya existen. |
| `input.rs` | `TextInput` como `Entity`, adaptado del ejemplo `examples/input.rs` de gpui 0.3 (`~/.cargo/registry/src/*/gpui-0.3.0/examples/input.rs`): escribir, borrar, mover el cursor, seleccionar con mouse y Shift, copiar, cortar, pegar, Ctrl+A. Placeholder, valor inicial, `disabled`, ícono opcional a la izquierda. Las acciones de teclado se registran con un `KeyContext` propio. |
| `field.rs` | `field(label, control, hint, error)`: etiqueta, control y ayuda. |
| `select.rs` | `Select` como `Entity`: botón con el valor y `arrow-down-01`; al abrir, una lista flotante con `deferred(anchored())` bajo el botón; la opción marcada lleva `tick-02`; opciones deshabilitadas; cierra al elegir, con Escape o al hacer clic fuera. Emite un evento con el índice elegido. |
| `toggle.rs` | `checkbox`, `radio` y `switch` (funciones que reciben el estado y un `on_click`). |
| `segmented.rs` | Grupo de opciones en píldora (como `.tab-list`): fondo `surface_alt`, la opción activa en `surface` con sombra suave. |
| `chip.rs` | `chip` seleccionable (filtro), `chip` con cruz para quitar, y `badge` de estado (neutral, acento, ok, aviso, error). |
| `alert.rs` | `alert(tone, title, text)` con los cuatro tonos: info (acento), ok, aviso, error. |
| `dialog.rs` | Capa que cubre toda la ventana (`deferred(anchored())` en 0,0 con el tamaño del viewport), fondo negro al 45 %, tarjeta centrada de 440 px con título, texto, pie con botones. Cierra con Escape, con la cruz y con clic en el fondo. |
| `toast.rs` | Pila abajo a la derecha de toda la ventana, compartida por todas las páginas: una `Entity<Toasts>` guardada en un `Global`, con `toast::push(cx, tone, title, text)`; la dibuja `Shell`. Cada aviso tiene ícono del tono, título, texto y cruz; se va solo a los 4 s (`cx.spawn` + `Timer`). |
| `progress.rs` | Barra de progreso de 6 px con etiqueta y porcentaje. |
| `card.rs` | Tarjeta de la galería: título, descripción corta y cuerpo. |

### Vista `src/pages/components/`

`ComponentsPage` es una `Entity` con su propio estado (valores de los campos,
opción del select, checks, switch, chips, diálogo abierto, toasts). Ocupa el contenido
con scroll vertical (`overflow_y_scroll` con un `ScrollHandle`) y padding 24.

```
┌ Componentes ─────────────────────────────────────────────────────────┐
│ Botones                                                              │
│ ┌ Variantes ───────────────────┐ ┌ Con ícono y tamaños ────────────┐ │
│ │ [Primario] [Secundario]      │ │ [+ Nuevo] [⇩ Exportar] [Sm]     │ │
│ │ [Fantasma] [Peligro] [Aviso] │ │ (✎) (⧉) (🗑)  ← icon_button     │ │
│ │ [Deshabilitado]              │ │                                 │ │
│ └──────────────────────────────┘ └─────────────────────────────────┘ │
│ Formulario                                                           │
│ ┌ Campos de texto (ancho completo) ─────────────────────────────────┐│
│ │ Correo del cliente      | Correo (con error) | Identificador (off) ││
│ │ Buscar pedido  [🔍 #AR-4821        ][Buscar]                       ││
│ └───────────────────────────────────────────────────────────────────┘│
│ ┌ Select ───────────────┐ ┌ Selección ────────────────────────────┐ │
│ │ Estado del pedido [v] │ │ ☑ Recordarme  ◉ Mensual ○ Anual  ⏻   │ │
│ └───────────────────────┘ └───────────────────────────────────────┘ │
│ ┌ Segmentado ───────────┐ ┌ Chips y estados ──────────────────────┐ │
│ │ (Día|Semana|Mes|Año)  │ │ filtros · chips con × · badges        │ │
│ └───────────────────────┘ └───────────────────────────────────────┘ │
│ Mensajes                                                             │
│ ┌ Avisos (ancho completo): info, ok, aviso, error ──────────────────┐│
│ ┌ Toast: [Éxito][Info][Aviso][Error] ┐ ┌ Diálogo: [Abrir][Borrar…] ┐ │
│ Varios                                                               │
│ ┌ Progreso ────────────┐ ┌ Identidad (avatar + nombre + correo) ──┐ │
│ ┌ Atajos (kbd)  Ctrl K ┐ ┌ Tooltip: icon_button con `.tooltip` ───┐ │
└──────────────────────────────────────────────────────────────────────┘
```

- Cada grupo empieza con un título (FONT_LG semibold) y una línea de descripción en
  `text_dim`, como `gallery-group-head` de la referencia.
- Las tarjetas van en una grilla de dos columnas con gap 16; las marcadas «ancho
  completo» ocupan las dos.
- Todo funciona de verdad: los campos se editan, el select elige, los checks y el
  switch cambian, los chips se quitan, los toasts aparecen y se van, el diálogo abre y
  cierra. «Borrar…» abre un diálogo con el botón de confirmar en rojo.

## Fase 3: ajustes, ícono de la app y lanzador

### Ícono de la aplicación

- `assets/app-icon.svg`, 256 × 256: cuadrado con esquinas de radio 56, degradado
  vertical de `2B93FF` a `0062C8`, y encima, en blanco, un avión de papel simple
  dibujado con trazos propios (no copiado de otra marca).
- Se usa en tres lugares:
  1. En la barra lateral, en lugar del círculo con la «P» (con `img()`, que respeta
     los colores; `svg()` lo pintaría de un solo color).
  2. Como ícono del lanzador.
  3. `app_id` de la ventana: `plane-rust-base`, igual que el nombre del `.desktop`,
     para que GNOME relacione la ventana con su ícono.

### Lanzador `.desktop`

Módulo `src/app/launcher.rs`:

- `status() -> LauncherStatus` (`NotInstalled`, `Installed { exec_ok: bool }`).
  `exec_ok` es falso si el `Exec` del archivo apunta a otro binario.
- `install() -> io::Result<PathBuf>`:
  - escribe el ícono en `$XDG_DATA_HOME/icons/hicolor/scalable/apps/plane-rust-base.svg`,
  - escribe `$XDG_DATA_HOME/applications/plane-rust-base.desktop`
    (`~/.local/share/...` si no hay `XDG_DATA_HOME`),
  - corre `update-desktop-database` sobre esa carpeta si existe; si falla, se ignora.
- `uninstall() -> io::Result<()>` borra los dos archivos.
- Contenido del `.desktop`:

```
[Desktop Entry]
Type=Application
Name=Plane base
Comment=Base de aplicación de escritorio con GPUI
Exec=<ruta absoluta de std::env::current_exe()>
Icon=plane-rust-base
Terminal=false
Categories=Utility;Development;
StartupWMClass=plane-rust-base
```

- Una función pura `desktop_entry(exec: &Path) -> String` arma el texto, con test.
  Si la ruta tiene espacios, va entre comillas.

### Vista `src/pages/settings/`

`SettingsPage` es una `Entity`. Columna centrada de 680 px de ancho máximo con scroll,
hecha de secciones. Cada sección: título, y una tarjeta con filas separadas por un
borde. Cada fila: a la izquierda título y descripción en `text_dim`; a la derecha el
control.

```
Apariencia
┌────────────────────────────────────────────────────────────┐
│ Tema                                       (Claro|Oscuro)  │
│ Color de acento                       ● ● ● ● ● ● ● ●      │
│ Desenfoque de fondo                                  [⏻]   │
│ La ventana deja ver el escritorio borroso detrás.          │
└────────────────────────────────────────────────────────────┘
Integración con el escritorio
┌────────────────────────────────────────────────────────────┐
│ [ícono] Lanzador de la aplicación      [Instalar] / [Quitar]│
│ Estado: no instalado / instalado / apunta a otro binario   │
│ ~/.local/share/applications/plane-rust-base.desktop        │
└────────────────────────────────────────────────────────────┘
Preferencias
┌────────────────────────────────────────────────────────────┐
│ Archivo   ~/.config/plane-rust-base/prefs.json (mono)      │
│ Restablecer preferencias               [Restablecer] rojo  │
└────────────────────────────────────────────────────────────┘
```

- Muestras de acento: círculos de 24 px; la elegida lleva un anillo de 2 px en el
  color de texto con 2 px de separación y `tick-02` blanco dentro. Tooltip con el nombre.
- El switch de desenfoque está deshabilitado (con la razón en la descripción) si se
  arrancó con `PLANE_BLUR=0`.
- Instalar y Quitar muestran un toast con el resultado o el error. Si el lanzador
  apunta a otro binario, el botón dice «Actualizar».
- Restablecer pide confirmación con el diálogo, vuelve a los valores por defecto,
  los aplica y guarda.
- Todos los cambios se ven al momento y se guardan.

### Cierre

- README al día: estructura de carpetas, cómo agregar un ícono (una línea en el macro),
  preferencias, lanzador. Sin menciones a la lista ni al benchmark.
- `cargo test --release --offline` pasa.
