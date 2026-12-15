# Prueba de transcribe.cpp para el dictado

[Resultados de la prueba local del 15 de diciembre de 2026](RESULTADOS-transcribe-cpp.md)

Este documento resume qué vamos a medir antes de decidir si el dictado deja
LibTorch y el Python de CUDA por [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp)
con Vulkan. La prueba se hace fuera de este repositorio y no cambia Kitt.

## Por qué

Hoy el dictado usa LibTorch en CPU y un Python con PyTorch para CUDA. Solo
funciona en NVIDIA, y el entorno Python se instala aparte. transcribe.cpp
ejecuta Cohere Transcribe 2 Nano con GGML, con licencia MIT, en CPU, Vulkan,
CUDA, Metal o ROCm. Vulkan cubre NVIDIA, AMD e Intel con el driver del sistema.

| | Hoy (medido en este equipo) | transcribe.cpp (cifras del proyecto) |
|---|---|---|
| GPU | Solo NVIDIA, venv CUDA aparte de 5,5 GB | Vulkan en cualquier GPU |
| Bibliotecas del motor | LibTorch y libgomp, 428 MB | ~22 MB comprimido (CPU + Vulkan) |
| Modelo | safetensors, 874 MB | GGUF Q8_0 528 MB, Q4_K_M 335 MB |
| RAM dictando en CPU | hasta 3,5 GB | 0,65–0,97 GB (Q8_0) |
| RAM dictando en GPU | hasta 3,0 GB | ~90–290 MB |
| VRAM | hasta 1,5 GB | ~590 MB (Q8_0) |
| AppImage | 1,0 GB | ~550 MB estimado |

Las cifras del proyecto vienen de un Apple M1 y de un Ryzen 4750U. En este
equipo están sin medir.

## Qué tiene que responder la prueba

1. **Velocidad en Vulkan frente a CUDA.** Kitt vuelve a transcribir el tramo
   abierto cada 0,3 s para mostrar el texto parcial. Cada pasada tiene que
   tardar bastante menos que eso con tramos de hasta 30 s. La interfaz de
   Cohere en Python marca hoy unos 0,14 s por pasada en la 5070 Ti.
2. **Memoria.** RAM pico y VRAM al cargar y al dictar, para comparar con
   `docs/ESTADISTICAS.md`.
3. **Calidad.** Texto en español de Q8_0 y de Q4_K_M frente al motor actual
   con el mismo audio.
4. **Marcas de tiempo por palabra.** El SRT del historial depende de ellas. El
   proyecto recomienda Q8_0 o más para que sean fiables.
5. **Respaldo a CPU.** Si el paquete CPU + Vulkan cae solo a CPU cuando no hay
   Vulkan. El proyecto no lo documenta.
6. **Portabilidad.** Qué bibliotecas del sistema necesita el binario (`ldd`),
   la versión mínima de glibc y si basta con `libvulkan.so.1` del sistema.
7. **Tiempo de carga.** Desde que se inicia el proceso hasta que puede
   transcribir, porque hoy cada dictado carga el modelo.

## Equipo

- CPU i5-12600K, 32 GB de RAM.
- GPU NVIDIA RTX 5070 Ti y RTX 5060 Ti, más la Intel UHD 770 integrada.
  `vulkaninfo` ve las tres. La Intel sirve para probar una GPU que no es NVIDIA.
- Ya instalados: `cmake`, `glslc`, cabeceras de Vulkan y `nvcc`.

## Pasos

1. Clonar transcribe.cpp en un directorio aparte (por ejemplo
   `/home/projects/transcribe-prueba`) y anotar la versión (v0.6.0 o la que
   haya).
2. Compilar dos variantes:
   - `cmake -B build-vk -DTRANSCRIBE_VULKAN=ON`
   - `cmake -B build-cuda -DTRANSCRIBE_CUDA=ON`, solo como referencia.
3. Descargar de `handy-computer/cohere-transcribe-2.0-nano-gguf` los archivos
   Q8_0 y Q4_K_M y anotar su sha256.
4. Grabar o tomar del historial tres audios en español a 16 kHz mono: uno de
   ~5 s, uno de ~11 s y uno de ~30 s, con su transcripción correcta escrita a
   mano.
5. Con `transcribe-cli -m <gguf> -l es --timestamps word` medir, para cada
   audio y cada cuantización:
   - Vulkan en la 5070 Ti, en la 5060 Ti y en la UHD 770.
   - CPU.
   - CUDA.

   Para el tiempo y la RAM pico se usa `/usr/bin/time -v`. La VRAM se lee con
   `nvidia-smi` durante la ejecución.
6. Pasar los mismos audios por `kitt-cohere` (CPU y CUDA) para tener la
   referencia del motor actual.
7. Ocultar Vulkan (`VK_ICD_FILENAMES=/dev/null`) y comprobar si la build Vulkan
   sigue funcionando en CPU o falla.
8. Revisar `ldd` y la glibc que exigen el binario y la biblioteca.

## Cómo decidir

Sigue adelante si:

- Vulkan en la 5070 Ti tarda 0,3 s o menos por pasada con el audio de 30 s, y
  en la UHD 770 sigue siendo usable.
- Q8_0 no comete más errores que el motor actual con los tres audios, y sus
  tiempos por palabra producen un SRT correcto.
- Sin Vulkan cae a CPU, o Kitt puede detectarlo y elegir CPU.

Si algo falla, el dictado se queda como está.

## Si sale bien: qué cambia en Kitt

- `dictation/src/backend.rs` pasa a llamar a transcribe.cpp. La lógica de
  tramos y texto parcial de `dictation/src/main.rs` se mantiene.
- El selector de procesador lista dispositivos Vulkan en vez de usar
  `nvidia-smi`, y `dictation_processor` necesita una migración, porque hoy
  guarda el UUID de una GPU NVIDIA.
- `dictation/nano.sha256` describe el GGUF en lugar de los safetensors.
- `install.sh` y `scripts/appimage.sh` dejan de copiar LibTorch y libgomp, y
  desaparecen el enlace `cuda-python` y `KITT_CUDA_PYTHON`.
- Hay tres formas de integrarlo: el binding de Rust del proyecto, que es una
  dependencia nueva y requiere aprobación, la API en C con FFI propio, o el CLI
  como proceso. La elección se hace con los resultados de la prueba.

## Riesgos conocidos

- El proyecto es joven: empezó en septiembre de 2026 y cambió la API en la
  0.2.
- Para Cohere no tiene streaming nativo. No afecta, porque Kitt simula el texto
  parcial repitiendo la transcripción del tramo.
- Con Q4_K_M los tiempos por palabra pueden fallar, así que el tamaño real del
  modelo sería el de Q8_0 (528 MB).
