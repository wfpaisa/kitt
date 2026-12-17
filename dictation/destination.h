#pragma once
#include <glib.h>
gboolean destination_capture(void);
gboolean destination_needs_bridge(void);
gboolean destination_inactive(void);
gboolean destination_refresh(void);
gboolean destination_insert(const char *text);
