# Peso y consumo de Kitt

[English](STATS.md)

Medido el 15 de diciembre de 2026 con la versión optimizada (`just install-app`) en un Intel Core i5-12600K con 32 GB de RAM y una NVIDIA RTX 5070 Ti. La RAM suma el proceso de Kitt y todos sus procesos hijos. Las cifras son orientativas: cambian con la longitud del texto, el tiempo de dictado y el equipo.

## Espacio en disco

| Parte | Qué incluye | Tamaño |
|---|---|---|
| Kitt | programa principal y barra de dictado | 78 MB |
| Texto a voz | modelo Phonon 40m (188 MB) y 34 voces de Gradium (7,7 MB) | ≈ 196 MB |
| Voz a texto | modelo Cohere Transcribe 2 Nano (891 MB), LibTorch para CPU (428 MB) y motor `kitt-cohere` (9 MB) | ≈ 1,33 GB |
| Voz a texto con CUDA | entorno de Python con PyTorch y bibliotecas de NVIDIA, que se instala aparte | ≈ 5,5 GB |
| Traductor | modelos de Firefox Translations, descargados al usarlos | ≈ 35 MB por par de idiomas |

Los datos del usuario crecen con el uso: las lecturas guardadas son archivos de audio (unos 250 MB en el equipo de prueba) y los dictados guardados solo ocupan texto.

## Memoria

| Estado | RAM | VRAM |
|---|---|---|
| En reposo, recién abierto | 323 MB | 0 |
| Leyendo en voz alta | 905 MB | ≈ 25 MB |
| En reposo después de leer | 905 MB | ≈ 25 MB |
| Dictando con GPU | hasta 3,0 GB | hasta 1,5 GB |
| Dictando con CPU | hasta 3,5 GB | 0 |
| En reposo después de dictar | 325–390 MB | 0 |

- **Texto a voz.** Phonon funciona en el procesador. Se carga al arrancar Kitt y se queda en memoria para que las lecturas empiecen al instante. Con **General → Liberar el modelo de voz sin uso**, se carga con la primera lectura y se libera tras 15 minutos sin leer y Kitt vuelve a unos 300 MB. Los 25 MB de VRAM son del indicador flotante, que se dibuja con la GPU.
- **Voz a texto con GPU.** El auxiliar de Python ocupa unos 2,3 GB de RAM y el modelo vive en la VRAM, que sube mientras hablas.
- **Voz a texto con CPU.** El modelo se carga dentro de `kitt-cohere` (unos 3,0 GB) y no usa VRAM.
- Al terminar un dictado, su proceso se cierra y libera toda la memoria del modelo.
