# Dictado con transcribe.cpp · 15 de diciembre de 2026

**Comparación de las dos AppImage**

La rama `codex/transcribe` integra transcribe.cpp 0.6.0 con Q8_0 para
comparación manual. La versión de referencia de `main` conserva LibTorch
y el auxiliar Python opcional. Los tamaños de los paquetes son 691 MB
y 1003 MB respectivamente, un ahorro del 31 %.

Medí cada auxiliar `kitt-cohere` extraído de su AppImage, con CPU, español,
seis hilos, modo literal y marcas de palabra. Cada ejecución recibe por stdin
el mismo PCM completo en cuanto arranca. La mediana de tres procesos incluye
carga, segmentación, inferencia y cierre. Se excluyen el arranque de la
interfaz y la extracción del paquete.

| Duración del audio | LibTorch | transcribe.cpp Q8_0 |
|---|---:|---:|
| 4,32 s | 1,22 s | 0,40 s |
| 10,80 s | 2,18 s | 0,98 s |
| 30 s | 2,80 s | 1,32 s |

Los dos auxiliares devolvieron 67 palabras en el audio largo. Se comprobó
la selección por UUID en las dos NVIDIA y la Intel, y el respaldo en CPU
al ocultar los controladores. La primera ejecución del auxiliar en la
5070 Ti con el audio de 30 s tardó 6,83 s en total. Conviene comparar
por separado el inicio y la fluidez tras el primer dictado.

## Prueba previa a la integración

