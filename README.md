# Kitt

Kitt lee en voz alta el texto seleccionado en GNOME Wayland. La interfaz usa GPUI sobre `plane-rust-base`. Kitt funciona en segundo plano, con síntesis local mediante Phonon, atajos globales, bandeja, indicador flotante e historial de lecturas.

Espacio en disco, RAM y VRAM de cada parte: [estadísticas](docs/ESTADISTICAS.md) ([English](docs/STATS.md)).

## Dictado local en el AppImage

Coloca el cursor de escritura en un campo editable. Pulsa **Super + Alt + D** para empezar directamente. También puedes iniciar el dictado con un clic izquierdo en el icono de **Voz a texto** de la bandeja. Mientras se prepara el modelo, el fondo parpadea en naranja. La captura empieza en cuanto se abre el micrófono, sin esperar al modelo. El fondo pasa a rojo cuando el modelo está listo y ya hay audio. Durante la captura, repite el atajo o haz clic izquierdo en la bandeja para terminar. En GNOME con Shell Bridge, el clic derecho abre el widget. En la bandeja estándar, elige **Voz a texto** en el menú contextual.

El widget de **Voz a texto** permite copiar el último dictado, cambiar **Ocultar indicador** y **Quitar muletillas**, y abrir los ajustes de dictado. La vista previa muestra solo una parte si el texto es largo. **Texto** guarda el texto completo en el portapapeles. Kitt conserva el último dictado en memoria hasta que lo sustituye otro o se cierra la aplicación.

- **Con indicador**. La barra se mantiene centrada y crece de 160 a 480 píxeles según el texto. Los botones se despliegan en 77 píxeles adicionales al pasar el puntero. Durante la carga aparece un indicador giratorio. La onda atenúa el ruido de fondo. La última palabra provisional se muestra en rojo mientras el texto se desplaza. Cuando el modelo corrige una palabra al oír más contexto, la nueva destella con fondo rojo y se apaga en algo más de un segundo. Pasa el puntero por la barra para ver **Copiar**, **Insertar** y **×**. Repetir el atajo o pulsar **Insertar** termina el dictado, procesa el último fragmento e inserta el texto. **Copiar** termina la captura, guarda el texto en el portapapeles y cierra la barra. **×** cancela.
- **Sin indicador**. Activa **Voz a texto → Dictado → Ocultar indicador**. Kitt escribe en el cursor del campo inicial en cuanto una palabra coincide en dos transcripciones sucesivas, incluso si es la última. Al terminar la frase se entrega lo que falte.
- **Destino**. Kitt usa el cursor de escritura. Cuando AT-SPI no expone un campo editable y Shell Bridge está disponible, Kitt usa el teclado virtual al terminar el dictado, incluso con el indicador oculto. Mantén el cursor en el editor. Kitt comprueba la ventana activa y su título, pero no puede distinguir campos dentro de esa ventana. Si cambia la ventana o su título, recupera el texto en **Último dictado**. Sin un destino disponible, el modo automático avisa y no graba. Con el indicador visible, al repetir el atajo se usa la posición actual del cursor en el mismo campo. Si no había campo al empezar, Kitt vuelve a buscarlo al terminar. Si no puede insertar, permite copiar. Si cambia el foco o se mueve el cursor durante la inserción, Kitt detiene el envío. En modo oculto avisa y permite recuperar el texto desde el widget sin abrir la barra. Solo el botón de copia sustituye el portapapeles.

Dictar detiene la lectura en curso. Al revés, si empiezas a leer mientras dictas, Kitt termina el dictado: con el indicador visible inserta el texto en el cursor; en modo oculto solo se detiene. Kitt mantiene hasta dos minutos de audio pendiente en RAM y lo procesa en orden. Si terminas antes de que cargue el modelo, espera a que se procese el audio capturado. Cancelar con × descarta el audio pendiente. En modo oculto, las correcciones tardías se usan para identificar qué palabras faltan, sin modificar lo que ya quedó escrito en el editor.

