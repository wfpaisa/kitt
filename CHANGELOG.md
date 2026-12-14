# Cambios

Lo que cambia en el base y cómo llevarlo a un proyecto derivado. Ver
`docs/BASE.md`.

Cada versión tiene hasta cuatro grupos: **Agregado**, **Cambiado**,
**Corregido** y **Migración** (qué hacer en un derivado cuando algo rompe).

## Sin publicar

### Agregado

- Componentes en `src/ui/`: selector de fecha (`date`), área de texto
  (`textarea`), `slider`, valoración (`rating`), indicador de estado
  (`dot::with_dot`), ruta (`breadcrumbs`), menú de acciones (`menu`) y
  cargando (`loading::spinner`, `loading::dots`), con su demo en la galería.
- `FIELD` en `theme::metrics`: alto común de los campos (38 px).
- Botón «Desinstalar» en el lanzador de los ajustes, visible siempre que haya
  algo instalado; quita el `.desktop` y el ícono.
- Ícono en la bandeja del sistema (StatusNotifierItem, crate `ksni`) con
  «Abrir» y «Salir»; el clic trae la ventana al frente. En GNOME lo muestra la
  extensión AppIndicator. El ícono es `assets/tray-icon.svg`.

### Cambiado

- `TextInput` pasa a ser un alias de `Editor<false>`, que comparte la edición
  con `TextArea` (`Editor<true>`). Su API pública no cambia.
- `ComponentsPage::new` recibe también la ventana.
- Valoración: las estrellas elegidas son sólidas (`Icon::StarFilled`) y sin
  recuadro de foco. Slider: la pista no brilla al enfocarla y la perilla
  lleva un aro del color de la tarjeta, con halo solo al enfocarla o arrastrarla.
- El ícono de la aplicación es `three-d-view` de HugeIcons en blanco sobre el
  fondo azul.

### Corregido

- Los grosores 300 y 700 de la tipografía no se veían con Inter: se
  embeben `Inter-Light` e `Inter-Bold`.
- Las fuentes variables se dibujaban siempre con su grosor por defecto en
  Linux. Se parchea `gpui_renderer_wgpu` 0.3.0 en `vendor/` hasta que GPUI
  publique el arreglo (ver `vendor/README.md`).
- Al instalar o desinstalar el lanzador se regenera la caché de íconos del
  usuario si existe; antes GNOME podía no mostrar el ícono instalado.

### Migración

- Un derivado que tenga su propio `[patch.crates-io]` en `Cargo.toml` debe
  juntar las dos secciones en una al traer este cambio.
- `assets/app-icon.svg` es de cada derivado: si `just base-update` choca ahí,
  conserva el tuyo (`git checkout --ours assets/app-icon.svg`).
- `assets/tray-icon.svg` también es de cada derivado: cámbialo por el ícono
  simbólico de tu app (un solo color; GNOME lo pinta como la barra).

## 0.1.0

Primera versión publicada del base.

### Agregado

- Ventana con barra lateral, buscador, páginas de Componentes y Ajustes.
- Ajustes de apariencia: idioma, tema, tipografía (fuente, y escala y grosor del
  texto y de títulos y etiquetas), tamaño de la interfaz, color de acento y
  desenfoque.
- Identidad de la app en un solo lugar: `name` en `Cargo.toml` y
  `src/identity.rs`.
- Textos propios de cada app en `src/i18n/app.rs`, aparte de las tablas del
  base.
- Recetas `just new-project`, `base-status`, `base-update` y `pick` para
  crear derivados y mover cambios entre ellos.
