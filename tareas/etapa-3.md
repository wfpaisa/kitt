# Etapa 3: Voces, Phonon, Lectura e Historial

Trabajas en `/home/projects/kitt`. Lee `PLAN.md` («Vistas»), `CLAUDE.md`, `tareas/etapa-2-resumen.md` y mira cómo
quedó `src/pages/general/` y `src/pages/indicator/`: sigue el mismo estilo (secciones con título y tarjetas de filas,
tokens del tema, `FIELD`, textos en `src/i18n/app.rs` en las cinco tablas). Referencia funcional:
`/home/projects/kit/src/ui/{voices,phonon,reading,history,controls}.rs` y `kit/src/ui/mod.rs` (no la modifiques).
Todo lo que esas vistas hacen en kit debe funcionar igual aquí. Cada página se suma al buscador de la barra
lateral (`pages/index.rs`, `destinations!`).

## Correcciones de la etapa 2 (hazlas primero)
- Indicador → Color: son **7** paletas, todas elegibles siempre (Aurora, Ocean, Red, Fire, Forest, Rose y Mono). Mono
  se dibuja como un círculo gris/blanco. Quita el caso especial que solo la mostraba si ya estaba elegida.
- Idioma inicial: si el `prefs.json` del base no existe todavía (primera vez), el idioma del base se toma de
  `settings.language` de Kitt (español → `es`, inglés → `en`) en lugar del idioma del sistema.

## Voces (`src/pages/voices/`)
- «Reproducción»: voz activa (con ✓ verde a la izquierda), «Aleatoria entre favoritas» (switch).
  Pausar / Reanudar / Detener de la lectura actual, como en kit (estado desde `UiEvent::PlaybackStatus`).
- «Favoritas»: lista en orden, quitar de favoritas.
- «Catálogo»: `ui::input` «Buscar voz…», filtro `ui::segmented` Todas / España / México / Propia, lista de voces del
  catálogo de `kitt::voices` + propias. Cada fila: nombre, acento, Escuchar (muestra de voz; mientras suena «Sonando…»
  y Detener; `UiEvent::ClearSample` / fin de la muestra la limpia), Usar (no se confunde con Escuchar: escuchar no
  selecciona), Favorita (estrella sólida/hueca). Voces propias: Renombrar (input en línea con el nombre
  seleccionado, Enter guarda, Esc cancela, valida como kit) y Borrar… (`ui::dialog` «¿Borrar esta voz?» / «No se puede
  deshacer»). «Sin resultados» si el filtro no deja nada.
- Botones «Subir voz…» (diálogo de archivo `.safetensors` con `cx.prompt_for_paths`, conversión hex→binario de
  `kitt::voices`) y «Abrir Gradium Studio» (abre la URL de kit con `cx.open_url`).
- Las acciones van al servicio con las mismas `VoiceAction` que kit (`Ui::action`).

## Phonon (`src/pages/phonon/`)
- Tarjeta «Reproducción»: Velocidad de reproducción (select con los valores de kit, incluido «Automático»).
- Tarjeta «Síntesis»: Velocidad (slider), Variación (slider), Cuantización (segmented «q8_0 (más calidad)» / «q4k
  (más ligero)»), Hilos (botones − / + con el número y «Se aplica al reiniciar»; «Automático» en 0).
- Probar (lee una frase de prueba con los valores actuales) y Restablecer (valores por defecto de Phonon, con
  confirmación si kit la tenía).

## Lectura (`src/pages/reading/`)
- «Motor»: normalizador segmented Kitt / ptts / Ninguno.
- «Reglas»: un switch por regla del normalizador (las de `kitt::normalize`, con sus nombres de kit), activas solo
  con el normalizador Kitt.
- «Copiar la selección» (switch, con su detalle de kit).
- «Traducción»: «Traducir antes de leer» (switch + detalle «Detecta el idioma del texto…»), Idioma de salida
  (select es/en/fr/de/it/pt), «Idiomas descargados» (lista o «No hay idiomas descargados»), estados
  Descargando… / Listo / No se pudo traducir.
- «Probar»: `ui::textarea` («Texto para probar…»), botón Leer, y debajo el texto normalizado (y traducido si aplica),
  seleccionable.

## Historial (`src/pages/history/`)
- «Conservar»: segmented 1 día / 7 días / 30 días / Siempre / No guardar (aplica `history_retention` al cambiar).
- Barra: `ui::input` «Buscar texto…», Abrir carpeta, Borrar todo… (dialog).
- «Lecturas»: lista virtual con `uniform_list` (cientos de entradas, solo filas visibles). Fila: fecha (`%Y-%m-%d`
  `%H:%M`), voz («Voz A → Voz B» si cambió), duración, extracto del texto en una línea. Acciones con íconos y
  tooltip: Reproducir, Releer con la voz actual, Copiar texto (✓ 2 s), Mostrar texto completo (la fila se expande con
  el texto seleccionable; esta vista **sí** muestra el texto, el recorte de texto es solo del widget), Borrar… (dialog).
- Error → toast «No se pudo actualizar el historial».
- Se actualiza solo al llegar `UiEvent::Refresh` o al cambiar el historial.

## Criterios
- `cargo build --release --offline`, `cargo clippy --release --offline --all-targets -- -D warnings`,
  `cargo test --release --offline` en verde.
- Pruebas (lógica separada de la vista, sin ventana): filtro y búsqueda de voces, que Escuchar no selecciona,
  validación del renombre, filtro del historial y formato de fila (duración, «A → B»), pasos de hilos/velocidad.
- No toques `src/ui/`, `src/theme/`, `src/pages/settings/`, `src/pages/components/`. Si un componente del base no
  alcanza, compónlo en la página.
- Sin commit. Resumen en `tareas/etapa-3-resumen.md`.
