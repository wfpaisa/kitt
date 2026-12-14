# Etapa 4: widget de la barra (sin texto)

Trabajas en `/home/projects/kitt`. Lee `PLAN.md` («Widget de la barra (sin texto)»), `CLAUDE.md` y los resúmenes
de las etapas 1–3. Referencia funcional: `/home/projects/kit/src/ui/popup.rs` (función `lector` y `Popup`),
`kit/src/shell_bridge.rs`, `kit/src/window_effects.rs` (no la modifiques).

**Lo que NO se porta:** el texto de la lectura (vista previa de dos líneas), expandirlo, «Texto completo», «Copiar
todo», «Contraer», la lista de frases y su scroll. Tampoco los estilos C y D del popup (`popup_style`): queda solo
el diseño «lector». El ajuste `popup_style` se sigue leyendo (compatibilidad) pero se ignora.

## Ventana
- `src/widget/mod.rs` + `src/widget/view.rs`. GPUI, `WindowDecorations::Client` sin barra, fondo transparente,
  `app_id` dev.kitt.Kitt, título único `kitt-popup` (Shell Bridge la busca por título, como en kit), no
  redimensionable, 340 px de ancho y alto exacto de la tarjeta (sin texto el alto es fijo: calcúlalo de las filas).
- `UiEvent::PopupToggle` abre o cierra, con la regla de kit (`Visibility`: si se cerró hace < 300 ms no se reabre;
  porta sus pruebas). En GPUI no se esconde: se **cierra** la ventana y se abre una nueva en el siguiente toggle
  (Shell Bridge la ubica bajo el ícono cada vez gracias a `popup.filter.title`).
- Al perder el foco (`window.observe_window_activation`), se cierra.
- Al abrir, la tarjeta espera 150 ms transparente (`REVEAL` de kit) y luego aparece (fade corto).
- Desenfoque: si el ajuste de desenfoque del base está activo, `WindowBackgroundAppearance::Blurred` y fondo de la
  tarjeta al 72 %; si no, opaco. Esc cierra.
- `UiEvent::PopupView(View)` actualiza el estado (leyendo, pausa, progreso, frase actual, tiempo, última lectura,
  voces) y redibuja. Mientras está abierta y leyendo, la hora relativa y el tiempo se refrescan.

## Tarjeta (colores fijos de kit: fondo `#17191e`, gris `#c3c7cf`, blanco 82 %, suave = blanco 13 %; radio 18,
padding 16, borde 1 px suave; gap 10)
1. Fila superior (24 px):
   - Leyendo: «Leyendo» o «En pausa» + « · » + nombre de la voz activa (truncado).
   - En reposo con lectura previa: chip «⟲ Repetir» (fondo suave, radio 8; click → `Action::Ultima`) + «Última
     lectura · hace X» (porta `relative_time` con sus pruebas).
   - Sin lecturas: «Selecciona un texto y presiona» + teclas del atajo de lectura dibujadas (chips pequeños, fondo
     suave). Usa la misma función que muestra las teclas en General.
   - A la derecha: botón redondo 24 px Cerrar Kitt (ícono power, tooltip) → `Action::Salir`.
2. Progreso (18 px): barra de 258 px (3 px, 5 px con el ratón encima), relleno blanco según progreso (1.0 en reposo
   con lectura previa), marca vertical gris bajo el puntero, arrastrar/soltar → salta a la frase
   (`seek_position` de kit → `Action::Saltar(índice)`). Tiempo `m:ss` a la derecha.
3. Pie (44 px): círculos de voces favoritas (28 px superpuestos cada 22 px, iniciales, activa blanca con texto
   oscuro, resto `#363940`; tooltip con el nombre; click la selecciona y guarda como kit), velocidad (texto
   `rate_label`; click rota la velocidad, rueda sube/baja; se aplica en vivo), espacio, Abrir carpeta
   (`Action::Carpeta`, cierra el widget), Configuración… (`Action::AbrirConfiguracion`, cierra), Detener (solo leyendo)
   y botón principal redondo 44 px blanco con ícono oscuro: Leer selección (`LeerPrimaria`) / Pausar / Reanudar
   (`Pausa`). Botones secundarios 28 px, transparentes, gris que pasa a blanco al pasar el ratón.
Todos los textos en `src/i18n/app.rs` (cinco tablas). Los íconos de `ui::Icon`; agrega los que falten (play,
pause, stop, folder, settings, power) como SVG en `assets/icons/`.

## Servicio
- Revisa que el servicio mande `PopupView` como kit mandaba `popup.receive(snapshot)` y `PopupToggle` en
  `tray::Action::Popup` (click izquierdo en el ícono de la barra). Sin Shell Bridge (bandeja SNI) el widget no se usa.
- Quita del `View` los campos que solo servían al texto (texto mostrado, rangos de frases para pintar) **solo** si
  nadie más los usa (el historial y el salto por frases siguen necesitando lo suyo).

## Criterios
- `cargo build --release --offline`, `cargo clippy --release --offline --all-targets -- -D warnings`,
  `cargo test --release --offline` en verde.
- Pruebas sin ventana: `Visibility` (300 ms), `relative_time`, posición de salto desde la barra, ciclo y pasos de
  velocidad (vuelve a 0,8 como kit), círculos con y sin favoritas (porta las de kit que apliquen).
- Sin commit. Resumen en `tareas/etapa-4-resumen.md`.
