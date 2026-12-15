// Barra GTK independiente del bucle de GPUI. El servicio controla la sesión
// por stdin. El audio viaja directamente de parec a kitt-cohere.
#include "destination.h"
#include <fontconfig/fontconfig.h>
#include <glib-unix.h>
#include <gtk/gtk.h>
#include <math.h>
#include <stdio.h>
#include <unistd.h>

static GtkWidget *window, *label, *wave, *action, *status;
static GSubprocess *mic, *engine;
static GString *pending, *written;
static gboolean stopping, finished, insert_on_finish, copied;
static gboolean automatic, destination, delivered, review;
static double levels[9];
static GdkRGBA accent;
static GtkWidget *mode, *timer;
static gint64 started;
static char *directory;
static int audio_fd = -1;

static void stop_capture(void) {
  if (!stopping && g_getenv("KITT_PORT_SIGNAL"))
    g_print("released\n"), fflush(stdout);
  stopping = TRUE;
  gtk_widget_hide(mode);
  memset(levels, 0, sizeof levels);
  gtk_widget_queue_draw(wave);
  if (audio_fd >= 0) {
    close(audio_fd);
    audio_fd = -1;
  }
  if (mic)
    g_subprocess_send_signal(mic, SIGTERM);
}
static void cancel(void) {
  stop_capture();
  if (engine && !finished)
    g_subprocess_force_exit(engine);
  gtk_main_quit();
}
static gboolean control(gint fd, GIOCondition condition, gpointer unused) {
  char c;
  if ((condition & G_IO_HUP) || read(fd, &c, 1) != 1) {
    cancel();
    return G_SOURCE_REMOVE;
  }
  if (finished) {
    cancel();
    return G_SOURCE_REMOVE;
  }
  stop_capture();
  gtk_label_set_text(GTK_LABEL(status), "Finalizando…");
  return G_SOURCE_CONTINUE;
}
// Indicador circular con la misma paleta y barras redondeadas del reproductor.
static gboolean draw(GtkWidget *widget, cairo_t *cr, gpointer unused) {
  double r = gtk_widget_get_allocated_width(widget) / 2.;
  cairo_translate(cr, r, gtk_widget_get_allocated_height(widget) / 2.);
  cairo_arc(cr, 0, 0, r - 1, 0, 2 * G_PI);
  cairo_set_source_rgba(cr, 1, 1, 1, .06);
  cairo_fill_preserve(cr);
  cairo_set_line_width(cr, 1);
  cairo_set_source_rgba(cr, 1, 1, 1, .10);
  cairo_stroke(cr);
  cairo_set_line_width(cr, 3);
  cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
  for (int i = 0; i < 9; i++) {
    double x = (i - 4) * 4;
    double h = levels[i] * 15;
    if (h > .6)
      gdk_cairo_set_source_rgba(cr, &accent);
    else
      cairo_set_source_rgba(cr, 1, 1, 1, .28);
    cairo_move_to(cr, x, -h);
    cairo_line_to(cr, x, h);
    cairo_stroke(cr);
  }
  return FALSE;
}

typedef enum { INSERT, STOP, COPY, CLOSE } Glyph;
static Glyph primary;
static gboolean draw_icon(GtkWidget *widget, cairo_t *cr, gpointer data) {
  Glyph glyph = GPOINTER_TO_INT(data) == CLOSE ? CLOSE : primary;
  cairo_translate(cr, gtk_widget_get_allocated_width(widget) / 2.,
                  gtk_widget_get_allocated_height(widget) / 2.);
  GdkRGBA ink;
  GtkStyleContext *style = gtk_widget_get_style_context(widget);
  gtk_style_context_get_color(style, gtk_style_context_get_state(style), &ink);
  gdk_cairo_set_source_rgba(cr, &ink);
  cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
  cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
  cairo_set_line_width(cr, 2);
  switch (glyph) {
  case INSERT:
    cairo_move_to(cr, 0, -10);
    cairo_line_to(cr, 0, 5);
    cairo_move_to(cr, -7, -2);
    cairo_line_to(cr, 0, 5);
    cairo_line_to(cr, 7, -2);
    cairo_move_to(cr, -9, 10);
    cairo_line_to(cr, 9, 10);
    break;
  case STOP:
    cairo_set_line_width(cr, 4);
    cairo_rectangle(cr, -6, -6, 12, 12);
    cairo_fill_preserve(cr);
    break;
  case COPY:
    cairo_rectangle(cr, -4, -4, 13, 14);
    cairo_move_to(cr, -8, 4);
    cairo_line_to(cr, -9, 4);
    cairo_line_to(cr, -9, -9);
    cairo_line_to(cr, 4, -9);
    break;
  case CLOSE:
    cairo_move_to(cr, -6, -6);
    cairo_line_to(cr, 6, 6);
    cairo_move_to(cr, -6, 6);
    cairo_line_to(cr, 6, -6);
    break;
  }
  cairo_stroke(cr);
  return FALSE;
}

