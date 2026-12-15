// GJS conserva los valores de tipo as, incluso las rutas con comillas.
const {Gio, GLib} = imports.gi;
const [operation, exe] = ARGV;
const settings = new Gio.Settings({schema_id: 'org.gnome.shell.extensions.shell-bridge'});
const clients = settings.get_strv('allowed-clients');
const allowed = settings.get_boolean('allow-all') ||
    clients.includes(exe) || clients.includes(GLib.path_get_basename(exe));
if (!allowed && operation === 'grant') {
    if (!settings.set_strv('allowed-clients', [...clients, exe]))
        throw new Error('Shell Bridge: allowed-clients');
    Gio.Settings.sync();
}
print(allowed ? 'allowed' : 'missing');
