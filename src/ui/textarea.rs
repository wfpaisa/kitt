//! Editor multilínea con ajuste al ancho, selección y desplazamiento interno.
use super::{input::Editor, text::selectable};
use crate::theme::*;
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub type TextArea = Editor<true>;
actions!(text_area, [Up, Down, SelectUp, SelectDown, Newline]);

pub(super) fn init(cx: &mut App) {
    let context = Some("TextArea");
    cx.bind_keys([
        KeyBinding::new("up", Up, context),
        KeyBinding::new("down", Down, context),
        KeyBinding::new("shift-up", SelectUp, context),
        KeyBinding::new("shift-down", SelectDown, context),
        KeyBinding::new("enter", Newline, context),
        KeyBinding::new("shift-enter", Newline, context),
    ]);
}

impl TextArea {
    pub fn rows(mut self, min: usize, max: usize) -> Self {
        let min = min.max(1);
        self.rows = (min, max.max(min));
        self
    }
    pub fn limit(mut self, n: usize) -> Self {
        self.limit = Some(n);
        if let Some((i, _)) = self.content.grapheme_indices(true).nth(n) {
            self.content = self.content[..i].to_owned().into();
            self.selected_range = i..i;
        }
        self
    }
    fn vertical(&mut self, dir: f32, select: bool, w: &Window, cx: &mut Context<Self>) {
        let Some(layout) = &self.area else { return };
        let mut pos = layout.position(self.cursor_offset(), self.downstream);
        pos.y += layout.height * (dir + 0.5);
        let offset = layout.index(pos).min(self.content.len());
        let downstream = layout.is_downstream(offset, pos);
        if select {
            self.select_to(offset, w, cx)
        } else {
            self.move_to(offset, w, cx)
        }
        self.downstream = downstream;
    }
    fn wheel(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(layout) = &self.area {
            let next = (self.scroll - e.delta.pixel_delta(layout.height).y)
                .clamp(px(0.), layout.max_scroll());
            if next != self.scroll {
                self.scroll = next;
                self.reveal = false;
                cx.stop_propagation();
                cx.notify()
            }
        }
    }
}

impl Render for TextArea {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().tokens;
        let focused = self.focus_handle.is_focused(w);
        let border = if self.error {
            t.error
        } else if focused {
            t.accent
        } else {
            t.border_strong
        };
        let ring = if self.error {
            t.error_soft
        } else {
            t.accent_soft
        };
        let field = div()
            .flex_none()
            .min_w_0()
            .px(u(12.))
            .py(u(10.))
            .rounded(u(RADIUS_MD))
            .border_1()
            .border_color(border)
            .bg(if self.error { t.error_soft } else { t.field })
            .body(12.5, 18., cx)
            .when(focused, |d| {
                d.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), ring.into())
                        .spread_radius(u(3.).to_pixels(w.rem_size())),
                ])
            });
        let field = if self.disabled {
            let line = cx.theme().typography.sized(TypeRole::Text, 18.);
            field.opacity(0.6).child(
                div()
                    .id("disabled-lines")
                    .min_h(u(line * self.rows.0 as f32))
                    .max_h(u(line * self.rows.1 as f32))
                    .overflow_y_scroll()
                    .child(selectable(
                        ("disabled-area", cx.entity_id()),
                        self.content.clone(),
                        cx,
                    )),
            )
        } else {
            self.bind(field, cx)
                .on_action(cx.listener(|s, _: &Up, w, cx| s.vertical(-1., false, w, cx)))
                .on_action(cx.listener(|s, _: &Down, w, cx| s.vertical(1., false, w, cx)))
                .on_action(cx.listener(|s, _: &SelectUp, w, cx| s.vertical(-1., true, w, cx)))
                .on_action(cx.listener(|s, _: &SelectDown, w, cx| s.vertical(1., true, w, cx)))
                .on_action(
                    cx.listener(|s, _: &Newline, w, cx| s.replace_text_in_range(None, "\n", w, cx)),
                )
                .on_scroll(cx.listener(Self::wheel))
                .child(div().overflow_hidden().child(AreaElement(cx.entity())))
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(u(4.))
            .child(field)
            .when_some(self.limit, |d, n| {
                let count = self.value().graphemes(true).count();
                let ink = if count >= n {
                    t.error
                } else if count >= n - n / 10 {
                    t.warning
                } else {
                    t.text_faint
                };
                d.child(
                    div().flex().justify_end().child(
                        selectable(("count", cx.entity_id()), format!("{count} / {n}"), cx)
                            .body(FONT_XS, 15., cx)
                            .text_color(ink),
                    ),
                )
            })
    }
}

