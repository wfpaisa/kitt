import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import Meta from 'gi://Meta';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import * as W from './windows.js';
import {SwitcherPatch} from './switcher.js';
import {IndicatorManager} from './indicators.js';

Gio._promisify(Gio.DBusConnection.prototype, 'call');

export const BUS_NAME = 'dev.kitt.Kitt.Shell';
export const OBJECT_PATH = '/dev/kitt/Kitt/Shell';
export const API_VERSION = '1';

// Solo lo que Kitt necesita en GNOME:
//  - sus iconos en la barra, con estilo y animaciones, y cada clic con su botón;
//  - colocar sus propias ventanas (widget bajo el icono, indicador de lectura);
//  - los monitores;
//  - la ventana enfocada, volver a ella y pegar, para el dictado.
// Los datos con varios campos van como JSON en un string.
const IFACE = `
<node>
  <interface name="${BUS_NAME}">
    <property name="Version" type="s" access="read"/>
    <method name="ListMonitors">
      <arg type="s" name="json" direction="out"/>
    </method>
    <signal name="MonitorsChanged">
      <arg type="s" name="json"/>
    </signal>
    <method name="PlaceMine">
      <arg type="s" name="filter" direction="in"/>
      <arg type="s" name="options" direction="in"/>
      <arg type="u" name="timeoutMs" direction="in"/>
      <arg type="t" name="id" direction="out"/>
    </method>
    <method name="GetFocusedWindow">
      <arg type="s" name="json" direction="out"/>
    </method>
    <method name="GetWindow">
      <arg type="t" name="id" direction="in"/>
      <arg type="s" name="json" direction="out"/>
    </method>
    <method name="Activate">
      <arg type="t" name="id" direction="in"/>
    </method>
    <method name="SendKeys">
      <arg type="s" name="combo" direction="in"/>
    </method>
    <method name="RegisterIndicator">
      <arg type="s" name="id" direction="in"/>
      <arg type="s" name="options" direction="in"/>
    </method>
    <method name="UpdateIndicator">
      <arg type="s" name="id" direction="in"/>
      <arg type="s" name="options" direction="in"/>
    </method>
    <method name="RemoveIndicator">
      <arg type="s" name="id" direction="in"/>
    </method>
    <!-- Solo le llega al programa dueño del icono -->
    <signal name="IndicatorClicked">
      <arg type="s" name="id"/>
      <arg type="u" name="button"/>
      <arg type="s" name="rect"/>
    </signal>
  </interface>
</node>`;

// Pegar es lo único que Kitt teclea: el dictado se pega en el editor de origen.
const PASTE = {
    'ctrl+v': [Clutter.KEY_Control_L, Clutter.KEY_v],
    'shift+Insert': [Clutter.KEY_Shift_L, Clutter.KEY_Insert],
};

function parseJson(text, what) {
    if (!text)
        return {};
    try {
        return JSON.parse(text);
    } catch (e) {
        throw new Error(`Formato JSON no válido en ${what}: ${e.message}`);
    }
}

function windowOrThrow(id) {
    const win = W.findWindow(id);
    if (!win)
        throw new Error(`no existe la ventana ${id}`);
    return win;
}

export class KittShellService {
    constructor() {
        this._switcher = new SwitcherPatch();
        this._keyboard = null;
        this._impl = null;
        this._ownerId = 0;
        this._monitorsId = 0;
        this._pids = new Map();
        this._waiters = new Set();
        this._indicators = null;
    }

    enable() {
        this._switcher.enable();
        this._impl = Gio.DBusExportedObject.wrapJSObject(IFACE, this);
        this._impl.export(Gio.DBus.session, OBJECT_PATH);
        this._monitorsId = Main.layoutManager.connect('monitors-changed', () =>
            this._impl?.emit_signal('MonitorsChanged',
                new GLib.Variant('(s)', [JSON.stringify(W.describeMonitors())])));
        this._indicators = new IndicatorManager((owner, id, button, rect) =>
            this._emitTo(owner, 'IndicatorClicked', '(sus)', [id, button, JSON.stringify(rect)]));
        // El nombre se toma al final: Kitt registra sus iconos apenas lo ve aparecer.
        this._ownerId = Gio.bus_own_name_on_connection(Gio.DBus.session, BUS_NAME,
            Gio.BusNameOwnerFlags.REPLACE, null,
            () => console.warn(`[kitt] No se pudo registrar el nombre ${BUS_NAME}`));
    }

