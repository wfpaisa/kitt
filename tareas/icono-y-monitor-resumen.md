# Icono y monitor del indicador

- Copié el trazo de Voice en `assets/kitt-symbolic.svg` y regeneré `assets/tray-32.rgba` para los estados con color de SNI.
- Añadí el ajuste y la reapertura del indicador en `src/kitt/{settings,bridge,shell_bridge}.rs`, `src/hud/{mod,window}.rs` y `src/app/desktop.rs`. Si falta el índice, se usa el monitor activo y se conserva la preferencia.
- Incorporé la fila, la búsqueda, los cinco idiomas y la actualización por `MonitorsChanged` en `src/pages/indicator/mod.rs`, `src/ui/select.rs`, `src/i18n/app.rs` y `src/app/{shell,search}.rs`. El índice ya incluye los destinos de Indicador.

Comparé el trazo con el original y el RGBA con una nueva rasterización. Las pruebas de Shell Bridge comprueban las variantes clara (`#ffffff`) y oscura (`#1e1e1e`). Las de SNI verifican el SVG en un directorio temporal y el color del mapa de píxeles. La selección y la desconexión se probaron con datos simulados. No hubo prueba visual en GNOME porque Shell Bridge no respondió por D-Bus en este entorno.

Pasaron `just check`, `cargo clippy --release --offline --all-targets -- -D warnings` y `git diff --check`.
