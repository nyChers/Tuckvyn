//! Tuckvyn desktop shell: a single-window cpui application that drives the
//! headless `tuckvyn-app` archive service (list / extract / create / test).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod api;
mod app;
mod browse;
mod browse_page;
mod browse_worker;
mod dragout;
mod plugins;
mod plugins_page;
mod prefs;
mod util;
mod view;
mod worker;

use app::DesktopApp;
use cpui::{Bitmap, Options};
use prefs::{MIN_WINDOW_H, MIN_WINDOW_W, Prefs};

/// The committed 256 px brand raster. It feeds both the window icon and the
/// sidebar brand mark; the Windows executable icon is embedded by `build.rs`.
const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/branding/png/tuckvyn-256.png");

/// Decode the embedded brand icon. The asset is covered by a unit test, so a
/// failure here means a broken build rather than bad user input.
pub(crate) fn brand_bitmap() -> Bitmap {
    Bitmap::from_png(APP_ICON_PNG).expect("embedded brand icon decodes")
}

fn main() {
    let prefs = Prefs::load();
    let options = Options::new("Tuckvyn 压缩管理器")
        .size(prefs.window_w, prefs.window_h)
        .min_size(MIN_WINDOW_W, MIN_WINDOW_H)
        .centered()
        .appearance(view::appearance(prefs.theme))
        .themes(view::themes().0, view::themes().1)
        .text_scale(view::text_scale())
        .locale(view::locale(prefs.locale))
        .fonts(view::font_set(&prefs))
        .icon(brand_bitmap());
    if let Err(error) = cpui::run(options, DesktopApp::new()) {
        eprintln!("Tuckvyn desktop failed to start: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::brand_bitmap;

    #[test]
    fn embedded_brand_icon_decodes_at_256() {
        assert_eq!(brand_bitmap().size(), (256, 256));
    }
}
