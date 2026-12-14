# Cambios

Lo que cambia en el base y cómo llevarlo a un proyecto derivado. Ver
`docs/BASE.md`.

Cada versión tiene hasta cuatro grupos: **Agregado**, **Cambiado**,
**Corregido** y **Migración** (qué hacer en un derivado cuando algo rompe).

## Sin publicar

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
