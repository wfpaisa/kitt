//! Fecha gregoriana y selector con calendario de seis semanas.
use super::{
    Icon,
    button::{Button, icon_button},
    icon,
    menu::anchored_list,
    text::selectable,
    tooltip::Tooltip,
};
use crate::{i18n::t, theme::*};
use gpui::{prelude::*, *};
use std::{
    cell::Cell,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub fn month_grid(year: i32, month: u8) -> [Date; 42] {
    let first = Date {
        year,
        month,
        day: 1,
    };
    let monday = first.add_days(-i32::from(first.weekday()));
    std::array::from_fn(|i| monday.add_days(i as i32))
}

impl Date {
    pub fn today() -> Self {
        // UTC: sin zona horaria para no sumar dependencias
        let days = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(d) => (d.as_secs() / 86400) as i64,
            Err(e) => -(e.duration().as_nanos().div_ceil(86400000000000) as i64),
        };
        Self::civil_from_days(days)
    }
    // Algoritmos de Howard Hinnant: ciclos de 400 años que empiezan en marzo.
    fn civil_from_days(days: i64) -> Self {
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = z.rem_euclid(146097);
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        Self {
            year: (era * 400 + yoe + i64::from(month <= 2)) as i32,
            month: month as u8,
            day: day as u8,
        }
    }
    fn days(self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let m = (i64::from(self.month) + 9) % 12;
        365 * y + y.div_euclid(4) - y.div_euclid(100)
            + y.div_euclid(400)
            + (153 * m + 2) / 5
            + i64::from(self.day)
            - 719469
    }
    pub fn weekday(self) -> u8 {
        (self.days() + 3).rem_euclid(7) as u8
    }
    pub fn add_days(self, n: i32) -> Self {
        Self::civil_from_days(self.days() + i64::from(n))
    }
    pub fn add_months(self, n: i32) -> Self {
        let index = i64::from(self.month) - 1 + i64::from(n);
        let year = (i64::from(self.year) + index.div_euclid(12)) as i32;
        let month = (index.rem_euclid(12) + 1) as u8;
        Self {
            year,
            month,
            day: self.day.min(days_in_month(year, month)),
        }
    }
    pub fn format(self) -> String {
        t("date.format")
            .replace("{d}", &self.day.to_string())
            .replace("{m}", t(SHORT[self.month as usize - 1]))
            .replace("{y}", &self.year.to_string())
    }
}
const SHORT: [&str; 12] = [
    "date.month_short.1",
    "date.month_short.2",
    "date.month_short.3",
    "date.month_short.4",
    "date.month_short.5",
    "date.month_short.6",
    "date.month_short.7",
    "date.month_short.8",
    "date.month_short.9",
    "date.month_short.10",
    "date.month_short.11",
    "date.month_short.12",
];
const MONTH: [&str; 12] = [
    "date.month.1",
    "date.month.2",
    "date.month.3",
    "date.month.4",
    "date.month.5",
    "date.month.6",
    "date.month.7",
    "date.month.8",
    "date.month.9",
    "date.month.10",
    "date.month.11",
    "date.month.12",
];
const WEEK: [&str; 7] = [
    "date.weekday.1",
    "date.weekday.2",
    "date.weekday.3",
    "date.weekday.4",
    "date.weekday.5",
    "date.weekday.6",
    "date.weekday.7",
];

pub struct DateChanged(pub Date);
pub struct DatePicker {
    value: Option<Date>,
    cursor: Date,
    open: bool,
    keyboard: bool,
    focus: FocusHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}
