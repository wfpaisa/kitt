use crate::pages::{Anchor, Item, Page, index::destinations};

destinations! {
    Components, ComponentsAnchor,
    "components.buttons.title" => {
        Buttons => ("components.buttons.title", Some("components.buttons.help"), "buttons"),
        Variants => ("components.buttons.variants.title", Some("components.buttons.variants.help"), "buttons.variants"),
        Icons => ("components.buttons.icons.title", Some("components.buttons.icons.help"), "buttons.icons"),
    }
    "components.form.title" => {
        Form => ("components.form.title", Some("components.form.help"), "form"),
        Fields => ("components.form.fields.title", Some("components.form.fields.help"), "form.fields"),
        Email => ("components.form.email.title", Some("components.form.email.help"), "form.email"),
        Invalid => ("components.form.invalid.title", Some("components.form.invalid.help"), "form.invalid"),
        Id => ("components.form.id.title", Some("components.form.id.help"), "form.id"),
        Search => ("components.form.search", None, "form.search"),
        Select => ("components.form.select.title", Some("components.form.select.help"), "form.select"),
        Status => ("components.form.status", None, "form.status"),
        Country => ("components.form.country", None, "form.country"),
        Choices => ("components.form.choices.title", Some("components.form.choices.help"), "form.choices"),
        Remember => ("components.form.remember", None, "form.remember"),
        Monthly => ("components.form.monthly", None, "form.monthly"),
        Annual => ("components.form.annual", None, "form.annual"),
        Weekly => ("components.form.weekly", None, "form.weekly"),
        Period => ("components.form.period.title", Some("components.form.period.help"), "form.period"),
        Chips => ("components.form.chips.title", Some("components.form.chips.help"), "form.chips"),
        Date => ("components.form.date.title", Some("components.form.date.help"), "form.date"),
        Notes => ("components.form.notes.title", Some("components.form.notes.help"), "form.notes"),
        Slider => ("components.form.slider.title", Some("components.form.slider.help"), "form.slider"),
        Rating => ("components.form.rating.title", Some("components.form.rating.help"), "form.rating"),
    }
    "nav.messages" => {
        Messages => ("nav.messages", Some("components.messages.help"), "messages"),
        Alerts => ("components.messages.alerts.title", Some("components.messages.alerts.help"), "messages.alerts"),
        Toast => ("components.messages.toast.title", Some("components.messages.toast.help"), "messages.toast"),
        Dialog => ("components.messages.dialog.title", Some("components.messages.dialog.help"), "messages.dialog"),
    }
    "components.misc.title" => {
        Misc => ("components.misc.title", Some("components.misc.help"), "misc"),
        Progress => ("components.misc.progress.title", Some("components.misc.progress.help"), "misc.progress"),
        Identity => ("components.misc.identity.title", Some("components.misc.identity.help"), "misc.identity"),
        Shortcuts => ("components.misc.shortcuts.title", Some("components.misc.shortcuts.help"), "misc.shortcuts"),
        Tooltip => ("components.misc.tooltip.title", Some("components.misc.tooltip.help"), "misc.tooltip"),
        Loading => ("components.misc.loading.title", Some("components.misc.loading.help"), "misc.loading"),
        Dots => ("components.misc.dots.title", Some("components.misc.dots.help"), "misc.dots"),
        Breadcrumbs => ("components.misc.breadcrumbs.title", Some("components.misc.breadcrumbs.help"), "misc.breadcrumbs"),
        Actions => ("components.misc.actions.title", Some("components.misc.actions.help"), "misc.actions"),
        Faq => ("components.misc.faq.title", Some("components.misc.faq.help"), "misc.faq"),
    }
}
