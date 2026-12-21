// Barra GTK independiente del bucle de GPUI. El servicio controla la sesión
// por stdin. El audio viaja directamente de parec a kitt-cohere.
#include "destination.h"
#include <fontconfig/fontconfig.h>
#include <glib-unix.h>
#include <gtk/gtk.h>
#include <math.h>
#include <stdio.h>
#include <unistd.h>

static GtkWidget *window, *label, *wave, *action, *copy_button, *srt_button,
    *controls,
    *close_control;
static GSubprocess *mic, *engine;
static GString *pending, *written;
static gboolean receiving, model_ready;
static GtkWidget *spinner;
static gboolean stopping, finished, insert_on_finish, copy_on_finish, copy_srt;
static gboolean paste;
static gboolean editor_bridge, automatic, hidden, destination, delivered, destination_lost;
// Nivel del micrófono, el que se ve (suavizado por cuadro) y el reloj de la onda.
static double peak, envelope, shown, wave_time;
static GtkWidget *overlay;
// La ventana transparente no cambia de geometría. Solo la cápsula centrada
// recibe eventos, incluso durante la transición.
static GtkWidget *content;
static int max_width, text_width = 172, current_width = 172, initial_width;
static gint64 transition_start;
static guint animation;
static void input_region(GtkWidget *widget, GtkAllocation *allocation,
                         gpointer unused) {
  if (!gtk_widget_get_realized(window))
    return;
  int x, y;
  if (!gtk_widget_translate_coordinates(widget, window, 0, 0, &x, &y))
    return;
  cairo_rectangle_int_t rect = {x, y, allocation->width, allocation->height};
  cairo_region_t *region = cairo_region_create_rectangle(&rect);
  gtk_widget_input_shape_combine_region(window, region);
  cairo_region_destroy(region);
}
// XWayland puede mapear la barra antes de aplicar la posición solicitada.
static int bar_x, bar_y;
static gint64 map_started;
static gboolean reveal_positioned(GtkWidget *widget, GdkFrameClock *clock,
                                  gpointer unused) {
  int x, y;
  gtk_window_get_position(GTK_WINDOW(window), &x, &y);
  // El gestor de ventanas puede ajustar las coordenadas al área disponible.
  if ((x != bar_x || y != bar_y) && g_get_monotonic_time() - map_started < 200000)
    return G_SOURCE_CONTINUE;
  gtk_widget_set_opacity(widget, 1.);
  return G_SOURCE_REMOVE;
}
static void mapped(GtkWidget *widget, gpointer unused) {
  GtkAllocation allocation;
  gtk_widget_get_allocation(widget, &allocation);
  input_region(widget, &allocation, NULL);
  map_started = g_get_monotonic_time();
  gtk_widget_set_opacity(widget, 0.);
  gtk_widget_add_tick_callback(widget, reveal_positioned, NULL, NULL);
}
static gboolean resize_step(GtkWidget *widget, GdkFrameClock *clock,
                            gpointer unused) {
  double t = CLAMP((gdk_frame_clock_get_frame_time(clock) - transition_start) /
                       200000.,
                   0., 1.);
  double ease = 1. - (1. - t) * (1. - t) * (1. - t);
  current_width =
      initial_width + (int)round((text_width - initial_width) * ease);
  gtk_widget_set_size_request(content, current_width - 35, 32);
  if (t < 1.)
    return G_SOURCE_CONTINUE;
  animation = 0;
  return G_SOURCE_REMOVE;
}
static void fit_bar(void) {
  static int target;
  text_width = MIN(text_width, max_width);
  if (target == text_width)
    return;
  target = text_width;
  if (!gtk_widget_get_mapped(window)) {
    current_width = text_width;
    gtk_widget_set_size_request(content, current_width - 35, 32);
    return;
  }
  initial_width = current_width;
  transition_start = g_get_monotonic_time();
  if (!animation)
    animation = gtk_widget_add_tick_callback(window, resize_step, NULL, NULL);
}

// Agrupar tres muestras por paso y dejar caer el nivel más lentamente.
static gboolean animate_wave(gpointer unused) {
  if (stopping || finished)
    return G_SOURCE_REMOVE;
  double normalized = CLAMP((peak - .009) / .105, 0., 1.);
  double target = pow(normalized, .75);
  peak = 0;
  envelope += (target - envelope) * (target > envelope ? .78 : .36);
  if (envelope < .035)
    envelope = 0;
  return G_SOURCE_CONTINUE;
}
// Redibuja la onda en cada cuadro; se detiene con la captura.
static gboolean wave_frame(GtkWidget *widget, GdkFrameClock *clock,
                           gpointer unused) {
  if (stopping || finished) {
    shown = 0;
    gtk_widget_queue_draw(widget);
    return G_SOURCE_REMOVE;
  }
  wave_time = gdk_frame_clock_get_frame_time(clock) / 1e6;
  shown += (envelope - shown) * (envelope > shown ? .35 : .12);
  gtk_widget_queue_draw(widget);
  return G_SOURCE_CONTINUE;
}
static GdkRGBA accent;
static GtkWidget *timer;
static GdkPixbuf *cursor_icon, *copy_icon, *srt_icon;
static gint64 started;
static char *directory;
static int audio_fd = -1;

