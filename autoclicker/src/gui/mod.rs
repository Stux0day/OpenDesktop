//! Interface graphique (eframe / egui).

mod app;

use eframe::egui;

pub use app::AutoClickerApp;

/// Ouvre la fenêtre principale et rend la main à sa fermeture.
pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("AutoClicker")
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
