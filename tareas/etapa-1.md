# Etapa 1: núcleo de Kitt sin Rune

Trabajas en `/home/projects/kitt`, un derivado de `plane-rust-base` (GPUI 0.3). Lee primero `PLAN.md`
(decisiones, arquitectura y vistas) y `CLAUDE.md` (reglas del base). La app de referencia es
`/home/projects/kit` (Kitt hecho con Rune): **no la modifiques**, solo lee y copia de ella.

Objetivo: traer todo el núcleo de Kitt (servicio, voz, CLI, bandeja, Shell Bridge, historial, traductor,
normalizador) sin depender de Rune, con GPUI corriendo en el hilo principal sin abrir ventana. Las páginas de
Kitt NO se hacen en esta etapa.

## Pasos

1. **Dependencias** (`Cargo.toml`): suma las de kit (`/home/projects/kit/Cargo.toml`) **excepto** `rune`,
   `rune-kit`, `rune-theme-opencode` y `wgpu`. No dupliques las que el base ya tiene (`serde`, `serde_json`,
   `wayland-*`): une features si hace falta. Suma `wayland-sys` solo si algo lo usa. Todo compila con
   `--offline` (las crates ya están en la caché porque kit compila). No agregues ninguna crate que no esté en
   kit o en el base.
2. **Módulos del núcleo** en `src/kitt/` (con `src/kitt/mod.rs`), copiados de `kit/src/`:
   `paths settings service selection clipboard keyboard html normalize/ tts player voices media history
   autostart translate shortcuts notifications gpu shell_bridge i18n`. Cambia las rutas `crate::X` por
   `crate::kitt::X`. Conserva sus pruebas unitarias y los avisos de licencia de Hex en los archivos que los tienen.
   Copia `kit/tests/normalizador_casos.tsv` a `tests/` y ajusta el `include_str!`. Copia también los tests de
   integración `normalizar_cli.rs` y `traducir_cli.rs` si pasan sin red; `modelo_real.rs` igual que en kit
   (ignorado o condicionado como allí).
   - `i18n.rs` de kit queda como `src/kitt/i18n.rs` (textos del núcleo es/en: notificaciones, menú de bandeja).
     Quita su prueba que lee `include_str!("ui/…")` (esos archivos no existen aquí).
   - No copies `hgi.rs`, `window_effects.rs`, `tray/sni.rs`, `ui/` ni el pintor del HUD.
3. **HUD sin pintar** en `src/hud/`: copia de kit solo la lógica sin GPU: `model.rs`, `feeder.rs`,
   `interaction.rs`, `spring.rs`, `dot_scope.rs` (y `hud_placement.rs` si es pura). Crea `HudSender` con la misma API
   pública que usa el servicio (`enabled`, `disable`, `configure`, `send`) que reenvía los eventos por el puente
   (paso 5). `player.rs` debe seguir usando `crate::hud::{HudEvent, feeder::Feeder}`.
4. **Modelo del widget** en `src/widget/model.rs`: mueve aquí, sin Rune, lo que el servicio toma de
   `ui::popup`: el struct `View` (y lo que contenga), `reader_voices`, `initials`. Pruebas de `initials` y del orden de
   voces, copiadas de kit.
5. **Puente** `src/kitt/bridge.rs`: reemplaza a `rune::AppHandle<Ui>` y `AppHandle<Popup>`.
   - `pub enum UiEvent { OpenWindow, OpenVoices, Refresh, ClearSample, PlaybackStatus(u8), HistoryError(String),
     PopupToggle, PopupView(View), Hud(HudEvent), Quit }` (agrega lo que el servicio necesite).
   - `#[derive(Clone)] pub struct UiHandle(async_channel::Sender<UiEvent>)` con métodos que no bloquean
     (`try_send`; si el canal está lleno o cerrado, se ignora).
   - En `service.rs` y `shortcuts.rs` cambia cada `window.update(...)`/`popup.update(...)`/`window.open()`/`handle.update`
     por el evento equivalente (`Refresh` donde solo se pedía redibujar).
