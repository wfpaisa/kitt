# Etapa 3 · Voces, Phonon, Lectura e Historial

## Cambios

- Indicador siempre ofrece las siete paletas. Mono usa el degradado gris y blanco del núcleo. Sin preferencias previas, Kitt inicializa el idioma de la interfaz desde el servicio. Las preferencias ya guardadas conservan su idioma.
- Las cuatro páginas tienen secciones, tarjetas, destinos de búsqueda y traducciones en las cinco tablas de la app. Comparten los controles de reproducción, el estado de pausa y la limpieza de muestras por eventos.
- Voces separa la escucha de la selección. Incluye favoritas ordenadas, reproducción aleatoria, catálogo filtrable, edición en línea, confirmación de borrado, importación y Gradium Studio. El selector de GPUI admite un archivo y no ofrece filtro por extensión. La página comprueba la extensión al elegirlo. El motor decodifica y valida el tensor antes de publicarlo.
- Phonon permite ajustar las dos velocidades, la variación, la cuantización y los hilos, probar y restablecer. Kit solo define cinco velocidades numéricas. La opción adicional «Automático» sigue el valor predeterminado de Phonon, hoy 1×. El campo opcional de configuración `playback_auto` distingue esa elección de 1× explícito. Se conserva el restablecimiento directo de kit.
- Lectura permite cambiar de motor, ajustar las 13 reglas, copiar la selección y configurar la traducción. Muestra el texto normalizado al editar. Al leer, el motor publica por frases la traducción de la prueba. Se usa el mismo flujo de descarga, detección y síntesis que para la lectura. Cuando falta el modelo, la primera prueba usa el original mientras se descarga.
- Historial usa el catálogo compartido y recalcula el filtro al cambiar las entradas o la consulta. La lista virtual monta las filas visibles. El texto completo ocupa una fila adicional desplazable y seleccionable. Se conservan la cadena de voces del grabador, la copia con marca de dos segundos, la reproducción, la relectura, la retención y las confirmaciones de borrado. Los errores del monitor y las acciones llegan como avisos.

## Alcance

Se modificaron las páginas, el índice, la integración de la ventana y preferencias, las tablas de idioma y el puente con el servicio, los ajustes y el motor de Kitt. Sin cambios en el proyecto de referencia, UI, tema, Ajustes ni Componentes. Sin dependencias nuevas ni commit.

## Verificación

- Pasaron `cargo build --release --offline`, `cargo clippy --release --offline --all-targets -- -D warnings`, `cargo fmt --check` y `git diff --check`.
- `cargo test --release --offline` pasó 217 pruebas. Cubren el idioma inicial, las búsquedas, la separación de muestra y selección, el renombre, el formato y filtro del historial, los pasos y la persistencia de velocidad.
- `cargo test --release --offline -- --ignored --test-threads=1` pasó las seis pruebas opcionales de rendimiento y modelo real, incluida la conversión hexadecimal.
- La verificación se hizo sin ventana. Queda sin comprobar la interacción gráfica con los controles, el foco del editor, el selector de archivos y el portapapeles del escritorio.
