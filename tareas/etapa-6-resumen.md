# Etapa 6 · Empaquetado y reemplazo

- El instalador compila sin red, solicita el cierre con `kitt salir` y espera hasta cinco segundos por el candado compartido. Si sigue ocupado, conserva el binario. Reutiliza las rutas, los íconos y la identidad de la versión anterior.
- Ajustes y el instalador escriben `dev.kitt.Kitt.desktop` con el mismo contenido para un mismo ejecutable. La prueba de Rust compara la entrada con la plantilla del script. Ajustes usa la ruta del proceso en ejecución.
- GNOME recibe un aviso si Shell Bridge falta en la lista de extensiones y otro sobre AppIndicator si faltan ambas. La lista indica presencia. El permiso y el funcionamiento de la extensión se verifican en la sesión gráfica.
- La desinstalación conserva los datos. La purga confirmada incluye las preferencias GPUI en `dev.kitt.Kitt/prefs.json` y deja intactos los archivos vecinos.
- Añadí las recetas `just instalar` y `just desinstalar`, las licencias, el README y la guía del derivado. Retiré el arranque y la bandeja sin uso del base, junto con dos variantes sin uso de Shell Bridge.

## Verificación

- Pasaron `just check` (227 pruebas, seis opcionales omitidas), `cargo clippy --release --offline --all-targets -- -D warnings`, `cargo fmt --check`, `git diff --check` y la comprobación de sintaxis de los scripts.
- Pasó `python3 tests/install_scripts.py` con PREFIX y rutas XDG temporales. Se simularon el cliente de cierre y las extensiones de GNOME. Se comprobaron el candado, el reemplazo, los avisos, la conservación de datos y la purga.
- Queda al revisor la instalación real y la prueba gráfica. Sin cambios en el proyecto de referencia ni commit.