impl EventEmitter<DateChanged> for DatePicker {}
impl DatePicker {
    pub fn new(value: Option<Date>, cx: &mut Context<Self>) -> Self {
        Self {
            value,
            cursor: value.unwrap_or_else(Date::today),
            open: false,
            keyboard: false,
            focus: cx.focus_handle().tab_stop(true),
            bounds: Default::default(),
        }
    }
    pub fn value(&self) -> Option<Date> {
        self.value
    }
    fn show(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.cursor = self.value.unwrap_or_else(Date::today);
        self.keyboard = false;
        self.open = true;
        w.focus(&self.focus, cx);
        cx.notify();
    }
    pub fn close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.open = false;
            w.focus(&self.focus, cx);
            cx.notify()
        }
    }
    fn choose(&mut self, date: Date, w: &mut Window, cx: &mut Context<Self>) {
        self.value = Some(date);
        self.close(w, cx);
        cx.emit(DateChanged(date))
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        match (self.open, e.keystroke.key.as_str()) {
            (false, "space" | "enter") => self.show(w, cx),
            (true, "escape") => self.close(w, cx),
            (true, "tab") => {
                self.close(w, cx);
                return;
            }
            (true, "enter") => self.choose(self.cursor, w, cx),
            (true, key) => {
                self.cursor = match key {
                    "left" => self.cursor.add_days(-1),
                    "right" => self.cursor.add_days(1),
                    "up" => self.cursor.add_days(-7),
                    "down" => self.cursor.add_days(7),
                    "pageup" => self.cursor.add_months(-1),
                    "pagedown" => self.cursor.add_months(1),
                    _ => return,
                };
                self.keyboard = true;
                cx.notify()
            }
            _ => return,
        }
        cx.stop_propagation()
    }
    fn calendar(&self, w: &Window, cx: &Context<Self>) -> Deferred {
        let colors = cx.theme().tokens;
        let Date { year, month, .. } = self.cursor;
        let today = Date::today();
        let title = t("date.month_year")
            .replace("{m}", t(MONTH[month as usize - 1]))
            .replace("{y}", &year.to_string());
        let header = div()
            .flex()
            .items_center()
            .child(
                selectable("month-year", title, cx)
                    .flex_1()
                    .heading(FONT_BODY, 18., cx),
            )
            .children(
                [
                    ("date.prev", Icon::ArrowLeft, -1),
                    ("date.next", Icon::ArrowRight, 1),
                ]
                .into_iter()
                .map(|(label, glyph, n)| {
                    icon_button(label, glyph, cx)
                        .tooltip(move |_, cx| cx.new(|_| Tooltip(label)).into())
                        .on_click(cx.listener(move |s, _, w, cx| {
                            w.focus(&s.focus, cx);
                            s.cursor = s.cursor.add_months(n);
                            s.keyboard = false;
                            cx.notify()
                        }))
                }),
            );
        let row = || div().flex().justify_between().items_center();
        let cell = || {
            div()
                .size(u(34.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
        };
        let list = div()
            .id("calendar")
            .w(u(280.))
            .p(u(12.))
            .body(FONT_SM, 18., cx)
            .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, w, cx| {
                if !s.bounds.get().contains(&e.position) {
                    s.close(w, cx)
                }
            }))
            .child(header)
            .child(
                row()
                    .heading(FONT_XS, 16., cx)
                    .text_color(colors.text_faint)
                    .children(WEEK.map(|key| cell().child(selectable(key, t(key), cx)))),
            )
            .children(
                month_grid(year, month)
                    .chunks(7)
                    .enumerate()
                    .map(|(r, week)| {
                        row().children(week.iter().copied().enumerate().map(|(i, date)| {
                            cell()
                                .id(r * 7 + i)
                                .rounded_full()
                                .cursor_pointer()
                                .text_color(if date.month == month {
                                    colors.text
                                } else {
                                    colors.text_faint
                                })
                                .when(date == today, |d| d.border_1().border_color(colors.accent))
                                .hover(move |d| d.bg(colors.hover))
                                .when(self.value() == Some(date), |d| {
                                    d.bg(colors.accent)
                                        .text_color(white())
                                        .font_weight(FontWeight::SEMIBOLD)
                                })
                                .when(
                                    self.keyboard
                                        && self.cursor == date
                                        && Some(date) != self.value,
                                    |d| {
                                        d.bg(colors.hover)
                                            .border_1()
                                            .border_color(colors.border_strong)
                                    },
                                )
                                .child(date.day.to_string())
                                .on_click(cx.listener(move |s, _, w, cx| s.choose(date, w, cx)))
                        }))
                    }),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("today", "date.today")
                        .small()
                        .ghost()
                        .on_click(cx.listener(|s, _, w, cx| s.choose(Date::today(), w, cx))),
                ),
            );
        anchored_list(list, self.bounds.get(), w, cx)
    }
}
impl Render for DatePicker {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().tokens;
        let bounds = self.bounds.clone();
        let open = self.open;
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_children_prepainted(move |children, w, _| {
                if bounds.replace(children[0]) != children[0] && open {
                    w.request_animation_frame()
                }
            })
            .child(
                div()
                    .id("date")
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(u(FIELD))
                    .px(u(12.))
                    .rounded(u(RADIUS_MD))
                    .border_1()
                    .border_color(colors.border_strong)
                    .bg(colors.field)
                    .body(12.5, 18., cx)
                    .cursor_pointer()
                    .when(self.focus.is_focused(w), |d| {
                        d.border_color(colors.accent).shadow(vec![
                            BoxShadow::new(px(0.), px(0.), colors.accent_soft.into())
                                .spread_radius(u(3.).to_pixels(w.rem_size())),
                        ])
                    })
                    .when(self.value.is_none(), |d| d.text_color(colors.text_faint))
                    .child(
                        self.value
                            .map(Date::format)
                            .unwrap_or_else(|| t("date.placeholder").to_string()),
                    )
                    .child(icon(Icon::Calendar, 16., colors.text_dim))
                    .on_click(cx.listener(|s, _, w, cx| {
                        if s.open {
                            s.close(w, cx)
                        } else {
                            s.show(w, cx)
                        }
                    })),
            )
            .when(open, |d| d.child(self.calendar(w, cx)))
    }
}
#[cfg(test)]
mod tests {
    use super::{Date, days_in_month, month_grid};
    fn date(year: i32, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }
    #[test]
    fn leap_years() {
        for (year, n) in [(2000, 29), (1900, 28), (2024, 29)] {
            assert_eq!(days_in_month(year, 2), n)
        }
    }
    #[test]
    fn weekdays() {
        assert_eq!(date(2026, 12, 14).weekday(), 0);
        assert_eq!(date(1970, 1, 1).add_days(-1), date(1969, 12, 31));
    }
    #[test]
    fn months() {
        assert_eq!(date(2024, 1, 31).add_months(1), date(2024, 2, 29));
        assert_eq!(date(2026, 3, 31).add_months(-1), date(2026, 2, 28));
    }
    #[test]
    fn grid() {
        let grid = month_grid(2026, 2);
        assert_eq!(grid[0], date(2026, 1, 26));
        assert_eq!(grid[41], date(2026, 3, 8));
    }
    #[test]
    fn today() {
        let d = Date::today();
        assert_eq!(d.add_days(0), d);
    }
}
