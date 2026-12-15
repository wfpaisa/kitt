# Encargo: icono «voice» en la barra y monitor del indicador

Proyecto: `/home/projects/kitt` (Kitt sobre GPUI, derivado de `plane-rust-base`). Lee `.claude/CLAUDE.md` y
`PLAN.md` antes de empezar. Reglas de siempre: comentarios en español, sin dependencias nuevas, compila con
`--offline`, no toques archivos del base salvo lo mínimo y marcado con `// kitt:`.

## 1. Icono de la barra: «voice» de Hugeicons

Felipe quiere en la barra de GNOME (icono de Shell Bridge) y en la bandeja SNI el icono `VoiceIcon` de Hugeicons.
Está en su librería local: `/home/projects/ia/icons/svg/voice.svg` (24 × 24, `fill="currentColor"`).

- Reemplaza el dibujo de `assets/kitt-symbolic.svg` por el de `voice.svg`, conservando lo que el código espera de ese
  archivo: un grupo `<g class="ColorScheme-Text" style="color:#ffffff" fill="currentColor">` que envuelve el trazo.
  `Icons::write` en `src/kitt/shell_bridge.rs` cambia `color:#ffffff` por el color de cada variante (claro y
  oscuro) y la bandeja SNI (`src/kitt/tray.rs`) instala el mismo archivo. Usa el `viewBox` del icono nuevo
  (`0 0 24 24`) y deja `width`/`height` en 18 como el actual, para que GNOME lo pinte del mismo tamaño.
- No cambies el icono de la app (`assets/kitt.png`, `kitt-512.png`) ni el del lanzador.
- Comprueba que las pruebas de `shell_bridge.rs` y `tray.rs` que leen el SVG siguen pasando y que las dos variantes
  generadas (`kitt-bar-light.svg`, `kitt-bar-dark.svg`) llevan el color correcto.

## 2. Ajuste: en qué monitor sale el indicador

Hoy el indicador flotante (`src/hud/window.rs`, ubicado con `shell_bridge::place_hud`) sale en el monitor activo.
Felipe quiere elegirlo en la configuración.

- Ajuste nuevo en `src/kitt/settings.rs`: `indicator_monitor`, con `#[serde(default)]` para que los
  `settings.json` actuales sigan cargando. Valores: «activo» (por defecto, el comportamiento de hoy) o el índice de
  un monitor. Serialízalo de forma legible, por ejemplo `"active"` o un número. Agrega su prueba de lectura junto a
  las de `indicator_position`.
- `place_hud` recibe el monitor y, si hay uno elegido, manda la opción `"monitor": <índice>` en `PlaceMine`
  (está documentada en `/home/projects/gnome-extensions/api-window/skill/reference/api.md`). Con «activo» no la
  manda. No cambies los reintentos ni la segunda llamada que ya tiene `place_hud`: resuelven carreras de GNOME.
- Si el monitor elegido ya no existe (se desconectó), usa el activo sin error.
- Página Indicador (`src/pages/indicator/mod.rs`): nueva fila «Monitor» debajo de «Posición», con un desplegable del
  mismo componente que usa «Estilo». Opciones: «Monitor activo» y una por monitor, con su número, resolución y
  «principal» si lo es, por ejemplo «Monitor 1 · 2560 × 1440 (principal)». La lista sale de `ListMonitors` de Shell
  Bridge (método abierto, no necesita permiso); pídela al abrir la página y cuando llegue la señal `MonitorsChanged`
  si es fácil, o al menos al abrir la página. Sin Shell Bridge, muestra solo «Monitor activo» y la fila deshabilitada.
  La fila se apaga también cuando la posición es «Oculto».
- Al cambiar el monitor con el indicador abierto (por ejemplo con «Probar»), se reabre en el monitor nuevo, igual que
  hoy al cambiar la posición (`hud::configure`).
- Textos en los cinco idiomas de `src/i18n/app.rs`. Agrega la fila al índice de búsqueda (`src/pages/index.rs`).

## Verificación

- `just check` (clippy con `-D warnings` y pruebas) en verde.
- No ejecutes `install.sh` ni toques la instalación del usuario ni su Kitt en marcha. No hagas commit.
- Al terminar escribe un resumen corto en `tareas/icono-y-monitor-resumen.md`: archivos tocados y cómo se probó.
