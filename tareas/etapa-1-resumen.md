# Etapa 1 · Núcleo de Kitt

- Porté el servicio, la CLI, Phonon, el reproductor, los atajos, la selección, el historial, el traductor, el normalizador y Shell Bridge. Conservé las pruebas y los avisos de Hex. El TSV de referencia contiene 120 casos de oro.
- Conecté el servicio con GPUI mediante un canal de eventos. La bandeja usa ksni y cede el lugar a Shell Bridge cuando aparece. El HUD y el widget tienen lógica y modelo, sin dibujo.
- Adapté el arranque del base para abrir o activar la ventana bajo pedido y seguir en segundo plano al cerrarla. Actualicé la identidad, los íconos, la prueba de colores y los textos en cinco idiomas. El lanzador distingue la entrada oculta del portal.
- Quedan para etapas posteriores las páginas, el dibujo del widget y el HUD, su ubicación y el empaquetado. Falta comprobar en una sesión gráfica la lectura de la selección, la bandeja, Shell Bridge y la reapertura de la ventana. El entorno rechazó el inicio de Xvfb y bloqueó la creación de sockets locales.

Compilación y Clippy en verde en release sin red. Pasaron 207 pruebas y, por separado, las seis que se omiten por defecto, incluidas las de síntesis con modelos locales.
