//! Interface graphique (eframe / egui).

mod app;
mod icon;
mod tray;

use eframe::egui;

pub use app::AutoClickerApp;

/// Taille de l'icône de la fenêtre, en pixels.
const WINDOW_ICON_SIZE: u32 = 64;

/// Ouvre la fenêtre principale et rend la main quand l'application se ferme.
pub fn run() -> eframe::Result {
    let icon = egui::IconData {
        rgba: icon::rgba(WINDOW_ICON_SIZE),
        width: WINDOW_ICON_SIZE,
        height: WINDOW_ICON_SIZE,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AutoClicker")
            .with_icon(icon)
            .with_inner_size([300.0, 170.0])
            .with_min_inner_size([260.0, 150.0]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "AutoClicker",
        options,
        Box::new(|cc| Ok(Box::new(AutoClickerApp::new(cc)))),
    )
}
