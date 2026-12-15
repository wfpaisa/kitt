// Mantener referencias al campo y la ventana originales. No enviar teclas
// globales ni volver a buscar otro campo si se pierde el destino.
#include "destination.h"
#include <atspi/atspi.h>
#include <string.h>

static AtspiAccessible *field, *window;
static int caret, length;
static gint64 deadline;

static gboolean state(AtspiAccessible *node, AtspiStateType type) {
  atspi_accessible_clear_cache(node);
  AtspiStateSet *states = atspi_accessible_get_state_set(node);
  if (!states)
    return FALSE;
  gboolean ok = atspi_state_set_contains(states, type);
  g_object_unref(states);
  return ok;
}
static gboolean editable(AtspiAccessible *node) {
  AtspiRole role = atspi_accessible_get_role(node, NULL);
  return (role == ATSPI_ROLE_ENTRY || role == ATSPI_ROLE_TEXT) &&
         state(node, ATSPI_STATE_EDITABLE) && state(node, ATSPI_STATE_FOCUSED);
}
static gboolean find_field(AtspiAccessible *node, int depth) {
  if (depth > 24 || g_get_monotonic_time() > deadline)
    return FALSE;
  if (depth == 2 && !state(node, ATSPI_STATE_ACTIVE))
    return FALSE;
  if (depth >= 2 && state(node, ATSPI_STATE_FOCUSED) && editable(node)) {
    field = g_object_ref(node);
  } else {
    int count = atspi_accessible_get_child_count(node, NULL);
    for (int i = 0; i < count && g_get_monotonic_time() < deadline; i++) {
      AtspiAccessible *child =
          atspi_accessible_get_child_at_index(node, i, NULL);
      if (!child)
        continue;
      gboolean found = find_field(child, depth + 1);
      g_object_unref(child);
      if (found)
        break;
    }
  }
  if (field && depth == 2)
    window = g_object_ref(node);
  return field != NULL;
}
static gboolean position(gboolean capture) {
  if (!window || !state(window, ATSPI_STATE_ACTIVE) || !editable(field))
    return FALSE;
  AtspiText *text = atspi_accessible_get_text_iface(field);
  if (!text)
    return FALSE;
  int pos = atspi_text_get_caret_offset(text, NULL);
  int size = atspi_text_get_character_count(text, NULL);
  int selections = atspi_text_get_n_selections(text, NULL);
  g_object_unref(text);
  if (pos < 0 || size < pos || selections != 0)
    return FALSE;
  if (capture) {
    caret = pos;
    length = size;
  }
  return pos == caret && size == length;
}
gboolean destination_capture(void) {
  if (atspi_init() != 0)
    return FALSE;
  atspi_set_timeout(150, 300);
  AtspiAccessible *desktop = atspi_get_desktop(0);
  if (!desktop)
    return FALSE;
  deadline = g_get_monotonic_time() + 750000;
  find_field(desktop, 0);
  g_object_unref(desktop);
  return position(TRUE);
}
gboolean destination_insert(const char *value) {
  if (!position(FALSE))
    return FALSE;
  AtspiEditableText *target = atspi_accessible_get_editable_text_iface(field);
  if (!target)
    return FALSE;
  gboolean sent = atspi_editable_text_insert_text(target, caret, value,
                                                  strlen(value), NULL);
  g_object_unref(target);
  if (!sent)
    return FALSE;
  int n = g_utf8_strlen(value, -1);
  caret += n;
  length += n;
  return position(FALSE);
}
