# Etapa 4 · Widget de la barra

## Implementación

- Shell Bridge localiza cada ventana GPUI por el título `kitt-popup`. La tarjeta mide 340 × 140 px. Las filas suman 86 px, los dos espacios 20 px y el relleno con el borde 34 px. Espera 150 ms y aparece en 100 ms. El fondo usa el ajuste de desenfoque del tema.
- El segundo clic, Esc y la pérdida de foco cierran la ventana. Se conserva la espera de 300 ms antes de reabrir. La carpeta y la configuración también cierran la tarjeta. La bandeja SNI mantiene su comportamiento.
- El servicio ya emitía `PopupToggle` y `PopupView`. La interfaz consume ambos eventos. Las voces incluyen la ruta para guardar la selección. La rueda cambia la velocidad por pasos y el clic vuelve a 0,8× después de 2×. Ambos desactivan el modo automático y actualizan el reproductor por el canal de ajustes.
- El salto usa el texto y los rangos de la lectura activa o calcula los rangos de la última lectura en reposo. Se conservaron esos datos para ponderar las frases por caracteres. La tarjeta no muestra el contenido de la lectura. Se mantiene la lectura de `popup_style` por compatibilidad.
- General y el widget comparten el formato de teclas. Se añadieron los textos en los cinco idiomas y cinco SVG a `ui::Icon`. Configuración reutiliza el ícono existente.

## Verificación

- Pasaron `cargo build --release --offline`, `cargo clippy --release --offline --all-targets -- -D warnings`, `cargo test --release --offline`, `cargo fmt --check` y `git diff --check`.
- Pasaron 222 pruebas y se omitieron las seis opcionales. Las seis del widget cubren el cierre y la reapertura, el tiempo relativo, las coordenadas de la barra, el salto por frases, las velocidades y los círculos de voces.
- La verificación fue sin ventana. Queda comprobar en una sesión gráfica la ubicación bajo el ícono, el foco, el desenfoque, la aparición y la interacción con los controles.
- Sin dependencias nuevas, cambios en kit ni commit.
