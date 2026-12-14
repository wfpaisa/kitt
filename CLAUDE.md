# plane-rust-base

Base de apps de escritorio en Rust con GPUI. Otras apps nacen de este repo con
su historia (`just new-project`) y reciben sus mejoras con `just base-update`.
La guía completa está en `docs/BASE.md`.

Este archivo es del base y llega a los derivados con cada actualización. Las
instrucciones propias de un derivado van en `.claude/CLAUDE.md`, que el base no
tiene.

## ¿Base o derivado?

Mira `name` en `Cargo.toml` (o `just --evaluate app`):

- `plane-rust-base` → estás en el base.
- Otro nombre → es un derivado, y el remoto `base` apunta al base.

## Al cambiar el base

Cada cambio tiene que poder llegar limpio a un derivado que ya tiene su propio
código.

- **Genérico.** Nada propio de una app concreta. Lo que cambia entre apps se
  lee de `src/identity.rs`, `src/i18n/app.rs`, `src/app/nav.rs` o de un punto de
  extensión (opción, `trait`, callback), no de valores escritos a mano.
- **Sin tocar lo del derivado.** No cambies `src/identity.rs`, `src/i18n/app.rs`,
  `assets/app-icon.svg`, `assets/tray-icon.svg` ni la estructura de `nav.rs` y `Page` salvo que la tarea
  lo pida. Si hace falta, explica la migración en el `CHANGELOG.md`.
- **Compatible.** Al cambiar una API pública de `ui/` o `theme/`, mejor agregar
  que romper: un método nuevo antes que cambiar la firma de uno que ya existe.
  Si hay que romper, el commit lleva `!` (`feat(ui)!: …`) y el `CHANGELOG.md`
  dice cómo migrar.
- **Commits que se pueden llevar solos.** Un commit por mejora, con Conventional
  Commits (`feat(ui): …`, `fix(theme): …`). No mezcles en el mismo commit
  formato, refactor y funcionalidad: un derivado debe poder hacer
  `cherry-pick` de uno sin arrastrar otro.
- **Textos.** Las claves nuevas del base van en las cinco tablas de
  `src/i18n/{es,en,zh,hi,fr}.rs`. Nunca en `app.rs`.
- **CHANGELOG.** Cada cambio visible o de API suma una línea en
  `## Sin publicar` de `CHANGELOG.md`, en **Agregado**, **Cambiado**,
  **Corregido** o **Migración**.
- `just check` en verde antes de cada commit.

## Al trabajar en un derivado

- Lo propio de la app va en los archivos del derivado (tabla en `docs/BASE.md`)
  y en módulos nuevos. No edites archivos del base para cosas de la app.
- Si una mejora sirve para cualquier app (un componente de `ui/`, un arreglo del
  tema, una receta), avísale a Felipe y propón hacerla en el base. Si se queda
  aquí, déjala en un commit aparte, sin código de la app, listo para
  `just pick` desde el base.
- Para actualizar desde el base: `just base-status` y `just base-update`. Lee
  antes el `CHANGELOG.md` del base.

## Reglas generales

- Comentarios y textos de la documentación en español.
- Sin dependencias nuevas sin preguntar; se compila con `--offline`.
- `ui/` no depende de `pages/`.
