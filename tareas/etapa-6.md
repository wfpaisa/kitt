# Etapa 6: empaquetado y reemplazo del Kitt anterior

Trabajas en `/home/projects/kitt`. Lee `PLAN.md`, `CLAUDE.md` y los resúmenes de las etapas 1–5.
Referencia: `/home/projects/kit/{install.sh,uninstall.sh,scripts/install-common.sh,README.md,LICENSE,LICENSE-HEX,
tests/install_scripts.py}` (no la modifiques).

1. **Scripts**: copia `install.sh`, `uninstall.sh` y `scripts/install-common.sh` de kit y adáptalos. Mismas rutas
   (binario `~/.local/bin/kitt`, `.desktop` `dev.kitt.Kitt.desktop` con `X-Kitt-Installed=true`, iconos de kit,
   `Exec=… app`, `StartupWMClass=dev.kitt.Kitt`). Así, instalar el nuevo **reemplaza** al viejo: `stop_app` cierra el
   Kitt que esté corriendo (viejo o nuevo) antes de copiar. Quita el aviso de la extensión AppIndicator si Shell Bridge
   está activo (`gnome-extensions list | grep shell-bridge@wfelipe.com`) y avisa si falta Shell Bridge.
   Copia `tests/install_scripts.py` y ajústalo si hace falta.
2. **Lanzador del base** (Ajustes → Lanzador, `src/app/launcher.rs`): debe escribir el mismo `.desktop` que
   `install.sh` (nombre, `Exec=… app`, ícono PNG de 512 por ruta absoluta, `X-Kitt-Installed=true`) para que los dos
   caminos no dejen lanzadores duplicados. Haz el cambio mínimo y márcalo con `// kitt:`; si basta con datos de
   `identity.rs`, mejor ahí.
3. **justfile**: agrega recetas de Kitt **al final** en una sección propia (sin tocar las del base):
   `just instalar` (= `./install.sh`), `just desinstalar`.
4. **Licencias**: copia `LICENSE` (MIT) y `LICENSE-HEX` de kit; avisos de Hex en los archivos que vienen de Hex.
5. **README.md**: reemplaza el del base por el de Kitt (desde `kit/README.md`) actualizado: GPUI y plane-rust-base,
   sección de desarrollo con las recetas `just`, órdenes de la CLI, requisitos (Shell Bridge en GNOME o
   AppIndicator), licencia del modelo (CC BY-NC). Conserva una sección corta «Base» con `just base-status` /
   `just base-update`.
6. **`.claude/CLAUDE.md`** del derivado: qué es Kitt, forma de trabajo (Claude escribe `tareas/`, Codex
   `gpt-6.3-astra` bajo implementa con `< /dev/null`, Claude revisa), mapa de módulos (`src/kitt/`, `src/hud/`,
   `src/widget/`, `src/pages/<kitt>/`), archivos del base tocados con `// kitt:` y por qué, y una sección «Estado».
7. **Limpieza**: sin código muerto ni `#[allow(dead_code)]` injustificado; `cargo fmt`.

## Criterios
- `just check` en verde (`cargo build`, `clippy -D warnings`, `cargo test`, todos `--release --offline`).
- `python3 tests/install_scripts.py` pasa (usa rutas temporales con `PREFIX`/`XDG_*`, nunca las del usuario).
- No ejecutes `./install.sh` sobre las rutas reales del usuario: eso lo hace el revisor.
- Sin commit. Resumen en `tareas/etapa-6-resumen.md`.
