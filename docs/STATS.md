# Kitt size and resource use

[Español](ESTADISTICAS.md)

Measured on 15 December 2026 with the optimized build (`just install-app`) on an Intel Core i5-12600K with 32 GB of RAM and an NVIDIA RTX 5070 Ti. RAM includes the Kitt process and all its child processes. The figures are a guide: they change with text length, dictation time and hardware.

## Disk space

| Part | Contents | Size |
|---|---|---|
| Kitt | main program and dictation bar | 78 MB |
| Text to speech | Phonon 40m model (188 MB) and 34 Gradium voices (7.7 MB) | ≈ 196 MB |
| Speech to text | Cohere Transcribe 2 Nano model (891 MB), LibTorch for CPU (428 MB) and the `kitt-cohere` engine (9 MB) | ≈ 1.33 GB |
| Speech to text with CUDA | Python environment with PyTorch and NVIDIA libraries, installed separately | ≈ 5.5 GB |
| Translator | Firefox Translations models, downloaded on first use | ≈ 35 MB per language pair |

User data grows with use: saved readings are audio files (about 250 MB on the test machine), and saved dictations are plain text.

## Memory

| State | RAM | VRAM |
|---|---|---|
| Idle, just started | 323 MB | 0 |
| Reading aloud | 905 MB | ≈ 25 MB |
| Idle after reading | 905 MB | ≈ 25 MB |
| Dictating on GPU | up to 3.0 GB | up to 1.5 GB |
| Dictating on CPU | up to 3.5 GB | 0 |
| Idle after dictating | 325–390 MB | 0 |

- **Text to speech.** Phonon runs on the processor. It loads when Kitt starts and stays in memory so readings start right away. With **General → Release the unused voice model**, it loads with the first reading and is released after 15 minutes without reading and Kitt drops back to about 300 MB. The 25 MB of VRAM belong to the floating indicator, which is drawn on the GPU.
- **Speech to text on GPU.** The Python helper takes about 2.3 GB of RAM, and the model lives in VRAM, which grows while you speak.
- **Speech to text on CPU.** The model loads inside `kitt-cohere` (about 3.0 GB) and uses no VRAM.
- When a dictation ends, its process exits and frees all the model's memory.
