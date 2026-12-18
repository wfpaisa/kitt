//! Ventana flotante, reloj y muestra compartida con la página Indicador.
use super::{
    HudAction, HudEvent, dot_scope,
    draw::{self, Design, Frame, XY},
    interaction::Interaction,
    model::IndicatorModel,
    region,
};
use crate::kitt::{
    settings::{
        IndicatorColor, IndicatorMonitor, IndicatorPosition as Position, IndicatorSize,
        IndicatorStyle as Style, Settings,
    },
    shell_bridge,
};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};
use tokio::{runtime::Handle, sync::mpsc::Sender};

fn voice(t: f32) -> f32 {
    let m = t % 6.0;
    let g = ((4.6 - m) * 4.0).clamp(0.0, 1.0) * (m * 4.0).clamp(0.0, 1.0);
    let syl = (t * 9.0).sin().max(0.0).powf(0.7) * 0.7 + 0.3 * (t * 5.3 + 1.0).sin().max(0.0);
    g * (0.25 + 0.75 * syl) * (0.8 + 0.2 * (t * 1.7).sin())
}

#[derive(Default)]
pub struct Animation {
    model: IndicatorModel,
    controls: Interaction,
    last: Option<Instant>,
    time: f32,
    target: f32,
    level: f32,
    quiet: f32,
    speech: f32,
}
impl Animation {
    fn advance(
        &mut self,
        example: bool,
        height: f32,
        reduce: bool,
    ) -> (super::model::DotFrame, Option<HudAction>) {
        let now = Instant::now();
        let dt = self.last.replace(now).map_or(1. / 60., |at| {
            now.duration_since(at).as_secs_f32().min(0.05)
        });
        if !reduce && !self.controls.paused {
            self.time += dt
        }
        if example {
            self.target = voice(if reduce { 1. } else { self.time });
            let average = 10_f32.powf((-40. + 30. * self.target) / 20.);
            self.model.handle(
                HudEvent::Meter {
                    average,
                    peak: average,
                },
                reduce,
            );
        }
        let target = if self.controls.paused {
            0.
        } else {
            self.target
        };
        self.level += (target - self.level) * (1. - 0.78_f32.powf(dt * 60.));
        self.quiet = if target > 0.04 { 0. } else { self.quiet + dt };
        self.speech += (f32::from(self.quiet < 0.5) - self.speech) * (1. - 0.94_f32.powf(dt * 60.));
        let action = self.controls.step(dt, height, reduce);
        (self.model.step(dt, reduce), action)
    }
    fn frame<'a>(&'a self, dots: &'a super::model::DotFrame, reduce: bool) -> Frame<'a> {
        Frame {
            dots,
            time: if reduce { 0. } else { self.time },
            level: self.level,
            speech: self.speech,
            controls: &self.controls,
            reduce,
        }
    }
    pub fn thumbnails(color: IndicatorColor) -> impl Iterator<Item = (Style, Div)> {
        // Una muestra fija compartida para comparar estilos sin otros cinco relojes.
        let mut sample = Self::default();
        sample.model.handle(HudEvent::Started, true);
        for _ in 0..20 {
            sample.model.step(0.05, true);
        }
        sample.level = 0.7;
        sample.speech = 1.;
        let (dots, _) = sample.advance(true, 48., true);
        Style::ALL.into_iter().map(move |style| {
            let design = Design(style, color, IndicatorSize::Medium);
            (
                style,
                div()
                    .size_full()
                    .child(draw::thumbnail(design, &sample.frame(&dots, true))),
            )
        })
    }
    pub fn preview(&mut self, s: &Settings, help: bool, w: &Window, cx: &App) -> Div {
        let design = Design(s.indicator_style, s.indicator_color, s.indicator_size);
        let (_, h) = design.dimensions();
        let reduce = cx.reduce_motion();
        if !self.model.active() {
            self.model.handle(HudEvent::Started, true);
            if reduce {
                for _ in 0..20 {
                    self.model.step(0.05, true);
                }
            }
        }
        if !reduce {
            w.request_animation_frame()
        }
        let (dots, _) = self.advance(true, h, reduce);
        let mut frame = self.frame(&dots, reduce);
        let mut controls = Interaction::default();
        if help {
            controls.hover_amount = 1.;
            controls.button_hover = true;
            controls.pause_amount = if reduce {
                0.
            } else {
                draw::smooth((self.time % 4. - 2.) * 6.)
            };
            frame.controls = &controls;
        }
        div()
            .w_full()
            .h(px(h + 32.))
            .child(draw::canvas_for(design, &frame))
    }
}

