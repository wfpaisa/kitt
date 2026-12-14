//! Estado y acciones del lanzador de escritorio.
use super::SettingsAnchor;
use super::{SettingsPage, description, path_text, row};
use crate::theme::u;
use crate::{
    app::{
        APP_ICON,
        launcher::{self, LauncherStatus},
    },
    ui::{alert::Tone, button::Button, toast},
};
use gpui::{prelude::*, *};

impl SettingsPage {
    pub fn refresh_launcher(&mut self, cx: &mut Context<Self>) {
        self.launcher = launcher::status();
        cx.notify();
    }

    /// Instala o actualiza el lanzador y su ícono; `uninstall` quita los dos.
    fn change_launcher(&mut self, uninstall: bool, cx: &mut Context<Self>) {
        let result = match (uninstall, self.launcher) {
            (true, _) => launcher::uninstall().map(|_| "settings.launcher.removed"),
            (false, LauncherStatus::Installed { .. }) => {
                launcher::install().map(|_| "settings.launcher.updated")
            }
            (false, LauncherStatus::NotInstalled) => {
                launcher::install().map(|_| "settings.launcher.installed")
            }
        };
        self.refresh_launcher(cx);
        match result {
            Ok(title) => toast::push(cx, Tone::Ok, title, "settings.launcher.success"),
            Err(e) => toast::push(cx, Tone::Error, "settings.launcher.error", e.to_string()),
        }
    }

    pub(super) fn integration(&self, cx: &Context<Self>) -> Div {
        // Instalar o actualizar es la acción principal; desinstalar se
        // ofrece siempre que haya algo instalado.
        let (state, button) = match self.launcher {
            LauncherStatus::NotInstalled => (
                "settings.launcher.absent",
                Some(Button::new("install", "settings.launcher.install").primary()),
            ),
            LauncherStatus::Installed { exec_ok: true } => ("settings.launcher.present", None),
            LauncherStatus::Installed { exec_ok: false } => (
                "settings.launcher.stale",
                Some(Button::new("update", "settings.launcher.update").primary()),
            ),
        };
        let installed = matches!(self.launcher, LauncherStatus::Installed { .. });
        let path = launcher::path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|e| e.to_string());
        let detail = div()
            .flex()
            .flex_col()
            .gap(u(3.))
            .child(description("launcher-status", state, cx))
            .child(path_text("launcher-path", path, cx));
        let action = div()
            .flex()
            .gap(u(8.))
            .when(installed, |d| {
                d.child(
                    Button::new("uninstall", "settings.launcher.uninstall")
                        .on_click(cx.listener(|this, _, _, cx| this.change_launcher(true, cx))),
                )
            })
            .when_some(button, |d, button| {
                d.child(
                    button.on_click(cx.listener(|this, _, _, cx| this.change_launcher(false, cx))),
                )
            });
        let launcher = div()
            .flex()
            .items_center()
            .pl(u(20.))
            .child(img(APP_ICON).size(u(40.)).flex_none())
            .child(
                row("settings.launcher.title", detail, action, cx)
                    .flex_1()
                    .min_w_0(),
            );
        self.section(
            "settings.launcher.section",
            vec![(SettingsAnchor::Launcher, launcher)],
            cx,
        )
    }
}
