// Oculta ventanas de Alt+Tab y del overview sin que la app tenga que hacer nada.
//
// Alt+Tab pide las ventanas con global.display.get_tab_list(), así que se
// envuelve ese método y se quitan las ventanas marcadas.
// El overview revisa Workspace.prototype._isOverviewWindow(), que se reemplaza
// mientras la extensión está activa. Si GNOME cambia esas funciones internas,
// esta parte deja de funcionar, pero el resto de la API sigue igual.

import * as Workspace from 'resource:///org/gnome/shell/ui/workspace.js';

export class SwitcherPatch {
    constructor() {
        this._hidden = new Set();
        this._unmanagedIds = new Map();
        this._origOverview = null;
    }

    enable() {
        const display = global.display;
        const hidden = this._hidden;
        const orig = display.get_tab_list.bind(display);
        display.get_tab_list = (type, workspace) =>
            orig(type, workspace).filter(w => !hidden.has(w));

        const proto = Workspace.Workspace?.prototype;
        if (proto?._isOverviewWindow) {
            this._origOverview = proto._isOverviewWindow;
            const origOverview = this._origOverview;
            proto._isOverviewWindow = function (win) {
                const meta = typeof win.get_meta_window === 'function' ? win.get_meta_window() : win;
                if (hidden.has(meta))
                    return false;
                return origOverview.call(this, win);
            };
        }
    }

    disable() {
        delete global.display.get_tab_list;
        if (this._origOverview) {
            Workspace.Workspace.prototype._isOverviewWindow = this._origOverview;
            this._origOverview = null;
        }
        for (const [win, id] of this._unmanagedIds)
            win.disconnect(id);
        this._unmanagedIds.clear();
        this._hidden.clear();
    }

    setHidden(win, hidden) {
        if (hidden) {
            if (this._hidden.has(win))
                return;
            this._hidden.add(win);
            this._unmanagedIds.set(win, win.connect('unmanaged', () => this.setHidden(win, false)));
        } else {
            this._hidden.delete(win);
            const id = this._unmanagedIds.get(win);
            if (id) {
                win.disconnect(id);
                this._unmanagedIds.delete(win);
            }
        }
    }

    isHidden(win) {
        return this._hidden.has(win);
    }
}
