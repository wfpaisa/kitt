# Etapa 2: ventana de Kitt, General e Indicador (formulario)

Trabajas en `/home/projects/kitt` (derivado de `plane-rust-base`, GPUI 0.3). Lee `PLAN.md` (sección «Vistas»),
`CLAUDE.md` y `tareas/etapa-1-resumen.md`. La referencia funcional es `/home/projects/kit` (Rune): **no la
modifiques**. Copia su comportamiento, no su código de Rune.

## 1. Navegación y páginas

- `src/pages/mod.rs` (`Page`, archivo del derivado): agrega `General`, `Voices`, `Phonon`, `Reading`, `History`,
  `Indicator`. Quita `Overview`, `Reports`, `Metrics`, `Messages`, `Help`. Conserva `Settings` y `Components`.
  `#[default]` = `General`. Íconos: usa variantes de `ui::Icon` que existan; si falta alguno, suma el SVG en
  `assets/icons/` siguiendo cómo están los demás (HugeIcons, stroke). `badge()` → `None`.
- `src/app/nav.rs`: sección `app.nav.section` («Kitt») con General, Voces, Phonon, Lectura, Historial, Indicador;
  sección «Ajustes» con `Page::Settings`; `Page::Components` en esa sección solo con `cfg!(debug_assertions)`
  (si las constantes no lo permiten, usa dos tablas con `#[cfg]`). `FOOTER` vacío. `OPEN_GROUPS` vacío.
- `src/app/shell.rs` (del base, cambio mínimo marcado `// kitt:`): `render` muestra la entidad de cada página de
  Kitt. Las páginas viejas guardadas en `prefs.page` que ya no existen deben caer en `General` sin pánico (revisa
  el `Deserialize` de `Page`: usa `#[serde(other)]` en una variante o un default al cargar).
- Páginas de Voces, Phonon, Lectura e Historial: por ahora un esqueleto con su título (se llenan en la etapa 3).
- Buscador de la barra lateral: suma los destinos de General e Indicador a `pages/index.rs` con el macro
  `destinations!` (un `Anchor` nuevo por página, por ejemplo `Anchor::General(GeneralAnchor)`).

## 2. Ventana bajo pedido

- La ventana se abre con `UiEvent::OpenWindow` (bandeja, barra, `kitt abrir`, relanzar). `OpenVoices` la abre en
  Voces. Si ya está abierta, la trae al frente. Al cerrarla, Kitt sigue corriendo.
- Página inicial al abrir: la última visitada (prefs del base) o General.
- «Salir» de la barra lateral del base debe cerrar **Kitt entero** por el servicio (`tray::Action::Salir` por el
  canal que ya recibe `run_kitt`), no solo la ventana. Si el base no tiene un punto de extensión para eso, agrega
  uno mínimo (un global con un callback) marcado `// kitt:`.
- Prueba manual del revisor: se lanza con `XDG_RUNTIME_DIR` aparte; no dependas de rutas fijas de `/run/user`.
- `UiEvent::Refresh` redibuja; `HistoryError(detalle)` y los errores de guardado se muestran con `ui::toast`.

## 3. Página General (`src/pages/general/`)

Mismo diseño que `src/pages/settings/mod.rs`: secciones con título y tarjeta de filas (`row(título, detalle,
control)`), contenido centrado de 680 px máx. con scroll. Lee y guarda con `kitt::settings::Shared` (como
`kit/src/ui/mod.rs`: `Ui::save`). Referencia: `kit/src/ui/mod.rs` (`general`) y `kit/src/ui/shortcuts.rs`.

Tarjeta «Atajos»:
- «Atajo de lectura» y «Siguiente voz favorita»: grabador. Usa `ui::shortcut` del base si sirve para grabar una
  combinación y mostrarla con teclas dibujadas; si su API no alcanza, crea `src/pages/general/recorder.rs`
  con las mismas piezas visuales. Comportamiento como kit: «Pulsa las teclas…», Esc cancela, muestra «Guardado»,
  botones Restaurar y Quitar, estado «Desactivado». Mientras se graba, `shared.recording` = true (el servicio suelta los
  atajos globales). Con portal GNOME guarda el atajo como kit (`kitt::shortcuts`, formato del portal: porta
  `portal_shortcut` de `kit/src/ui/mod.rs` con sus pruebas, adaptado a `gpui::Keystroke`).
  Error al configurar → toast «No se pudo configurar el atajo».
- «Comando para atajos propios»: texto mono `kitt leer` y `kitt siguiente-voz`, cada uno con botón Copiar que
  cambia 2 s a ✓ «Copiado» (portapapeles de GPUI `cx.write_to_clipboard`).
Tarjeta «Sistema»:
- «Iniciar con el sistema»: `ui::toggle::switch`, usa `kitt::autostart` como `Ui::autostart` de kit.
- «Pausar música y vídeos mientras lee»: switch.
- «Volumen»: `ui::slider` 0–200 %, paso 5, etiqueta con el %.
El idioma lo da la página Ajustes del base: al cambiar el idioma del base (`LanguageChanged`), copia el valor a
`settings.language` de Kitt (`es` → español, cualquier otro → inglés) y guarda.

## 4. Página Indicador (`src/pages/indicator/`)

Referencia: `kit/src/ui/indicator.rs`. Tarjeta «Indicador»:
- Posición: `ui::segmented` Arriba / Abajo / Oculto.
- Estilo: `ui::select` (o segmented si cabe) Puntos, Anillo, Cinta, Espejo, Kitt (los valores de `IndicatorStyle`).
- Tamaño: segmented con los 3 tamaños. Color: las 6 paletas como círculos de color elegibles (los colores de cada
  paleta salen de `kitt::settings` / kit `hud`); el elegido con aro de acento.
- Vista previa: un recuadro reservado (alto según el estilo) con el texto «Vista previa sin sonido»; se llenará en la
  etapa 5 con el dibujo real.
- Botón «Probar»: manda `HudEvent::Preview` al servicio como kit (6 s).
- Botón «Cómo usar el indicador»: abre `ui::dialog` con el texto de ayuda de kit («Pasa el ratón por encima y pulsa
  el botón del centro.», detener deslizando al borde) y «Entendido». Si la posición es Oculto, aviso «El indicador
  está oculto».
Cada cambio guarda y llama `hud.configure(&settings)`.

## 5. Textos

Claves `app.*` en `src/i18n/app.rs` en las **cinco** tablas (es, en, zh, hi, fr); los textos en español e inglés
salen de `kit/src/i18n.rs`, y traduce tú los de zh/hi/fr. Nunca escribas texto visible fijo en el código.

## Criterios

- `cargo build --release --offline`, `cargo clippy --release --offline --all-targets -- -D warnings`,
  `cargo test --release --offline` en verde.
- Pruebas: `portal_shortcut` (formato del portal), que `Page` viejo guardado cae en General, que la tabla de
  navegación no tiene Components en release, y que un cambio de volumen/posición se guarda en `Shared`.
- Usa los tokens del tema (`cx.theme().tokens`) y las medidas de `theme::metrics` (`FIELD` para la altura de controles).
- No toques `src/ui/`, `src/theme/`, `src/pages/settings/`, `src/pages/components/`, salvo lo indicado.
- Sin commit. Resumen en `tareas/etapa-2-resumen.md` (qué hiciste, archivos del base tocados, pendientes).
