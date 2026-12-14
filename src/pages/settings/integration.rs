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

    fn change_launcher(&mut self, cx: &mut Context<Self>) {
        let result = match self.launcher {
            LauncherStatus::Installed { exec_ok: true } => {
                launcher::uninstall().map(|_| "settings.launcher.removed")
            }
            LauncherStatus::Installed { exec_ok: false } => {
                launcher::install().map(|_| "settings.launcher.updated")
            }
            LauncherStatus::NotInstalled => {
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
        let (state, button) = match self.launcher {
            LauncherStatus::NotInstalled => (
                "settings.launcher.absent",
                Button::new("install", "settings.launcher.install").primary(),
            ),
            LauncherStatus::Installed { exec_ok: true } => (
                "settings.launcher.present",
                Button::new("remove", "common.remove"),
            ),
            LauncherStatus::Installed { exec_ok: false } => (
                "settings.launcher.stale",
                Button::new("update", "settings.launcher.update").primary(),
            ),
        };
        let path = launcher::path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|e| e.to_string());
        let detail = div()
            .flex()
            .flex_col()
            .gap(u(3.))
            .child(description("launcher-status", state, cx))
            .child(path_text("launcher-path", path, cx));
        let action = button.on_click(cx.listener(|this, _, _, cx| this.change_launcher(cx)));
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