// Los índices de WrappedLine son locales al párrafo y se expresan en bytes.
struct Paragraph {
    start: usize,
    y: Pixels,
    line: WrappedLine,
}
pub(super) struct Layout {
    paragraphs: Vec<Paragraph>,
    height: Pixels,
    bounds: Bounds<Pixels>,
    scroll: Pixels,
    total: Pixels,
    text: SharedString,
    rows: Vec<Range<usize>>,
}
impl Layout {
    fn max_scroll(&self) -> Pixels {
        (self.total - self.bounds.size.height).max(px(0.))
    }
    fn origin(&self) -> Point<Pixels> {
        self.bounds.origin - point(px(0.), self.scroll)
    }
    fn position(&self, index: usize, downstream: bool) -> Point<Pixels> {
        let origin = self.origin();
        if downstream && let Ok(row) = self.rows.binary_search_by_key(&index, |r| r.start) {
            return origin + point(px(0.), self.height * row);
        }
        for p in &self.paragraphs {
            if index <= p.start + p.line.len() {
                return origin
                    + point(px(0.), p.y)
                    + p.line
                        .position_for_index(index - p.start, self.height)
                        .unwrap_or_default();
            }
        }
        origin
    }
    pub(super) fn index(&self, pos: Point<Pixels>) -> usize {
        let local = pos - self.origin();
        if local.y < px(0.) {
            return 0;
        }
        for p in &self.paragraphs {
            if local.y < p.y + p.line.size(self.height).height {
                let pos = local - point(px(0.), p.y);
                let i = p.line.index_for_position(pos, self.height).map_or_else(
                    |i| i,
                    |_| {
                        p.line
                            .closest_index_for_position(pos, self.height)
                            .unwrap_or_else(|i| i)
                    },
                );
                return p.start + i;
            }
        }
        self.text.len()
    }
    pub(super) fn is_downstream(&self, index: usize, pos: Point<Pixels>) -> bool {
        pos.y >= self.position(index, false).y + self.height
    }
    pub(super) fn edge(&self, index: usize, downstream: bool, end: bool) -> usize {
        let row = visual_row(&self.rows, index, downstream);
        self.rows
            .get(row)
            .map_or(index, |r| if end { r.end } else { r.start })
    }
    pub(super) fn rects(&self, range: Range<usize>) -> Vec<Bounds<Pixels>> {
        let mut start = self.position(range.start, !range.is_empty());
        let end = self.position(range.end, false);
        let mut rects = Vec::new();
        while start.y < end.y {
            rects.push(Bounds::from_corners(
                start,
                point(self.bounds.right(), start.y + self.height),
            ));
            start = point(self.bounds.left(), start.y + self.height);
        }
        rects.push(Bounds::from_corners(
            start,
            point(end.x.max(start.x + px(1.)), start.y + self.height),
        ));
        rects
    }
}

fn visual_row(rows: &[Range<usize>], index: usize, downstream: bool) -> usize {
    let row = rows.partition_point(|r| r.end < index);
    if downstream && rows.get(row + 1).is_some_and(|r| r.start == index) {
        row + 1
    } else {
        row
    }
}

