//! Tuckvyn desktop shell: a single-window cpui application that drives the
//! headless `tuckvyn-app` archive service (list / extract / create / test).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod api;
mod app;
mod browse;
mod browse_page;
mod browse_worker;
mod plugins;
mod plugins_page;
mod prefs;
mod util;
mod worker;

use app::DesktopApp;
use cpui::Options;
use prefs::{MIN_WINDOW_H, MIN_WINDOW_W, Prefs};

fn main() {
    let prefs = Prefs::load();
    let options = Options::new("Tuckvyn 压缩管理器")
        .size(prefs.window_w, prefs.window_h)
        .min_size(MIN_WINDOW_W, MIN_WINDOW_H)
        .centered()
        .appearance(prefs.theme.to_appearance());
    if let Err(error) = cpui::run(options, DesktopApp::new()) {
        eprintln!("Tuckvyn desktop failed to start: {error}");
        std::process::exit(1);
    }
}
