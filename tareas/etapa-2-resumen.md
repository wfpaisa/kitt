# Etapa 2 · Ventana, General e Indicador

## Implementación

- La ventana se abre bajo pedido y recupera la última página. Una página antigua desconocida cae en General. Abrir Voces también funciona durante la apertura de la ventana. Cerrar la ventana mantiene el servicio y «Salir» envía `tray::Action::Salir`.
- La barra lateral incluye las seis páginas de Kitt y Ajustes. Componentes solo aparece en desarrollo. El buscador lleva a las filas de General e Indicador y las resalta. Voces, Phonon, Lectura e Historial muestran su título.
- General incluye ambos grabadores, copia de comandos, autoarranque, pausa de medios y volumen. El grabador local permite observar la combinación y liberar la sesión del portal durante la captura. Restaurar corresponde a lectura y Quitar a la siguiente favorita, como en Kit.
- Indicador guarda posición, estilo, tamaño y color. Kit y el núcleo enumeran siete paletas. Se muestran las seis cromáticas y también Mono si estaba seleccionada en los ajustes anteriores. La ayuda depende de la posición.
- Los formularios publican cambios por `Shared::update`. El servicio ya llama a `hud.configure` al recibirlos y convierte `indicator_preview` en `HudEvent::Preview`. El modelo recibe una prueba de seis segundos que se interrumpe al empezar la lectura. El recuadro de la página reserva espacio según estilo y tamaño.
- Los textos están en las cinco tablas de la app. El núcleo recibe español para es e inglés para los otros idiomas. Los avisos cubren errores del historial, los atajos, el autoarranque y el guardado.

## Archivos

- Del base se adaptaron `src/app/mod.rs`, `prefs.rs`, `shell.rs`, `sidebar.rs` y las pruebas de `search.rs`. En `src/pages/index.rs` se ampliaron las anclas y las claves del buscador.
- Del derivado cambiaron `src/app/nav.rs`, `src/pages/mod.rs`, `src/i18n/app.rs`, `src/kitt/bridge.rs` y `src/kitt/shortcuts.rs`. Se añadieron `src/app/desktop.rs`, `src/pages/form.rs`, `src/pages/general/` y `src/pages/indicator/`.
- Sin cambios en Kit, los componentes de UI, el tema ni las páginas Ajustes y Componentes. Sin dependencias nuevas ni commit.

## Verificación y pendientes
- Compilación y Clippy con todos los objetivos y advertencias como errores en verde en release sin red. Pasaron las 211 pruebas activas y las seis opcionales en serie. La primera ejecución paralela de las opcionales excedió el límite del normalizador (24,1 ms para 20 000 caracteres frente a 20 ms). Se conservó el umbral.
- Las pruebas nuevas cubren el formato del portal, las preferencias antiguas, la visibilidad de Componentes y la persistencia de volumen y posición. También se actualizó la búsqueda localizada.
- Queda la comprobación gráfica de apertura, reactivación, cierre, salida desde la barra lateral, portapapeles y portal GNOME. La solicitud para ejecutar Xvfb con D-Bus y directorios XDG aislados fue rechazada sin más detalle.
- La etapa 3 completará las cuatro páginas con título. La etapa 5 dibujará la vista previa y la ventana flotante del HUD.
