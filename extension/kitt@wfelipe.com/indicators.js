import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Mtk from 'gi://Mtk';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';

// Iconos de Kitt en la barra de arriba, sin AppIndicator ni StatusNotifierItem.
// Kitt dibuja el icono (estilo, colores, animación) y decide qué hace cada botón:
// la extensión solo avisa del clic con el botón y la posición del icono.
// Los iconos se borran solos cuando Kitt se cierra.

function makeGIcon(icon) {
    if (!icon)
        return Gio.ThemedIcon.new('application-x-executable-symbolic');
    if (GLib.path_is_absolute(icon))
        return Gio.FileIcon.new(Gio.File.new_for_path(icon));
    return Gio.ThemedIcon.new(icon);
}

// Convierte {background: '#222', radius: 8, css: '...'} en CSS de GNOME Shell.
// Los números van en píxeles, salvo los que no tienen unidad.
const STYLE_ALIASES = {
    background: 'background-color',
    radius: 'border-radius',
    size: 'icon-size',
};
const UNITLESS = new Set(['font-weight', 'opacity']);

function toCss(style) {
    if (!style)
        return '';
    if (typeof style === 'string')
        return clean(style);
    const parts = [];
    for (const [key, value] of Object.entries(style)) {
        if (key === 'css' || value === null || value === undefined)
            continue;
        const prop = STYLE_ALIASES[key] ?? key.replace(/[A-Z]/g, c => `-${c.toLowerCase()}`);
        if (!/^-?[a-z][a-z-]*$/.test(prop))
            continue;
        const v = typeof value === 'number' && !UNITLESS.has(prop) ? `${value}px` : String(value);
        parts.push(`${prop}: ${clean(v)};`);
    }
    if (style.css)
        parts.push(clean(style.css));
    return parts.join(' ');
}