La conclusión inicial fue mantener el motor de referencia en `main`.
Según los [criterios de la prueba](PRUEBA-transcribe-cpp.md#cómo-decidir),
la velocidad en la RTX 5070 Ti por sí sola no basta. La Intel UHD 770 tarda
1,22 s en cada actualización de un tramo de 20 s, cuatro veces el intervalo
de 0,3 s que usa Kitt. En NVIDIA sí hay mejoras de velocidad y memoria.

## Dictado parcial

Mediana en milisegundos de cinco pasadas sin marcas de tiempo, después de
una inicial. El auxiliar Python CUDA actual se midió a través de su tubería
con el modelo cargado, sin segmentar, descartando la primera de cinco pasadas.
Cada columna usa el mismo audio en los cuatro motores.

| Motor | 20 s | 30 s |
|---|---:|---:|
| Kitt Python CUDA, RTX 5070 Ti | 251 | 355 |
| Vulkan Q8_0, RTX 5070 Ti | 64 | 97 |
| Vulkan Q8_0, RTX 5060 Ti | 80 | 115 |
| Vulkan Q8_0, UHD 770 | 1220 | 1919 |

La primera inferencia importa porque Kitt reinicia el motor con cada
dictado. En la 5070 Ti, preparar Q8_0 tomó 0,30–0,37 s y la primera
pasada sin marcas, otros 1,25–1,61 s. En el primer ensayo de 30 s con
marcas, mientras se compilaba CUDA, la primera inferencia llegó a 19,33 s.
Es un valor observado bajo carga, no una estimación de arranque habitual.
El auxiliar Python tardó 3,46 s hasta indicar que estaba listo, incluido
su calentamiento.

## Pasadas con marcas por palabra

Medianas en ms de las tres últimas de cuatro pasadas por archivo, sin
compilaciones simultáneas. Carga en ms desde el lanzamiento del proceso
hasta la primera inferencia (mediana de los cuatro archivos). RAM en MB
de RSS máxima observada del CLI, muestreada cada 10 ms con psutil porque
el equipo no tenía `/usr/bin/time`. La memoria compartida de la Intel
no se contabiliza por separado.

| Dispositivo | GGUF | 4,32 s | 10,80 s | 20 s | 30 s | Carga | RAM |
|---|---|---:|---:|---:|---:|---:|---:|
| Vulkan 5070 Ti | Q8_0 | 27 | 48 | 70 | 99 | 332 | 369 |
| Vulkan 5070 Ti | Q4_K_M | 26 | 46 | 68 | 99 | 277 | 376 |
| Vulkan 5060 Ti | Q8_0 | 33 | 61 | 87 | 134 | 296 | 282 |
| Vulkan 5060 Ti | Q4_K_M | 30 | 59 | 83 | 121 | 236 | 275 |
| Vulkan UHD 770 | Q8_0 | 363 | 837 | 1282 | 2005 | 336 | 218 |
| Vulkan UHD 770 | Q4_K_M | 295 | 682 | 1056 | 1676 | 282 | 211 |
| CPU | Q8_0 | 152 | 350 | 610 | 1021 | 178 | 943 |
| CPU | Q4_K_M | 140 | 299 | 483 | 765 | 163 | 754 |
| CUDA 5070 Ti | Q8_0 | 18 | 31 | 44 | 64 | 242 | 802 |
| CUDA 5070 Ti | Q4_K_M | 17 | 28 | 42 | 61 | 214 | 837 |

## Memoria y disco frente a Kitt

[Las estadísticas de Kitt](ESTADISTICAS.md) incluyen la interfaz y los
procesos hijos, hasta 3,5 GB de RAM en CPU y 3,0 GB en GPU. En esta prueba
aislada, `kitt-cohere` y sus hijos alcanzaron 3175 MB en CPU y 2710 MB
con CUDA. Con Q8_0 el motor Vulkan de la 5070 Ti usó alrededor de un 86 %
menos RAM que el motor actual con CUDA. El ahorro total de la aplicación
queda por medir.

En otra ejecución de 30 s, `nvidia-smi` cada 25 ms mostró en la 5070 Ti
un aumento de 529 MiB al cargar Q8_0 y un pico de 763 MiB durante la
inferencia. Con Q4_K_M fueron 347 y 622 MiB. Son diferencias sobre la
memoria total de la tarjeta antes de arrancar, sensibles a otros procesos.
El auxiliar CUDA actual llegó a 1330 MiB según el contador por proceso.

El CLI Vulkan ocupa 52,5 MB y Q8_0 ocupa 527,8 MB. Juntos suman unos
580 MB frente a los 1330 MB actuales para CPU, con un ahorro potencial
de 750 MB. Vulkan también permitiría prescindir de los 5,5 GB del entorno
CUDA opcional. Los tamaños finales de las AppImage figuran al inicio.

## Calidad y subtítulos

Usé tres lecturas sintetizadas del historial de Kitt y sus textos originales.
Son pruebas reproducibles de lectura, con poca variedad de voz y ruido.
La muestra es insuficiente para estimar la precisión en conversación.
Los audios y las transcripciones completas quedaron fuera del repositorio.

| Audio mono PCM 16 kHz | Palabras | Errores de Kitt CPU y CUDA | Errores de Q8_0 | Errores de Q4_K_M |
|---|---:|---:|---:|---:|
| 4,32 s | 13 | 0 | 0 | 0 |
| 10,80 s | 29 | 0 | 0 | 0 |
| 30 s | 67 | 0 | 1 | 1 |

Distancia de edición entre palabras en minúsculas sin puntuación.
Ambos GGUF escribieron «Dioxys» por «Dioxus» (1/109, WER del 0,92 %).
El [motor de Kitt](../dictation/src/main.rs) corta a los 20 s. Al pasar
solo los primeros 20 s, Q8_0 acertó el nombre en Vulkan. Al alimentar directamente el
auxiliar Python CUDA con 30 s sin cortar, también escribió «Dioxys».
La tabla compara Kitt con sus cortes normales frente al CLI de una sola
pasada. Al conservar hasta «que» en el primer tramo y
reprocesar desde 18,68 s, como hace Kitt, Vulkan Q8_0 en la 5070 Ti recuperó
las 67 palabras. El error del nombre no demuestra una pérdida por cuantización.

Las marcas por palabra se comprobaron con la función `subtitles` de
[Kitt](../src/kitt/dictation.rs). Los tres SRT dieron 2, 5 y 11 bloques,
respectivamente, sin perder palabras. Se verificó el orden de los intervalos
y su duración positiva a la resolución del CLI. Falta evaluar de oído la
sincronización con voz natural.

## Entorno y reproducción

- i5-12600K, 32 GB, Linux x86-64. Kitt `72ef7ed`.
- [transcribe.cpp 0.6.0](https://github.com/handy-computer/transcribe.cpp/tree/fcdf11ce393741db1bf7a84c9d3b6d74c6684866).
  Compilaciones Release separadas con `TRANSCRIBE_VULKAN=ON` y
  `TRANSCRIBE_CUDA=ON` (arquitectura 120). Se añadió un cronómetro monotónico
  alrededor de cada llamada a `transcribe_run` en el CLI externo.
- [Cohere Transcribe 2 Nano GGUF](https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf).
  SHA-256 de las descargas locales:

```text
2afb16bce03e75f2c25aefc3dbc0eaba8734a98a6ddb3bba50147d6b6fcbcd89  cohere-transcribe-2.0-nano-Q8_0.gguf
96685bb54510d43e6cd7c729d02931a232466721cc4de3cec5d5d4f3438bcf81  cohere-transcribe-2.0-nano-Q4_K_M.gguf
```

```sh
transcribe-cli --list-devices
transcribe-cli -m "$modelo" -l es --style verbatim --timestamps word \
  --threads 6 --repeat 4 --device "$indice" "$audio"
```

Para CPU y CUDA se sustituyó `--device` por `--backend cpu` o `--backend cuda`.
Con `VK_ICD_FILENAMES=/dev/null` y selección automática, el CLI Vulkan
transcribió el audio corto en CPU. El cargador sigue siendo obligatorio.
Según `ldd`, el binario enlaza libvulkan.so.1, libstdc++, libm, libgcc_s y
libc. Los símbolos requieren GLIBC_2.43 y GLIBCXX_3.4.32 en esta compilación.
Para distribuirlo en sistemas anteriores habría que recompilar con una base
compatible y comprobar la selección de CPU sin el cargador.
