# Plan: multi idioma y búsqueda de contenido

Lo implementa Codex en dos fases; Claude revisa cada una. Cada fase termina con
`cargo build --release --offline`, `cargo clippy --release --offline --all-targets`
(sin errores ni advertencias) y `cargo test --offline` en verde.

## Reglas

- Mismas reglas de `docs/PLAN.md` (paleta intacta, comentarios en español, `ui/`
  sin depender de páginas, `selectable` para texto de solo lectura, nada de
  `use gpui::*` dentro de `mod tests`, sin `unwrap()` sobre archivos del usuario).
- Sin dependencias nuevas: se compila con `--offline`.
- Ya hay cambios sin commit en el árbol (buscador, acordeón). Se construye encima
  de ellos; no se revierten.
- Los ids de elementos de GPUI (`ElementId`, `selectable(id, ...)`) no se traducen:
  siguen siendo fijos. Solo cambia el texto que se ve.

## Fase 1: idiomas

### 1.1 Idiomas

Cinco idiomas, los más hablados que se escriben de izquierda a derecha (el árabe
queda fuera porque GPUI no maneja texto de derecha a izquierda):

| Código | Nombre en el selector |
|--------|-----------------------|
| `es`   | Español               |
| `en`   | English               |
| `zh`   | 中文                  |
| `hi`   | हिन्दी                 |
| `fr`   | Français              |

### 1.2 Módulo `src/i18n/`

- `mod.rs`: `enum Lang { Es, En, Zh, Hi, Fr }` con `Serialize/Deserialize`,
  `Lang::ALL`, `Lang::code()`, `Lang::native_name()` y `Lang::detect()`, que lee
  `LC_ALL`, `LC_MESSAGES` y `LANG` (en ese orden) y toma las dos primeras letras;
  si no reconoce el idioma devuelve `Lang::Es`.
- Idioma activo en un `static CURRENT: AtomicU8`, con `i18n::set(lang)` y
  `i18n::current()`. Así `Page::label()` y las funciones sin `cx` pueden traducir.
- `pub fn t(key: &'static str) -> &'static str`: busca la clave en la tabla del
  idioma activo; si falta, cae a español; si tampoco está, devuelve la clave (y en
  `debug_assertions` lo avisa con `eprintln!` una vez).
- Tablas en `src/i18n/{es,en,zh,hi,fr}.rs`, cada una
  `pub const STRINGS: &[(&str, &str)]`. Se convierten a `HashMap` una sola vez con
  `std::sync::LazyLock`.
- Claves con puntos y por zona: `nav.overview`, `nav.section.main`,
  `settings.appearance.title`, `settings.appearance.blur.title`,
  `settings.appearance.blur.help`, `components.buttons.title`, `common.cancel`…
- Textos con datos (`format!`): la tabla guarda una plantilla con `{}` y el código
  hace `t("…").replacen("{}", &valor, 1)`. Nada de concatenar trozos traducidos.
- Tests en `i18n/mod.rs`:
  - las cinco tablas tienen exactamente el mismo conjunto de claves que `es`;
  - ninguna tabla repite una clave;
  - ningún valor está vacío;
  - el número de `{}` de cada valor coincide con el de `es`.

### 1.3 Pasar todos los textos visibles por `t()`

Todo texto que el usuario ve: `Page::label`, `nav.rs` (secciones y grupos),
barra lateral (buscador, «Resultados», «Salir», mensajes vacíos), barra de
título, Ajustes (las tres secciones, filas, descripciones, botones, diálogo de
restablecer, toasts del lanzador), Componentes (títulos y descripciones de cada
grupo, botones, etiquetas, placeholders, opciones del `Select`, preguntas del
acordeón, atajos), `ui/` (textos por defecto como «Enter» o el tooltip de un
botón), `AccentId::OPTIONS` y los nombres del tema.