struct Hud {
    design: Design,
    position: Position,
    monitor: IndicatorMonitor,
    click_through: bool,
    animation: Animation,
    actions: Sender<HudAction>,
    runtime: Handle,
    generation: u64,
    window: Option<WindowHandle<Overlay>>,
    preview: Option<Task<()>>,
    /// La ventana se abrió por `Prepare` y espera la voz; vence sola si nunca suena.
    preparing: Option<Task<()>>,
    reading: bool,
    paused: bool,
}
impl Global for Hud {}
pub fn init(actions: Sender<HudAction>, runtime: Handle, cx: &mut App) {
    // GPUI en Linux no inicializa esta preferencia desde GNOME.
    let setting = runtime.spawn_blocking(|| {
        std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .is_ok_and(|out| out.status.success() && out.stdout == b"false\n")
    });
    cx.spawn(async move |cx| {
        if setting.await.unwrap_or(false) {
            cx.update(|cx| cx.set_reduce_motion(true));
        }
    })
    .detach();
    cx.set_global(Hud {
        design: Design::default(),
        position: Position::default(),
        monitor: IndicatorMonitor::default(),
        click_through: false,
        animation: Animation::default(),
        actions,
        runtime,
        generation: 0,
        window: None,
        preview: None,
        preparing: None,
        reading: false,
        paused: false,
    });
}

pub fn monitors(cx: &App) -> async_channel::Receiver<Vec<shell_bridge::Monitor>> {
    let (tx, rx) = async_channel::bounded(1);
    let hud = cx.global::<Hud>();
    if crate::kitt::gnomekit::with(&gnomekit::Capability::WindowsOverlay).is_none()
        && crate::kitt::data_control::layer_shell()
    {
        let primary = cx.primary_display().map(|d| d.id());
        let _ = tx.try_send(
            cx.displays()
                .iter()
                .enumerate()
                .map(|(index, d)| {
                    let size = d.bounds().size;
                    shell_bridge::Monitor {
                        index: index as u32,
                        width: f32::from(size.width) as u32,
                        height: f32::from(size.height) as u32,
                        primary: Some(d.id()) == primary,
                    }
                })
                .collect(),
        );
    } else {
        hud.runtime.spawn(async move {
            // GnomeKit's monitor list when it allows overlays, else Shell Bridge's.
            if crate::kitt::gnomekit::watch_monitors(tx.clone())
                .await
                .is_err()
            {
                let _ = shell_bridge::watch_monitors(tx).await;
            }
        });
    }
    rx
}

pub use super::region::supported as supports_click_through;