static gboolean tick(gpointer unused) {
  if (stopping || finished)
    return G_SOURCE_REMOVE;
  int seconds = (g_get_monotonic_time() - started) / G_USEC_PER_SEC;
  char text[32];
  g_snprintf(text, sizeof text, "%d:%02d", seconds / 60, seconds % 60);
  gtk_label_set_text(GTK_LABEL(timer), text);
  return G_SOURCE_CONTINUE;
}
static void preview(const char *partial) {
  const char *history = review ? "" : written->str;
  g_autofree char *confirmed = g_strconcat(
      history, *history && pending->len ? " " : "", pending->str, NULL);
  if (!*confirmed && !*partial && !stopping && started)
    partial = "Habla para empezar…";
  g_autofree char *markup = g_markup_printf_escaped(
      "%s%s<span foreground='#c3c7cf'>%s</span>", confirmed,
      *confirmed && *partial ? " " : "", partial);
  gtk_label_set_markup(GTK_LABEL(label), markup);
  gtk_widget_set_tooltip_text(label, *confirmed ? confirmed : NULL);
}
static void copy_mode(void) {
  destination = automatic = insert_on_finish = FALSE;
  primary = COPY;
  if (review)
    gtk_widget_show_all(window);
  gtk_widget_queue_draw(action);
  gtk_label_set_text(GTK_LABEL(mode), "·  Solo copiar");
  atk_object_set_name(gtk_widget_get_accessible(action),
                      "Copiar texto pendiente");
  gtk_widget_set_tooltip_text(action, "Copiar texto pendiente");
}
static void deliver(void) {
  if (!pending->len || copied)
    return;
  if (destination) {
    g_autofree char *value =
        g_strconcat(delivered ? " " : "", pending->str, NULL);
    if (destination_insert(value)) {
      delivered = TRUE;
      g_string_append(written, value);
      g_string_truncate(pending, 0);
      if (finished)
        gtk_main_quit();
    } else {
      review = TRUE;
      copy_mode();
      preview("");
      stop_capture();
      gtk_label_set_text(GTK_LABEL(status),
                         "Verifica el destino antes de copiar");
      gtk_widget_set_sensitive(action, TRUE);
    }
    return;
  }
  GtkClipboard *clip = gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
  gtk_clipboard_set_text(clip, pending->str, -1);
  gtk_clipboard_store(clip);
  copied = TRUE;
  gtk_widget_hide(mode);
  gtk_label_set_text(GTK_LABEL(status), "Copiado · pega antes de cerrar");
}
static void clicked(void) {
  if (finished) {
    deliver();
    return;
  }
  insert_on_finish = TRUE;
  stop_capture();
  gtk_widget_set_sensitive(action, FALSE);
  gtk_label_set_text(GTK_LABEL(status), "Finalizando…");
}
static void fail(const char *message) {
  automatic = FALSE;
  gtk_widget_show_all(window);
  stop_capture();
  gtk_label_set_text(GTK_LABEL(status), message);
  preview("");
  gtk_widget_set_sensitive(action, FALSE);
}
static void start_mic(void);
static void event(GObject *source, GAsyncResult *res, gpointer unused) {
  GDataInputStream *in = G_DATA_INPUT_STREAM(source);
  g_autofree char *line =
      g_data_input_stream_read_line_finish_utf8(in, res, NULL, NULL);
  if (!line) {
    if (!finished) {
      fail("Error del motor · revisa el modelo");
      finished = TRUE;
      gtk_widget_set_sensitive(action, pending->len > 0);
    }
    return;
  }
  if (!strcmp(line, "ready")) {
    if (!stopping)
      start_mic();
    else {
      cancel();
      return;
    }
  } else if (g_str_has_prefix(line, "level ")) {
    memmove(levels, levels + 1, sizeof(levels) - sizeof(double));
    levels[8] = MIN(1., sqrt(g_ascii_strtod(line + 6, NULL) * 7));
    gtk_widget_queue_draw(wave);
  } else if (g_str_has_prefix(line, "partial ")) {
    preview(line + 8);
  } else if (g_str_has_prefix(line, "review ")) {
    review = TRUE;
    copy_mode();
    stop_capture();
    if (pending->len)
      g_string_append_c(pending, ' ');
    g_string_append(pending, line + 7);
    preview("");
    gtk_label_set_text(GTK_LABEL(status),
                       "Frase corregida · revisa lo ya escrito");
  } else if (g_str_has_prefix(line, "final ")) {
    if (line[6]) {
      if (pending->len)
        g_string_append_c(pending, ' ');
      g_string_append(pending, line + 6);
    }
    preview("");
    if (automatic)
      deliver();
  } else if (!strcmp(line, "done")) {
    finished = TRUE;
    if (!stopping)
      fail("Micrófono desconectado");
    else if (mic && !review && (destination || !delivered))
      gtk_label_set_text(GTK_LABEL(status),
                         pending->len ? "Listo" : "Sin voz detectada");
    preview("");
    gtk_widget_set_sensitive(action, pending->len > 0);
    if (automatic && !pending->len && stopping)
      gtk_main_quit();
    else if (insert_on_finish)
      deliver();
    return;
  }
  g_data_input_stream_read_line_async(in, G_PRIORITY_DEFAULT, NULL, event,
                                      NULL);
}
static void start_mic(void) {
  g_autoptr(GSubprocessLauncher) launcher =
      g_subprocess_launcher_new(G_SUBPROCESS_FLAGS_NONE);
  g_subprocess_launcher_take_stdout_fd(launcher, audio_fd);
  audio_fd = -1;
  mic = g_subprocess_launcher_spawn(launcher, NULL, "parec", "--raw",
                                    "--format=s16le", "--rate=16000",
                                    "--channels=1", "--latency-msec=40", NULL);
  if (!mic)
    fail("No se pudo abrir parec");
  else {
    gtk_label_set_text(GTK_LABEL(status), "Escuchando");
    gtk_widget_show(mode);
    started = g_get_monotonic_time();
    preview("");
    g_timeout_add(250, tick, NULL);
  }
}
static gboolean start(gpointer unused) {
  if (stopping) {
    cancel();
    return G_SOURCE_REMOVE;
  }
  int fds[2];
  if ((!automatic && !gtk_widget_get_mapped(window)) ||
      pipe2(fds, O_CLOEXEC) < 0) {
    fail("No se pudo iniciar la captura");
    return G_SOURCE_REMOVE;
  }
  audio_fd = fds[1];
  g_autoptr(GSubprocessLauncher) launcher =
      g_subprocess_launcher_new(G_SUBPROCESS_FLAGS_STDOUT_PIPE);
  g_subprocess_launcher_take_stdin_fd(launcher, fds[0]);
  g_autofree char *exe = g_build_filename(directory, "kitt-cohere", NULL);
  g_autofree char *libs = g_build_filename(directory, "lib", NULL);
  g_autofree char *model = g_build_filename(directory, "cohere", NULL);
  g_subprocess_launcher_setenv(launcher, "LD_LIBRARY_PATH", libs, TRUE);
  g_subprocess_launcher_setenv(launcher, "OMP_NUM_THREADS", "6", FALSE);
  const char *language = g_getenv("KITT_DICTATION_LANGUAGE");
  engine = g_subprocess_launcher_spawn(launcher, NULL, exe, model,
                                       language ? language : "es",
                                       automatic ? "--auto" : "--manual", NULL);
  if (!engine)
    fail("No se encontró el motor de dictado");
  else {
    g_autoptr(GDataInputStream) in =
        g_data_input_stream_new(g_subprocess_get_stdout_pipe(engine));
    g_data_input_stream_read_line_async(in, G_PRIORITY_DEFAULT, NULL, event,
                                        NULL);
  }
  return G_SOURCE_REMOVE;
}
static GtkWidget *button(Glyph glyph, const char *tip, GCallback callback) {
  GtkWidget *b = gtk_button_new();
  gtk_widget_set_valign(b, GTK_ALIGN_CENTER);
  GtkWidget *icon = gtk_drawing_area_new();
  gtk_widget_set_size_request(icon, 24, 24);
  gtk_container_add(GTK_CONTAINER(b), icon);
  g_signal_connect(icon, "draw", G_CALLBACK(draw_icon), GINT_TO_POINTER(glyph));
  atk_object_set_name(gtk_widget_get_accessible(b), tip);
  gtk_widget_set_tooltip_text(b, tip);
  gtk_widget_set_focus_on_click(b, FALSE);
  g_signal_connect_swapped(b, "clicked", callback, NULL);
  return b;
}
static char *monitor_name(GdkDisplay *display, int index) {
  GdkMonitor *m = gdk_display_get_monitor(display, index);
  const char *model = gdk_monitor_get_model(m);
  return g_strdup_printf("%d · %s", index + 1, model ? model : "Monitor");
}
int main(int argc, char **argv) {
  gdk_set_allowed_backends("x11");

  g_autofree char *path = g_file_read_link("/proc/self/exe", NULL);
  directory = g_path_get_dirname(path);
  g_autofree char *fonts = g_build_filename(directory, "fonts", NULL);
  FcConfigAppFontAddDir(NULL, (const FcChar8 *)fonts);
  gtk_init(&argc, &argv);
  GdkDisplay *display = gdk_display_get_default();
  if (argc > 1 && !strcmp(argv[1], "--monitors")) {
    for (int i = 0; i < gdk_display_get_n_monitors(display); i++) {
      g_autofree char *name = monitor_name(display, i);
      g_print("%s\n", name);
    }
    return 0;
  }
  pending = g_string_new(NULL);
  written = g_string_new(NULL);
  destination = destination_capture();
  automatic = argc > 1 && !strcmp(argv[1], "--auto");
  if (automatic && !destination) {
    // Al hacer clic en la bandeja Shell puede tardar en devolver el foco.
    g_usleep(120000);
    destination = destination_capture();
    if (!destination) {
      g_autoptr(GDBusConnection) bus =
          g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
      if (bus) {
        g_autoptr(GVariant) result = g_dbus_connection_call_sync(
            bus, "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications", "org.freedesktop.Notifications",
            "Notify",
            g_variant_new("(susssasa{sv}i)", "Kitt", 0u, "", "Dictado de Kitt",
                          "Coloca el cursor en un campo de texto editable y "
                          "vuelve a iniciar el dictado.",
                          NULL, NULL, 4500),
            NULL, G_DBUS_CALL_FLAGS_NONE, 1000, NULL, NULL);
        (void)result;
      }
      return 1;
    }
  }
  window = gtk_window_new(GTK_WINDOW_TOPLEVEL);
  GtkWindow *win = GTK_WINDOW(window);
  gtk_window_set_title(win, "Dictado de Kitt");
  gtk_window_set_decorated(win, FALSE);
  gtk_window_set_accept_focus(win, FALSE);
  gtk_window_set_focus_on_map(win, FALSE);
  gtk_window_set_keep_above(win, TRUE);
  gtk_window_set_skip_taskbar_hint(win, TRUE);
  gtk_window_set_type_hint(win, GDK_WINDOW_TYPE_HINT_NOTIFICATION);
  gtk_window_set_resizable(win, FALSE);

  GdkDevice *pointer =
      gdk_seat_get_pointer(gdk_display_get_default_seat(display));
  int x, y;
  gdk_device_get_position(pointer, NULL, &x, &y);
  GdkMonitor *monitor = gdk_display_get_monitor_at_point(display, x, y);
  for (int i = 0; i < gdk_display_get_n_monitors(display); i++) {
    g_autofree char *name = monitor_name(display, i);
    if (!g_strcmp0(name, g_getenv("KITT_MONITOR")))
      monitor = gdk_display_get_monitor(display, i);
  }
  GdkRectangle area;
  gdk_monitor_get_workarea(monitor, &area);
  GdkVisual *visual = gdk_screen_get_rgba_visual(gtk_widget_get_screen(window));
  if (visual)
    gtk_widget_set_visual(window, visual);
  const char *color = g_getenv("KITT_ACCENT");
  if (!color || !gdk_rgba_parse(&accent, color))
    gdk_rgba_parse(&accent, "#f42734");
  g_autofree char *rgb = gdk_rgba_to_string(&accent);
  const char *font = g_getenv("KITT_FONT");
  g_autofree char *family =
      g_strescape(font && *font ? font : "Inter 18pt", NULL);
  g_autofree char *rules = g_strdup_printf(
      "window {background:transparent; color:#f7f7fa;}"
      "box#bar {background:#17191e;padding:15px 17px;border:1px solid "
      "rgba(255,255,255,.13);border-radius:22px;}"
      "label {font-family:\"%s\",\"Inter "
      "18pt\",sans-serif;font-size:15px;color:#f7f7fa;}"
      "label#status {font-size:16px;font-weight:600;}"
      "label#detail "
      "{font-size:13px;color:#c3c7cf;font-feature-settings:'tnum';}"
      "separator {background:rgba(255,255,255,.13);min-width:1px;}"
      "button "
      "{background:transparent;border:0;box-shadow:none;padding:0;min-width:"
      "36px;min-height:36px;"
      "border-radius:99px;color:#c3c7cf;transition:background 120ms;}"
      "button:hover {background:#363940;color:white;}"
      "button#primary "
      "{background:%s;color:white;min-width:52px;min-height:52px;}"
      "button#primary:hover {background:mix(%s,white,.15);}"
      "button#primary:active {background:mix(%s,black,.15);}"
      "button:disabled {opacity:.45;}",
      family, rgb, rgb, rgb);
  GtkCssProvider *css = gtk_css_provider_new();
  gtk_css_provider_load_from_data(css, rules, -1, NULL);
  gtk_style_context_add_provider_for_screen(
      gtk_widget_get_screen(window), GTK_STYLE_PROVIDER(css),
      GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
  g_object_unref(css);
  GtkWidget *box = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12);
  gtk_widget_set_name(box, "bar");
  gtk_container_add(GTK_CONTAINER(window), box);
  wave = gtk_drawing_area_new();
  gtk_widget_set_size_request(wave, 52, 52);
  g_signal_connect(wave, "draw", G_CALLBACK(draw), NULL);
  gtk_container_add(GTK_CONTAINER(box), wave);
  GtkWidget *stack = gtk_box_new(GTK_ORIENTATION_VERTICAL, 4);
  gtk_widget_set_valign(stack, GTK_ALIGN_CENTER);
  gtk_box_pack_start(GTK_BOX(box), stack, TRUE, TRUE, 0);
  GtkWidget *header = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 9);
  gtk_container_add(GTK_CONTAINER(stack), header);
  status = gtk_label_new("Preparando dictado…");
  gtk_widget_set_name(status, "status");
  gtk_label_set_xalign(GTK_LABEL(status), 0);
  gtk_label_set_ellipsize(GTK_LABEL(status), PANGO_ELLIPSIZE_END);
  gtk_container_add(GTK_CONTAINER(header), status);
  mode = gtk_label_new(automatic     ? "·  Automático"
                       : destination ? "·  Manual"
                                     : "·  Solo copiar");
  gtk_widget_set_name(mode, "detail");
  gtk_widget_set_no_show_all(mode, TRUE);
  gtk_container_add(GTK_CONTAINER(header), mode);
  timer = gtk_label_new("0:00");
  gtk_widget_set_name(timer, "detail");
  gtk_box_pack_end(GTK_BOX(header), timer, FALSE, FALSE, 0);
  label = gtk_label_new("");
  gtk_label_set_xalign(GTK_LABEL(label), 0);
  gtk_label_set_ellipsize(GTK_LABEL(label), PANGO_ELLIPSIZE_START);
  gtk_container_add(GTK_CONTAINER(stack), label);
  preview("");
  gtk_container_add(GTK_CONTAINER(box),
                    button(CLOSE, "Cancelar", G_CALLBACK(cancel)));
  GtkWidget *separator = gtk_separator_new(GTK_ORIENTATION_VERTICAL);
  gtk_widget_set_valign(separator, GTK_ALIGN_CENTER);
  gtk_widget_set_size_request(separator, 1, 24);
  gtk_container_add(GTK_CONTAINER(box), separator);
  primary = automatic ? STOP : INSERT;
  action = button(primary, automatic ? "Finalizar" : "Insertar",
                  G_CALLBACK(clicked));
  gtk_widget_set_name(action, "primary");
  if (!destination)
    copy_mode();
  gtk_container_add(GTK_CONTAINER(box), action);
  g_signal_connect(window, "destroy", G_CALLBACK(cancel), NULL);
  int width = MIN(640, area.width - 24);
  gtk_widget_set_size_request(box, width, -1);
  gtk_window_move(win, area.x + (area.width - width) / 2,
                  area.y + (g_strcmp0(g_getenv("KITT_DICTATION_TOP"), "1") == 0
                                ? 40
                                : area.height - 124));
  gtk_widget_set_no_show_all(
      wave, g_strcmp0(g_getenv("KITT_DICTATION_WAVE"), "0") == 0);
  gtk_widget_set_no_show_all(
      timer, g_strcmp0(g_getenv("KITT_DICTATION_TIMER"), "0") == 0);
  if (!automatic)
    gtk_widget_show_all(window);
  g_unix_fd_add(STDIN_FILENO, G_IO_IN | G_IO_HUP, control, NULL);
  g_idle_add(start, NULL);
  gtk_main();
  return 0;
}