En **Voz a texto → Dictado** puedes elegir el atajo, el idioma y el micrófono. Si eliges un puerto de la tarjeta de audio, Kitt cambia esa entrada del sistema durante la captura y restaura la anterior si el puerto sigue siendo el mismo. Con **Predeterminado del sistema** se respeta la entrada actual.

En **Indicador** puedes seleccionar el monitor de la barra manual, colocarla arriba o abajo y mostrar u ocultar la onda y el tiempo. En GNOME, las pantallas se muestran con el número y el nombre de Ajustes de pantalla cuando se pueden identificar por conector. El monitor activo sigue al puntero al iniciar la sesión. Los ajustes se aplican al siguiente dictado. El audio y el texto no se añaden al historial de lectura.

### Dictados largos y recuperación

Kitt procesa bloques de hasta unos 12 segundos. La barra dibuja solo el texto reciente. Al crecer cada bloque, las actualizaciones provisionales se espacian de 300 a 750 ms. Copiar e insertar conservan el texto completo.

Con el historial habilitado, Kitt actualiza una misma entrada de **Voz a texto** al confirmar cada bloque. Si la aplicación se interrumpe, allí quedan el texto confirmado y los subtítulos. **×** elimina el borrador al cancelar. **No guardar** desactiva estas escrituras. El audio permanece en memoria.

Si el proceso de inferencia falla, Kitt intenta reiniciarlo una vez en CPU y repetir el bloque pendiente. Si también falla el segundo intento, el audio sin confirmar puede perderse. Para ver los diagnósticos del motor, inicia Kitt con `KITT_DICTATION_DEBUG=1`.

### Procesamiento del dictado

