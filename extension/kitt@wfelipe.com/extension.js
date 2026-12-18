import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

import {KittShellService} from './service.js';

export default class KittExtension extends Extension {
    enable() {
        this._service = new KittShellService();
        this._service.enable();
    }

    disable() {
        this._service?.disable();
        this._service = null;
    }
}
