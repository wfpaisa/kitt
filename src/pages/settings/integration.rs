//! Integración con el lanzador de escritorio y GNOME Shell.
use super::SettingsAnchor;
use crate::app::extension::{self, State};
use crate::kitt::gnomekit::{self, Access};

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
    pub fn refresh_integration(&mut self, cx: &mut Context<Self>) {
        // El usuario puede instalar o activar la extensión desde GNOME.
        if let Some(previous) = self.bridge
            && !self.bridge_busy
        {
            let check = cx.background_spawn(async { extension::detect() });
            cx.spawn(async move |weak, cx| {
                let next = check.await;
                let _ = weak.update(cx, |page, cx| {
                    if !page.bridge_busy && page.bridge == Some(previous) {
                        page.bridge = next;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        self.refresh_launcher(cx);
    }

    fn refresh_launcher(&mut self, cx: &mut Context<Self>) {
        self.launcher = launcher::status();
        cx.notify();
    }

    pub fn change_bridge(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.bridge else { return };
        if self.bridge_busy {
            return;
        }
        self.bridge_busy = true;
        cx.notify();
        let job = cx.background_spawn(async move { extension::change(state) });
        cx.spawn(async move |weak, cx| {
            let result = job.await;
            let _ = weak.update(cx, |page, cx| {
                page.bridge_busy = false;
                match result {
                    Ok(after) => {
                        page.bridge = Some(after);
                        if state != State::Active {
                            toast::push(cx, Tone::Info, "bridge.title", after.label());
                        }
                    }
                    Err(e) => {
                        page.refresh_integration(cx);
                        toast::push(cx, Tone::Error, "bridge.error", e.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// GnomeKit's state, with a button to show its consent dialog while something is
    /// still undecided. Hidden while GnomeKit does not run (KDE and other desktops).
    fn gnomekit_row(&self, cx: &Context<Self>) -> Option<Div> {
        let access = gnomekit::access();
        let state = match access {
            Access::Absent => return None,
            Access::Undecided => "gnomekit.undecided",
            Access::Partial => "gnomekit.partial",
            Access::Limited => "gnomekit.limited",
            Access::Allowed => "gnomekit.allowed",
        };
        let detail = div().child(description("gnomekit-status", state, cx));
        let buttons = div()
            .flex()
            .gap(u(8.))
            .when(access != Access::Undecided && gnomekit::can_manage(), |d| {
                d.child(
                    Button::new("gnomekit-manage", "gnomekit.manage")
                        .on_click(|_, _, _| gnomekit::open_settings()),
                )
            })
            .when(access.can_ask(), |d| {
                d.child(
                    Button::new("gnomekit-allow", "gnomekit.allow")
                        .primary()
                        .on_click(cx.listener(|page, _, _, cx| page.ask_gnomekit(cx))),
                )
            });
        Some(row("gnomekit.title", detail, buttons, cx))
    }

    /// Shows GnomeKit's consent dialog and redraws the page once the answer arrives.
    fn ask_gnomekit(&mut self, cx: &mut Context<Self>) {
        let Some(mut changes) = gnomekit::subscribe() else {
            return;
        };
        changes.mark_unchanged();
        gnomekit::ask();
        cx.spawn(async move |weak, cx| {
            // Every permission change redraws the page while it is open.
            while changes.changed().await.is_ok() {
                if weak.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();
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
        let mut rows = vec![(SettingsAnchor::Launcher, launcher)];
        if let Some(gnomekit) = self.gnomekit_row(cx) {
            rows.push((SettingsAnchor::GnomeKit, gnomekit));
        }
        if let Some(state) = self.bridge {
            let detail = div()
                .flex()
                .flex_col()
                .gap(u(5.))
                .child(description("bridge-status", state.label(), cx))
                .when(matches!(state, State::Active | State::Unauthorized), |d| {
                    d.child(path_text(
                        "bridge-exe",
                        std::env::current_exe()
                            .unwrap_or_default()
                            .display()
                            .to_string(),
                        cx,
                    ))
                })
                .child(super::bridge_link(cx));
            let action = match state {
                State::Missing => Some("settings.launcher.install"),
                State::Unauthorized => Some("bridge.authorize"),
                State::Active => Some("bridge.permissions"),
                State::Disabled => Some("bridge.enable"),
                _ => None,
            };
            let buttons = div().when_some(action, |d, label| {
                let mut button = Button::new("bridge-action", label);
                if state != State::Active {
                    button = button.primary();
                }
                if self.bridge_busy {
                    button = button.disabled();
                }
                d.child(button.on_click(cx.listener(|page, _, _, cx| page.change_bridge(cx))))
            });
            rows.push((
                SettingsAnchor::Bridge,
                row("bridge.title", detail, buttons, cx),
            ));
        }
        self.section("settings.launcher.section", rows, cx)
    }
}
