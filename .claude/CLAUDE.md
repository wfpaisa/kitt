# Kitt

Kitt lee la selección de Wayland con Phonon local. Es un derivado de
`plane-rust-base` con interfaz GPUI. Conserva la identidad `dev.kitt.Kitt`,
la CLI y los datos de la versión Rune en `~/.local/share/kitt`.
Consulta `PLAN.md`, el `CLAUDE.md` del base y los resúmenes en `tareas/` (local, fuera de git).
El proyecto anterior en `/home/projects/kit` es referencia de solo lectura.

## Trabajo por etapas

Claude escribe el encargo en `tareas/etapa-N.md`. Codex implementa con
`gpt-6.3-astra` y esfuerzo bajo. Sustituye N por el número de etapa.

```sh
mkdir -p tareas/logs
codex exec -m gpt-6.3-astra -c model_reasoning_effort=low --sandbox workspace-write "$(cat tareas/etapa-N.md)" < /dev/null > tareas/logs/etapa-N.log 2>&1 &
```

Claude supervisa el registro, revisa el diff y el resumen, ejecuta `just check`
y prueba en el equipo. Pide correcciones antes de cerrar la etapa. Para cambios
de empaquetado ejecuta `python3 tests/install_scripts.py` con su entorno temporal.
La instalación real queda a cargo del revisor.
Mientras se itera, `just quick` (clippy y tests en modo dev, ~10 s) en lugar de
`just check` (release, ~2 min); `just check` queda para cerrar el cambio.
Para mostrarle un cambio a Felipe, `just install-app-dev` (binario dev, segundos);
al cerrar, `just install-app` deja el binario optimizado.

## Mapa

- `src/main.rs` despacha la CLI y arranca GPUI. El hilo del servicio usa Tokio.
- `src/kitt/` contiene el socket, selección, atajos, ajustes, normalización,
  traducción, voces, síntesis, audio, historial, bandeja y Shell Bridge.
  `bridge.rs` entrega eventos a `src/app/desktop.rs`. La interfaz responde con
  `tray::Action` y guarda los ajustes compartidos con `Shared::update`.
- `src/hud/` dibuja el indicador, su vista previa y la ayuda. Gestiona gestos,
  región de entrada Wayland y ubicación de `kitt-hud` mediante Shell Bridge.
- `src/widget/` implementa `kitt-popup`, la tarjeta sin texto de la lectura.
- `src/pages/{general,voices,phonon,reading,history,indicator}/` contiene las
  seis páginas de Kitt. Comparten `form.rs`. Ajustes sigue en `settings/`.
- El derivado define la identidad en `src/identity.rs`, las páginas en
  `src/pages/mod.rs`, la navegación en `src/app/nav.rs` y los textos de los
  cinco idiomas en `src/i18n/app.rs`.

## Integración con el base

Al integrar cambios con `just base-update`, revisa las marcas `// kitt:`
y conserva estos comportamientos bajo `src/app/`.

- `mod.rs` inicializa sin ventana y permite abrirla o reactivarla. El servicio
  controla la salida. `app/tray.rs` y `run()` del base quedan sin uso:
  la bandeja la gestiona `kitt/tray.rs`. No se borran, para integrar el base sin conflictos.
- `shell.rs` mantiene el estado de las páginas, sincroniza idioma y libera la
  captura de atajos. `sidebar.rs` envía Salir al servicio.
- `prefs.rs` admite páginas anteriores, idioma inicial y errores de guardado.
- `assets.rs` comprueba el ícono propio. `launcher.rs` distingue la identidad
  oculta del portal y genera el mismo lanzador visible que `install.sh`.

Revisa también el índice de filas en `src/pages/index.rs`, las pruebas de
`src/app/search.rs`, los íconos del widget y las recetas al final de `justfile`.

## Estado

Etapas 1–6 implementadas. Queda la revisión en GNOME del reemplazo real,
los atajos, la lectura, la bandeja y el foco, ubicación y gestos de las
ventanas flotantes. Con Shell Bridge, comprueba el permiso de `kitt`.
Sin la extensión, comprueba el menú de AppIndicator.
