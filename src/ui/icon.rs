//! Una sola lista para las rutas y los recursos embebidos.

use crate::theme::u;
use gpui::{prelude::*, *};

macro_rules! icons {
    ($($variant:ident => $file:literal),+ $(,)?) => {
        #[derive(Clone, Copy)]
        pub enum Icon { $($variant),+ }

        impl Icon {
            pub const fn path(self) -> &'static str {
                match self {
                    $(Self::$variant => concat!("icons/", $file, ".svg")),+
                }
            }
        }

        pub const ICON_FILES: &[(&str, &[u8])] = &[
            $((Icon::$variant.path(),
               include_bytes!(concat!("../../assets/icons/", $file, ".svg")))),+
        ];
    };
}

icons! {
    Eye => "eye",
    EyeOff => "eye-off",
    TextClear => "text-clear",
    Text => "text",
    Microphone => "microphone",
    Power => "power",
    Folder => "folder",
    Stop => "stop",
    Pause => "pause",
    Play => "play",
    ArrowLeft => "arrow-left-01",
    Spinner => "loading-03",
    Search => "search-01",
    ColorPicker => "color-picker",
    Sidebar => "sidebar-left",
    Overview => "dashboard-square-01",
    Components => "cube",
    Data => "pie-chart",
    Reports => "left-to-right-list-bullet",
    Metrics => "dashboard-speed-01",
    Messages => "message-01",
    Settings => "settings-02",
    Help => "book-open-01",
    Logout => "logout-03",
    ChevronDown => "arrow-down-01",
    ChevronUp => "arrow-up-01",
    ChevronRight => "arrow-right-01",
    Close => "cancel-01",
    Minus => "minus-sign",
    Square => "square",
    Restore => "minimize-screen",
    Sun => "sun-01",
    Moon => "moon-02",
    Info => "information-circle",
    Success => "checkmark-circle-02",
    Warning => "alert-02",
    CancelCircle => "cancel-circle",
    AlertCircle => "alert-circle",
    Tick => "tick-02",
    Copy => "copy-01",
    Add => "add-01",
    Delete => "delete-02",
    Edit => "edit-02",
    Paint => "paint-board",
    Blur => "blur",
    Rocket => "rocket-01",
    Heart => "favourite",
    HeartFilled => "favourite-solid",
    Star => "star",
    StarFilled => "star-solid",
    AudioLines => "audio-lines",
    Filter => "filter",
    User => "user",
    Mail => "mail-01",
    Calendar => "calendar-03",
    Download => "download-04",
    Reset => "refresh-01",
    Translate => "translate",
    Srt => "arrow-down-one-0",
}

pub fn icon(icon: Icon, size: f32, color: Rgba) -> Svg {
    svg()
        .path(icon.path())
        .flex_none()
        .size(u(size))
        .text_color(color)
}

#[allow(non_upper_case_globals)]
impl Icon {
    pub const ArrowRight: Self = Self::ChevronRight;
    pub const ArrowDown: Self = Self::ChevronDown;
    pub const Refresh: Self = Self::Reset;
}