6. **Bandeja SNI con ksni** en `src/kitt/tray.rs`: porta `kit/src/tray.rs` quitando `rune::Tray`. Usa `ksni`
   (`blocking`, como `src/app/tray.rs` del base) con el mismo menú y las mismas `Action` de kit: Leer última ·
   Abrir carpeta de audios · Pausar/Reanudar · Detener · Configuración… · Cerrar; clic en el ícono = abrir
   configuración. Íconos: `kit/assets/tray.svg` / `kitt-symbolic.svg` copiados a `assets/` (reemplaza
   `assets/tray-icon.svg` del base por el de Kitt y `assets/app-icon.svg` por un SVG que use `kitt.png` o quita la
   referencia si no hay SVG; copia `kitt.png` y `kitt-512.png`). El color del ícono cambia al hablar (verde) y en
   pausa (amarillo) como en kit (`icon_pixmap` en ksni). La lógica de Shell Bridge (`shell_bridge.rs`,
   `await_bridge`, cambiar de bandeja a barra cuando aparece la extensión) se conserva igual que en kit.
7. **Identidad**: `src/identity.rs` → `APP_ID = "dev.kitt.Kitt"` (Wayland app_id, `.desktop`, portal; usa la
   constante de `shortcuts::APP_ID` desde aquí) y `APP_NAME = "Kitt"`. El nombre del paquete y del binario sigue
   siendo `kitt`. Revisa que `src/app/launcher.rs` y `prefs.rs` del base sigan bien con ese id.
8. **`main.rs`**: la CLI de kit (clap) completa, con las mismas órdenes en español y sus pruebas. `kitt` sin orden
   y `kitt app` arrancan la app de escritorio. Quita los argumentos de captura de Rune (`app -- --snap`).
   La función `desktop()` hace lo mismo que en kit (autoarranque, `Shared`, logs, `gpu::configure`,
   `xn::set_num_threads`, hilo `servicio-kitt` con tokio, cierre si la sesión gráfica se pierde tras 5 s) pero en
   lugar de Rune llama a `crate::app::run_kitt(ui_rx, shared, tray_tx, …)`.
9. **Arranque GPUI** en `src/app/mod.rs` (archivo del base: cambios mínimos, marcados con `// kitt:`):
   - Separa la apertura de la ventana principal en `pub fn open_main_window(cx: &mut App)` (si ya existe una,
     la activa con `window.activate_window()`; guarda el handle en un global).
   - `run_kitt(...)`: igual que `run()` (fuentes, tema, prefs) pero **sin abrir ventana**, sin `tray::start` del
     base, y cerrar la ventana **no** cierra la app (`on_window_closed` no llama a `cx.quit`).
     Una tarea `cx.spawn` recibe `UiEvent`: `OpenWindow`/`OpenVoices` → `open_main_window`; `Quit` → `cx.quit()`;
     el resto se ignora por ahora (se usará en las etapas siguientes) salvo `Refresh` → `cx.refresh_windows()`.
   - `run()` del base sigue existiendo y funcionando igual.
   - Si `kitt app` se lanza con Kitt ya corriendo, la segunda instancia manda `Abrir` al socket y termina (como kit).
10. **Textos del base**: `src/i18n/app.rs` → `app.comment` = «Lee en voz alta el texto seleccionado» en los cinco
    idiomas.

## Criterios

- `cargo build --release --offline`, `cargo clippy --release --offline --all-targets -- -D warnings` y
  `cargo test --release --offline` en verde. Ninguna referencia a `rune` en el código.
- Todas las pruebas unitarias de los módulos copiados de kit pasan aquí (normalizador con sus 102 casos, historial,
  traductor sin red, ajustes, voces, player, CLI).
- No borres ni cambies `src/ui/`, `src/theme/`, `src/window/`, `src/pages/settings/`, `src/pages/components/`.
- Comentarios en español. Sin `unwrap()` nuevos fuera de pruebas.
- No hagas commit: lo hace el revisor.
- Al terminar escribe un resumen corto en `tareas/etapa-1-resumen.md`: qué copiaste, qué cambiaste del base y qué
  quedó pendiente.