- Donde hoy hay `&'static str` fijo en una estructura (`Section.label`,
  `Group.label`, `STATES`, `AccentId::OPTIONS`) se guarda la **clave** y se traduce
  al dibujar.
- `Select::new` recibe claves y traduce al dibujar, para que el menú cambie de
  idioma sin recrear la entidad.
- Los `TextInput` creados en `new` (placeholder «Buscar», «Número de pedido»…)
  guardan la clave del placeholder y la traducen en `render`, o se les llama a un
  `set_placeholder` al cambiar de idioma. Elegir lo más simple que funcione.
- Los valores de ejemplo que son datos (correos, `#AR-4821`, `ACC-90412`) no se
  traducen.

### 1.4 Preferencia y selector

- `Prefs` gana `lang: Lang`; `Prefs::initial()` usa `Lang::detect()`. Un JSON viejo
  sin el campo carga con el idioma detectado (`#[serde(default)]` ya llama a
  `initial`). Actualizar el test `json_round_trip`.
- En `app::run`, antes de abrir la ventana: `i18n::set(prefs.lang)`.
- Ajustes › Apariencia, primera fila: «Idioma», descripción «Idioma de la
  interfaz.», control: el `Select` de `ui/select.rs` con los cinco nombres nativos
  (los nombres nativos no se traducen).
- Al elegir: `i18n::set`, guardar en `prefs` (la página emite un evento
  `LanguageChanged(Lang)` que `Shell` escucha, igual que `ResetPreferences`),
  `cx.refresh_windows()`. El cambio se ve al instante, sin reiniciar.
- «Restablecer preferencias» **no** cambia el idioma (igual que el lanzador).
- El título de la ventana (`window.set_window_title`) queda con el nombre del
  paquete.

### 1.5 Fuentes

El chino y el hindi necesitan glifos que las fuentes propias no tienen. GPUI en
Linux usa las fuentes del sistema como respaldo. Comprobar con
`fc-list :lang=zh` y `fc-list :lang=hi` que existe alguna; no se embeben fuentes
nuevas. Si en la prueba aparecen cuadros vacíos, avisarlo en el resumen en vez de
añadir archivos.

## Fase 2: búsqueda del contenido

Objetivo: escribir «desenfoque» en el buscador de la barra lateral encuentra
«Desenfoque de fondo», muestra que está en Ajustes › Apariencia y, al abrirlo,
lleva a Ajustes, desplaza hasta esa fila y la resalta.

### 2.1 Índice (`src/app/search.rs`)

- Nuevo tipo en `pages/mod.rs` o en un `pages/index.rs`:

  ```rust
  pub struct Item {
      pub page: Page,
      pub section: &'static str,   // clave i18n, p. ej. "settings.appearance.title"
      pub label: &'static str,     // clave i18n del título de la fila
      pub detail: Option<&'static str>, // clave i18n de la descripción
      pub keywords: &'static str,  // clave i18n con sinónimos separados por comas
      pub anchor: Anchor,          // a qué elemento desplazarse
  }
  pub enum Anchor { Settings(SettingsAnchor), Components(ComponentsAnchor) }
  ```

  `SettingsAnchor` y `ComponentsAnchor` son enums `Copy` con una variante por
  fila o grupo que se puede buscar.
- Una lista `pub const ITEMS: &[Item]` por página (`settings::ITEMS`,
  `components::ITEMS`) y una función que las une. Mismo orden en el que aparecen
  en la pantalla.
- Qué se indexa:
  - Ajustes: Idioma, Tema, Tamaño de la interfaz, Color de acento, Desenfoque de
    fondo, Lanzador de escritorio (las filas de integración), Archivo de
    preferencias, Restablecer preferencias.
  - Componentes: cada grupo (Botones, Formulario, Mensajes, Varios) y los
    controles con nombre propio dentro de ellos (interruptor, casilla, selector,
    segmentado, chips, atajos de teclado, alertas, toasts, diálogo, acordeón…).
    Solo lo que tiene un título visible.