    disable() {
        this._indicators?.destroy();
        this._indicators = null;
        for (const w of this._waiters)
            w.cancel();
        this._waiters.clear();
        if (this._monitorsId) {
            Main.layoutManager.disconnect(this._monitorsId);
            this._monitorsId = 0;
        }
        if (this._ownerId) {
            Gio.bus_unown_name(this._ownerId);
            this._ownerId = 0;
        }
        this._impl?.unexport();
        this._impl = null;
        this._keyboard = null;
        this._pids.clear();
        this._switcher.disable();
    }

    get Version() {
        return API_VERSION;
    }

    _emitTo(destination, name, sig, values) {
        try {
            Gio.DBus.session.emit_signal(destination, OBJECT_PATH, BUS_NAME, name,
                new GLib.Variant(sig, values));
        } catch (e) {
            console.warn(`[kitt] no se pudo enviar ${name}: ${e.message}`);
        }
    }

    // PID del que llama, para que solo coloque sus propias ventanas.
    async _pid(invocation) {
        const sender = invocation.get_sender();
        if (this._pids.has(sender))
            return this._pids.get(sender);
        const reply = await invocation.get_connection().call(
            'org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
            'GetConnectionUnixProcessID', new GLib.Variant('(s)', [sender]),
            new GLib.VariantType('(u)'), Gio.DBusCallFlags.NONE, -1, null);
        const [pid] = reply.deepUnpack();
        if (this._pids.size > 32)
            this._pids.delete(this._pids.keys().next().value);
        this._pids.set(sender, pid);
        return pid;
    }

    // Corre fn y devuelve el resultado con la firma outSig.
    async _run(invocation, outSig, fn) {
        try {
            const result = await fn();
            invocation.return_value(outSig ? new GLib.Variant(outSig, [result]) : null);
        } catch (e) {
            if (e instanceof GLib.Error)
                invocation.return_gerror(e);
            else
                invocation.return_error_literal(Gio.DBusError, Gio.DBusError.FAILED, e.message);
        }
    }

    ListMonitorsAsync(_p, inv) {
        return this._run(inv, '(s)', () => JSON.stringify(W.describeMonitors()));
    }

    GetFocusedWindowAsync(_p, inv) {
        return this._run(inv, '(s)', () => {
            const win = global.display.get_focus_window();
            return JSON.stringify(win ? W.describeWindow(win) : null);
        });
    }

    GetWindowAsync([id], inv) {
        return this._run(inv, '(s)', () => JSON.stringify(W.describeWindow(windowOrThrow(id))));
    }

    ActivateAsync([id], inv) {
        return this._run(inv, null, () => windowOrThrow(id).activate(global.get_current_time()));
    }

    SendKeysAsync([combo], inv) {
        return this._run(inv, null, () => {
            const keys = PASTE[combo];
            if (!keys)
                throw new Error(`solo se puede pegar (${Object.keys(PASTE).join(', ')})`);
            if (!this._keyboard) {
                const seat = global.stage.context.get_backend().get_default_seat();
                this._keyboard = seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
            }
            const key = (keyval, pressed) => this._keyboard.notify_keyval(
                GLib.get_monotonic_time(), keyval,
                pressed ? Clutter.KeyState.PRESSED : Clutter.KeyState.RELEASED);
            for (const k of keys)
                key(k, true);
            for (const k of [...keys].reverse())
                key(k, false);
        });
    }

    RegisterIndicatorAsync([id, options], inv) {
        return this._run(inv, null, () =>
            this._indicators.register(inv.get_sender(), id, parseJson(options, 'las opciones')));
    }

    UpdateIndicatorAsync([id, options], inv) {
        return this._run(inv, null, () =>
            this._indicators.update(inv.get_sender(), id, parseJson(options, 'las opciones')));
    }

    RemoveIndicatorAsync([id], inv) {
        return this._run(inv, null, () => this._indicators.unregister(inv.get_sender(), id));
    }

