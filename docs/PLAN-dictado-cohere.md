# Dictado local con Cohere en Kitt

Propuesta para GNOME Wayland en Linux x86_64. El AppImage debe poder dictar desde el primer arranque sin red, Python instalado, servidor externo ni acceso a /home/projects/cohere.

## Experiencia

1. La persona coloca el cursor de escritura en un campo y pulsa un atajo global configurable. Probar Super+Alt+D si está libre. Guardar el destino antes de mostrar la barra. Pausar la lectura de Phonon para evitar que el micrófono la transcriba.
2. Mostrar en el monitor activo una barra oscura, redondeada y sin foco. A la izquierda, un círculo con una onda calculada a partir del nivel real del micrófono. En el centro, la última línea del dictado, con la parte provisional en gris y la confirmada en blanco. A la derecha, un botón circular ↓ con etiqueta accesible «Insertar». Conservar el texto completo aunque la barra solo muestre el final.
3. **Manual, por defecto.** El segundo atajo detiene la captura e inserta el texto tras procesar el último fragmento. Pulsar Insertar durante o después de grabar procesa el último audio, pega todo una sola vez y cierra. Permitir expandir para leer el texto completo.
4. **Automático.** Mostrar cada hipótesis en la barra y enviar al cursor solo los fragmentos estables mientras se habla. Cambiar el botón a «Finalizar». Al finalizar, enviar únicamente lo pendiente. Cancelar descarta lo pendiente y respeta lo ya escrito. Nunca pulsar Enter.
5. Ofrecer cancelar desde la barra y desde un atajo de sesión. Indicar preparación, escucha, silencio, procesamiento, destino perdido y error. Si falla la inserción, conservar el texto pendiente y ofrecer Copiar. No guardar audio ni dictado en el historial por defecto.

## Implementación por entregas

### 1. (Validación parcial) Probar los dos riesgos antes de integrar la interfaz

