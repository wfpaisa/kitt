# Investigación: qué framework de interfaz en Rust rinde mejor

Diciembre de 2026. Linux (CachyOS), GNOME 51.2 en Wayland, monitores de 60 Hz,
RTX 5070 Ti + RTX 5060 Ti + Intel UHD 770 integrada, 32 GB de RAM, Rust 1.100.1.

Este proyecto base (GPUI) salió de esta comparación.

## Qué se comparó

| Framework | Versión | Cómo dibuja |
|---|---|---|
| egui (eframe) | 0.38 | Modo inmediato, wgpu |
| GPUI (el de Zed) | 0.3 | Vistas con estado, renderer propio sobre wgpu/Vulkan |
| Dioxus desktop | 0.7.10 | Componentes tipo React en un webview (WebKitGTK) |
| Dioxus native | 0.7.10 | Mismos componentes, HTML/CSS dibujado con Blitz (Stylo + Taffy + Vello) |

Estrellas en GitHub a la fecha: Tauri 113 k, Zed 97 k (GPUI vive en ese repo),
Dioxus 40 k, egui 33 k, Iced 32 k, Slint 25 k, gpui-kit 22 k.

## La prueba

La misma app en las cuatro: ventana de 900 × 700, barra con un botón contador y una
lista de 10.000 filas de 32 px (cuadrado de color, número y texto).

- egui usa `ScrollArea::show_rows` y GPUI usa `uniform_list`. Las dos son listas
  virtualizadas: solo dibujan las filas visibles.
- Las dos Dioxus montan las 10.000 filas como `div` reales, que es como lo haría una
  app web normal. Esto también es parte de lo que se mide.

Cada variante se corrió 3 veces en reposo y 3 con autoscroll; los valores son la mediana.

- Arranque: del lanzamiento del proceso al primer frame dibujado.
- RAM: PSS sumando todos los procesos de la app (WebKitGTK usa varios).
- CPU en reposo: 10 s sin tocar la ventana, después de 5 s para asentarse.
- Autoscroll: 10 s a 4000 px/s. La posición sale del tiempo transcurrido, así que un
  frame lento se ve como salto. Se registra el intervalo entre frames. A 60 Hz lo
  ideal es 16,7 ms; más de 25 ms es un frame perdido.

El script es [datos/measure.py](datos/measure.py) y los resultados crudos de cada
corrida están en [datos/measure.json](datos/measure.json).

## Resultados

### Recursos

| | egui | GPUI (Intel, por defecto) | GPUI (RTX) | Dioxus desktop | Dioxus native |
|---|---|---|---|---|---|
| Arranque | 272 ms | 190 ms | 279 ms | 289 ms | 1.153 ms |
| RAM (PSS) | 170 MB | 144 MB | 160 MB | 492 MB (6 procesos) | 426 MB |
| Memoria de GPU | 213 MiB | 87 MiB* | 57 MiB | 5 MiB** | 246 MiB* |
| CPU en reposo | ~1 % | 0 % | 0 % | ~1 % | 0 % |
| CPU en scroll | 4,4 % | 6,2 % | 6,4 % | 43 % | 99 % |
| Binario release | 33 MB | 39 MB | 39 MB | 10 MB | 38 MB |

\* En la Intel es memoria del sistema asignada por el driver i915.
\** Dudoso: WebKit renderiza en otro proceso y el script no lo capturó bien.

### Scroll

| | fps | p50 | p95 | Peor frame | Frames > 25 ms |
|---|---|---|---|---|---|
| egui | 56 | 17,5 ms | 26 ms | 53 ms | 30 de ~560 |
| GPUI (Intel) | 50 | 16,8 ms | 38 ms | 59 ms | 79 de ~500 |
| GPUI (RTX) | 55 | 16,9 ms | 36 ms | 59 ms | 41 de ~550 |
| Dioxus desktop | 49 | 19 ms | 32 ms | 76 ms | 71 de ~490 |
| Dioxus native | 3,5 | 284 ms | 291 ms | 291 ms | 35 de 36 |

## Qué se concluyó

- egui tuvo el scroll más estable y casi no gasta CPU. Es el que más VRAM reserva
  en la NVIDIA.
- GPUI fue el más liviano en RAM y el que más rápido arranca. Su scroll varió mucho
  entre corridas (entre 26 y 60 fps), así que su mediana es menos confiable que la de egui.
- Dioxus desktop funciona bien (49 fps), pero ocupa 3 veces más RAM y gasta 10 veces
  más CPU al scrollear, en parte porque monta las 10.000 filas en el DOM.
- Dioxus native (Blitz) todavía no sirve para listas grandes: cada redibujado tarda
  unos 290 ms con el hilo principal al 100 %. El costo está en Blitz; el
  `scroll_node_by` tarda menos de un microsegundo.
- Las estimaciones iniciales de RAM (30–120 MB para egui y GPUI) se quedaron cortas:
  cualquier app con GPU carga primero las bibliotecas de NVIDIA y Vulkan.

## Hallazgos de GPUI en este equipo

- **Elige la GPU integrada.** GPUI usa la GPU que el compositor le reporta, y GNOME
  le reporta la Intel aunque la pantalla vaya por la RTX. Para forzar la RTX 5070 Ti:
  `GPUI_DEVICE_ID=0x2c05`. Con la Intel el scroll bajó a 26–50 fps.
- **No trae bordes en GNOME.** Por defecto pide decoraciones al compositor con
  `xdg-decoration`, que Mutter no implementa, y la ventana queda sin barra ni bordes.
  Hay que dibujarlos con `WindowDecorations::Client`, `start_window_move`,
  `start_window_resize` y `set_client_inset`, que es lo que hace este proyecto.
- **El blur funciona en GNOME 51.** `WindowBackgroundAppearance::Blurred` usa
  `ext-background-effect-v1`, que Mutter ya expone. Cuesta durante el scroll rápido:
  con blur, 35–45 fps; sin blur (`PLANE_BLUR=0`), 57 fps. El estilo de la app
  en sí no pesa: sin blur scrollea igual o mejor que la lista simple.
- `gpui_platform` trae Wayland y X11 desactivados por defecto: hay que activar
  las features `wayland` y `x11` o la app corre sin ventana.
- GPUI 0.3 necesita Rust 1.100 o más nuevo (`std::mem::DropGuard`).

## Problemas de dependencias que aparecieron

- Blitz fija `image = 0.25.6` y eframe pide una versión más nueva: no conviven en
  el mismo workspace.
- `gpui_platform` arrastra un backend web con otra versión de `unicode-properties`
  que choca con egui.

En ambos casos la salida fue compilar cada uno en su propio workspace.

## Archivos

- [datos/measure.json](datos/measure.json): resultados por corrida.
- [datos/scroll-*.json](datos/): último reporte de autoscroll de cada variante.
- [datos/measure.py](datos/measure.py): script de medición (necesita los binarios
  de las variantes, que ya no están).
- [datos/PLAN.md](datos/PLAN.md): especificación de la app de prueba.
- [datos/README-gui-bench.md](datos/README-gui-bench.md): notas de implementación de
  cada variante.
- [PLAN-gpui-plane.md](PLAN-gpui-plane.md): especificación visual de este proyecto base.
