# Kitt

Lectura en voz alta y dictado locales para GNOME. Kitt lee el texto seleccionado con [Phonon](https://huggingface.co/gradium/phonon-40m-es) y transcribe lo que dices con Cohere Transcribe 2 Nano mediante [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp). Todo ocurre en tu equipo: no envía audio ni texto a ningún servidor.

Está escrito en Rust con [GPUI](https://www.gpui.rs/) y funciona en segundo plano, con bandeja, atajos globales, un indicador flotante e historial.

## Kitt en acción

En 43 segundos, mira cómo Kitt escribe lo que dictas, lee una selección en voz alta y te permite cambiar la voz y el indicador flotante.

**[▶ Ver en español](demo/Kitt-ES.mp4) · [▶ Watch in English](demo/Kitt-EN.mp4)**
Both videos show the Spanish interface and a Spanish voice sample. The English version includes English on-screen instructions.

| Widget de dictado | Controles de lectura |
| :---: | :---: |
| ![Último dictado con opciones para copiar texto y subtítulos SRT](demo/capturas/03-dictado.png) | ![Lectura en curso con controles de voz, velocidad y pausa](demo/capturas/05-lectura.png) |

<details>
<summary>Ver el dictado en vivo, el editor y la configuración</summary>

### Del dictado a la lectura

El indicador muestra las palabras mientras hablas.

![Indicador flotante con el tiempo de grabación y la transcripción parcial](demo/capturas/01-dictado.png)

| Texto insertado al terminar el dictado | Párrafo seleccionado para escuchar |
| :---: | :---: |
| ![Texto del dictado en el editor](demo/capturas/02-dictado.png) | ![Selección de texto para leer en voz alta](demo/capturas/04-lectura.png) |

### Voces y apariencia

![Catálogo de voces con filtros y favoritos](demo/capturas/06-voces.png)

![Vista previa del indicador con opciones de estilo, tamaño y color](demo/capturas/07-indicador.png)

![Ajustes de tamaño del texto, escala de la interfaz y color de acento](demo/capturas/08-ajustes.png)

</details>

[Descargar las ocho capturas en PNG (ZIP)](demo/Capturas.zip)

## Qué hace

- **Leer la selección.** Selecciona texto en cualquier aplicación y pulsa **Ctrl+Alt+L**. Kitt normaliza cifras, fechas, siglas y correos para que suenen naturales en español.
- **Dictar.** Pulsa **Super+Alt+D**, habla y repite el atajo: el texto se escribe donde está el cursor, con tildes y signos.
- **Varias voces.** Elige voces, marca favoritas y cambia entre ellas con un atajo. Puedes subir voces propias creadas en [Gradium Studio](https://studio.gradium.ai/voices/clone).
- **Traducir.** Traduce el texto antes de leerlo, o el dictado antes de copiarlo, con modelos locales.
- **Subtítulos.** Copia el último dictado como texto o como SRT.
- **Historial.** Guarda las lecturas y los dictados, con búsqueda y retención configurable.
- **CPU o GPU.** El dictado usa la CPU o cualquier GPU con Vulkan, sin Python ni CUDA.

La interfaz está en español, inglés, chino, hindi y francés. La síntesis y el normalizador son para español.

## Requisitos

- Linux x86_64 con GNOME en Wayland y el portal de atajos globales.
- XWayland, GTK 3, AT-SPI y PulseAudio o PipeWire (con `pipewire-pulse`).
- `wl-clipboard` (`wl-paste`) y `dconf`.
- Recomendada: la extensión [Shell Bridge](https://github.com/wfpaisa/shell-bridge) (`shell-bridge@wfelipe.com`). Con ella aparecen el widget de la barra y el indicador flotante, y Kitt puede pegar el dictado. Sin ella, AppIndicator muestra el menú de bandeja y la lectura sigue funcionando.
- Optional: [GnomeKit](https://github.com/wfpaisa/GnomeKit). When it runs, Kitt uses it for the top bar icons, the widget, the HUD, the dictation focus check and notices, and keeps Shell Bridge for the rest. See [docs/GNOMEKIT.md](docs/GNOMEKIT.md).

## Instalar

Descarga `Kitt-x86_64.AppImage` de la [última versión](https://github.com/wfpaisa/kitt/releases/latest). Trae Phonon, las voces, Cohere Nano y los módulos de CPU y Vulkan, así que funciona sin conexión desde el primer arranque.

```sh
chmod +x Kitt-x86_64.AppImage
./Kitt-x86_64.AppImage app
```

Desde **Ajustes → Lanzador** puedes crear la entrada **Kitt** del menú de aplicaciones, y desde **General** activar el autoarranque. Si falta Shell Bridge, Kitt ofrece instalarla; después permite a `kitt` usarla en sus ajustes.

## Uso

1. Arranca **Kitt** desde el menú de aplicaciones o con `kitt app`.
2. Selecciona texto y pulsa **Ctrl+Alt+L**. La primera vez GNOME pide permiso para el atajo. Pulsa de nuevo para detener.
3. En el ícono de la bandeja, un clic lee la selección, la pausa o la reanuda, y un doble clic la detiene. Con Shell Bridge, el clic derecho abre el widget; en otras bandejas, elige «Abrir widget» en el menú.
4. Sobre el indicador, pulsa el centro para pausar o arrástralo hacia el borde de la pantalla para detener.
5. La ventana reúne General, Voces, Phonon, Lectura, Historial, Indicador, Voz a texto y Ajustes. Cada grupo empieza con **Cómo funciona**, que explica los pasos y los modelos sin términos técnicos.

Los ajustes se aplican sin reiniciar, salvo los que lo indican.

### Dictado

Pon el cursor en un campo editable y pulsa **Super+Alt+D**, o haz clic en el ícono de **Voz a texto** de la bandeja. Mientras carga el modelo, el fondo de la barra parpadea en naranja; cuando pasa a rojo, ya está transcribiendo. La captura empieza en cuanto se abre el micrófono, así que no se pierde lo que dices mientras carga.

- **Con indicador.** La barra muestra el texto mientras hablas. Al pasar el puntero aparecen **Copiar**, **Insertar** y **×**. Repetir el atajo o pulsar **Insertar** termina y escribe el texto en el cursor. **Copiar** lo deja en el portapapeles. **×** cancela.
- **Sin indicador.** Activa **Voz a texto → Dictado → Ocultar indicador**. Kitt escribe cada palabra en cuanto la confirma.
- **Destino.** Kitt escribe en el campo donde empezaste. Si cambias de ventana, no escribe en otro sitio: recupera el texto en el widget, en **Último dictado**.

El modelo queda cargado entre dictados, así que solo el primero espera. Se libera tras 15 minutos sin dictar.

En **Voz a texto → Dictado** eliges el atajo, el idioma, el micrófono y el procesador: **CPU** (predeterminado), **Automático** (primera GPU Vulkan) o una tarjeta concreta. Si la GPU falla, Kitt repite en CPU. **Quitar muletillas** omite «eh», «este» y las repeticiones.

Al terminar, el widget de **Voz a texto** copia el dictado como texto o como SRT, o lo traduce y lo copia. Los dictados se guardan en **Voz a texto → Historial** si el historial está activo. Si Kitt se cierra a mitad de un dictado largo, allí queda lo que ya había confirmado.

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
| `kitt reproducir <id>` | Reproduce una lectura del historial. |
| `kitt estado` | Muestra el estado del motor. |
| `kitt siguiente-voz` | Pasa a la siguiente voz favorita. |
| `kitt traducir "texto" [--a es]` | Traduce con los modelos locales. |
| `kitt normalizar "texto" [--con plane\|ptts\|ninguno]` | Normaliza sin cargar el modelo; sin texto, lee stdin. |
| `kitt widget` | Alterna el widget de la barra. |
| `kitt salir` | Cierra la app. |

## Datos y configuración

En `$XDG_DATA_HOME/kitt` (por defecto `~/.local/share/kitt`):

- `settings.json`: ajustes, incluidas las rutas del modelo y las voces.
- `audios/`: WAV, texto y metadatos de cada lectura.
- `dictados/`: historial de dictados.
- `voces/`: voces propias.
- `logs/kitt.log`: registro para diagnóstico.

Las preferencias de la interfaz están en `$XDG_CONFIG_HOME/dev.kitt.Kitt/prefs.json`.

## Solución de problemas

- **El atajo no responde:** revisa GNOME → Configuración → Teclado → Atajos de aplicaciones.
- **No hay ícono ni indicador:** activa Shell Bridge o AppIndicator y comprueba que `kitt` tenga permiso en Shell Bridge. Si acabas de instalar, cierra sesión y vuelve a entrar.
- **No lee la selección:** comprueba `wl-paste --primary` en la misma sesión.
- **El dictado no escribe:** el campo debe aceptar texto y seguir enfocado. Si no se pudo escribir, el texto queda en el widget.
- **Diagnóstico del dictado:** arranca Kitt con `KITT_DICTATION_DEBUG=1`. Con `KITT_DICTATION_SHARED=0` cada dictado carga su propio modelo.
- **No abre la interfaz con NVIDIA:** revisa `vulkan_icd` en los ajustes o define `VK_DRIVER_FILES`.

Estadísticas de disco, RAM y VRAM: [docs/ESTADISTICAS.md](docs/ESTADISTICAS.md) ([English](docs/STATS.md)).

## Compilar desde el código

Necesitas Rust (edición 2024), `just`, un compilador C/C++, CMake, glslc, las cabeceras y el cargador de Vulkan, patchelf, pkg-config, curl, squashfs-tools y las licencias SPDX (`/usr/share/licenses/spdx`). La aplicación se compila con `--offline`, así que descarga antes las dependencias con `cargo fetch`.

### AppImage

Descarga el modelo de Cohere y los de Phonon, y genera el paquete:

```sh
export COHERE_MODEL="$PWD/target/models"
mkdir -p "$COHERE_MODEL"
file=cohere-transcribe-2.0-nano-Q8_0.gguf
curl -fL "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/e964315c3683c5c767418452ccce0819f455ac11/$file" -o "$COHERE_MODEL/$file"
hf download gradium/phonon-40m-es --revision e5e052b26e31abd5918ade71d3135e69d51a66f8
hf download gradium/phonon-voices --revision da6c9ec0d47be8df5c87c730a3aa97187f3229c3
just appimage
```

El resultado queda en `target/Kitt-dictado-x86_64.AppImage`. La receta comprueba el GGUF con `dictation/nano.sha256`. Phonon se busca en `~/.cache/huggingface/hub`; cambia la caché con `PHONON_HUB` o indica snapshots concretos con `PHONON_MODEL` y `PHONON_VOICES`.

### Instalación local

`just install-app` (o `./install.sh`) copia el binario a `~/.local/bin/kitt`, el motor de dictado a `~/.local/libexec/kitt`, los íconos y el lanzador. Es por usuario y no pide root. Respeta `PREFIX`, `XDG_DATA_HOME` y `XDG_CONFIG_HOME`. Con `KITT_DICTATION=0` instala sin dictado y con `--no-start` no arranca la aplicación.

Fuera del AppImage, Kitt busca Phonon y las voces en las rutas de `model_dir` y `voices_dir` de `settings.json`. Apúntalas a los directorios `snapshots/<revisión>` de tu caché de Hugging Face y ajusta `voice_file` a un `.safetensors` de ese catálogo.

Para desinstalar, `just uninstall-app` (o `./uninstall.sh`). Con `--purge` también borra audios, voces, historial y ajustes, tras escribir BORRAR.

### Desarrollo

```sh
just dev app          # ejecuta en modo desarrollo
just quick            # clippy y pruebas en modo dev
just check            # compilación, clippy y pruebas en release
just install-app-dev  # instala y reinicia el binario de desarrollo
python3 tests/install_scripts.py
scripts/test-dictation.sh   # requiere Xvfb, xdotool y PyGObject
```

Kitt nace de [plane-rust-base](https://github.com/wfpaisa/plane-rust-base). `just base-status` y `just base-update` integran sus cambios; más detalles en [docs/BASE.md](docs/BASE.md).

## Licencias

El código de Kitt tiene licencia **MIT**, © 2026 Felipe Uribe; véase [LICENSE](LICENSE). Las partes basadas en [Hex](https://github.com/anomalyco/hex) también son MIT y conservan su aviso en el código y en [LICENSE-HEX](LICENSE-HEX).

El AppImage incluye componentes con licencias propias:

- **Phonon 40m**: CC BY-NC 4.0, solo uso no comercial. La licencia MIT del código no cambia esa restricción.
- **Voces de Gradium**: cada voz tiene sus propios términos.
- **Cohere Transcribe 2 Nano**: Apache-2.0.
- **transcribe.cpp** y sus dependencias: las licencias van dentro del paquete, en `usr/share/kitt/licenses`.
- **Inter** e **IBM Plex Mono**: SIL Open Font License.
