# Kitt sobre plane-rust-base: plan

Kitt (seleccionas un texto, pulsas un atajo y Phonon lo lee) pasa de Rune a GPUI usando
`plane-rust-base`. El proyecto anterior está en `/home/projects/kit` y es la referencia de
**toda** la funcionalidad: lo que allí funciona debe funcionar aquí igual, salvo lo que este plan
cambia de forma explícita.

## Decisiones del usuario

| Tema | Decisión |
|---|---|
| Base | Derivado de `plane-rust-base` con su historia (remoto `base`). Se usan sus componentes (`src/ui/`), su tema, su barra lateral, su barra de título y su página de Ajustes. |
| Reemplazo | Kitt nuevo reemplaza al viejo: mismo binario `kitt`, mismo app id `dev.kitt.Kitt`, misma carpeta de datos `~/.local/share/kitt` (ajustes, voces, historial, traductor). Las órdenes de la CLI no cambian. |
| Indicador flotante | Se redibuja en GPUI (sin shaders WGSL propios). Los estilos se parecen lo más posible a los de kit, con `canvas`/`paint_path`/`paint_quad`. |
| Widget de la barra | Igual que el diseño «lector» de kit **sin el texto**: no se muestra el texto leído ni se expande. Se conservan los estilos C y D solo si caben sin el texto; si no, se quitan y queda solo «lector». |
| Navegación y ajustes | Barra lateral del base. Secciones de Kitt + la página Ajustes del base (apariencia, idioma, tipografía, desenfoque, lanzador) conservada tal cual. |
| Idiomas | Los del base (es, en, zh, hi, fr). Los textos de Kitt van en `src/i18n/app.rs` con prefijo `app.`, en las cinco tablas (lo exige la prueba `translations_are_complete`). |
| Avance | Etapas seguidas, sin pausa: revisión, `just check` y commit por etapa. |

## Cómo se trabaja

- Claude escribe cada encargo en `tareas/etapa-N.md` y supervisa.
- Codex implementa: `codex exec -m gpt-6.3-astra -c model_reasoning_effort=low --sandbox workspace-write "$(cat tareas/etapa-N.md)" < /dev/null`
  (en segundo plano, con su salida en `tareas/logs/etapa-N.log`, vigilando que no se cuelgue).
- Claude revisa el diff, corre `just check` (build, clippy, test), prueba en el equipo y pide correcciones.
- Un commit por etapa, solo a nombre de wfpaisa.

## Arquitectura

```
src/
  main.rs            CLI de kit (clap, órdenes en español). `kitt app` arranca GPUI; las demás hablan con el socket.
  identity.rs        APP_ID para Wayland/.desktop/portal = "dev.kitt.Kitt", APP_NAME = "Kitt".
  app/               del base. Cambios mínimos y marcados con `// kitt:`: arranque sin ventana,
                     cerrar la ventana no cierra la app, abrir/traer la ventana bajo pedido.
  app/nav.rs         navegación de Kitt (archivo del derivado).
  pages/             Page (derivado) + páginas de Kitt en módulos nuevos:
    general/ voices/ phonon/ reading/ history/ indicator/
    settings/        la del base, sin tocar.
    components/      galería del base: solo en la navegación con debug_assertions.
  kitt/              núcleo traído de kit, sin Rune:
    paths settings service selection clipboard keyboard html normalize/ tts player voices
    media history autostart translate shortcuts notifications gpu shell_bridge tray i18n
    bridge.rs        puente servicio ↔ GPUI (reemplaza rune::AppHandle).
  widget/            ventanita bajo el ícono de la barra (popup), en GPUI.
  hud/               indicador flotante, en GPUI.