static void stop_capture(void) {
  if (!stopping && g_getenv("KITT_PORT_SIGNAL")) {
    g_print("released\n");
    fflush(stdout);
  }
  stopping = TRUE;
  envelope = shown = 0;
  gtk_widget_queue_draw(wave);
  if (audio_fd >= 0) {
    close(audio_fd);
    audio_fd = -1;
  }
  if (mic) {
    g_subprocess_send_signal(mic, SIGTERM);
    g_clear_object(&mic);
  }
}
static void cancel(void) {
  stop_capture();
  if (engine && !finished)
    g_subprocess_force_exit(engine);
  gtk_main_quit();
}
// Distinguir una cancelación explícita de un cierre inesperado del servicio.
static void discard(void) {
  if (g_getenv("KITT_PORT_SIGNAL")) {
    g_print("discard\n");
    fflush(stdout);
  }
  cancel();
}
static void clicked(void);
static void copy_mode(void);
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
  // Al pasar a lectura, ocultar la barra mientras llega el último tramo.
  if (c == 'r') {
    hidden = TRUE;
    gtk_widget_hide(window);
  }
  if (!stopping) {
    clicked();
    // Detener el micrófono antes de consultar el foco por AT-SPI.
    if (c == 's' && !editor_bridge && !automatic && !destination_lost) {
      // Only refresh the original field. Never retarget a different editor.
      if (destination && !destination_refresh()) {
        destination_lost = TRUE;
        copy_mode();
      }
    }
  }
  return G_SOURCE_CONTINUE;
}
// La onda del indicador de texto a voz en miniatura: nueve líneas finas, más
// altas al centro, con la misma ondulación. El micrófono decide cuánto suben.
static void line_rect(cairo_t *cr, double x, double h, double w) {
  double r = MIN(1., MIN(w, h) / 2.), y = -h / 2.;
  cairo_new_sub_path(cr);
  cairo_arc(cr, x + w / 2. - r, y + r, r, -G_PI / 2., 0);
  cairo_arc(cr, x + w / 2. - r, y + h - r, r, 0, G_PI / 2.);
  cairo_arc(cr, x - w / 2. + r, y + h - r, r, G_PI / 2., G_PI);
  cairo_arc(cr, x - w / 2. + r, y + r, r, G_PI, 3. * G_PI / 2.);
  cairo_close_path(cr);
}
static gboolean draw(GtkWidget *widget, cairo_t *cr, gpointer unused) {
  cairo_translate(cr, gtk_widget_get_allocated_width(widget) / 2.,
                  gtk_widget_get_allocated_height(widget) / 2.);
  double t = wave_time, energy = CLAMP(shown, 0., 1.);
  for (int i = -4; i <= 4; i++) {
    double a = fabs(i * 4. / 18.);
    double env = exp(-1.5 * a * a);
    double core = 1. + .28 * exp(-7.5 * a * a);
    double w1 = .5 + .5 * sin(a * 7. - t * 7.4);
    double w2 = .5 + .5 * sin(a * 12.5 - t * 11.2 + .9);
    double band = .18 + .82 * pow(.62 * w1 + .38 * w2, 1.45);
    double rest = (2.6 + 1.1 * sin(a * 3.8 - t * 2.1)) * env;
    double h = CLAMP((rest + energy * 24. * band * env) * core, 2.4, 28.);
    double white = .14 * MIN(1., h / 24.);
    cairo_set_source_rgba(cr, accent.red + (1. - accent.red) * white,
                          accent.green + (1. - accent.green) * white,
                          accent.blue + (1. - accent.blue) * white,
                          .25 + .71 * MIN(1., h / 16.));
    line_rect(cr, i * 4., h, 2.4);
    cairo_fill(cr);
  }
  return FALSE;
}