pub fn configure(
    style: Style,
    color: IndicatorColor,
    size: IndicatorSize,
    position: Position,
    monitor: IndicatorMonitor,
    click_through: bool,
    cx: &mut App,
) {
    let hud = cx.global_mut::<Hud>();
    let design = Design(style, color, size);
    if hud.design == design
        && hud.position == position
        && hud.monitor == monitor
        && hud.click_through == click_through
    {
        return;
    }
    hud.design = design;
    hud.position = position;
    hud.monitor = monitor;
    hud.click_through = click_through;
    let paused = hud.animation.controls.paused;
    hud.animation.controls = Interaction::default();
    hud.animation.controls.paused = paused;
    if position == Position::Hidden && hud.preview.is_some() {
        receive(HudEvent::Reset, cx);
        return;
    }
    reopen(cx);
}
pub fn receive(event: HudEvent, cx: &mut App) {
    let reduce = cx.reduce_motion();
    let playing = crate::app::playing(cx);
    let hud = cx.global_mut::<Hud>();
    let a = &mut hud.animation;
    match event {
        HudEvent::Prepare => {
            if hud.reading || hud.preview.is_some() || hud.position == Position::Hidden {
                return;
            }
            let timer = cx.background_executor().timer(Duration::from_secs(4));
            let task = cx.spawn(async move |cx| {
                timer.await;
                cx.update(|cx| {
                    cx.global_mut::<Hud>().preparing = None;
                    redraw(cx);
                });
            });
            cx.global_mut::<Hud>().preparing = Some(task);
            if cx.global::<Hud>().window.is_none() {
                reopen(cx)
            }
        }
        HudEvent::Started | HudEvent::Preview => {
            let preview = event == HudEvent::Preview;
            if preview && (playing || hud.reading || hud.position == Position::Hidden) {
                return;
            }
            hud.reading = !preview;
            hud.preview = None;
            hud.preparing = None;
            let paused = !preview && hud.paused;
            *a = Animation::default();
            a.controls.paused = paused;
            a.model.handle(HudEvent::Started, reduce);
            if preview {
                let timer = cx.background_executor().timer(Duration::from_secs(6));
                let task = cx.spawn(async move |cx| {
                    timer.await;
                    cx.update(|cx| receive(HudEvent::Ended, cx));
                });
                cx.global_mut::<Hud>().preview = Some(task);
            }
            if cx.global::<Hud>().window.is_none() {
                reopen(cx)
            } else {
                // La ventana preparada esperaba sin pedir cuadros.
                redraw(cx)
            }
        }
        HudEvent::Meter { average, peak } => {
            a.target = dot_scope::fixed_level(dot_scope::loudness(average.min(peak).max(0.)));
            a.model.handle(event, reduce);
        }
        HudEvent::Paused(p) => {
            hud.paused = p;
            if hud.preview.is_none() {
                a.controls.paused = p
            }
        }
        HudEvent::Ended | HudEvent::Reset => {
            hud.reading = false;
            hud.paused = false;
            hud.preview = None;
            hud.preparing = None;
            a.controls.paused = false;
            a.target = 0.;
            a.model.handle(event, reduce);
            if event == HudEvent::Reset || hud.window.is_none() {
                a.model.handle(HudEvent::Reset, reduce);
                reopen(cx);
            } else {
                // Si solo estaba preparada, al dibujar se cierra.
                redraw(cx)
            }
        }
    }
}
fn window_size(design: Design) -> Size<Pixels> {
    let (w, h) = design.dimensions();
    // Aire para la sombra (baja 6 px y se difumina unos 28) a cada lado de la píldora.
    let margin = 2. * shell_bridge::HUD_PAD * design.2.scale();
    size(px((w + margin).round()), px((h + margin).round()))
}
fn redraw(cx: &mut App) {
    if let Some(handle) = cx.global::<Hud>().window {
        let _ = handle.update(cx, |_, _, cx| cx.notify());
    }
}
fn reopen(cx: &mut App) {
    open_overlay(cx, true);
}
fn open_overlay(cx: &mut App, allow_layer: bool) {
    let hud = cx.global_mut::<Hud>();
    hud.generation += 1;
    let generation = hud.generation;
    let old = hud.window.take();
    let position = hud.position;
    let monitor = hud.monitor;
    let design = hud.design;
    let visible = (hud.animation.model.active() && (hud.reading || hud.preview.is_some())
        || hud.preparing.is_some())
        && position != Position::Hidden;
    let runtime = hud.runtime.clone();
    if let Some(old) = old {
        let _ = old.update(cx, |_, w, _| w.remove_window());
    }
    if !visible {
        return;
    }
    // GnomeKit reserves the HUD's place before the window exists, so it never shows
    // anywhere else, never takes focus and never animates. Shell Bridge is the fallback,
    // and layer-shell outside GNOME.
    let kit = crate::kitt::gnomekit::with(&gnomekit::Capability::WindowsOverlay);
    let bottom = position == Position::Bottom;
    cx.spawn(async move |cx| {
        let reserved = match kit {
            Some(session) => match runtime
                .spawn(crate::kitt::gnomekit::prepare_hud(session, position, monitor))
                .await
            {
                Ok(Ok(placement)) => Some(placement),
                Ok(Err(error)) => {
                    tracing::warn!(%error, "GnomeKit did not reserve the HUD; using Shell Bridge");
                    None
                }
                Err(_) => None,
            },
            None => None,
        };
        let cancel = reserved.as_ref().map(gnomekit::Placement::canceller);
        let canceller_runtime = runtime.clone();
        let cancel_reservation = move || {
            if let Some(cancel) = cancel.clone() {
                canceller_runtime.spawn(async move {
                    let _ = cancel.cancel().await;
                });
            }
        };
        // Sin Shell Bridge el indicador se abre igual y GNOME decide dónde ponerlo.
        let conn = if reserved.is_some() {
            None
        } else {
            runtime
                .spawn(shell_bridge::hud_connection())
                .await
                .ok()
                .and_then(Result::ok)
        };
        let layer = allow_layer
            && reserved.is_none()
            && conn.is_none()
            && crate::kitt::data_control::layer_shell();
        let (ready, mapped) = tokio::sync::oneshot::channel();
        let title = shell_bridge::hud_title(generation);
        let placing = conn.map(|conn| {
            runtime.spawn(shell_bridge::place_hud(
                conn,
                title.clone(),
                bottom,
                monitor,
                mapped,
            ))
        });
        // La superficie vive lo que la ventana; nadie más espera su cierre.
        let (_lifetime, surface) = tokio::sync::oneshot::channel::<()>();
        let pending = cx.update(|cx| {
            if cx.global::<Hud>().generation != generation {
                return None;
            }
            let size = window_size(design);
            let mut options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size, cx))),
                window_min_size: Some(size),
                window_decorations: Some(WindowDecorations::Client),
                focus: false,
                // Shell Bridge busca la ventana por título en cuanto aparece: debe nacer con él.
                titlebar: Some(TitlebarOptions {
                    title: Some(title.clone().into()),
                    ..Default::default()
                }),
                is_resizable: false,
                app_id: Some(crate::identity::APP_ID.into()),
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            };
            if layer {
                use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
                if let IndicatorMonitor::Index(index) = monitor {
                    options.display_id = cx.displays().get(index as usize).map(|d| d.id());
                }
                options.kind = WindowKind::LayerShell(LayerShellOptions {
                    namespace: "kitt-hud".into(),
                    layer: Layer::Overlay,
                    anchor: if bottom { Anchor::BOTTOM } else { Anchor::TOP },
                    keyboard_interactivity: KeyboardInteractivity::None,
                    ..Default::default()
                });
            }
            Some(cx.open_window(options, move |w, cx| {
                shell_bridge::after_map(w, ready);
                w.set_input_region(Some(&[]));
                cx.new(|_| Overlay {
                    _surface: Some(surface),
                    wayland: region::supported(w),
                    ..Overlay::default()
                })
            }))
        });
        let Some(pending) = pending else {
            cancel_reservation();
            return;
        };
        let handle = match pending.await {
            Ok(handle) => handle,
            Err(error) => {
                if layer {
                    cx.update(|cx| {
                        if cx.global::<Hud>().generation == generation {
                            open_overlay(cx, false);
                        }
                    });
                    return;
                }
                cancel_reservation();
                tracing::warn!(%error,"No se pudo abrir el indicador");
                return;
            }
        };
        let opened = cx.update(|cx| {
            if cx.global::<Hud>().generation != generation {
                let _ = handle.update(cx, |_, w, _| w.remove_window());
                return false;
            }
            cx.global_mut::<Hud>().window = Some(handle);
            true
        });
        if !opened {
            cancel_reservation();
            return;
        }
        let result = match (reserved, placing) {
            (Some(placement), _) => {
                let placed = runtime
                    .spawn(crate::kitt::gnomekit::hud_placed(placement))
                    .await
                    .unwrap_or(false);
                Ok(if placed {
                    Ok(())
                } else {
                    Err(anyhow::anyhow!("GnomeKit did not place the HUD"))
                })
            }
            (None, Some(placing)) => placing.await,
            (None, None) => Ok(Ok(())),
        };
        cx.update(|cx| {
            let hud = cx.global_mut::<Hud>();
            if generation != hud.generation {
                return;
            }
            if let Some(handle) = hud.window {
                if matches!(result, Ok(Ok(()))) {
                    let _ = handle.update(cx, |view, _, cx| {
                        view.ready = true;
                        cx.notify()
                    });
                } else {
                    tracing::warn!(?result, "No se pudo ubicar el indicador");
                    hud.window = None;
                    let _ = handle.update(cx, |_, w, _| w.remove_window());
                }
            }
        });
    })
    .detach();
}