struct AreaElement(Entity<TextArea>);
impl Element for AreaElement {
    type RequestLayoutState = ();
    type PrepaintState = Option<Box<Layout>>;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        w: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let input = self.0.read(cx);
        let (min, max) = input.rows;
        let style = w.text_style();
        let height = w.line_height();
        let font = style.font_size.to_pixels(w.rem_size());
        let (text, runs) = input.runs(&style, cx);
        let mut layout = Style::default();
        layout.size.width = relative(1.).into();
        let id = w.request_measured_layout(layout, move |known, available, w, _| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                _ => px(0.),
            });
            let rows = w
                .text_system()
                .shape_text(text.clone(), font, &runs, Some(width.max(px(1.))), None)
                .map(|lines| {
                    lines
                        .iter()
                        .map(|line| 1 + line.wrap_boundaries().len())
                        .sum::<usize>()
                })
                .unwrap_or(min);
            size(width, height * rows.clamp(min, max) as f32)
        });
        (id, ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        w: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.0.read(cx);
        let style = w.text_style();
        let (text, runs) = input.runs(&style, cx);
        let height = w.line_height();
        let lines = w
            .text_system()
            .shape_text(
                text.clone(),
                style.font_size.to_pixels(w.rem_size()),
                &runs,
                Some(bounds.size.width.max(px(1.))),
                None,
            )
            .ok()?;
        let mut layout = Layout {
            paragraphs: Vec::new(),
            rows: Vec::new(),
            bounds,
            height,
            scroll: input.scroll,
            total: px(0.),
            text,
        };
        let mut start = 0;
        for line in lines {
            let y = layout.total;
            layout.total += line.size(height).height;
            let mut row_start = start;
            for boundary in line.wrap_boundaries() {
                let run = &line.unwrapped_layout.runs[boundary.run_ix];
                let next_row = start + run.glyphs[boundary.glyph_ix].index;
                layout.rows.push(row_start..next_row);
                row_start = next_row;
            }
            layout.rows.push(row_start..start + line.len());
            let next = start + line.len() + 1;
            layout.paragraphs.push(Paragraph { start, y, line });
            start = next;
        }
        if input.reveal
            || input
                .area
                .as_ref()
                .is_none_or(|old| old.bounds.size != bounds.size)
        {
            let y = layout.position(input.cursor_offset(), input.downstream).y - layout.origin().y;
            layout.scroll = layout.scroll.min(y).max(y + height - bounds.size.height);
        }
        layout.scroll = layout.scroll.clamp(px(0.), layout.max_scroll());
        Some(Box::new(layout))
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut Self::PrepaintState,
        w: &mut Window,
        cx: &mut App,
    ) {
        let Some(layout) = state.take() else { return };
        let input = self.0.read(cx);
        let focus = input.focus_handle.clone();
        let selection = input.selected_range.clone();
        let downstream = input.downstream;
        w.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);
        if focus.is_focused(w) && !selection.is_empty() {
            for rect in layout.rects(selection.clone()) {
                w.paint_quad(fill(rect, cx.theme().tokens.selection))
            }
        }
        for p in &layout.paragraphs {
            let origin = layout.origin() + point(px(0.), p.y);
            let _ = p
                .line
                .paint(origin, layout.height, TextAlign::Left, None, w, cx);
        }
        if focus.is_focused(w) && selection.is_empty() {
            let mut pos = layout.position(selection.start, downstream);
            let width = u(2.).to_pixels(w.rem_size());
            pos.x = pos.x.min(bounds.right() - width);
            w.paint_quad(fill(
                Bounds::new(pos, size(width, layout.height)),
                cx.theme().tokens.accent,
            ));
        }
        self.0.update(cx, |s, _| {
            s.scroll = layout.scroll;
            s.area = Some(layout);
            s.reveal = false
        });
    }
}

#[cfg(test)]
mod tests {
    use super::visual_row;
    #[test]
    fn visual_edges() {
        // La primera línea se ajusta y la siguiente termina con un salto explícito.
        let rows = [0..4, 4..7, 8..8, 9..12];
        assert_eq!(visual_row(&rows, 4, false), 0);
        assert_eq!(visual_row(&rows, 4, true), 1);
        assert_eq!(visual_row(&rows, 7, true), 1);
        assert_eq!(visual_row(&rows, 8, true), 2);
        assert_eq!(visual_row(&rows, 12, true), 3);
    }
}
