# Crates parcheados

Copias de dependencias con un arreglo que todavía no está publicado. Cada una
se engancha en `[patch.crates-io]` de `Cargo.toml` y se borra en cuanto la
versión publicada trae el arreglo.

## gpui_renderer_wgpu 0.3.0

- **Qué arregla:** en Linux, las fuentes variables se dibujaban siempre con su
  grosor por defecto. Ahora `font_id` crea una instancia por grosor pedido y
  las métricas, el ancho de las letras y el dibujo usan el eje `wght`.
- **Origen:** la idea de zed-industries/gpui#359 (integrado el 2026-12-12),
  reescrita sobre el código de 0.3.0, porque el parche original se apoya en
  cambios posteriores. Solo cambia `src/cosmic_text_system.rs`; el diff contra
  el crate publicado está en `gpui_renderer_wgpu.patch`.
- **Cuándo quitarlo:** al subir de versión de GPUI. `gpui_platform` fija
  `gpui_renderer_wgpu` a la versión exacta, así que con la versión nueva Cargo
  avisa «Patch `gpui_renderer_wgpu v0.3.0` was not used in the crate graph».
  Si la versión nueva trae el arreglo, se borran `vendor/gpui_renderer_wgpu`,
  este apartado y la línea de `[patch.crates-io]`. Si no lo trae, hay que
  portar el diff a la versión nueva.
