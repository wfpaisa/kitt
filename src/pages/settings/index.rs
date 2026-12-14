use crate::pages::{Anchor, Item, Page, index::destinations};

destinations! {
    Settings, SettingsAnchor,
    "settings.appearance.title" => {
        Language => ("settings.appearance.language.title", Some("settings.appearance.language.help"), "language"),
        Theme => ("settings.appearance.theme.title", Some("settings.appearance.theme.help"), "theme"),
        Scale => ("settings.appearance.scale.title", Some("settings.appearance.scale.help"), "scale"),
        Accent => ("settings.appearance.accent.title", Some("settings.appearance.accent.help"), "accent"),
        Blur => ("settings.appearance.blur.title", Some("settings.appearance.blur.help"), "blur"),
    }
    "settings.launcher.section" => {
        Launcher => ("settings.launcher.title", None, "launcher"),
    }
    "settings.preferences.title" => {
        File => ("settings.preferences.file", None, "file"),
        Reset => ("settings.preferences.reset.title", Some("settings.preferences.reset.help"), "reset"),
    }
}
