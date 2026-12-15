//! Recursos embebidos en el binario: fuentes e íconos SVG.

use crate::ui::ICON_FILES;
use gpui::{App, AssetSource, Result, SharedString};
use std::borrow::Cow;

pub fn load_fonts(cx: &mut App) {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        // Los cinco grosores que ofrecen los ajustes de tipografía (300 a 700).
        Cow::Borrowed(include_bytes!("../../assets/fonts/inter/Inter-Light.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/inter/Inter-Regular.ttf")),
        Cow::Borrowed(include_bytes!("../../assets/fonts/inter/Inter-Medium.ttf")),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/inter/Inter-SemiBold.ttf"
        )),
        Cow::Borrowed(include_bytes!("../../assets/fonts/inter/Inter-Bold.ttf")),
        Cow::Borrowed(include_bytes!(
            "../../assets/fonts/ibm-plex-mono/IBMPlexMono-Regular.ttf"
        )),
    ];
    cx.text_system().add_fonts(fonts).expect("embedded fonts");
}

pub const APP_ICON: &str = "app-icon.svg";
pub const APP_ICON_BYTES: &[u8] = include_bytes!("../../assets/app-icon.svg");
// kitt: ícono de voz (el mismo de la barra de GNOME) para la marca.
pub const KITT_MARK: &str = "kitt-symbolic.svg";
const KITT_MARK_BYTES: &[u8] = include_bytes!("../../assets/kitt-symbolic.svg");
/// Ícono simbólico de la bandeja: GNOME lo pinta del color de la barra.
pub const TRAY_ICON_BYTES: &[u8] = include_bytes!("../../assets/tray-icon.svg");

fn files() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    ICON_FILES
        .iter()
        .copied()
        .chain([(APP_ICON, APP_ICON_BYTES)])
        // kitt: ícono de voz de la barra, también arriba en la barra lateral.
        .chain([(KITT_MARK, KITT_MARK_BYTES)])
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(files()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(bytes)))
    }
    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(files()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(name))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::{APP_ICON, Assets};
    use gpui::{AssetSource, SvgRenderer};
    use std::sync::Arc;

    #[test]
    fn app_icon_keeps_colors() -> gpui::Result<()> {
        let bytes = Assets.load(APP_ICON)?.expect("Falta el ícono embebido");
        let renderer = SvgRenderer::new(Arc::new(Assets));
        let image = renderer.render_single_frame(&bytes, 1.)?;
        let pixels = image.as_bytes(0).expect("Falta el cuadro del SVG");
        // GPUI entrega los canales en orden BGRA.
        let (colors, _) = pixels.as_chunks::<4>();
        // kitt: el ícono combina un escáner rojo, fondo oscuro y esquinas transparentes.
        assert!(
            colors
                .iter()
                .any(|p| p[2] > 220 && p[1] < 90 && p[3] == 255)
        );
        assert!(colors.iter().any(|p| p[0] < 60 && p[2] < 60 && p[3] == 255));
        assert!(colors.iter().any(|p| p[3] == 0));
        Ok(())
    }
}
