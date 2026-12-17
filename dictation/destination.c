// Mantener referencias al campo y la ventana originales sin redirigir el
// dictado.
#include "destination.h"
#include <atspi/atspi.h>
#include <gio/gio.h>
#include <string.h>

static AtspiAccessible *field, *window;
static int caret, length, selection_start = -1;
static gboolean protected_field;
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
static gboolean writable_field(AtspiAccessible *node) {
  AtspiRole role = atspi_accessible_get_role(node, NULL);
  if (role == ATSPI_ROLE_PASSWORD_TEXT && state(node, ATSPI_STATE_FOCUSED))
    protected_field = TRUE;
  return role != ATSPI_ROLE_PASSWORD_TEXT && role != ATSPI_ROLE_INVALID &&
         !state(node, ATSPI_STATE_READ_ONLY) &&
         state(node, ATSPI_STATE_EDITABLE);
}
static gboolean editable(AtspiAccessible *node) {
  return writable_field(node) && state(node, ATSPI_STATE_FOCUSED);
}
// Only direct EditableText operations may target an inactive window.
static gboolean original_field(void) {
  if (!field || !window || !writable_field(field))
    return FALSE;
  if (state(window, ATSPI_STATE_ACTIVE))
    return state(field, ATSPI_STATE_FOCUSED);
  if (!state(field, ATSPI_STATE_SHOWING) || !state(window, ATSPI_STATE_VISIBLE))
    return FALSE;
  AtspiAccessible *node = g_object_ref(field);
  for (int depth = 0; node && depth < 64; depth++) {
    AtspiAccessible *parent = atspi_accessible_get_parent(node, NULL);
    g_object_unref(node);
    node = parent;
    if (node == window) {
      g_object_unref(node);
      return TRUE;
    }
  }
  g_clear_object(&node);
  return FALSE;
}
// Preguntar primero por el foco para no recorrer el documento de un navegador.
static void focused_descendant(AtspiAccessible *root) {
  AtspiCollection *collection = atspi_accessible_get_collection_iface(root);
  if (!collection)
    return;
  AtspiStateSet *states = atspi_state_set_new(NULL);
  atspi_state_set_add(states, ATSPI_STATE_FOCUSED);
  atspi_state_set_add(states, ATSPI_STATE_EDITABLE);
  AtspiMatchRule *rule = atspi_match_rule_new(
      states, ATSPI_Collection_MATCH_ALL, NULL, ATSPI_Collection_MATCH_ALL,
      NULL, ATSPI_Collection_MATCH_ALL, NULL, ATSPI_Collection_MATCH_ALL,
      FALSE);
  GArray *matches = atspi_collection_get_matches(
      collection, rule, ATSPI_Collection_SORT_ORDER_CANONICAL, 1, TRUE, NULL);
  if (matches) {
    for (guint i = 0; i < matches->len; i++) {
      AtspiAccessible *candidate = g_array_index(matches, AtspiAccessible *, i);
      if (candidate && !field && editable(candidate))
        field = g_object_ref(candidate);
      if (candidate)
        g_object_unref(candidate);
    }
    g_array_free(matches, TRUE);
  }
  g_object_unref(rule);
  g_object_unref(states);
  g_object_unref(collection);
}
static gboolean find_field(AtspiAccessible *node, int depth) {
  if (depth > 64 || g_get_monotonic_time() > deadline)
    return FALSE;
  if (depth == 2 && !state(node, ATSPI_STATE_ACTIVE))
    return FALSE;
  if (depth == 2)
    focused_descendant(node);
  if (!field && depth >= 2 && state(node, ATSPI_STATE_FOCUSED) &&
      editable(node)) {
    field = g_object_ref(node);
  } else if (!field) {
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
  if (!original_field())
    return FALSE;
  AtspiText *text = atspi_accessible_get_text_iface(field);
  if (!text)
    return FALSE;
  int pos = atspi_text_get_caret_offset(text, NULL);
  int size = atspi_text_get_character_count(text, NULL);
  int selections = atspi_text_get_n_selections(text, NULL);
  int start = -1;
  if (selections == 1) {
    g_autofree AtspiRange *range = atspi_text_get_selection(text, 0, NULL);
    if (range) {
      int lo = MIN(range->start_offset, range->end_offset);
      int hi = MAX(range->start_offset, range->end_offset);
      if (lo >= 0 && hi <= size && (lo == hi || pos == lo || pos == hi)) {
        selections = 0;
        if (lo != hi) {
          start = lo;
          pos = hi;
        }
      }
    }
  }
  g_object_unref(text);
  if (pos < 0 || size < pos || selections != 0)
    return FALSE;
  if (capture) {
    caret = pos;
    length = size;
    selection_start = start;
  }
  return pos == caret && size == length && start == selection_start;
}
// El usuario puede recolocar el cursor en el mismo campo antes de confirmar.
gboolean destination_inactive(void) {
  return window && !state(window, ATSPI_STATE_ACTIVE);
}
gboolean destination_refresh(void) {
  return position(!destination_inactive());
}
gboolean destination_capture(void) {
  protected_field = FALSE;
  g_clear_object(&field);
  g_clear_object(&window);
  if (atspi_init() < 0)
    return FALSE;
  atspi_set_timeout(150, 300);
  AtspiAccessible *desktop = atspi_get_desktop(0);
  if (!desktop)
    return FALSE;
  deadline = g_get_monotonic_time() + 1500000;
  find_field(desktop, 0);
  g_object_unref(desktop);
  return window && !destination_inactive() && position(TRUE);
}
// Con selección, exigir que AT-SPI pueda colocar y verificar el cursor.
gboolean destination_needs_bridge(void) {
  if (protected_field)
    return FALSE;
  if (!field)
    return TRUE;
  if (!position(FALSE) || selection_start >= 0)
    return FALSE;
  AtspiEditableText *target = atspi_accessible_get_editable_text_iface(field);
  if (!target)
    return TRUE;
  g_object_unref(target);
  return FALSE;
}
// Los campos web pueden publicar Text sin EditableText. Usar Shell Bridge
// solo si sigue enfocado el mismo campo, sin selección ni teclas de control.
static gboolean type_focused(const char *value) {
  for (const char *p = value; *p; p = g_utf8_next_char(p))
    if (g_unichar_iscntrl(g_utf8_get_char(p)))
      return FALSE;
  g_autoptr(GDBusConnection) bus =
      g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
  if (!bus || !position(FALSE) || destination_inactive() || !editable(field))
    return FALSE;
  g_autoptr(GVariant) reply = g_dbus_connection_call_sync(
      bus, "com.wfelipe.ShellBridge", "/com/wfelipe/ShellBridge",
      "com.wfelipe.ShellBridge", "TypeText", g_variant_new("(s)", value),
      G_VARIANT_TYPE_UNIT, G_DBUS_CALL_FLAGS_NO_AUTO_START, 1000, NULL, NULL);
  if (!reply)
    return FALSE;
  int n = g_utf8_strlen(value, -1);
  caret += n;
  length += n;
  for (int i = 0; i < 10; i++) {
    g_usleep(12000);
    if (position(FALSE))
      return TRUE;
  }
  return FALSE;
}
gboolean destination_insert(const char *value) {
  if (!position(FALSE))
    return FALSE;
  // No tocar la selección al grabar, copiar o cancelar. Verificar que
  // realmente desapareció antes de enviar texto al editor.
  if (selection_start >= 0) {
    AtspiText *text = atspi_accessible_get_text_iface(field);
    if (!text)
      return FALSE;
    atspi_text_set_caret_offset(text, caret, NULL);
    g_object_unref(text);
    selection_start = -1;
    if (!position(FALSE))
      return FALSE;
  }
  AtspiEditableText *target = atspi_accessible_get_editable_text_iface(field);
  if (!target)
    return type_focused(value);
  gboolean sent = atspi_editable_text_insert_text(target, caret, value,
                                                  strlen(value), NULL);
  g_object_unref(target);
  if (!sent)
    return FALSE;
  int n = g_utf8_strlen(value, -1);
  // Algunos editores aceptan InsertText sin desplazar el punto de inserción.
  AtspiText *text = atspi_accessible_get_text_iface(field);
  if (!text)
    return FALSE;
  if (atspi_text_get_caret_offset(text, NULL) == caret &&
      atspi_text_get_character_count(text, NULL) == length + n &&
      original_field()) {
    g_autofree char *inserted =
        atspi_text_get_text(text, caret, caret + n, NULL);
    if (!g_strcmp0(inserted, value))
      atspi_text_set_caret_offset(text, caret + n, NULL);
  }
  g_object_unref(text);
  caret += n;
  length += n;
  return position(FALSE);
}
