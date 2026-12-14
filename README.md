# plane-rust-base

Base de escritorio en Rust con [GPUI 0.3](https://crates.io/crates/gpui),
barra lateral plegable, barra de título propia y ventanas redimensionables.
La primera vez se abre **Componentes**, una galería interactiva de controles,
formularios, diálogos y avisos. En esa página, `Ctrl+K` enfoca el buscador de
pedidos. En **Ajustes** puedes personalizar la ventana e instalar el lanzador.

## Usarlo como base de otra app

Las apps nuevas salen de este repo con su historia, y así reciben sus mejoras
con un merge:

```bash
just new-project ../text-to-speech text-to-speech "Text to speech"
```

En el proyecto nuevo, `just base-update` trae lo último del base. En el base,
`just pick ../text-to-speech <sha>` copia una mejora que nació en el derivado.
El nombre de la app está en `Cargo.toml` (`name`) y en `src/identity.rs`, y sus
textos propios van en `src/i18n/app.rs`. Detalles y reparto de archivos en
[docs/BASE.md](docs/BASE.md); los cambios de cada versión, en
[CHANGELOG.md](CHANGELOG.md).

## Compilar y ejecutar

El proyecto fija Rust 1.100.1 en `rust-toolchain.toml`. Con las dependencias
en la caché local, compila y verifica el proyecto desde la raíz con
[just](https://github.com/casey/just).

```sh
just            # lista las recetas
just build      # compila el ejecutable optimizado
just run        # compila en release y abre la aplicación
just dev        # compila en modo dev, más rápido al editar, y abre la aplicación
just lint       # revisa el código con Clippy
just test       # ejecuta las pruebas
just fmt        # da formato al código
just check      # build, lint y test, en ese orden
just install    # instala el ejecutable en ~/.cargo/bin
just uninstall  # lo quita de ~/.cargo/bin
just clean      # borra target/
```

`run` y `dev` pasan a la aplicación los argumentos que pongas después del nombre
de la receta. Sin just, estos son los comandos de Cargo equivalentes.

```sh
# Compila el ejecutable en target/release/.
#   --release  perfil optimizado, más lento de compilar y más rápido al correr
#   --offline  no consulta crates.io; usa solo las dependencias ya descargadas
cargo build --release --offline

# Revisa el código con los lints de Clippy.
#   --all-targets  incluye tests, ejemplos y benchmarks, no solo el binario
cargo clippy --release --offline --all-targets

# Compila y ejecuta las pruebas.
cargo test --release --offline
```

Para abrir la aplicación desde una sesión gráfica, ejecuta
`./target/release/plane-rust-base`.

| Variable opcional | Efecto |
|---|---|
| `GPUI_DEVICE_ID=0x2c05` | Selecciona la RTX 5070 Ti en el equipo de desarrollo. Sin la variable, GPUI elige la GPU. |
| `PLANE_BLUR=0` | Fuerza el fondo opaco durante la sesión y deshabilita el interruptor de desenfoque. Conserva la preferencia guardada. |

## Preferencias

Los cambios de tema, acento, tipografía (fuente, y escala y grosor del texto y de
los títulos y etiquetas) y desenfoque se aplican al momento. La
aplicación también recuerda la página activa, si la barra está plegada y qué
grupos están abiertos. Guarda los cambios mediante un archivo temporal y un
cambio de nombre en la misma carpeta.

La ruta es `$XDG_CONFIG_HOME/plane-rust-base/prefs.json`. Si la variable no
contiene una ruta absoluta, se usa `~/.config/plane-rust-base/prefs.json`.
Puedes copiar la ruta desde **Ajustes → Preferencias**.

Si falta el archivo o está dañado, la aplicación arranca con tema oscuro, acento
azul, tipografía Inter (texto al 100 % en Normal; títulos y
etiquetas al 100 % en Seminegrita), desenfoque activo, barra desplegada, grupo Datos abierto
y la página Componentes. **Restablecer** pide confirmación antes de aplicar y
guardar esos valores. El lanzador se conserva.

## Lanzador de escritorio

En **Ajustes → Integración con el escritorio**, pulsa **Instalar** para añadir
Plane base al menú de aplicaciones del usuario. El lanzador apunta a la ruta
absoluta del ejecutable en uso. Si cambias el binario de sitio, abre la aplicación
desde su nueva ubicación y pulsa **Actualizar**.

Se crean dos archivos bajo `$XDG_DATA_HOME` o, en su defecto, `~/.local/share`.

- `applications/plane-rust-base.desktop`
- `icons/hicolor/scalable/apps/plane-rust-base.svg`

**Quitar** elimina ambos archivos y conserva el ejecutable. Al instalar o
actualizar, se intenta refrescar el menú con `update-desktop-database`.
El identificador de la ventana y el nombre del lanzador comparten
`plane-rust-base` para que GNOME los asocie.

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

```text
assets/
├── app-icon.svg         vista 3D en blanco sobre azul
├── tray-icon.svg        la misma vista 3D, simbólica, para la bandeja
├── fonts/               Inter e IBM Plex Mono con sus licencias
└── icons/               SVG monocromos de HugeIcons
src/
├── main.rs              entrada de la aplicación
├── identity.rs          id y nombre visible de la app
├── app/
│   ├── mod.rs           arranque, atajos y ventana principal
│   ├── assets.rs        recursos embebidos
│   ├── launcher.rs      instalación y estado del lanzador
│   ├── nav.rs           secciones y grupos del menú
│   ├── prefs.rs         preferencias en JSON
│   ├── shell.rs         entidades de las páginas y avisos globales
│   ├── sidebar.rs       barra lateral
│   └── tray.rs          ícono de bandeja con «Abrir» y «Salir»
├── pages/
│   ├── mod.rs           Page y contenido provisional
│   ├── components/      galería interactiva
│   └── settings/        apariencia, escritorio y preferencias
├── ui/                  controles reutilizables, íconos y texto copiable
│   ├── input.rs         campo de texto y atajos en el contexto TextInput
│   └── input/           composición, selección y dibujo de la línea
├── i18n/                textos del base por idioma; app.rs, los de la app
├── theme/               tema global, paleta y medidas
├── input/               tableta en Wayland
└── window/              marco y barra de título
vendor/
└── gpui_renderer_wgpu/  GPUI parcheado hasta que se publique el arreglo
```

### Agregar un ícono

Copia el SVG de `/home/projects/ia/icons/svg` a `assets/icons/` con su
nombre original. En el bloque `icons!` de `src/ui/icon.rs`, añade una línea
con la variante y el nombre sin extensión. Por ejemplo, la lupa se declara así.

```rust
Search => "search-01",
```

El macro genera la variante, la ruta y los bytes embebidos. Usa
`icon(Icon::Search, 16., cx.theme().tokens.text_dim)` y asigna el color de
hover con `group` y `group_hover`. Para el ícono de la app se usa
`img(APP_ICON)`, que conserva los colores del SVG.

### Agregar una página

1. Añade una variante a `Page` en `src/pages/mod.rs` y completa su nombre e ícono.
2. Colócala en `SECTIONS` o `FOOTER` de `src/app/nav.rs`.
3. Crea la vista en `src/pages/`. Si tiene estado, crea su entidad una vez en `Shell::new`.
4. Añade el caso correspondiente a `match self.prefs.page` en `Shell::render`.

Mantén los controles compartidos en `src/ui/`, independientes de las páginas.
Lee los colores con `cx.theme().tokens` y usa `ui::text::selectable` con un
identificador único para los textos de solo lectura.
