# Plan: selector de tipografía en Ajustes

Lo implementa Codex en una sola fase; Claude revisa el resultado. La fase termina
con `just check` en verde: `cargo build --release --offline`,
`cargo clippy --release --offline --all-targets` sin errores ni advertencias y
`cargo test --release --offline`.

## Reglas

- Mismas reglas de `docs/PLAN.md`: paleta intacta, comentarios en español, `ui/`
  sin depender de páginas, `selectable` para texto de solo lectura, nada de
  `use gpui::*` dentro de `mod tests`, sin `unwrap()` sobre datos del usuario.
- Sin dependencias nuevas: se compila con `--offline`.
- Hay cambios sin commit en `README.md` y `justfile`. No se revierten.
- No hagas commit.
- `FONT_MONO` (IBM Plex Mono) no cambia: el selector solo cambia la fuente de la
  interfaz.

## Qué ve el usuario

En **Ajustes → Apariencia** aparece una fila nueva, **Tipografía**, entre
**Tema** y **Tamaño de la interfaz**:

```text
┌──────────────────────────────────────────────────────────────┐
│ Tipografía                                   ┌──────────────┐│
│ Fuente del texto de la interfaz.             │ Inter       ⌄││
│                                              └──────────────┘│
└──────────────────────────────────────────────────────────────┘
```

- El control es el `Select` de `src/ui/select.rs`, de `u(220.)` de ancho.
- La primera opción es **Inter**, la fuente embebida. Después van las familias
  instaladas en el sistema, en orden alfabético sin distinguir mayúsculas.
- Cada opción de la lista se dibuja con su propia fuente, y el botón muestra la
  elegida con su fuente. Así se ve cómo queda antes de elegir.
- La lista tiene alto máximo de `u(320.)` y se desplaza. Al abrirla, la opción
  elegida queda a la vista.
- Al elegir una fuente cambia toda la ventana al momento y se guarda en
  `prefs.json`.
- **Restablecer** vuelve a Inter y el selector lo refleja.
- Si la fuente guardada ya no está instalada, la app arranca con Inter.
- El buscador de Ajustes encuentra la fila (palabra clave `font`).

## Cambios por archivo

### `src/theme/mod.rs`

- Campo nuevo `pub font: SharedString` en `Theme`.
- `Theme::init` recibe la fuente como último parámetro.
- `Theme::set_font(cx, font: SharedString)`.
- Submódulo nuevo `src/theme/fonts.rs`, reexportado:
  - `pub fn font_choices(names: impl IntoIterator<Item = String>) -> Vec<SharedString>`:
    función pura. Quita duplicados y nombres que empiezan con `.`, ordena sin
    distinguir mayúsculas y pone `FONT_UI` primero (aunque no venga en `names`).
  - `pub fn available_fonts(cx: &App) -> Vec<SharedString>`: llama a
    `font_choices(cx.text_system().all_font_names())`.
  - `pub fn resolve_font(cx: &App, saved: &str) -> SharedString`: devuelve
    `saved` si está en `available_fonts`, si no `FONT_UI`.
  - `pub fn font_label(name: &str) -> &str`: `"Inter"` para `FONT_UI` y el mismo
    nombre para las demás.
  - Pruebas de `font_choices`: Inter primero, sin duplicados, orden sin
    mayúsculas, sin nombres con punto.

### `src/app/prefs.rs`

- Campo `pub font: String`. En `Prefs::initial()` vale `FONT_UI`.
- Actualiza `json_round_trip` con otra fuente y `missing_and_extra_keys` para
  comprobar que sin la clave queda `FONT_UI`.

### `src/app/mod.rs` y `src/app/shell.rs`

- Al iniciar y en `ResetPreferences`, pasa a `Theme::init` el resultado de
  `resolve_font(cx, &prefs.font)`.
- El observador del tema guarda `this.prefs.font = theme.font.to_string()`.
- En `Shell::render` cambia `.font_family(FONT_UI)` por la fuente del tema.

### `src/ui/tooltip.rs`

- Los tooltips se dibujan fuera del árbol de `Shell` y no heredan la fuente:
  ponles `.font_family(cx.theme().font.clone())`. Revisa si pasa lo mismo con
  otros elementos que se pintan aparte (`deferred` hereda, los tooltips no).

### `src/ui/select.rs`

- Cambia `options` y `native` por un enum privado:

  ```rust
  enum Options {
      /// Claves de i18n, se traducen al dibujar.
      Keys(&'static [(&'static str, bool)]),
      /// Texto tal cual, como los nombres de idioma.
      Native(&'static [(&'static str, bool)]),
      /// Familias tipográficas: cada opción se dibuja con su fuente.
      Fonts(Vec<SharedString>),
  }
  ```

  con métodos `len`, `label(i) -> SharedString`, `enabled(i)` y
  `font(i) -> Option<SharedString>`. `Select::new` y `Select::languages` siguen
  funcionando igual para quien los usa.
- `Select::fonts(names: Vec<SharedString>, selected: usize, cx)`.
- `pub fn set_selected(&mut self, i: usize, cx)` para sincronizar desde fuera.
- La lista se dibuja con `uniform_list` (solo pinta lo visible; puede haber
  cientos de fuentes) con filas de `u(32.)`, alto
  `min(filas * 34, 320)` en unidades `u()`, y un `UniformListScrollHandle`. Al
  abrir llama a `scroll_to_item(selected)`. Conserva bordes, sombra, animación de
  entrada, cierre al hacer clic fuera y con Escape.
- En `Fonts`, cada fila y la etiqueta del botón usan `.font_family(...)`. La
  etiqueta se corta con `truncate()` si no cabe.

### `src/pages/settings/`

- `index.rs`: `Font => ("settings.appearance.font.title", Some("settings.appearance.font.help"), "font")`
  entre `Theme` y `Scale`.
- `mod.rs`: campo `font: Entity<Select>` creado con `Select::fonts`, con la lista
  de `available_fonts` y el índice de la fuente del tema. Al recibir `Selected(i)`
  llama a `Theme::set_font`. Con `cx.observe_global::<Theme>` sincroniza el índice
  si la fuente del tema cambia por fuera (Restablecer).
- `appearance.rs`: la fila nueva entre Tema y Tamaño, con
  `div().w(u(220.)).child(self.font.clone())`.

### `src/i18n/*.rs`

Claves nuevas en los cinco idiomas (`translations_are_complete` lo exige):

| Clave | es | en |
|---|---|---|
| `settings.appearance.font.title` | Tipografía | Typeface |
| `settings.appearance.font.help` | Fuente del texto de la interfaz. | Font for the interface text. |

Traduce también a `zh`, `hi` y `fr`.

### `README.md`

En **Preferencias**, agrega la tipografía a la lista de valores que se aplican al
momento y a los valores de arranque ("… acento azul, tipografía Inter, …").

## Revisión de Claude

1. `just check` en verde.
2. `git diff` revisado contra este plan.
3. La app abierta: elegir otra fuente, reiniciar y ver que se mantiene; abrir la
   lista y ver que se desplaza y se dibuja con cada fuente; Restablecer.