// Solo declaraciones sueltas: nada de llaves ni comentarios.
function clean(css) {
    return String(css).replace(/[{}]|\/\*|\*\//g, '');
}

// Animaciones ya hechas. Kitt no manda código: solo pide una de estas.
//   {type: 'spin' | 'pulse' | 'blink' | 'bounce' | 'shake', duration, repeat}
// repeat: -1 es infinito (por defecto), 0 es una sola vez.
function animate(actor, anim) {
    if (!anim)
        return;
    const a = typeof anim === 'string' ? {type: anim} : anim;
    const repeatCount = Number.isInteger(a.repeat) ? a.repeat : -1;
    const base = {repeatCount, animationRequired: true};
    actor.set_pivot_point(0.5, 0.5);
    switch (a.type) {
    case 'spin':
        actor.ease({...base, rotation_angle_z: 360, duration: a.duration ?? 1000,
            mode: Clutter.AnimationMode.LINEAR});
        break;
    case 'pulse':
        actor.ease({...base, scale_x: a.scale ?? 1.25, scale_y: a.scale ?? 1.25,
            duration: a.duration ?? 600, autoReverse: true,
            mode: Clutter.AnimationMode.EASE_IN_OUT_QUAD});
        break;
    case 'blink':
        actor.ease({...base, opacity: a.opacity ?? 60, duration: a.duration ?? 500,
            autoReverse: true, mode: Clutter.AnimationMode.EASE_IN_OUT_QUAD});
        break;
    case 'bounce':
        actor.ease({...base, translation_y: -(a.height ?? 3), duration: a.duration ?? 300,
            autoReverse: true, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        break;
    case 'shake':
        actor.ease({...base, translation_x: a.distance ?? 2, duration: a.duration ?? 60,
            autoReverse: true, mode: Clutter.AnimationMode.EASE_IN_OUT_QUAD});
        break;
    }
}

const KittIndicator = GObject.registerClass(
class KittIndicator extends PanelMenu.Button {
    _init(id, opts, onClick) {
        // Sin menú propio: cada clic va a Kitt.
        super._init(0.5, opts.tooltip || id, true);
        this._state = {};
        this._timers = [];
        this.connect('destroy', () => this._stopTimers());
        this._box = new St.BoxLayout({style_class: 'panel-status-menu-box'});
        this.add_child(this._box);

        const gesture = new Clutter.ClickGesture();
        gesture.set_recognize_on_press(true);
        // 0: cualquier botón (izquierdo, medio y derecho).
        gesture.set_required_button(0);
        gesture.connect('recognize', () => onClick(gesture.get_button()));
        this.add_action(gesture);

        this.update(opts);
    }

    update(opts) {
        Object.assign(this._state, opts);
        if ('tooltip' in opts)
            this.accessible_name = opts.tooltip ?? '';
        this._render();
    }

    _stopTimers() {
        this._timers.forEach(id => GLib.source_remove(id));
        this._timers = [];
    }

    // Sin `content` es un icono y un texto opcional.
    //   content: [{type: 'icon', icon, style, animation, frames, interval},
    //             {type: 'label', text, style}, {type: 'spacer', width}]
    _render() {
        const st = this._state;
        this._stopTimers();
        this._box.remove_all_transitions();
        this._box.set({rotation_angle_z: 0, scale_x: 1, scale_y: 1, opacity: 255,
            translation_x: 0, translation_y: 0});
        this.style = toCss(st.style);
        this._box.style = toCss(st.boxStyle);
        this._box.destroy_all_children();

        const parts = Array.isArray(st.content) ? st.content : [
            {type: 'icon', icon: st.icon},
            ...(st.label ? [{type: 'label', text: st.label}] : []),
        ];

        for (const part of parts) {
            if (part.type === 'icon') {
                const icon = new St.Icon({
                    style_class: 'system-status-icon',
                    gicon: makeGIcon(part.icon ?? st.icon),
                    y_align: Clutter.ActorAlign.CENTER,
                });
                icon.style = `${toCss(st.iconStyle)} ${toCss(part.style)}`;
                this._box.add_child(icon);
                animate(icon, part.animation);
                // Secuencia de iconos, por ejemplo para un «cargando».
                if (Array.isArray(part.frames) && part.frames.length > 1) {
                    const gicons = part.frames.slice(0, 60).map(makeGIcon);
                    let i = 0;
                    this._timers.push(GLib.timeout_add(GLib.PRIORITY_DEFAULT,
                        Math.max(50, Number(part.interval) || 150), () => {
                            i = (i + 1) % gicons.length;
                            icon.gicon = gicons[i];
                            return GLib.SOURCE_CONTINUE;
                        }));
                }
            } else if (part.type === 'label') {
                const label = new St.Label({
                    text: String(part.text ?? ''),
                    y_align: Clutter.ActorAlign.CENTER,
                });
                label.style = `${toCss(st.labelStyle)} ${toCss(part.style)}`;
                this._box.add_child(label);
                animate(label, part.animation);
            } else if (part.type === 'spacer') {
                this._box.add_child(new St.Widget({width: Number(part.width) || 4}));
            }
        }
        animate(this._box, st.animation);
    }

    rect() {
        const [x, y] = this.get_transformed_position();
        const [width, height] = this.get_transformed_size();
        return {
            x: Math.round(x), y: Math.round(y),
            width: Math.round(width), height: Math.round(height),
            monitor: global.display.get_monitor_index_for_rect(
                new Mtk.Rectangle({x: Math.round(x), y: Math.round(y), width: 1, height: 1})),
        };
    }
});

export class IndicatorManager {
    // clicked(owner, id, button, rect): avisa a Kitt de un clic.
    constructor(clicked) {
        this._clicked = clicked;
        this._items = new Map();     // id -> {owner, button}
        this._watches = new Map();   // owner -> watch id
    }

    destroy() {
        for (const id of [...this._items.keys()])
            this._remove(id);
        for (const w of this._watches.values())
            Gio.bus_unwatch_name(w);
        this._watches.clear();
    }

    _role(id) {
        return `kitt-${id}`;
    }

    _ownedEntry(sender, id) {
        const entry = this._items.get(id);
        if (!entry)
            throw new Error(`no existe el indicador ${id}`);
        if (entry.owner !== sender)
            throw new Error(`el indicador ${id} es de otro programa`);
        return entry;
    }

    register(sender, id, opts) {
        if (!/^[A-Za-z0-9._-]{1,64}$/.test(id))
            throw new Error('el id solo puede tener letras, números, punto, guion y guion bajo');
        const existing = this._items.get(id);
        if (existing && existing.owner !== sender)
            throw new Error(`el indicador ${id} ya lo registró otro programa`);
        if (existing)
            this._remove(id);

        const button = new KittIndicator(id, opts, btn => {
            if (this._items.get(id)?.button === button)
                this._clicked(sender, id, btn, button.rect());
        });
        const box = ['left', 'center', 'right'].includes(opts.position) ? opts.position : 'right';
        Main.panel.addToStatusArea(this._role(id), button, opts.index ?? 0, box);

        this._items.set(id, {owner: sender, button});
        this._watchOwner(sender);
    }

    update(sender, id, opts) {
        this._ownedEntry(sender, id).button.update(opts);
    }

    unregister(sender, id) {
        this._ownedEntry(sender, id);
        this._remove(id);
    }

    rect(id) {
        const entry = this._items.get(id);
        if (!entry)
            throw new Error(`no existe el indicador ${id}`);
        return entry.button.rect();
    }

    _remove(id) {
        const entry = this._items.get(id);
        if (!entry)
            return;
        this._items.delete(id);
        delete Main.panel.statusArea[this._role(id)];
        entry.button.destroy();
    }

    // Cuando Kitt se cierra, su nombre sale del bus y se borran sus iconos.
    _watchOwner(owner) {
        if (this._watches.has(owner))
            return;
        const watch = Gio.bus_watch_name_on_connection(Gio.DBus.session, owner,
            Gio.BusNameWatcherFlags.NONE, null, () => {
                for (const [id, entry] of this._items) {
                    if (entry.owner === owner)
                        this._remove(id);
                }
                Gio.bus_unwatch_name(this._watches.get(owner));
                this._watches.delete(owner);
            });
        this._watches.set(owner, watch);
    }
}