#[derive(Default)]
struct Overlay {
    _surface: Option<tokio::sync::oneshot::Receiver<()>>,
    wayland: bool,
    ready: bool,
    press: Option<(XY, bool)>,
    region: Option<(i32, bool)>,
}
fn hit(design: Design, (x, y): XY) -> (bool, bool) {
    let (a, b) = draw::close_center(design.0);
    (x.hypot(y) <= 22., (x - a).hypot(y - b) <= 8.)
}
fn pointer(p: Point<Pixels>, w: &Window) -> XY {
    let size = w.viewport_size();
    (
        f32::from(p.x - size.width / 2.),
        f32::from(p.y - size.height / 2.),
    )
}
fn action(action: HudAction, cx: &mut App) {
    let hud = cx.global_mut::<Hud>();
    if hud.preview.is_some() {
        match action {
            HudAction::Stop => receive(HudEvent::Ended, cx),
            HudAction::TogglePause => {
                hud.animation.controls.paused = !hud.animation.controls.paused
            }
        }
    } else {
        let _ = hud.actions.try_send(action);
    }
}
impl Overlay {
    fn motion(&mut self, p: XY, cx: &mut App) {
        let hud = cx.global_mut::<Hud>();
        let i = &mut hud.animation.controls;
        if let Some(((x, y), _)) = self.press {
            i.drag(p.0 - x, p.1 - y, Instant::now())
        }
        let scale = hud.design.2.scale();
        i.hover = true;
        (i.button_hover, i.close_hover) = hit(hud.design, (p.0 / scale, (p.1 - i.offset) / scale));
    }
    fn release(&mut self, e: &MouseUpEvent, w: &mut Window, cx: &mut Context<Self>) {
        let Some((_, close)) = self.press else { return };
        self.motion(pointer(e.position, w), cx);
        self.press = None;
        let hud = cx.global_mut::<Hud>();
        let i = &mut hud.animation.controls;
        if let Some(a) = release_action(i, close, hud.design.dimensions().1) {
            action(a, cx);
        }
    }
}
impl Render for Overlay {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().id("hud").size_full();
        if !self.ready {
            return root;
        }
        let reduce = cx.reduce_motion();
        let hud = cx.global_mut::<Hud>();
        let design = hud.design;
        let passive = self.wayland && hud.click_through;
        let a = &mut hud.animation;
        a.controls.direction = if hud.position == Position::Bottom {
            1.
        } else {
            -1.
        };
        if !a.model.active() && hud.preparing.is_some() {
            // Lista y ubicada, sin pedir cuadros hasta que suene la voz.
            return root;
        }
        let (dots, send) = a.advance(hud.preview.is_some(), design.dimensions().1, reduce);
        if !a.model.active() {
            hud.window = None;
            w.remove_window();
            return root;
        }
        let region = (
            a.controls.offset.round() as i32,
            a.controls.hover_amount > 0.05,
        );
        // Each new surface starts with an empty Wayland input region.
        if !passive && self.region != Some(region) {
            region::apply(w, design, region.0, region.1);
            self.region = Some(region);
        }
        let drawing = draw::canvas_for(design, &a.frame(&dots, reduce));
        if let Some(send) = send {
            action(send, cx)
        }
        w.request_animation_frame();
        let root = root.child(drawing);
        if passive {
            return root;
        }
        root.cursor_pointer()
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, w, cx| {
                this.motion(pointer(e.position, w), cx)
            }))
            .on_mouse_exit(cx.listener(|_, _, _, cx| {
                let i = &mut cx.global_mut::<Hud>().animation.controls;
                i.hover = false;
                i.button_hover = false;
                i.close_hover = false;
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, w, cx| {
                    let p = pointer(e.position, w);
                    this.motion(p, cx);
                    let i = &mut cx.global_mut::<Hud>().animation.controls;
                    this.press = Some((p, i.close_hover));
                    i.begin(Instant::now());
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
    }
}
fn release_action(i: &mut Interaction, close: bool, height: f32) -> Option<HudAction> {
    let button = if close { i.close_hover } else { i.button_hover };
    i.release(height, false, button, Instant::now())
        .map(|a| if close { HudAction::Stop } else { a })
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn centro_y_cierre() {
        for style in Style::ALL {
            let design = Design(style, IndicatorColor::Mono, IndicatorSize::Medium);
            for (point, expected) in [
                ((0., 0.), HudAction::TogglePause),
                (draw::close_center(style), HudAction::Stop),
            ] {
                let mut i = Interaction::default();
                (i.button_hover, i.close_hover) = hit(design, point);
                i.begin(Instant::now());
                let close = i.close_hover;
                assert_eq!(
                    release_action(&mut i, close, design.dimensions().1),
                    Some(expected)
                );
            }
        }
    }
    #[test]
    fn configure_cambia_dimensiones() {
        use crate::kitt::bridge::{UiEvent, UiHandle};
        let (ui, rx) = UiHandle::channel();
        let sender = crate::hud::HudSender::new(ui);
        let mut settings = Settings::default();
        for (style, scale, w, h) in [
            (Style::Ring, IndicatorSize::Large, 250., 250.),
            (Style::Kitt, IndicatorSize::Medium, 320., 128.),
        ] {
            settings.indicator_style = style;
            settings.indicator_size = scale;
            sender.configure(&settings);
            let UiEvent::ConfigureHud(style, color, scale, ..) = rx.try_recv().unwrap() else {
                panic!()
            };
            assert_eq!(window_size(Design(style, color, scale)), size(px(w), px(h)));
        }
    }
}