En el widget de **Voz a texto** o en **Voz a texto → Dictado → Transcripción**, activa **Quitar muletillas** para que el modelo omita «eh», «este» y las repeticiones (modo *clean* de Cohere). Desactivada, transcribe palabra por palabra (*verbatim*). Los cambios se aplican al siguiente dictado. El texto siempre se inserta sin tiempos, pero Kitt calcula los tiempos por palabra al cerrar cada tramo. Al terminar, abre el widget y pulsa **Texto** para copiar el último dictado o **SRT** para copiarlo como subtítulos. El botón de idiomas abre la lista **Traducir y copiar a**. Al elegir un idioma, Kitt traduce el dictado en el equipo con el mismo traductor de **Lectura** y lo copia. Si falta el traductor de ese par, lo descarga primero. Si activas **Voz a texto → Dictado → Indicador → Botón para copiar SRT**, la barra muestra un botón más que termina el dictado y copia los subtítulos. Como en [Cohere Transcribe UI](https://github.com/simonw/cohere-transcribe-ui), cada subtítulo contiene hasta siete palabras y se corta al terminar una oración o tras una pausa mayor de 0,8 segundos.

En **Voz a texto → Dictado → Procesamiento**, elige **CPU** (predeterminada), **Automático** (primera GPU Vulkan disponible) o una tarjeta por nombre. El cambio se aplica al próximo dictado. Kitt conserva el UUID de las tarjetas NVIDIA que ya tenían una preferencia guardada. Si la GPU no está disponible o devuelve un error, vuelve a intentarlo en CPU.

El dictado usa [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp) con Cohere Transcribe 2 Nano GGUF Q8_0. La CPU y Vulkan comparten el mismo modelo local. No hace falta instalar Python ni CUDA. El selector consulta los dispositivos Vulkan del sistema, incluso si Kitt eligió un controlador concreto para dibujar la interfaz. Si defines `VK_DRIVER_FILES` antes de arrancar, también se respeta en el dictado.

### Probar cambios sin empaquetar

Ejecuta `just install-app-dev` para instalar y reiniciar Kitt en modo desarrollo. Reutiliza el motor y el modelo de `target/release` y actualiza los auxiliares si cambian sus fuentes. Si todavía no has preparado el modelo, usa `COHERE_MODEL=/ruta/a/los/gguf just install-app-dev` la primera vez. Mantén el directorio del proyecto mientras uses esta instalación.

### Construir el AppImage de dictado

Esta variante x86_64 incluye Phonon, voces, Cohere Nano, los módulos de CPU y Vulkan y parec. Requiere XWayland, GTK 3, AT-SPI, las bibliotecas de PulseAudio y el servidor de audio del escritorio. Para compilar en Arch Linux se necesitan Rust, compilador C/C++, CMake, glslc, cabeceras y cargador de Vulkan, patchelf, pkg-config, curl, squashfs-tools y licencias SPDX. La primera compilación descarga las dependencias del auxiliar. El paquete usa el modelo local sin servidor web.

```sh
export COHERE_MODEL="$PWD/target/models"
mkdir -p "$COHERE_MODEL"
file=cohere-transcribe-2.0-nano-Q8_0.gguf
curl -fL "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/e964315c3683c5c767418452ccce0819f455ac11/$file" -o "$COHERE_MODEL/$file"
just appimage
./target/Kitt-dictado-x86_64.AppImage
```

Se pueden indicar los snapshots de lectura con `PHONON_MODEL` y `PHONON_VOICES`. La receta valida el GGUF con `dictation/nano.sha256`. Para desarrollo, `scripts/build-dictation.sh` prepara los auxiliares junto a `target/release/kitt`. Puedes comprobar las GPU con `target/release/kitt-cohere --list-devices`. El instalador copia la barra, el motor, las bibliotecas y el modelo en `~/.local/libexec/kitt`. En las reinstalaciones enlaza los archivos que no cambiaron. Con `KITT_DICTATION=0` se instala sin dictado. Las pruebas de campo de texto se ejecutan con `scripts/test-dictation.sh` y requieren Xvfb, xdotool y PyGObject.

## Requisitos

- Linux con GNOME Wayland y el portal de atajos globales de GNOME.
- En GNOME, activa **Shell Bridge** (`shell-bridge@wfelipe.com`) y permite a `kitt` usar la extensión para ver el widget de la barra y el indicador flotante. Como alternativa, **AppIndicator** muestra el menú de bandeja. La lectura funciona sin el indicador.
- `wl-clipboard` (`wl-paste`) para leer la selección y `dconf` para guardar los atajos.
- Rust y Cargo con las dependencias del proyecto ya disponibles localmente: la aplicación principal se compila con `cargo build --release --offline`. El auxiliar de dictado se compila aparte.
- Vulkan para la interfaz; en equipos NVIDIA, el controlador y su archivo ICD. El ajuste `vulkan_icd` fija `VK_DRIVER_FILES` antes de iniciar la interfaz, salvo que esa variable ya esté definida. Phonon usa CPU.
- Una salida de audio y una sesión D-Bus.
- `flock` y `setsid` (util-linux). Se recomienda `magick` (ImageMagick) para generar los PNG pequeños y `gtk-update-icon-cache` o `gtk4-update-icon-cache` para actualizar una caché existente. `update-desktop-database` es opcional.

El modelo **Phonon 40m español** y las voces deben estar disponibles en la caché local de Hugging Face. Los ajustes actuales todavía apuntan al entorno `tts-prueba` de desarrollo:

```text
model_dir: /home/projects/ia/tts-prueba/.cache/huggingface/hub/models--gradium--phonon-40m-es/snapshots/e5e052b26e31abd5918ade71d3135e69d51a66f8
voices_dir: /home/projects/ia/tts-prueba/.cache/huggingface/hub/models--gradium--phonon-voices/snapshots/da6c9ec0d47be8df5c87c730a3aa97187f3229c3
```

En otro equipo, cambia `model_dir` y `voices_dir` en `settings.json` por los directorios `snapshots/<revisión>` de tu caché, normalmente en `~/.cache/huggingface/hub/`. `voices_dir` es la raíz del snapshot, que contiene el catálogo y `voices/`. Ajusta también `voice_file` a un `.safetensors` existente dentro de ese catálogo. Estas rutas se editan en el archivo de ajustes; todavía no tienen campos en la ventana. Reinicia después de cambiar las rutas. El instalador no incluye ni descarga el modelo o las voces.

## Instalar

Esta versión sustituye a la anterior y reutiliza sus ajustes, voces e historial. El instalador y **Ajustes → Lanzador** escriben el mismo archivo `~/.local/share/applications/dev.kitt.Kitt.desktop`. Ajustes apunta al ejecutable que tienes abierto. Para instalar el binario desde este repositorio, ejecuta una de estas órdenes.

```sh
just install-app     # equivale a ./install.sh
# Para instalar sin arrancar la aplicación:
./install.sh --no-start
```

La instalación es por usuario y no requiere root. Copia el binario a `~/.local/bin/kitt`, instala los iconos y un lanzador visible **Kitt** con la misma identidad que usa el portal de atajos. Cierra una instancia activa antes de sustituir el binario y arranca la copia instalada. Añade `~/.local/bin` a tu `PATH` para usar las órdenes desde cualquier terminal.

Se respetan `PREFIX` (por defecto `~/.local`), `XDG_DATA_HOME` (por defecto `~/.local/share`) y `XDG_CONFIG_HOME` (por defecto `~/.config`). Usa rutas absolutas. `PREFIX` cambia el destino del binario; los datos siguen las rutas XDG:

```sh
PREFIX=/ruta/local XDG_DATA_HOME=/ruta/datos XDG_CONFIG_HOME=/ruta/config ./install.sh --no-start
```

Para desinstalar, usa las mismas variables:

```sh
just uninstall-app   # equivale a ./uninstall.sh
# También borra los datos, tras escribir BORRAR en la confirmación:
./uninstall.sh --purge
```

Sin `--purge` se conservan audios, voces, historial y ajustes. La desinstalación retira el autoarranque solo si lo gestiona Kitt y el lanzador solo si pertenece a la instalación o a la identidad creada por la app. Conserva el repositorio para ejecutar estos scripts.

## Uso

1. Arranca **Kitt** desde el menú de aplicaciones o ejecuta `kitt app`.
2. Selecciona texto y pulsa **Ctrl+Alt+L**. La primera vez, GNOME puede pedir que concedas el atajo. Pulsa de nuevo para detener.
3. En el icono de Kitt, un clic izquierdo lee el texto seleccionado, pausa la lectura o la reanuda. Un doble clic izquierdo detiene la lectura. Con Shell Bridge, el clic derecho abre o cierra el widget. En otras bandejas, elige «Abrir widget» en el menú contextual. Desde la bandeja puedes leer la última grabación, abrir los audios, pausar o reanudar, detener, abrir la configuración y cerrar la app.
4. El indicador muestra la actividad: pasa el ratón y pulsa el centro para pausar o reanudar; arrástralo hacia el borde de la pantalla para detener.
5. La ventana reúne General, Voces, Phonon, Lectura, Historial, Indicador y Ajustes. Permite grabar los atajos de lectura y siguiente favorita, elegir voces y favoritas, subir voces propias, configurar el indicador, probar el normalizador y gestionar las lecturas guardadas. En **Voz a texto → Historial** están los dictados guardados en `~/.local/share/kitt/dictados`, con búsqueda y botones para copiar el texto o el SRT. Se conservan según el plazo elegido en esa página, una semana por defecto. Cada grupo empieza con **Cómo funciona**, una página con los pasos y los modelos que usa, explicada sin términos técnicos.

Los ajustes se aplican sin reiniciar, excepto los que lo indican, como los hilos. Puedes activar el autoarranque desde General. El idioma de la interfaz se puede cambiar entre español, inglés, chino, hindi y francés. El normalizador y el modelo de voz son para español: cambiar el idioma de la interfaz no cambia la lengua de síntesis.

## Línea de comandos

Consulta `kitt --help` y `kitt --version`.

| Orden | Acción |
| --- | --- |
| `kitt app` | Arranca el servicio; si ya corre, abre su ventana. |
| `kitt abrir` | Abre la configuración de una instancia activa. |
| `kitt leer` | Lee la selección o detiene la lectura actual. |
| `kitt parar` | Detiene la lectura. |
| `kitt pausa` | Pausa o reanuda. |
| `kitt ultima` | Reproduce la última lectura guardada. |
| `kitt reproducir <id>` | Reproduce una lectura del historial por su identificador. |
| `kitt estado` | Muestra el estado del motor. |
| `kitt siguiente-voz` | Pasa a la siguiente voz favorita. |
| `kitt traducir "texto" [--a es]` | Traduce con los modelos locales. El idioma de salida predeterminado es español. |
| `kitt widget` | Alterna el widget de la barra (orden interna). |
| `kitt salir` | Cierra la app. |
| `kitt normalizar "texto" [--con plane\|ptts\|ninguno]` | Normaliza sin cargar el modelo; sin texto, lee stdin. |

El lanzador usa `app`: permite arrancar sin una instancia previa y abrir la ventana cuando ya hay una activa.

## Datos y configuración

Dentro de `$XDG_DATA_HOME/kitt` (por defecto `~/.local/share/kitt`):

- `settings.json`: ajustes, incluidas rutas del modelo, voces y controlador Vulkan.
- `audios/`: WAV, texto y metadatos JSON de cada lectura. El historial permite configurar su retención.
- `voces/`: voces propias.
- `logs/kitt.log`: registro para diagnóstico.

Las preferencias de interfaz se guardan en `$XDG_CONFIG_HOME/dev.kitt.Kitt/prefs.json`. La purga también elimina ese archivo. El autoarranque gestionado está en `$XDG_CONFIG_HOME/autostart/kitt.desktop`. `$XDG_CONFIG_HOME/kitt` se conserva al desinstalar y se elimina con `--purge`, aunque los ajustes actuales viven en la carpeta de datos. El socket y el candado están en `$XDG_RUNTIME_DIR`; si falta, se usa la carpeta de datos.

## Solución de problemas

- **El atajo no responde:** revisa GNOME → Configuración → Teclado → Atajos de aplicaciones. Comprueba el atajo concedido a Kitt y que `dconf` esté disponible.
- **El icono no aparece:** comprueba que Shell Bridge o AppIndicator esté habilitada. Cierra sesión y vuelve a entrar para que GNOME Shell vea los iconos instalados.
- **No hay indicador:** revisa el permiso de `kitt` en Shell Bridge y elige Arriba o Abajo en Indicador. La lectura puede seguir funcionando sin indicador.
- **No lee la selección:** comprueba `wl-paste --primary` en la misma sesión Wayland.
- **Falla el modelo o una voz:** revisa `model_dir`, `voices_dir`, `voice_file` y el registro. El instalador no corrige las rutas de `tts-prueba`.
- **No abre la interfaz con NVIDIA:** comprueba `vulkan_icd` y si `VK_DRIVER_FILES` ya está definida; una variable existente tiene prioridad.

## Desarrollo

Usa Rust con soporte para la edición 2024 y `just`. Las recetas de compilación necesitan la caché local de Cargo.

```sh
just dev app        # ejecuta en modo de desarrollo
just run app        # ejecuta en release
just build          # genera target/release/kitt
just fmt
just check          # compilación, Clippy y pruebas en release sin red
cargo clippy --release --offline --all-targets -- -D warnings
python3 tests/install_scripts.py
```

La prueba de instalación usa rutas temporales y omite el arranque gráfico. Usa `just install-app` para integrar Kitt en el escritorio. Las recetas heredadas `just install` y `just uninstall` solo gestionan el binario de Cargo.

## Base

Consulta los cambios pendientes con `just base-status`. Lee el CHANGELOG de `plane-rust-base` y usa `just base-update` para integrarlos. Más detalles en [docs/BASE.md](docs/BASE.md).

## Licencias

El código propio del proyecto se distribuye con licencia **MIT**, © 2026 Felipe Uribe; véase [LICENSE](LICENSE). Las partes basadas en [Hex](https://github.com/anomalyco/hex) también son MIT y conservan la atribución en el código y en [LICENSE-HEX](LICENSE-HEX).

El modelo **Phonon 40m** tiene licencia **CC BY-NC 4.0: uso no comercial**. La licencia MIT del código no cambia esa restricción. Las voces de Gradium tienen sus propios términos; revisa los correspondientes a cada voz. Para crear una voz propia, visita [Gradium Studio](https://studio.gradium.ai/voices/clone), descárgala y usa «Subir voz…» en Kitt.
