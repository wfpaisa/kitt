# plane-rust-base

Proyecto base en Rust con [GPUI](https://crates.io/crates/gpui) (el framework de Zed)
con tema oscuro y claro, barra lateral, barra de título
propia con bordes para redimensionar, y blur de GNOME detrás de la ventana.

Por qué GPUI y cómo rindió frente a egui y Dioxus: [docs/benchmark](docs/benchmark/README.md).

## Correr

Necesita Rust 1.100.1 (lo fija `rust-toolchain.toml`).

```sh
cargo build --release
GPUI_DEVICE_ID=0x2c05 ./target/release/plane-rust-base
```

| Variable | Efecto |
|---|---|
| `GPUI_DEVICE_ID=0x2c05` | Usa la RTX 5070 Ti. Sin ella, GPUI elige la Intel integrada que reporta GNOME. |
| `PLANE_BLUR=0` | Fondo opaco, sin blur. El blur cuesta fps durante el scroll rápido. |
| `BENCH_AUTOSCROLL=1` | Recorre la lista 10 s y deja la medición en `results/`. |

## Tableta (Wacom)

GPUI no implementa el protocolo `tablet-v2` de Wayland, y GNOME no convierte el
lápiz en puntero para las apps que no lo implementan. `src/input/tablet.rs` lee
el lápiz con su propia cola sobre la conexión de GPUI y lo entrega a la ventana
como eventos del mouse:

| Lápiz | Evento en GPUI |
|---|---|
| Punta | Clic izquierdo, con doble clic |
| Presión de la punta | `MousePressureEvent` (0 a 1) |
| Botón inferior | Clic derecho |
| Botón superior | Clic central |

El scroll con el lápiz llega como rueda normal desde tabletd (Tablet Center).
En X11 no hace falta nada: el lápiz ya mueve el puntero.

Falta: mover o redimensionar la ventana arrastrando con el lápiz. GPUI no expone
su `xdg_toplevel`, y Mutter pide el serial del lápiz para empezar el arrastre.

## Estructura

```
src/
├── main.rs              entrada: llama a app::run
├── app/                 arranque y vista raíz
│   ├── mod.rs           fuentes, tema, atajos y ventana principal
│   ├── assets.rs        fuentes embebidas
│   ├── shell.rs         Shell: marco, barra de título y página activa
│   └── sidebar.rs       barra lateral: logo, navegación y panel de estado
├── theme/               tema global, se lee con cx.theme()
│   ├── mod.rs           Theme (claro/oscuro, blur) y el trait ActiveTheme
│   ├── palette.rs       colores de cada tema
│   └── metrics.rs       medidas, radios, tamaños de letra y familias
├── ui/                  componentes que sirven en cualquier vista
│   ├── button.rs        botón de ícono y botones redondos de la ventana
│   ├── icon.rs          glifos de HugeIcons y cruz de cerrar dibujada
│   ├── icons.rs         codepoints de HugeIcons
│   └── text.rs          texto seleccionable y copiable con Ctrl+C
├── input/
│   └── tablet.rs        lápiz de tableta en Wayland (tablet-v2)
├── window/              decoraciones propias de la ventana
│   ├── frame.rs         sombra, esquinas y zonas para redimensionar
│   └── titlebar.rs      zona de arrastre, cambio de tema y botones
├── pages/               una carpeta o archivo por página
│   ├── mod.rs           enum Page (nombre, ícono, subtítulo) y página vacía
│   └── list/            página de ejemplo: tabla virtualizada de 10.000 filas
│       ├── mod.rs       ListPage: estado y vista
│       ├── table.rs     cabecera, filas y celdas
│       └── data.rs      datos de prueba
└── bench/               medición del scroll (BENCH_AUTOSCROLL=1)
    ├── mod.rs           autoscroll y marca del primer cuadro
    └── stats.rs         fps y percentiles en JSON
```

Reglas de la base:

- Los colores salen de `cx.theme().tokens`; no hay colores fijos en las vistas.
- Lo de `ui/` y `window/` no conoce a ninguna vista: recibe el contexto y devuelve elementos.
- Cada página con estado propio es una entidad (`Entity<ListPage>`), y `Shell` solo decide cuál mostrar.
- Para un texto copiable usa `ui::text::selectable(id, texto, cx)` con un id único en la ventana.

### Agregar una página

1. Suma la variante a `Page` en `src/pages/mod.rs` y completa `label`, `icon` y, si aplica, `subtitle` y `badge`.
2. Crea su vista en `src/pages/` (una entidad si tiene estado).
3. Muéstrala en el `match self.page` de `Shell::render` (`src/app/shell.rs`).

`assets/fonts` trae Inter, IBM Plex Mono (SIL OFL 1.1, licencias incluidas) y un
subconjunto de HugeIcons. `docs/referencia` guarda capturas y código usados como
referencia visual.
