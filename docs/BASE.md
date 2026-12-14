# Proyectos derivados del base

`plane-rust-base` es el punto de partida de otras apps (por ejemplo,
`text-to-speech`). Cada app derivada comparte la historia de git con el base, y
eso permite llevar mejoras en las dos direcciones con `merge` y `cherry-pick`,
sin copiar archivos a mano.

## Crear un proyecto derivado

```bash
just new-project ../text-to-speech text-to-speech "Text to speech" git@github.com:wfpaisa/text-to-speech.git
```

La receta:

1. Clona el base con su historia completa y deja su remoto con el nombre `base`.
2. Cambia `name` en `Cargo.toml` y `APP_NAME` en `src/identity.rs`.
3. Actualiza `Cargo.lock` y hace el commit `chore: iniciar … desde plane-rust-base`.
4. Agrega `origin` si le pasas la URL. Después sube con `git push -u origin main`.

No uses «Use this template» de GitHub: crea un repo sin la historia del base y
cada actualización se vuelve un conflicto de archivos completos.

## Qué archivo es de quién

El derivado cambia lo suyo en archivos que el base casi no toca. Así los merges
no chocan.

| Del derivado (el base casi nunca los cambia) | Del base (el derivado no los edita) |
|---|---|
| `Cargo.toml`: `name` y dependencias propias | `src/ui/`, `src/theme/`, `src/window/`, `src/input/` |
| `src/identity.rs`: nombre visible | `src/i18n/{es,en,zh,hi,fr}.rs` y `src/i18n/mod.rs` |
| `src/i18n/app.rs`: textos propios, claves `app.*` | `src/app/` salvo `nav.rs` |
| `assets/app-icon.svg`, `assets/tray-icon.svg` | `src/pages/settings/`, `src/pages/components/` |
| `src/app/nav.rs`, `Page` en `src/pages/mod.rs` y sus vistas | `justfile`, `docs/BASE.md`, `CLAUDE.md` |
| Módulos y páginas nuevos (`src/pages/<nueva>/`) | |

Si un derivado necesita cambiar un archivo del base, hay dos caminos:

- El cambio sirve para cualquier app: va al base (ver abajo).
- Es solo de esa app: mejor un punto de extensión en el base (una opción, un
  `trait`, un callback) que editar el archivo del base en el derivado.

## Traer mejoras del base a un derivado

```bash
just base-status          # qué commits del base faltan
just base-update          # merge de base/main y `just check`
just base-update v0.3.0   # o hasta una versión etiquetada
```

Lee el `CHANGELOG.md` del base antes de actualizar: la sección **Migración**
dice qué ajustar en el derivado cuando un cambio rompe algo.

Si hay conflictos:

- `Cargo.lock`: `git checkout --theirs Cargo.lock && cargo build`, y después
  `git add Cargo.lock`.
- `Cargo.toml`: conserva el `name` del derivado y suma las dependencias de los
  dos lados.
- Cualquier otro archivo: resuélvelo, haz `git add` y `git commit`, y corre
  `just check`.

## Llevar una mejora de un derivado al base

Lo ideal es hacer la mejora directamente en el base y después `just base-update`
en el derivado. Si ya la hiciste en el derivado:

1. En el derivado, deja la mejora en commits propios, sin mezclarla con código
   de la app (`git add -p` ayuda a separarla).
2. En el base:

   ```bash
   just pick ../text-to-speech <sha> [<sha>…]
   ```

   `cherry-pick -x` anota de qué commit viene. Si la mejora dependía de algo de
   la app, generalízala en el base antes del commit.
3. En el base: `just check`, entrada en `CHANGELOG.md` y `git push`.
4. En el derivado, `just base-update`. Git reconoce el cambio repetido y el
   merge sale limpio o con un conflicto mínimo.

## Parches de dependencias

Cuando GPUI u otra dependencia tiene un arreglo integrado pero sin publicar,
el base lleva una copia parcheada en `vendor/` y la engancha con
`[patch.crates-io]` en `Cargo.toml`. `vendor/README.md` dice qué arregla cada
copia y cuándo quitarla. Un derivado no toca `vendor/`: le llega y se le va
con `just base-update`. Si el derivado necesita su propio parche, va en la
misma sección `[patch.crates-io]`.

## Versiones

El base etiqueta versiones (`v0.2.0`) cuando junta cambios que vale la pena
llevar. Cada entrada del `CHANGELOG.md` dice qué cambió y, si rompe algo, cómo
migrar. Un derivado puede quedarse en una versión y saltar a otra cuando
quiera.
