import Meta from 'gi://Meta';

// Leer ventanas y monitores, y colocar las ventanas de Kitt.

export function allWindows() {
    return global.display.list_all_windows()
        .filter(w => w.get_window_type() !== Meta.WindowType.DESKTOP);
}

export function findWindow(id) {
    const wanted = BigInt(id);
    return allWindows().find(w => BigInt(w.get_id()) === wanted) ?? null;
}

const TYPE_NAMES = {
    [Meta.WindowType.NORMAL]: 'normal',
    [Meta.WindowType.DIALOG]: 'dialog',
    [Meta.WindowType.MODAL_DIALOG]: 'modal-dialog',
    [Meta.WindowType.UTILITY]: 'utility',
    [Meta.WindowType.SPLASHSCREEN]: 'splash',
    [Meta.WindowType.DOCK]: 'dock',
    [Meta.WindowType.TOOLBAR]: 'toolbar',
    [Meta.WindowType.MENU]: 'menu',
};

export function describeWindow(win) {
    const rect = win.get_frame_rect();
    const ws = win.get_workspace();
    const focus = global.display.get_focus_window();
    return {
        id: Number(win.get_id()),
        pid: win.get_pid(),
        title: win.get_title() ?? '',
        appId: win.get_gtk_application_id() ?? win.get_sandboxed_app_id() ?? null,
        wmClass: win.get_wm_class() ?? null,
        wmClassInstance: win.get_wm_class_instance() ?? null,
        type: TYPE_NAMES[win.get_window_type()] ?? 'other',
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        monitor: win.get_monitor(),
        workspace: ws ? ws.index() : -1,
        onAllWorkspaces: win.is_on_all_workspaces(),
        above: win.is_above(),
        focused: focus === win,
        minimized: win.minimized,
        maximized: win.is_maximized(),
        fullscreen: win.is_fullscreen(),
        skipTaskbar: win.is_skip_taskbar(),
    };
}

export function describeMonitors() {
    const display = global.display;
    const ws = global.workspace_manager.get_active_workspace();
    const primary = display.get_primary_monitor();
    const current = display.get_current_monitor();
    const out = [];
    for (let i = 0; i < display.get_n_monitors(); i++) {
        const g = display.get_monitor_geometry(i);
        const wa = ws.get_work_area_for_monitor(i);
        out.push({
            index: i,
            primary: i === primary,
            current: i === current,
            scale: display.get_monitor_scale(i),
            x: g.x, y: g.y, width: g.width, height: g.height,
            workArea: {x: wa.x, y: wa.y, width: wa.width, height: wa.height},
        });
    }
    return out;
}

// Coincide una ventana con un filtro {appId, wmClass, title, titleContains}.
// Los campos vacíos no se revisan.
export function matches(win, filter = {}) {
    if (filter.appId) {
        const id = win.get_gtk_application_id() ?? win.get_sandboxed_app_id();
        if (id !== filter.appId)
            return false;
    }
    if (filter.wmClass && win.get_wm_class() !== filter.wmClass &&
        win.get_wm_class_instance() !== filter.wmClass)
        return false;
    if (filter.title && win.get_title() !== filter.title)
        return false;
    if (filter.titleContains && !(win.get_title() ?? '').includes(filter.titleContains))
        return false;
    return true;
}

const ANCHORS = new Set([
    'top-left', 'top', 'top-right',
    'left', 'center', 'right',
    'bottom-left', 'bottom', 'bottom-right',
]);

// Calcula la posición final a partir de las opciones de Place.
// Si hay anchor, x e y se suman como desplazamiento desde ese punto.
function computeRect(win, opts) {
    const current = win.get_frame_rect();
    const monitor = Number.isInteger(opts.monitor) ? opts.monitor : win.get_monitor();
    const width = opts.width ?? current.width;
    const height = opts.height ?? current.height;

    // Debajo de un rectángulo (por ejemplo un ícono de la barra), centrada y
    // sin salirse del área libre del monitor.
    if (opts.belowRect) {
        const r = opts.belowRect;
        const mon = Number.isInteger(r.monitor) && r.monitor >= 0 ? r.monitor : monitor;
        const ws = global.workspace_manager.get_active_workspace();
        const area = ws.get_work_area_for_monitor(mon);
        const gap = opts.margin ?? 4;
        let x = Math.round(r.x + r.width / 2 - width / 2) + (opts.x ?? 0);
        let y = Math.max(r.y + r.height, area.y) + gap + (opts.y ?? 0);
        x = Math.min(Math.max(x, area.x + gap), area.x + area.width - width - gap);
        y = Math.min(y, area.y + area.height - height);
        return {x, y, width, height};
    }

    if (!opts.anchor) {
        return {
            x: opts.x ?? current.x,
            y: opts.y ?? current.y,
            width, height,
        };
    }

    if (!ANCHORS.has(opts.anchor))
        throw new Error(`Punto de referencia (anchor) no válido: ${opts.anchor}`);

    const ws = global.workspace_manager.get_active_workspace();
    const area = opts.ignoreWorkArea
        ? global.display.get_monitor_geometry(monitor)
        : ws.get_work_area_for_monitor(monitor);
    const margin = opts.margin ?? 0;
    const [v, h] = opts.anchor === 'center'
        ? ['center', 'center']
        : opts.anchor.includes('-') ? opts.anchor.split('-')
        : ['top', 'bottom'].includes(opts.anchor) ? [opts.anchor, 'center']
        : ['center', opts.anchor];

    let x = area.x + Math.round((area.width - width) / 2);
    if (h === 'left')
        x = area.x + margin;
    else if (h === 'right')
        x = area.x + area.width - width - margin;

    let y = area.y + Math.round((area.height - height) / 2);
    if (v === 'top')
        y = area.y + margin;
    else if (v === 'bottom')
        y = area.y + area.height - height - margin;

    return {x: x + (opts.x ?? 0), y: y + (opts.y ?? 0), width, height};
}

// Aplica todas las opciones de ubicación a una ventana.
//   opts: {monitor, x, y, width, height, anchor, margin, ignoreWorkArea,
//          above, sticky, skipSwitcher, workspace, focus}
export function place(win, opts, switcherPatch) {
    if (win.is_fullscreen())
        win.unmake_fullscreen();
    if (win.is_maximized())
        win.unmaximize();
    if (win.minimized)
        win.unminimize();

    if (Number.isInteger(opts.monitor) && opts.monitor !== win.get_monitor())
        win.move_to_monitor(opts.monitor);

    if (Number.isInteger(opts.workspace) && opts.workspace >= 0)
        win.change_workspace_by_index(opts.workspace, true);

    const r = computeRect(win, opts);
    win.move_resize_frame(true, r.x, r.y, r.width, r.height);

    if (opts.above === true)
        win.make_above();
    else if (opts.above === false)
        win.unmake_above();

    if (opts.sticky === true)
        win.stick();
    else if (opts.sticky === false)
        win.unstick();

    if (typeof opts.skipSwitcher === 'boolean')
        switcherPatch.setHidden(win, opts.skipSwitcher);

    if (opts.focus)
        win.activate(global.get_current_time());

    return r;
}