- **Motor.** Usar /home/projects/cohere/iniciar-cpu.sh y ui/server.py como referencia de calidad con Nano 450M en español. Fijar una revisión de [cohere_transcribe_rs](https://github.com/second-state/cohere_transcribe_rs) y probar su backend Linux CPU con libtorch en el equipo objetivo. Verificar formato de pesos, tokenizador, marcas de palabra y entrada PCM. Comparar las mismas grabaciones cortas y largas con el servidor local. Medir carga fría, RAM, tiempo por ventana y retraso bajo dictado continuo. Si Rust falla, evaluar un proceso Python CPU autocontenido y medir su tamaño antes de elegirlo.
- **Destino.** Probar en una aplicación GTK, navegador y editor Electron que mostrar la barra y pulsar ↓ preserven el foco. Evaluar AT-SPI para identificar campo, posición y protección de contraseña, y Shell Bridge para detectar cambio de ventana. Comprobar qué señales expone cada aplicación. Si no se puede validar el destino, desactivar la escritura automática y ofrecer copia manual. Bloquear la inserción en campos protegidos.

### 2. (Implementada) Crear una sesión de dictado aislada

- Añadir src/kitt/dictation/ y conectar service.rs, shortcuts.rs y settings.rs. Configurar atajo, modo, idioma y micrófono. Mantener intactos los ajustes existentes. Impedir sesiones simultáneas.
- Lanzar un proceso auxiliar Rust con el modelo cargado una vez por sesión y comunicación por tuberías privadas. Separar captura, inferencia e interfaz. Cerrar el micrófono al detener, cancelar o perder el proceso. Descartar eventos de sesiones anteriores.
- Capturar por PipeWire o PulseAudio y convertir a PCM mono de 16 kHz. Enviar nivel suavizado al indicador independientemente de la inferencia. Usar una cola acotada y sustituir parciales atrasados sin perder audio ni resultados finales.
- Partir del algoritmo de [cohere-transcribe-ui](https://github.com/simonw/cohere-transcribe-ui) observado en la copia local. Conservar 500 ms previos al habla, probar parciales cada 300 ms y cerrar tras 1 s de silencio. Para habla continua, probar confirmación anticipada del prefijo coincidente entre hipótesis sucesivas con margen de dos palabras. A los 20 s cortar en límite de palabra conservando 2 s de contexto. Ajustar con mediciones. Si las hipótesis divergen, esperar al cierre de frase.
- Registrar por sesión el intervalo de audio confirmado y el último fragmento entregado. Reconciliar solapamientos por marcas temporales, respetando repeticiones reales, espacios, tildes y puntuación. Al detener, vaciar el audio restante incluso sin silencio final.

### 3. (Probado en GTK) Entregar primero el modo manual

- Reutilizar src/hud/{model,draw,waves,interaction,window}.rs y el posicionamiento de shell_bridge.rs. Separar la onda del micrófono de la salida de lectura. Probar escalado y varios monitores. Si el indicador no se puede mostrar, avisar sin iniciar una grabación invisible.
- Ampliar clipboard.rs y keyboard.rs. Probar pegado mediante uinput tras soltar los modificadores y revalidar el destino. Restaurar el portapapeles solo tras la lectura y si Kitt aún conserva la propiedad. Si no se puede preservar el contenido, ofrecer copia explícita. Evitar doble envío ante clics repetidos o resultado incierto.

### 4. (Probado en GTK) Habilitar el modo automático por compatibilidad

Preferir inserción directa mediante AT-SPI EditableText cuando funcione y verificar el avance del cursor. Si cambia el campo, la selección o la posición esperada, suspender la entrega y conservar el resto para revisión. No redirigir el dictado a otra ventana. Si solo se dispone de pegado sin confirmación fiable, mantener el modo manual. Probar cancelación durante inferencia, edición simultánea y cambios de foco dentro de la misma ventana.

### 5. (Imagen generada y extraída) Construir y comprobar el AppImage

- Añadir una receta en justfile y un script de empaquetado. Reutilizar la resolución de APPDIR de src/kitt/paths.rs. Incluir el auxiliar en usr/libexec/kitt/, sus bibliotecas CPU privadas y el modelo en usr/share/kitt/cohere/. Aislar las bibliotecas del auxiliar para evitar conflictos con GPUI y Phonon.
- Fijar revisión y sumas de verificación. Materializar los enlaces del snapshot local y validar todos los archivos requeridos por el motor. No copiar la caché completa ni el entorno virtual de desarrollo. Incluir licencias y avisos del [modelo Nano](https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano), motor y dependencias. Medir el incremento real de tamaño.
- Probar el AppImage en un usuario limpio sin red, caché de Hugging Face ni rutas de desarrollo. Repetir tras moverlo y reiniciarlo. Documentar requisitos del escritorio, permisos de micrófono y uinput, y disponibilidad de Shell Bridge. Verificar que lectura, bandeja y atajos anteriores sigan funcionando.

## Criterios de aceptación

- La onda responde al micrófono incluso mientras el motor procesa. En silencio no se inserta texto.
- En caliente, objetivo inicial de primer parcial en menos de 1 s y entrega estable en menos de 2 s tras una pausa, medidos en p95 en el equipo objetivo. Registrar también arranque frío y retraso durante 60 s sin pausas.
- En ambos modos, probar «sí, sí», números, tildes, frases entre ventanas de audio y parada a mitad de frase. Ningún fragmento se entrega dos veces ni se pierde el último por detener sin pausa.
- Al cambiar de destino, denegar permisos o cerrar el auxiliar, no se escribe en otro campo ni queda el micrófono abierto tras cancelar. Verificar que el portapapeles del usuario se conserva.
- Publicar una matriz por aplicación con inserción manual, automática y copia de respaldo. Aprobar el modo automático únicamente donde se haya verificado el destino y la entrega.

## Registro de implementación

- [x] Etapa 1. Compilar cohere-transcribe-rs 2.0.1 y libtorch CPU 2.7.0 en x86_64. Cargar el snapshot local bb5db01 de Nano y reconocer sample2.wav en inglés.
- [x] Etapa 2. Auxiliar Rust con entrada PCM, nivel, detección por energía, parciales, finales y cola acotada. Pruebas de silencio y pausa.
- [ ] Comparar con Python en español y medir latencia p95. Validar cortes largos. Un ensayo con corte a 6 s introdujo un «We» adicional en sample1. Se mantiene el límite previsto de 20 s.
- [x] Etapa 2. Registrar dictar en el portal y dconf, añadir la orden kitt dictar y los ajustes de idioma, dispositivo, modo y atajo. Un solo proceso de barra por servicio.
- [x] Reconocer la muestra es_419-1664 en español. El resultado final coincide con la referencia de Transformers incluida en tests/samples.json del modelo.
- [x] Etapa 3. Barra GTK aislada, captura con parec, onda RMS, texto provisional y final, detención y copia explícita. Probada en Xvfb con audio español simulado. La ventana usa XWayland para pedir que no se active, sin modificar el HUD de lectura.
- [x] Etapas 3 y 4. Insertar por AT-SPI con comprobación del campo y el cursor. En automático se entregan prefijos estables y finales. Sin campo verificable, solo se ofrece copiar. Se conserva el portapapeles salvo petición explícita de copia.
- [x] Xvfb y GtkEntry. Inserción manual, automática con dos frases y bloqueo al desplazar el cursor. Repetir con scripts/test-dictation.sh.
- [ ] Verificar en GNOME Wayland con micrófono físico, navegador y Electron. La validación de compatibilidad sigue abierta.
- [x] Etapa 5. Generar AppImage x86_64 con Nano, libtorch CPU, auxiliares, Phonon y voces. Verificar los ocho archivos de Nano con SHA-256. Extraer la imagen, ejecutar AppRun --help y transcribir la muestra española con el motor y los pesos extraídos en un entorno de variables vacío.
- [ ] Validar el montaje FUSE y el escritorio completo en otro equipo sin cachés. Revisar avisos de redistribución antes de publicar.
- [x] Voz a texto → Dictado. Cambiar el atajo, detectar conflictos con lectura y voz favorita, copiar la orden y activar la inserción automática. Traducir estos controles a los cinco idiomas de Kitt.
- [x] Etapa 4. Comparar dos hipótesis y entregar las palabras estables sin reservar las dos últimas. Ante una corrección tardía, alinear el prefijo entregado y continuar con las palabras nuevas. Una reproducción de es_419-1664 a velocidad real produjo 13 fragmentos cuya concatenación coincidió con el texto de referencia.
- [x] Prueba integral con los auxiliares extraídos de la imagen final en Xvfb. Sustituir únicamente la fuente del micrófono por el WAV de es_419-1664 a velocidad real. GtkEntry recibió 15 inserciones incrementales. Cada valor conservó el anterior y el resultado coincidió con la referencia del modelo.
- [ ] Completar la revisión expandida de textos largos y el atajo de cancelación. La versión inicial permite revisar al pasar el puntero por el texto y cancelar con ×.
- [x] Unificar la barra de dictado con el widget de lectura. Usar el acento y la fuente guardados en Kitt, incluir Inter en el AppImage y mostrar tiempo, modo y onda de audio. Verificar en Xvfb la nueva posición del botón y los modos manual y automático.

- [x] Separar Texto a voz y Voz a texto en la barra lateral. Añadir selección de micrófono, idioma, posición, onda y temporizador al panel de dictado. Verificado en Xvfb el indicador arriba con onda y temporizador ocultos.

### Ajustes de la prueba de escritorio

- [x] Enumerar los puertos de entrada y permitir elegir la pantalla del indicador manual.
- [x] Implementar la barra de una línea con cinco barras y controles al pasar el puntero.
- [x] Añadir el icono de bandeja con fondo rojo y el modo automático sin barra durante la captura.
- [x] Ampliar la búsqueda del campo editable y comprobar el avance del cursor.
- [ ] Probar con `just install-app-dev` los dos monitores, Mic frente y Mic atrás, la restauración del puerto, la bandeja y la inserción en el editor de uso diario.
- [ ] Ejecutar las pruebas actualizadas y generar el AppImage tras validar los cambios.

### Segunda revisión del indicador

- [x] Suavizar el nivel visual y limitar el ancho centrado entre 160 y 480 píxeles.
- [x] Separar Copiar e Insertar y finalizar con inserción al repetir el atajo.
- [x] Renombrar la opción a Ocultar indicador y confirmar la última palabra estable sin esperar palabras adicionales.
- [ ] Validar en desarrollo la onda, el ancho máximo, el segundo atajo, la copia y el cierre de frases cortas.

### Bandeja y pantallas

- [x] Distinguir carga con fondo amarillo intermitente, captura en rojo y reposo sin fondo.
- [x] Usar los nombres y el orden de GNOME. Verificar con GDK la correspondencia de HDMI-2 con el Dell de 24″ y DP-4 con el de 27″.
- [ ] Validar el parpadeo y la selección en la interfaz de desarrollo.

### Widget de Voz a texto y crecimiento de la barra

- [x] Animar el crecimiento de la barra centrada en 200 ms sin redimensionar la ventana. Reservar 77 píxeles adicionales para las acciones.
- [x] Usar copy-01.svg y transferir el texto al proceso principal para cerrar la barra al copiar.
- [x] Abrir el widget de dictado desde la bandeja, mostrar el último texto en memoria y ofrecer copia completa, micrófono y ajustes.
- [ ] Validar con `just install-app-dev` el foco al iniciar desde el widget, el portapapeles tras cerrar la barra y la transición al dictar textos largos.

### Procesamiento y texto provisional

- [x] Añadir el selector CPU, Automático y GPU NVIDIA por UUID. Mantener la CPU como valor inicial y respaldo.
- [x] Añadir la plantilla de transcripción al manifiesto y probar el auxiliar CUDA con la muestra española en las RTX 5070 Ti y 5060 Ti, con español explícito y detección automática.
- [x] Conectar el clic derecho de Shell Bridge al widget y ofrecer la opción en el menú de bandeja estándar.
- [x] Resaltar en rojo la última palabra provisional y animar el desplazamiento con margen derecho.
- [ ] Comprobar en la instalación de desarrollo el selector, la captura con cada dispositivo, el clic derecho y el desplazamiento del texto.

### Continuidad durante la carga y el dictado oculto

- [x] Empezar a capturar antes de cargar el modelo y conservar hasta 120 segundos de audio en memoria. Procesar la cola al detener, incluso antes de recibir la señal de disponibilidad.
- [x] Mostrar una animación de carga en la barra visible y mantener el aviso amarillo de bandeja hasta recibir audio y completar la carga.
- [x] Evitar que una revisión de palabras detenga la captura o abra la barra oculta. Mantener la comprobación del campo y recuperar el dictado desde el widget si se pierde el destino.
- [ ] Probar con CPU y CUDA al hablar desde el comienzo, al detener durante la carga y al dictar más de 40 segundos seguidos. Verificar los límites de bloque y el cambio de foco en el editor.

### Formato del último dictado

- [x] Guardar Verbatim o Clean y la opción de marcas por palabra para la próxima sesión de CPU o CUDA.
- [x] Conservar los tiempos desde el inicio de la captura y ofrecer copia de texto o SRT en el widget.
- [ ] Probar ambos motores con pausas y más de 20 segundos de voz. Confirmar que al terminar un nuevo dictado sin marcas desaparece SRT y sigue disponible Texto.

### Opciones del widget con nombres claros

- [x] Mostrar las tres opciones como filas con título, explicación e interruptor: Escribir mientras hablas, Quitar muletillas y Tiempos para subtítulos. Repetir las dos últimas en Ajustes → Dictado → Transcripción.
- [x] Reintentar la ubicación del widget durante unos 2,4 s para que la primera apertura tras un rato sin uso quede bajo el ícono.
- [ ] Comprobar en GNOME la primera apertura tras varios minutos sin uso y el texto de las filas en los cinco idiomas.