typedef enum { INSERT, COPY, SRT, CLOSE } Glyph;
static gboolean draw_icon(GtkWidget *widget, cairo_t *cr, gpointer data) {
  Glyph glyph = GPOINTER_TO_INT(data);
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
    if (cursor_icon) {
      gdk_cairo_set_source_pixbuf(cr, cursor_icon, -10, -10);
      cairo_paint(cr);
    } else {
      cairo_move_to(cr, -4, -7);
      cairo_line_to(cr, 4, -7);
      cairo_move_to(cr, 0, -7);
      cairo_line_to(cr, 0, 7);
      cairo_move_to(cr, -4, 7);
      cairo_line_to(cr, 4, 7);
    }
    break;
  case COPY:
    if (copy_icon) {
      gdk_cairo_set_source_pixbuf(cr, copy_icon, -10, -10);
      cairo_paint(cr);
      break;
    }
    cairo_rectangle(cr, -4, -4, 13, 14);
    cairo_move_to(cr, -8, 4);
    cairo_line_to(cr, -9, 4);
    cairo_line_to(cr, -9, -9);
    cairo_line_to(cr, 4, -9);
    break;
  case SRT:
    if (srt_icon) {
      gdk_cairo_set_source_pixbuf(cr, srt_icon, -10, -10);
      cairo_paint(cr);
      break;
    }
    cairo_move_to(cr, 0, -7);
    cairo_line_to(cr, 0, 7);
    break;
  case CLOSE:
    cairo_set_line_width(cr, 1.5);
    cairo_move_to(cr, -3, -3);
    cairo_line_to(cr, 3, 3);
    cairo_move_to(cr, -3, 3);
    cairo_line_to(cr, 3, -3);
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
// El dictado completo permanece en pending/written. Dibujar la línea
// sin elipsis permite desplazarla por píxeles en vez de saltar entre palabras.
static double scroll_x, scroll_from, scroll_to;
static gint64 scroll_start;
static guint scrolling;

static gboolean scroll_step(GtkWidget *widget, GdkFrameClock *clock,
                            gpointer unused) {
  double t = CLAMP(
      (gdk_frame_clock_get_frame_time(clock) - scroll_start) / 185000., 0., 1.);
  scroll_x = scroll_from + (scroll_to - scroll_from) * t * t * (3. - 2. * t);
  gtk_widget_queue_draw(widget);
  if (t < 1.)
    return G_SOURCE_CONTINUE;
  scrolling = 0;
  return G_SOURCE_REMOVE;
}
static gboolean draw_text(GtkWidget *widget, cairo_t *cr, gpointer unused) {
  g_autoptr(PangoLayout) line =
      pango_layout_copy(gtk_label_get_layout(GTK_LABEL(widget)));
  pango_layout_set_ellipsize(line, PANGO_ELLIPSIZE_NONE);
  pango_layout_set_width(line, -1);
  int pixels, height;
  pango_layout_get_pixel_size(line, &pixels, &height);
  int width = gtk_widget_get_allocated_width(widget);
  int available = width + MAX(0, text_width - current_width);
  double target = MAX(0, pixels - available);
  if (target != scroll_to) {
    scroll_from = scroll_x;
    scroll_to = target;
    scroll_start = g_get_monotonic_time();
    if (!scrolling)
      scrolling = gtk_widget_add_tick_callback(widget, scroll_step, NULL, NULL);
  }
  cairo_save(cr);
  cairo_rectangle(cr, 0, 0, width, gtk_widget_get_allocated_height(widget));
  cairo_clip(cr);
  // Las correcciones pueden acortar una frase de golpe.
  double offset = MIN(scroll_x, MAX(0, pixels - width));
  cairo_move_to(cr, -offset,
                (gtk_widget_get_allocated_height(widget) - height) / 2);
  cairo_set_source_rgb(cr, .97, .97, .98);
  pango_cairo_show_layout(cr, line);
  cairo_restore(cr);
  return TRUE;
}
// Palabras provisionales en pantalla. Cada hipótesis nueva se alinea con la
// anterior por la subsecuencia común más larga: las palabras que reemplazan a
// otras destellan en rojo y las que solo se agregan al final aparecen sin más.
#define FLASH_HOLD 350000
#define FLASH_TOTAL 1400000
typedef struct {
  char *text;
  gint64 flash;
} Word;
static GArray *words;
static char *shown_confirmed;
static guint flashing;

static char *normalize(const char *word) {
  GString *out = g_string_new(NULL);
  for (const char *p = word; *p; p = g_utf8_next_char(p)) {
    gunichar c = g_utf8_get_char(p);
    if (g_unichar_isalnum(c))
      g_string_append_unichar(out, g_unichar_tolower(c));
  }
  return g_string_free(out, FALSE);
}
static void clear_word(gpointer word) { g_free(((Word *)word)->text); }

static void morph(const char *partial, gint64 now) {
  g_auto(GStrv) tokens = g_strsplit_set(partial, " \t\n", -1);
  GPtrArray *next = g_ptr_array_new();
  for (char **t = tokens; *t; t++)
    if (**t)
      g_ptr_array_add(next, *t);
  guint n = words->len, m = next->len;
  char **a = g_new0(char *, n + 1), **b = g_new0(char *, m + 1);
  for (guint i = 0; i < n; i++)
    a[i] = normalize(g_array_index(words, Word, i).text);
  for (guint j = 0; j < m; j++)
    b[j] = normalize(next->pdata[j]);
  guint16 *dp = g_new0(guint16, (n + 1) * (m + 1));
#define DP(i, j) dp[(i) * (m + 1) + (j)]
  for (int i = n - 1; i >= 0; i--)
    for (int j = m - 1; j >= 0; j--)
      DP(i, j) = !strcmp(a[i], b[j]) ? DP(i + 1, j + 1) + 1
                                     : MAX(DP(i + 1, j), DP(i, j + 1));
  int *map = g_new(int, m + 1);
  for (guint j = 0; j < m; j++)
    map[j] = -1;
  for (guint i = 0, j = 0; i < n && j < m;) {
    if (!strcmp(a[i], b[j]))
      map[j++] = i++;
    else if (DP(i + 1, j) >= DP(i, j + 1))
      i++;
    else
      j++;
  }
#undef DP
  GArray *result = g_array_sized_new(FALSE, FALSE, sizeof(Word), m);
  g_array_set_clear_func(result, clear_word);
  int previous = -1, gap = 0;
  for (guint j = 0; j < m; j++) {
    Word word = {g_strdup(next->pdata[j]), 0};
    if (map[j] >= 0) {
      // La misma palabra con otra puntuación o mayúscula conserva su destello.
      word.flash = g_array_index(words, Word, map[j]).flash;
      previous = map[j];
    } else {
      if (j == 0 || map[j - 1] >= 0) {
        int following = n;
        for (guint k = j + 1; k < m; k++)
          if (map[k] >= 0) {
            following = map[k];
            break;
          }
        gap = following - previous - 1;
      }
      if (gap-- > 0)
        word.flash = now;
    }
    g_array_append_val(result, word);
  }
  g_strfreev(a);
  g_strfreev(b);
  g_free(dp);
  g_free(map);
  g_ptr_array_free(next, TRUE);
  g_array_unref(words);
  words = result;
}

// Devuelve si queda algún destello activo.
static gboolean render(void) {
  gint64 now = g_get_monotonic_time();
  gboolean active = FALSE;
  GString *markup = g_string_new(NULL);
  g_autofree char *head = g_markup_escape_text(shown_confirmed, -1);
  g_string_append(markup, head);
  for (guint i = 0; i < words->len; i++) {
    Word *word = &g_array_index(words, Word, i);
    g_autofree char *text = g_markup_escape_text(word->text, -1);
    gint64 age = now - word->flash;
    if (i || *shown_confirmed)
      g_string_append_c(markup, ' ');
    if (word->flash && age < FLASH_TOTAL) {
      active = TRUE;
      double fade = age < FLASH_HOLD ? 1.
                                     : 1. - (double)(age - FLASH_HOLD) /
                                                (FLASH_TOTAL - FLASH_HOLD);
      g_string_append_printf(markup,
                             "<span foreground='#ffffff' background='#e01b24' "
                             "bgalpha='%d%%'>%s</span>",
                             MAX(1, (int)round(fade * 100)), text);
    } else {
      // La última palabra sigue formándose.
      g_string_append_printf(markup, "<span foreground='%s'>%s</span>",
                             i + 1 == words->len ? "#ff525e" : "#c3c7cf",
                             text);
    }
  }
  gtk_label_set_markup(GTK_LABEL(label), markup->str);
  g_string_free(markup, TRUE);
  return active;
}
static gboolean flash_step(gpointer unused) {
  if (render())
    return G_SOURCE_CONTINUE;
  flashing = 0;
  return G_SOURCE_REMOVE;
}

// Acotar tanto las mediciones de Pango como la matriz de alineación.
// El límite en caracteres también cubre idiomas sin espacios entre palabras.
static const char *recent(const char *end, const char *begin) {
  const char *p = end;
  int spaces = 0;
  for (int i = 0; i < 256 && p > begin; i++) {
    const char *prev = g_utf8_prev_char(p);
    if (g_unichar_isspace(g_utf8_get_char(prev)) && ++spaces == 24)
      break;
    p = prev;
  }
  return p;
}
static const char *tail(const GString *text) {
  return recent(text->str + text->len, text->str);
}
static void preview(const char *partial) {
  if (hidden)
    return;
  const char *history = destination_lost ? "" : tail(written);
  g_autofree char *combined = g_strconcat(
      history, *history && pending->len ? " " : "", tail(pending), NULL);
  g_autofree char *confirmed = g_strdup(recent(combined + strlen(combined), combined));
  partial = recent(partial + strlen(partial), partial);
  gboolean placeholder = !*confirmed && !*partial;
  if (placeholder) {
    partial = stopping ? "Sin voz detectada" : "";
    if (stopping)
      text_width = MAX(text_width, 270);
  } else if (!automatic && text_width < max_width) {
    g_autofree char *line = g_strconcat(confirmed, " ", partial, NULL);
    g_autoptr(PangoLayout) layout = gtk_widget_create_pango_layout(label, line);
    int pixels = 0;
    pango_layout_get_pixel_size(layout, &pixels, NULL);
    text_width = MAX(text_width, MIN(max_width, pixels + 160));
  }
  fit_bar();
  if (placeholder)
    g_array_set_size(words, 0);
  morph(partial, g_get_monotonic_time());
  g_free(shown_confirmed);
  shown_confirmed = g_steal_pointer(&confirmed);
  if (placeholder && words->len) {
    // El aviso no es una palabra en formación.
    g_autofree char *text = g_markup_printf_escaped(
        "<span foreground='#c3c7cf'>%s</span>", partial);
    gtk_label_set_markup(GTK_LABEL(label), text);
  } else if (render() && !flashing) {
    flashing = g_timeout_add(33, flash_step, NULL);
  }
  gtk_widget_set_tooltip_text(label,
                              *shown_confirmed ? shown_confirmed : NULL);
}
static void notify_user(const char *message) {
  g_autoptr(GDBusConnection) bus =
      g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
  if (bus) {
    g_autoptr(GVariant) result = g_dbus_connection_call_sync(
        bus, "org.freedesktop.Notifications", "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications", "Notify",
        g_variant_new("(susssasa{sv}i)", "Kitt", 0u, "", "Dictado de Kitt",
                      message, NULL, NULL, 4500),
        NULL, G_DBUS_CALL_FLAGS_NONE, 1000, NULL, NULL);
    (void)result;
  }
}
static void copy_mode(void) {
  destination = automatic = insert_on_finish = FALSE;
  if (destination_lost && !hidden)
    gtk_widget_show_all(window);
  gtk_widget_set_sensitive(action, FALSE);
  gtk_widget_set_tooltip_text(action,
                              "No hay un campo de escritura disponible");
  gtk_widget_set_sensitive(copy_button, TRUE);
  if (srt_button)
    gtk_widget_set_sensitive(srt_button, TRUE);
}
static void copy_text(void) {
  if (!pending->len)
    return;
  // Kitt conserva la propiedad del portapapeles tras cerrar este proceso.
  if (g_getenv("KITT_PORT_SIGNAL")) {
    // Con «srt», Kitt copia los subtítulos armados con los tiempos por palabra.
    g_print("%s %s\n", copy_srt ? "srt" : "copy", pending->str);
    fflush(stdout);
    gtk_main_quit();
    return;
  }
  GtkClipboard *clip = gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
  gtk_clipboard_set_text(clip, pending->str, -1);
  gtk_clipboard_store(clip);
  gtk_main_quit();
}
static void deliver(void) {
  if (!pending->len || !destination)
    return;
  g_autofree char *value = g_strconcat(
      delivered && !g_utf8_strchr(".,;:!?…", -1, g_utf8_get_char(pending->str))
          ? " "
          : "",
      pending->str, NULL);
  if (destination_insert(value)) {
    delivered = TRUE;
    g_string_append(written, value);
    g_string_truncate(pending, 0);
    if (finished)
      gtk_main_quit();
  } else {
    destination_lost = TRUE;
    copy_mode();
    preview("");
    stop_capture();
    gtk_widget_set_tooltip_text(copy_button,
                                "Cambió el destino · Copiar texto pendiente");
  }
}
static void finish_capture(gboolean copy) {
  if (finished) {
    if (copy)
      copy_text();
    else
      deliver();
    return;
  }
  if (stopping)
    return;
  copy_on_finish = copy;
  insert_on_finish = !copy && destination && !automatic;
  stop_capture();
  gtk_widget_set_sensitive(action, FALSE);
  gtk_widget_set_sensitive(copy_button, FALSE);
  if (srt_button)
    gtk_widget_set_sensitive(srt_button, FALSE);
  if (!hidden) {
    gtk_widget_set_tooltip_text(spinner, "Finalizando dictado…");
    gtk_widget_show(spinner);
    gtk_spinner_start(GTK_SPINNER(spinner));
    if (!pending->len)
      gtk_label_set_text(GTK_LABEL(label), "Finalizando…");
  }
}
static void clicked(void) { finish_capture(FALSE); }
static void copy_clicked(void) {
  copy_srt = FALSE;
  finish_capture(TRUE);
}
static void srt_clicked(void) {
  copy_srt = TRUE;
  finish_capture(TRUE);
}
static void stop_loading(void) {
  gtk_spinner_stop(GTK_SPINNER(spinner));
  gtk_widget_hide(spinner);
}
static void signal_recording(void) {
  if (model_ready && receiving && !stopping && g_getenv("KITT_PORT_SIGNAL")) {
    g_print("recording\n");
    fflush(stdout);
  }
}
static void fail(const char *message) {
  stop_loading();
  automatic = FALSE;
  stop_capture();
  if (hidden) {
    notify_user(message);
    gtk_main_quit();
    return;
  }
  gtk_widget_show_all(window);
  text_width = max_width;
  fit_bar();
  gtk_label_set_text(GTK_LABEL(label), message);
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
      gtk_widget_set_sensitive(action, destination && pending->len > 0);
      gtk_widget_set_sensitive(copy_button, pending->len > 0);
      if (srt_button)
        gtk_widget_set_sensitive(srt_button, pending->len > 0);
    }
    return;
  }
  if (!strcmp(line, "ready")) {
    model_ready = TRUE;
    if (!stopping)
      stop_loading();
    signal_recording();
    // EOF durante la carga también tiene resultados pendientes.
  } else if (g_str_has_prefix(line, "level ")) {
    if (!receiving) {
      receiving = TRUE;
      signal_recording();
    }
    if (!stopping)
      peak = MAX(peak, g_ascii_strtod(line + 6, NULL));
  } else if (g_str_has_prefix(line, "words ") ||
             g_str_has_prefix(line, "checkpoint ")) {
    if (g_getenv("KITT_PORT_SIGNAL")) {
      g_print("%s\n", line);
      fflush(stdout);
    }
  } else if (g_str_has_prefix(line, "partial ")) {
    if (!stopping)
      preview(line + 8);
  } else if (g_str_has_prefix(line, "final ")) {
    if (line[6]) {
      if (pending->len)
        g_string_append_c(pending, ' ');
      g_string_append(pending, line + 6);
    }
    if (!stopping)
      preview("");
    if (automatic)
      deliver();
  } else if (!strcmp(line, "done")) {
    stop_loading();
    finished = TRUE;
    gboolean requested = stopping;
    if (!requested)
      fail("Micrófono desconectado");
    else
      preview("");
    gtk_widget_set_sensitive(action, destination && pending->len > 0);
    gtk_widget_set_sensitive(copy_button, pending->len > 0);
    if (srt_button)
      gtk_widget_set_sensitive(srt_button, pending->len > 0);
    gboolean managed = g_getenv("KITT_PORT_SIGNAL") != NULL;
    g_autofree char *transcript = NULL;
    if (requested && !copy_on_finish && managed && (written->len || pending->len))
      transcript = g_strconcat(written->str, written->len && pending->len ? " " : "",
                               pending->str, NULL);
    if (insert_on_finish && !paste)
      deliver();
    gboolean switched = destination_lost && destination_inactive();
    if (transcript) {
      const char *event = editor_bridge ? "insert" : switched ? "copy" : "last";
      g_print("%s %s\n", event, transcript);
      fflush(stdout);
    }
    if (editor_bridge && requested && !copy_on_finish) {
      gtk_main_quit();
    } else if (hidden) {
      if (destination_lost || (!destination && pending->len))
        notify_user(
            "El destino cambió. Puedes recuperar el dictado en Voz a texto.");
      gtk_main_quit();
    } else if (copy_on_finish && pending->len)
      copy_text();
    else if (requested && !destination_lost && !pending->len)
      gtk_main_quit();
    // The widget now owns the transcript, even if focus changed while
    // waiting for the last segment. Standalone bars keep their copy button.
    if (requested && managed && destination_lost && !hidden && !copy_on_finish)
      gtk_main_quit();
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
    started = g_get_monotonic_time();
    preview("");
    g_timeout_add(250, tick, NULL);
    if (!hidden && gtk_widget_get_visible(wave)) {
      g_timeout_add(90, animate_wave, NULL);
      gtk_widget_add_tick_callback(wave, wave_frame, NULL, NULL);
    }
  }
}
static gboolean start(gpointer unused) {
  if (stopping) {
    cancel();
    return G_SOURCE_REMOVE;
  }
  int fds[2];
  if ((!hidden && !gtk_widget_get_mapped(window)) ||
      pipe2(fds, O_CLOEXEC) < 0) {
    fail("No se pudo iniciar la captura");
    return G_SOURCE_REMOVE;
  }
  audio_fd = fds[1];
  g_autoptr(GSubprocessLauncher) launcher =
      g_subprocess_launcher_new(G_SUBPROCESS_FLAGS_STDOUT_PIPE);
  g_subprocess_launcher_take_stdin_fd(launcher, fds[0]);
  g_autofree char *exe = g_build_filename(directory, "kitt-cohere", NULL);
  g_autofree char *model = g_build_filename(directory, "cohere", NULL);
  const char *language = g_getenv("KITT_DICTATION_LANGUAGE");
  engine = g_subprocess_launcher_spawn(launcher, NULL, exe, model,
                                       language ? language : "es",
                                       automatic ? "--auto" : "--manual", NULL);
  if (!engine)
    fail("No se encontró el motor de dictado");
  else {
    start_mic();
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
  gtk_widget_set_size_request(icon, glyph == CLOSE ? 14 : 22,
                              glyph == CLOSE ? 14 : 22);
  gtk_container_add(GTK_CONTAINER(b), icon);
  g_signal_connect(icon, "draw", G_CALLBACK(draw_icon), GINT_TO_POINTER(glyph));
  atk_object_set_name(gtk_widget_get_accessible(b), tip);
  gtk_widget_set_tooltip_text(b, tip);
  gtk_widget_set_focus_on_click(b, FALSE);
  g_signal_connect_swapped(b, "clicked", callback, NULL);
  return b;
}
static gboolean hover(GtkWidget *widget, GdkEventCrossing *event,
                      gpointer unused) {
  if (event->detail == GDK_NOTIFY_INFERIOR)
    return FALSE;
  gboolean show = event->type == GDK_ENTER_NOTIFY;

  if (show && !editor_bridge && !automatic && (!stopping || finished)) {
    // Hovering must not discard the original target before stop.
    gboolean available = destination && destination_refresh();
    gtk_widget_set_sensitive(action, available && (!finished || pending->len));
    gtk_widget_set_tooltip_text(action, available ? "Insertar" :
                                "No hay un campo de escritura disponible");
  }
  gtk_revealer_set_reveal_child(GTK_REVEALER(controls), show);
  gtk_revealer_set_reveal_child(GTK_REVEALER(close_control), show);
  return FALSE;
}
static GtkWidget *reveal(GtkWidget *child,
                         GtkRevealerTransitionType transition) {
  GtkWidget *r = gtk_revealer_new();
  gtk_revealer_set_transition_type(GTK_REVEALER(r), transition);
  gtk_revealer_set_transition_duration(GTK_REVEALER(r), 160);
  gtk_container_add(GTK_CONTAINER(r), child);
  return r;
}
static char *monitor_name(GdkDisplay *display, int index) {
  GdkMonitor *m = gdk_display_get_monitor(display, index);
  const char *model = gdk_monitor_get_model(m);
  return g_strdup_printf("%d · %s", index + 1, model ? model : "Monitor");
}
// Mutter enumera las pantallas físicas en el orden del panel de GNOME.
// GDK/XWayland puede enumerar primero la principal. Cruzar por conector.
static gboolean list_gnome_monitors(GdkDisplay *display) {
  g_autoptr(GDBusConnection) bus =
      g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
  if (!bus)
    return FALSE;
  g_autoptr(GVariant) state = g_dbus_connection_call_sync(
      bus, "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig",
      "org.gnome.Mutter.DisplayConfig", "GetCurrentState", NULL, NULL,
      G_DBUS_CALL_FLAGS_NO_AUTO_START, 1200, NULL, NULL);
  if (!state || g_variant_n_children(state) < 2)
    return FALSE;
  g_autoptr(GVariant) physical = g_variant_get_child_value(state, 1);
  if (!g_variant_is_of_type(physical,
                            G_VARIANT_TYPE("a((ssss)a(siiddada{sv})a{sv})")))
    return FALSE;
  g_autoptr(GString) rows = g_string_new(NULL);
  int matched = 0;
  for (gsize i = 0; i < g_variant_n_children(physical); i++) {
    g_autoptr(GVariant) item = g_variant_get_child_value(physical, i);
    g_autoptr(GVariant) spec = g_variant_get_child_value(item, 0);
    g_autoptr(GVariant) props = g_variant_get_child_value(item, 2);
    const char *connector, *name;
    g_variant_get_child(spec, 0, "&s", &connector);
    if (!g_variant_lookup(props, "display-name", "&s", &name))
      name = connector;
    for (int j = 0; j < gdk_display_get_n_monitors(display); j++) {
      GdkMonitor *screen = gdk_display_get_monitor(display, j);
      if (g_strcmp0(gdk_monitor_get_model(screen), connector))
        continue;
      g_string_append_printf(rows, "%s\t%zu · %s\n", connector, i + 1, name);
      matched++;
      break;
    }
  }
  if (!matched || matched != gdk_display_get_n_monitors(display))
    return FALSE;
  g_print("%s", rows->str);
  return TRUE;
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
    if (list_gnome_monitors(display))
      return 0;
    for (int i = 0; i < gdk_display_get_n_monitors(display); i++) {
      g_autofree char *name = monitor_name(display, i);
      const char *connector =
          gdk_monitor_get_model(gdk_display_get_monitor(display, i));
      g_print("%s\t%s\n", connector ? connector : name, name);
    }
    return 0;
  }
  words = g_array_new(FALSE, FALSE, sizeof(Word));
  g_array_set_clear_func(words, clear_word);
  shown_confirmed = g_strdup("");
  pending = g_string_new(NULL);
  written = g_string_new(NULL);
  // Con teclado virtual, enviar una sola vez al terminar y verificar el foco.
  destination = destination_capture();
  editor_bridge = g_getenv("KITT_PORT_SIGNAL") &&
                  !g_strcmp0(g_getenv("KITT_EDITOR_BRIDGE"), "1") &&
                  destination_needs_bridge();
  paste = !destination && g_getenv("KITT_PORT_SIGNAL") &&
          !g_strcmp0(g_getenv("KITT_PASTE"), "1") && destination_needs_bridge();
  if (paste)
    editor_bridge = TRUE;
  destination = editor_bridge || destination;
  hidden = argc > 1 && !strcmp(argv[1], "--auto");
  automatic = hidden && !editor_bridge;
  if (automatic && !destination) {
    // Al hacer clic en la bandeja Shell puede tardar en devolver el foco.
    g_usleep(120000);
    destination = destination_capture();
    if (!destination) {
      notify_user("Coloca el cursor en un campo de texto editable y vuelve a "
                  "iniciar el dictado.");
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
    GdkMonitor *candidate = gdk_display_get_monitor(display, i);
    const char *saved = g_getenv("KITT_MONITOR");
    const char *legacy = saved ? strstr(saved, " · ") : NULL;
    const char *connector = gdk_monitor_get_model(candidate);
    if (saved && *saved &&
        (connector
             ? !g_strcmp0(connector, legacy ? legacy + strlen(" · ") : saved)
             : !g_strcmp0(name, saved)))
      monitor = candidate;
  }
  GdkRectangle area;
  gdk_monitor_get_workarea(monitor, &area);
  GdkVisual *visual = gdk_screen_get_rgba_visual(gtk_widget_get_screen(window));
  if (visual)
    gtk_widget_set_visual(window, visual);
  const char *color = g_getenv("KITT_ACCENT");
  if (!color || !gdk_rgba_parse(&accent, color))
    gdk_rgba_parse(&accent, "#f42734");
  const char *font = g_getenv("KITT_FONT");
  g_autofree char *family =
      g_strescape(font && *font ? font : "Inter 18pt", NULL);
  g_autofree char *rules = g_strdup_printf(
      "window {background:transparent; color:#f7f7fa;}"
      "box#bar {background:#141414;padding:7px 12px;border:1px solid "
      "rgba(255,255,255,.13);border-radius:24px;}"
      "label {font-family:\"%s\",\"Inter "
      "18pt\",sans-serif;font-size:14px;color:#f7f7fa;}"
      "spinner {color:#f7f7fa;}"
      "label#detail "
      "{font-size:13px;color:#c3c7cf;font-feature-settings:'tnum';}"
      "button#close {background:#35383f;color:white;border:1px solid "
      "rgba(255,255,255,.18);min-width:16px;min-height:16px;}"
      "button#close:hover {background:#50545e;}"
      "button "
      "{background:transparent;border:0;box-shadow:none;padding:0;min-width:"
      "20px;min-height:20px;"
      "border-radius:99px;color:#c3c7cf;transition:background 120ms;}"
      "button.text-action {min-width:32px;min-height:32px;color:#f3f4f6;}"
      "button.text-action:hover {background:rgba(255,255,255,.10);}"
      "button.text-action:active {background:rgba(255,255,255,.16);}"
      "button:disabled {opacity:.45;}",
      family);
  GtkCssProvider *css = gtk_css_provider_new();
  gtk_css_provider_load_from_data(css, rules, -1, NULL);
  gtk_style_context_add_provider_for_screen(
      gtk_widget_get_screen(window), GTK_STYLE_PROVIDER(css),
      GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
  g_object_unref(css);
  overlay = gtk_overlay_new();
  GtkWidget *host = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
  gtk_container_add(GTK_CONTAINER(window), host);
  gtk_widget_set_halign(overlay, GTK_ALIGN_CENTER);
  gtk_container_add(GTK_CONTAINER(host), overlay);
  g_signal_connect(overlay, "map", G_CALLBACK(mapped), NULL);
  g_signal_connect(overlay, "size-allocate", G_CALLBACK(input_region), NULL);
  GtkWidget *box = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
  content = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 10);
  gtk_container_add(GTK_CONTAINER(box), content);
  gtk_widget_set_name(box, "bar");
  // La X queda fuera de la esquina de la barra, arriba a la derecha.
  gtk_widget_set_margin_top(box, 14);
  gtk_widget_set_margin_end(box, 14);
  gtk_container_add(GTK_CONTAINER(overlay), box);
  wave = gtk_drawing_area_new();
  gtk_widget_set_size_request(wave, 38, 32);
  g_signal_connect(wave, "draw", G_CALLBACK(draw), NULL);
  gtk_container_add(GTK_CONTAINER(content), wave);
  timer = gtk_label_new("0:00");
  gtk_widget_set_name(timer, "detail");
  gtk_container_add(GTK_CONTAINER(content), timer);
  spinner = gtk_spinner_new();
  gtk_widget_set_size_request(spinner, 16, 16);
  gtk_widget_set_valign(spinner, GTK_ALIGN_CENTER);
  gtk_widget_set_tooltip_text(spinner, "Cargando modelo · capturando audio");
  gtk_widget_set_no_show_all(spinner, TRUE);
  gtk_box_pack_start(GTK_BOX(content), spinner, FALSE, FALSE, 0);
  label = gtk_label_new("");
  gtk_label_set_xalign(GTK_LABEL(label), 0);
  gtk_widget_set_margin_end(label, 12);
  g_signal_connect(label, "draw", G_CALLBACK(draw_text), NULL);
  gtk_label_set_single_line_mode(GTK_LABEL(label), TRUE);
  // El ancho lo decide la barra. El texto largo se recorta por el inicio.
  gtk_label_set_max_width_chars(GTK_LABEL(label), 1);
  gtk_label_set_ellipsize(GTK_LABEL(label), PANGO_ELLIPSIZE_START);
  gtk_box_pack_start(GTK_BOX(content), label, TRUE, TRUE, 0);
  g_autofree char *svg = g_build_filename(directory, "arrow-down-a-z.svg", NULL);
  cursor_icon = gdk_pixbuf_new_from_file_at_scale(svg, 20, 20, TRUE, NULL);
  g_autofree char *copy_svg = g_build_filename(directory, "copy-01.svg", NULL);
  copy_icon = gdk_pixbuf_new_from_file_at_scale(copy_svg, 20, 20, TRUE, NULL);
  // El botón SRT es opcional: Ajustes → Dictado → Indicador.
  gboolean with_srt = !g_strcmp0(g_getenv("KITT_DICTATION_SRT"), "1");
  g_autofree char *srt_svg =
      g_build_filename(directory, "arrow-down-one-0.svg", NULL);
  srt_icon = gdk_pixbuf_new_from_file_at_scale(srt_svg, 20, 20, TRUE, NULL);
  GtkWidget *buttons = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 3);
  copy_button = button(COPY, "Copiar", G_CALLBACK(copy_clicked));
  action = button(INSERT, "Insertar", G_CALLBACK(clicked));
  gtk_style_context_add_class(gtk_widget_get_style_context(copy_button),
                              "text-action");
  gtk_style_context_add_class(gtk_widget_get_style_context(action),
                              "text-action");
  gtk_container_add(GTK_CONTAINER(buttons), copy_button);
  if (with_srt) {
    srt_button = button(SRT, "Copiar SRT", G_CALLBACK(srt_clicked));
    gtk_style_context_add_class(gtk_widget_get_style_context(srt_button),
                                "text-action");
    gtk_container_add(GTK_CONTAINER(buttons), srt_button);
  }
  gtk_container_add(GTK_CONTAINER(buttons), action);
  if (!destination)
    copy_mode();
  gtk_widget_set_margin_start(buttons, 10);
  controls = reveal(buttons, GTK_REVEALER_TRANSITION_TYPE_SLIDE_LEFT);
  gtk_container_add(GTK_CONTAINER(box), controls);
  GtkWidget *close_button = button(CLOSE, "Cancelar", G_CALLBACK(discard));
  gtk_widget_set_name(close_button, "close");
  close_control = reveal(close_button, GTK_REVEALER_TRANSITION_TYPE_CROSSFADE);
  gtk_widget_set_halign(close_control, GTK_ALIGN_END);
  gtk_widget_set_valign(close_control, GTK_ALIGN_START);
  gtk_overlay_add_overlay(GTK_OVERLAY(overlay), close_control);
  gtk_widget_add_events(window, GDK_ENTER_NOTIFY_MASK | GDK_LEAVE_NOTIFY_MASK);
  g_signal_connect(window, "enter-notify-event", G_CALLBACK(hover), NULL);
  g_signal_connect(window, "leave-notify-event", G_CALLBACK(hover), NULL);
  g_signal_connect(window, "destroy", G_CALLBACK(cancel), NULL);
  // Espacio para los botones: Copiar e Insertar, más SRT si está activo.
  int actions_width = with_srt ? 112 : 77;
  max_width = MIN(480, area.width - 24 - actions_width);
  int host_width = max_width + actions_width + 5;
  gtk_widget_set_size_request(host, host_width, 62);
  bar_x = area.x + (area.width - host_width) / 2;
  bar_y =
      area.y +
      (!g_strcmp0(g_getenv("KITT_DICTATION_TOP"), "1") ? 40 : area.height - 88);
  gtk_window_move(win, bar_x, bar_y);
  preview("");
  gtk_widget_set_no_show_all(
      wave, g_strcmp0(g_getenv("KITT_DICTATION_WAVE"), "0") == 0);
  gtk_widget_set_no_show_all(
      timer, g_strcmp0(g_getenv("KITT_DICTATION_TIMER"), "0") == 0);
  if (!hidden) {
    gtk_widget_show_all(window);
    gtk_widget_show(spinner);
    gtk_spinner_start(GTK_SPINNER(spinner));
  }
  g_unix_fd_add(STDIN_FILENO, G_IO_IN | G_IO_HUP, control, NULL);
  g_idle_add(start, NULL);
  gtk_main();
  return 0;
}
