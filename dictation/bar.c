// Barra GTK independiente del bucle de GPUI. El servicio controla la sesión
// por stdin. El audio viaja directamente de parec a kitt-cohere.
#include "destination.h"
#include <glib-unix.h>
#include <gtk/gtk.h>
#include <math.h>
#include <unistd.h>

static GtkWidget *window, *label, *wave, *action, *status;
static GSubprocess *mic, *engine;
static GString *pending, *written;
static gboolean stopping, finished, insert_on_finish, copied;
static gboolean automatic, destination, delivered, review;
static double levels[13];
static char *directory;
static int audio_fd = -1;

static void stop_capture(void) {
  stopping = TRUE;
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
static gboolean draw(GtkWidget *widget, cairo_t *cr, gpointer unused) {
  cairo_set_line_width(cr, 1.5);
  cairo_set_source_rgb(cr, 0.42, 0.83, 0.78);
  cairo_arc(cr, 23, 23, 21, 0, 2 * G_PI);
  cairo_stroke(cr);
  for (int i = 0; i < 13; i++) {
    double h = 1 + levels[i] * 12;
    cairo_move_to(cr, 8 + i * 2.5, 23 - h);
    cairo_line_to(cr, 8 + i * 2.5, 23 + h);
  }
  cairo_stroke(cr);
  return FALSE;
}
static void preview(const char *partial) {
  const char *history = review ? "" : written->str;
  g_autofree char *confirmed = g_strconcat(
      history, *history && pending->len ? " " : "", pending->str, NULL);
  g_autofree char *markup = g_markup_printf_escaped(
      "%s%s<span foreground='#a5adbc'>%s</span>", confirmed,
      *confirmed && *partial ? " " : "", partial);
  gtk_label_set_markup(GTK_LABEL(label), markup);
  gtk_widget_set_tooltip_text(label, *confirmed ? confirmed : NULL);
}
static void copy_mode(void) {
  destination = automatic = insert_on_finish = FALSE;
  gtk_button_set_label(GTK_BUTTON(action), "⧉");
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
      copy_mode();
      review = TRUE;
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
  stop_capture();
  gtk_label_set_text(GTK_LABEL(status), message);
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
    levels[12] = MIN(1., sqrt(g_ascii_strtod(line + 6, NULL) * 7));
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
    memset(levels, 0, sizeof levels);
    gtk_widget_queue_draw(wave);
    gtk_widget_set_sensitive(action, pending->len > 0);
    if (automatic && delivered && !pending->len)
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
  else
    gtk_label_set_text(GTK_LABEL(status), automatic ? "Escuchando · automático"
                                          : destination
                                              ? "Escuchando · insertar"
                                              : "Escuchando · solo copiar");
}
static gboolean start(gpointer unused) {
  if (stopping) {
    cancel();
    return G_SOURCE_REMOVE;
  }
  int fds[2];
  if (!gtk_widget_get_mapped(window) || pipe2(fds, O_CLOEXEC) < 0) {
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
static GtkWidget *button(const char *text, const char *tip,
                         GCallback callback) {
  GtkWidget *b = gtk_button_new_with_label(text);
  gtk_widget_set_tooltip_text(b, tip);
  gtk_widget_set_focus_on_click(b, FALSE);
  g_signal_connect_swapped(b, "clicked", callback, NULL);
  return b;
}
int main(int argc, char **argv) {
  gdk_set_allowed_backends("x11");
  gtk_init(&argc, &argv);
  g_autofree char *path = g_file_read_link("/proc/self/exe", NULL);
  directory = g_path_get_dirname(path);
  pending = g_string_new(NULL);
  written = g_string_new(NULL);
  destination = destination_capture();
  automatic = destination && argc > 1 && !strcmp(argv[1], "--auto");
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
  GdkDisplay *display = gtk_widget_get_display(window);
  GdkDevice *pointer =
      gdk_seat_get_pointer(gdk_display_get_default_seat(display));
  int x, y;
  gdk_device_get_position(pointer, NULL, &x, &y);
  GdkMonitor *monitor = gdk_display_get_monitor_at_point(display, x, y);
  GdkRectangle area;
  gdk_monitor_get_workarea(monitor, &area);
  GtkCssProvider *css = gtk_css_provider_new();
  gtk_css_provider_load_from_data(
      css,
      "window {background:#17191e;color:#f6f7fa;} box#bar "
      "{padding:12px;border:1px solid #646973;border-radius:16px;}"
      "label {font:16px Sans;} label#status {font:12px Sans;color:#8ddacc;}"
      "button "
      "{background:#30353f;color:white;border:none;border-radius:24px;min-"
      "width:30px;min-height:34px;font:18px Sans;}"
      "button:hover {background:#485366;}",
      -1, NULL);
  gtk_style_context_add_provider_for_screen(
      gtk_widget_get_screen(window), GTK_STYLE_PROVIDER(css),
      GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
  GtkWidget *box = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 12);
  gtk_widget_set_name(box, "bar");
  gtk_container_add(GTK_CONTAINER(window), box);
  wave = gtk_drawing_area_new();
  gtk_widget_set_size_request(wave, 46, 46);
  g_signal_connect(wave, "draw", G_CALLBACK(draw), NULL);
  gtk_container_add(GTK_CONTAINER(box), wave);
  GtkWidget *stack = gtk_box_new(GTK_ORIENTATION_VERTICAL, 3);
  gtk_container_add(GTK_CONTAINER(box), stack);
  status = gtk_label_new("Preparando Cohere…");
  gtk_widget_set_name(status, "status");
  gtk_label_set_xalign(GTK_LABEL(status), 0);
  gtk_container_add(GTK_CONTAINER(stack), status);
  label = gtk_label_new("");
  gtk_label_set_xalign(GTK_LABEL(label), 0);
  gtk_label_set_ellipsize(GTK_LABEL(label), PANGO_ELLIPSIZE_START);
  gtk_widget_set_size_request(label, 420, -1);
  gtk_container_add(GTK_CONTAINER(stack), label);
  action = button(automatic ? "■" : "↓", automatic ? "Finalizar" : "Insertar",
                  G_CALLBACK(clicked));
  if (!destination)
    copy_mode();
  gtk_container_add(GTK_CONTAINER(box), action);
  gtk_container_add(GTK_CONTAINER(box),
                    button("×", "Cancelar", G_CALLBACK(cancel)));
  g_signal_connect(window, "destroy", G_CALLBACK(cancel), NULL);

  gtk_window_move(win, area.x + (area.width - 640) / 2,
                  area.y + area.height - 120);
  gtk_widget_show_all(window);
  g_unix_fd_add(STDIN_FILENO, G_IO_IN | G_IO_HUP, control, NULL);
  g_idle_add(start, NULL);
  gtk_main();
  return 0;
}
