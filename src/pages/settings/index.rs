use crate::pages::{Anchor, Item, Page, index::destinations};

destinations! {
    Settings, SettingsAnchor,
    "settings.appearance.title" => {
        Language => ("settings.appearance.language.title", Some("settings.appearance.language.help"), "language"),
        Theme => ("settings.appearance.theme.title", Some("settings.appearance.theme.help"), "theme"),
        Font => ("settings.appearance.font.title", Some("settings.appearance.font.help"), "font"),
        Text => ("settings.appearance.text.title", Some("settings.appearance.text.help"), "text"),
        Titles => ("settings.appearance.titles.title", Some("settings.appearance.titles.help"), "titles"),
        Scale => ("settings.appearance.scale.title", Some("settings.appearance.scale.help"), "scale"),
        Accent => ("settings.appearance.accent.title", Some("settings.appearance.accent.help"), "accent"),
        Blur => ("settings.appearance.blur.title", Some("settings.appearance.blur.help"), "blur"),
    }
    "settings.launcher.section" => {
        GnomeKit => ("gnomekit.title", None, "gnomekit"),
        Bridge => ("bridge.title", None, "bridge"),
        Launcher => ("settings.launcher.title", None, "launcher"),
    }
    "settings.preferences.title" => {
        File => ("settings.preferences.file", None, "file"),
        Reset => ("settings.preferences.reset.title", Some("settings.preferences.reset.help"), "reset"),
    }
}
