//! Fuentes embebidas en el binario.

use gpui::App;
use std::borrow::Cow;

pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/inter/Inter-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/inter/Inter-Medium.ttf")),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/inter/Inter-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/ibm-plex-mono/IBMPlexMono-Regular.ttf"
        )),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/hugeicons/hugeicons-subset.ttf"
        )),
    ];
    cx.text_system().add_fonts(fonts).expect("embedded fonts");
}