    // Coloca una ventana del programa que llama. Si todavía no existe, espera a que
    // se abra y la ubica apenas se dibuja, para que GNOME no la vuelva a mover.
    //   options: {belowIndicator, monitor, anchor, margin, x, y, width, height,
    //             above, sticky, skipSwitcher, focus, hideUntilPlaced}
    PlaceMineAsync([filterText, options, timeoutMs], inv) {
        return this._run(inv, '(t)', async () => {
            const filter = parseJson(filterText, 'el filtro');
            const opts = parseJson(options, 'las opciones');
            if (opts.belowIndicator)
                opts.belowRect = this._indicators.rect(opts.belowIndicator);
            const pid = await this._pid(inv);
            const isMine = w => w.get_pid() === pid &&
                w.get_window_type() !== Meta.WindowType.DESKTOP && W.matches(w, filter);

            const existing = W.allWindows().find(isMine);
            if (existing) {
                W.place(existing, opts, this._switcher);
                return existing.get_id();
            }
            const win = await this._waitForWindow(isMine, timeoutMs || 5000,
                opts.hideUntilPlaced ? pid : null);
            W.place(win, opts, this._switcher);
            return win.get_id();
        });
    }

    // Espera una ventana nueva que cumpla el filtro. En Wayland el título y el
    // app id pueden llegar después de window-created, así que se revisa cuando
    // la ventana se muestra y cada vez que cambian esos datos.
    // Con hidePid, las ventanas nuevas de ese proceso quedan invisibles hasta
    // ubicarlas, así no se ven saltar de un lado a otro.
    _waitForWindow(predicate, timeoutMs, hidePid = null) {
        return new Promise((resolve, reject) => {
            const waiter = {};
            const watched = new Map();
            const hidden = new Set();
            let createdId = 0, timeoutId = 0;

            const reveal = win => {
                if (!hidden.delete(win))
                    return;
                const actor = win.get_compositor_private();
                if (actor)
                    actor.opacity = 255;
            };

            const cleanup = () => {
                for (const win of [...hidden])
                    reveal(win);
                if (createdId)
                    global.display.disconnect(createdId);
                if (timeoutId)
                    GLib.source_remove(timeoutId);
                for (const [win, ids] of watched)
                    ids.forEach(id => win.disconnect(id));
                watched.clear();
                createdId = timeoutId = 0;
                this._waiters.delete(waiter);
            };
            waiter.cancel = () => {
                cleanup();
                reject(new Error('la extensión se desactivó'));
            };
            this._waiters.add(waiter);

            const check = win => {
                const state = watched.get(win);
                if (!state?.shown || !predicate(win))
                    return;
                hidden.delete(win);
                cleanup();
                // Un ciclo más para que GNOME termine su propia ubicación inicial.
                GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
                    resolve(win);
                    GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
                        const actor = win.get_compositor_private();
                        if (actor)
                            actor.opacity = 255;
                        return GLib.SOURCE_REMOVE;
                    });
                    return GLib.SOURCE_REMOVE;
                });
            };

            createdId = global.display.connect('window-created', (_d, win) => {
                const ids = [];
                ids.shown = false;
                watched.set(win, ids);
                if (hidePid !== null && win.get_pid() === hidePid) {
                    const actor = win.get_compositor_private();
                    if (actor) {
                        actor.opacity = 0;
                        hidden.add(win);
                    }
                }
                ids.push(win.connect('shown', () => {
                    ids.shown = true;
                    check(win);
                    if (hidden.has(win) && !predicate(win))
                        reveal(win);
                }));
                for (const prop of ['title', 'gtk-application-id', 'wm-class'])
                    ids.push(win.connect(`notify::${prop}`, () => check(win)));
                ids.push(win.connect('unmanaged', () => {
                    ids.forEach(id => win.disconnect(id));
                    watched.delete(win);
                    hidden.delete(win);
                }));
            });
            timeoutId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, timeoutMs, () => {
                timeoutId = 0;
                cleanup();
                reject(new Error(`no apareció ninguna ventana en ${timeoutMs} ms`));
                return GLib.SOURCE_REMOVE;
            });
        });
    }
}