- Palabras clave útiles por idioma: en `es`, desenfoque → «transparencia, blur,
  vidrio, fondo»; tema → «oscuro, claro, modo»; tamaño → «zoom, escala, letra»;
  idioma → «lenguaje, language, traducción». Igual en los demás idiomas.
  Incluir siempre el término en inglés como palabra clave para quien busca así.

### 2.2 Algoritmo

- `fold` actual más `ç→c`, `ñ→n`, `œ→oe` y quitar diacríticos combinantes
  (U+0300–U+036F). Chino e hindi pasan tal cual.
- Se busca en el texto **del idioma activo** (traducido con `t`).
- `pub enum Hit { Page(Page), Item(&'static Item) }` y
  `pub fn find(query) -> Vec<Hit>` con rangos:
  0. página cuyo nombre empieza por la búsqueda
  1. página cuyo nombre la contiene
  2. página de un grupo que coincide
  3. ítem cuyo título empieza por la búsqueda, o alguna palabra del título
     empieza por ella («fondo» encuentra «Desenfoque de fondo»)
  4. ítem cuyo título la contiene
  5. ítem cuya palabra clave, descripción o sección la contiene
- Con varias palabras («color acento») cada palabra debe aparecer en
  título+descripción+claves+sección; el rango lo da la mejor palabra.
- Orden estable dentro de cada rango (orden del menú y de pantalla).
  Máximo 12 resultados.
- Tests (en `search.rs`, fijando `i18n::set(Lang::Es)` y luego otro idioma):
  - «desenfoque», «DESENFOQUE», «blur» y «transparencia» dan el ítem de
    Desenfoque de fondo de primero entre los ítems;
  - «ajustes» da la página Ajustes de primera;
  - «color acento» encuentra Color de acento;
  - con `Lang::En`, «blur» da «Background blur» y «ajustes» no da nada;
  - los tests de páginas que ya existen siguen pasando (se ajustan al tipo `Hit`).
  - Como `CURRENT` es global y los tests corren en paralelo, los tests que cambian
    el idioma se agrupan en uno solo o usan un `Mutex` de test.

### 2.3 Lista de resultados en la barra lateral

- Página: igual que hoy.
- Ítem: ícono de la página (atenuado), título en una línea y debajo, en
  `FONT_XS` y `text_faint`, la ruta «Ajustes › Apariencia». Altura fija para que
  las flechas no salten.
- La parte que coincide del título va en `text` normal y el resto igual; no hace
  falta resaltar letras (no complicar).
- Sin resultados: «No hay resultados para “…”» traducido.
- Flechas, Enter y Escape funcionan igual que hoy sobre la lista mezclada.

### 2.4 Abrir un ítem

- `Shell::open_result(hit)`: cierra el buscador, `select_page(item.page)` y luego
  `settings.update(|s, cx| s.reveal(anchor, window, cx))` o lo mismo en
  `components`.
- `reveal`: cada fila indexada tiene su `ScrollAnchor::for_handle(scroll.clone())`
  (como `form_anchor` en Componentes) y su elemento lleva `.anchor_scroll(...)`.
  `reveal` llama a `anchor.scroll_to(window, cx)`.
- Resaltado: la página guarda `highlight: Option<(Anchor, Instant)>`; la fila
  resaltada se dibuja con fondo `accent_soft` (o el tono suave de acento que ya
  exista en el tema) que se desvanece en ~1,2 s con `with_animation`, igual que
  las otras animaciones de `ui/`. Después se limpia el estado.
- Si la página se abre en la misma página en la que ya se está, desplaza y
  resalta igual.

## Revisión de Claude

Al terminar cada fase Claude compila, corre los tests, abre la app y revisa:
cambio de idioma en vivo en las cinco lenguas, textos que se quedaron sin
traducir (`grep` de cadenas con letras fuera de `i18n/`), búsqueda de
«desenfoque», «blur», «tema», «idioma» y el desplazamiento con resaltado.
