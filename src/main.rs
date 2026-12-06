#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod appearance;
mod engine;
mod model;
mod overlay;
mod platform;

const WINDOW_SIZE: [f32; 2] = [800.0, 510.0];

fn main() -> eframe::Result {
    migrate_settings();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size(WINDOW_SIZE)
            .with_min_inner_size([680.0, 485.0])
            .with_icon(app::window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Clicko",
        options,
        Box::new(|cc| Ok(Box::new(app::Clicko::new(cc)))),
    )
}

fn migrate_settings() {
    let Some(old) = eframe::storage_dir("Bahro Clicker").map(|dir| dir.join("app.ron")) else {
        return;
    };
    let Some(new_dir) = eframe::storage_dir("Clicko") else {
        return;
    };
    let new = new_dir.join("app.ron");
    if new.exists() || !old.is_file() {
        return;
    }
    if let Ok(settings) = std::fs::read(old)
        && std::fs::create_dir_all(&new_dir).is_ok()
        && let Ok(mut file) = std::fs::File::create_new(&new)
    {
        use std::io::Write;
        let _ = file.write_all(&settings);
    }
}