tests/normalizador_casos.tsv   los 102 casos de oro, copiados de kit.
```

### Hilos y comunicación

- Hilo principal: GPUI. Hilo `servicio-kitt`: runtime tokio con `service::app` de kit (Phonon, reproductor,
  socket, portal de atajos, historial, traductor, bandeja/Shell Bridge).
- `kitt/bridge.rs` reemplaza a `rune::AppHandle`:
  - servicio → GPUI: `async_channel::Sender<UiEvent>` (`OpenWindow`, `Quit`, `PopupToggle`, `PopupView(View)`,
    `Hud(HudEvent)`, `PlaybackStatus(u8)`, `SampleEnded`, `HistoryError(String)`, `ShortcutsChanged`, …).
    En GPUI una tarea `cx.spawn` recibe y actualiza las entidades.
  - GPUI → servicio: el `tokio::mpsc::Sender<tray::Action>` de kit, igual que hoy.
- `settings::Shared` de kit (ajustes compartidos con guardado) se conserva; las páginas leen y guardan con él y
  el servicio sigue viendo los cambios como en kit.
- Si GPUI termina después de 5 s de vida (se perdió la sesión gráfica), Kitt se cierra (igual que en kit).

### Bandeja e ícono de la barra

- Con Shell Bridge: igual que kit (`src/shell_bridge.rs`): ícono `kitt` en la barra, click izquierdo abre el
  widget debajo, central lee, derecho abre la configuración; fondo rojo que parpadea al hablar, amarillo en pausa;
  espera `NameOwnerChanged` y re-registra.
- Sin Shell Bridge: bandeja SNI con `ksni` (ya está en el base) con el menú de kit:
  Leer última · Abrir carpeta de audios · Pausar/Reanudar · Detener · Configuración… · Cerrar, e ícono que cambia de
  color (verde hablando, amarillo en pausa). Reemplaza a `src/tray/sni.rs` de kit y al «Abrir/Salir» del base
  (`app/tray.rs` del base no se arranca).

## Vistas

Todas con los componentes del base (`ui::button`, `toggle`, `select`, `segmented`, `slider`, `input`, `textarea`,
`card`, `dialog`, `toast`, `shortcut`, `chip`, `menu`, `loading`, `tooltip`, `field`) y las filas de ajustes
como en `pages/settings` (título, detalle, control a la derecha, agrupadas en tarjetas con título de sección).
Sin colores escritos a mano salvo los del HUD y del widget: todo sale de `cx.theme().tokens`.

### Ventana principal

- Marco, barra de título y barra lateral del base (plegable, buscador `Ctrl+K`, «Salir» abajo).
- Navegación (`app/nav.rs`):
  - Sección «Kitt»: General · Voces · Phonon · Lectura · Historial · Indicador.
  - Sección «Ajustes»: Ajustes (la del base). En debug también «Componentes».
  - Abajo: nada extra (se quita «Ayuda»).
- Página inicial: General. La ventana se abre desde la bandeja/barra, con `kitt abrir` o relanzando la app; al
  cerrarla Kitt sigue en segundo plano. Abrirla cuando ya existe la trae al frente.
- El buscador de la barra lateral encuentra también las filas de las páginas de Kitt (`pages/index.rs`).
- Errores del servicio (no se pudo guardar, no se pudo configurar el atajo, error del historial) como `toast`.

### General
Tarjeta «Atajos»:
- Atajo de lectura: grabador con `ui::shortcut` (teclas dibujadas). Con portal GNOME escribe en dconf como kit
  (`shortcuts.rs`) y vuelve a enlazar; mientras se graba se sueltan los atajos globales. Restaurar y Quitar.
- Siguiente voz favorita: mismo grabador.
- «Comando para atajos propios»: muestra `kitt leer` / `kitt siguiente-voz` con botón Copiar (✓ al copiar).
Tarjeta «Sistema»:
- Iniciar con el sistema (toggle, `autostart.rs`).
- Pausar música y vídeos mientras lee (toggle, `media.rs`).
- Volumen 0–200 % (slider).
El idioma y el desenfoque ya no están aquí: los da la página Ajustes del base. El idioma del base se copia a
`settings.language` de Kitt (zh/hi/fr usan los textos en inglés del núcleo: notificaciones, menú de bandeja).

### Voces
- Tarjeta «Reproducción»: voz activa (✓ verde a la izquierda), aleatoria entre favoritas (toggle).
- Tarjeta «Favoritas»: lista ordenada con quitar.
- Tarjeta «Catálogo»: buscador (`ui::input`), filtro por acento (`segmented`: Todas, España, México, Propia),
  lista con Escuchar (muestra; «Sonando…» y Detener mientras suena), Usar, Favorita (estrella), y para voces propias
  Renombrar (input en línea, Enter guarda, Esc cancela, valida el nombre) y Borrar… (diálogo de confirmación).
- Botones «Subir voz…» (selector de archivo `.safetensors`, conversión hex → binario) y «Abrir Gradium Studio».
- Pausar / Reanudar / Detener de la lectura en curso, como en kit.

### Phonon
- Velocidad de reproducción (lista: Automático y pasos de kit) y velocidad de síntesis (slider), Variación (slider),
  Cuantización (segmented q8_0 / q4k), Hilos (stepper con «Se aplica al reiniciar»), Probar y Restablecer.

### Lectura
- Normalizador: segmented Kitt / ptts / Ninguno. Reglas con toggles (una fila por regla de `normalize`).
- Copiar la selección (toggle, apagado por defecto).
- Traducción: «Traducir antes de leer» (toggle + detalle), idioma de salida (select es/en/fr/de/it/pt),
  idiomas descargados (lista), estado Descargando…/Listo/No se pudo traducir.
- Probar: `textarea` con texto de ejemplo, botón Leer, y el resultado normalizado debajo.

### Historial
- Conservar: segmented 1 día / 7 días / 30 días / Siempre / No guardar.
- Buscador de texto, Abrir carpeta, Borrar todo… (diálogo).
- Lista virtual (cientos de lecturas: solo se construyen las filas visibles, `uniform_list`): fecha/hora, voz
  («Voz A → Voz B» si cambió), duración, extracto del texto; acciones Reproducir, Releer con la voz actual,
  Copiar texto, Mostrar texto completo (fila expandible), Borrar… (diálogo).

### Indicador
- Posición: Arriba / Abajo / Oculto. Estilo: Puntos, Anillo, Cinta, Espejo, Kitt. Tamaño: 3. Color: 7 paletas (incluida Mono).
- Vista previa en vivo del estilo elegido dentro de la tarjeta (el mismo elemento GPUI del HUD, animado sin sonido).
- «Probar» (6 s en pantalla) y «Cómo usar el indicador» (diálogo con la ayuda animada: pasa el ratón y pulsa el
  centro para pausar o reanudar; desliza hacia el borde para detener).

### Widget de la barra (sin texto)
Ventana GPUI sin decoraciones, transparente, título único `kitt-popup`, 340 px de ancho, tarjeta oscura de radio 18
con borde suave (colores de kit). La ubica Shell Bridge (`popup.filter.title`). Se esconde al perder el foco y no
se reabre si el click llega antes de 300 ms. Al abrir espera 150 ms transparente mientras la extensión la ubica.
Contenido, de arriba abajo:
1. Fila superior (24 px): en reposo con lectura previa, chip «⟲ Repetir» + «Última lectura · hace X»; leyendo,
   «Leyendo» o «En pausa» + nombre de la voz; sin nada leído, «Selecciona un texto y presiona» + teclas del atajo.
   A la derecha, botón Cerrar Kitt (power).
2. Barra de progreso con salto: 258 px, se engrosa al pasar el ratón, muestra la marca bajo el puntero, al soltar
   salta a la frase (`Action::Saltar`). Tiempo m:ss a la derecha.
3. Pie (44 px): voces favoritas en círculos superpuestos (iniciales, activa en blanco; click la elige), velocidad
   (click la rota, rueda la sube/baja, se aplica en vivo), Abrir carpeta, Configuración…, Detener (solo leyendo) y
   el botón principal redondo 44 px: Leer selección / Pausar / Reanudar.
No hay: texto de la lectura, expandir, copiar todo, lista de frases.
Alto fijo de la ventana (winit/GPUI en Wayland no avisan del cambio de tamaño); la región de entrada de Wayland
se limita a la tarjeta.

### Indicador flotante (HUD)
- Ventana GPUI transparente, sin decoraciones, título `kitt-hud`, del tamaño del estilo. La ubica Shell Bridge con
  `PlaceMine` (`anchor` top/bottom, `above`, `sticky`, `skipSwitcher`, `focus: false`) cada vez que se muestra.
  Sin Shell Bridge no hay HUD (la lectura sigue).
- Región de entrada: vacía salvo la píldora, para el hover (play/pausa) y deslizar hacia el borde (detener).
- Se muestra al hablar, se oculta al terminar; recibe el nivel del audio (`hud::feeder` de kit) a ~60 fps con
  `window.request_animation_frame()` solo mientras está visible.
- Estilos redibujados en GPUI tomando la lógica de `kit/src/hud/*.wgsl` (dot_scope, spring, interaction se portan
  tal cual: son matemáticas sin GPU):
  - Puntos: píldora 240×48, 55×10 puntos, paso 4,4, degradado de los 3 colores de la paleta.
  - Anillo: círculo con blob líquido en reposo y ondas al hablar (paths con muestreo polar).
  - Cinta y Espejo: barras/onda simétrica en la píldora.
  - Kitt: el estilo rojo tipo escáner de kit.
  - Fondo de la píldora al ~78 % de opacidad, 7 paletas, 3 tamaños.

## Etapas

1. **Núcleo sin Rune.** Copiar módulos de kit a `src/kitt/`, quitar Rune (puente, bandeja ksni, Shell Bridge),
   CLI, servicio en su hilo, GPUI sin ventana. Prueba: `kitt app` + `kitt leer` lee la selección; bandeja/barra.
2. **Ventana: marco, General e Indicador (formulario).** Navegación, abrir/cerrar bajo pedido, General completo,
   página Indicador con sus ajustes (vista previa vacía hasta la etapa 5), textos en app.rs.
3. **Voces, Phonon, Lectura e Historial.**
4. **Widget de la barra sin texto.**
5. **Indicador flotante en GPUI** + vista previa en la página Indicador.
6. **Empaquetado y reemplazo:** `install.sh`/`uninstall.sh` (quitan el Kitt viejo, mismo `.desktop` dev.kitt.Kitt,
   iconos de kit), README, `.claude/CLAUDE.md` del derivado, permiso Shell Bridge.

Cada etapa: `just check` en verde (sin warnings de clippy) y commit.
