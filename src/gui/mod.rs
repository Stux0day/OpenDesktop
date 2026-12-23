//! Interface graphique (eframe / egui).

mod app;
mod logo_screen;
mod tray;
mod window_icon;

use eframe::egui;

pub use app::OpenDesktopApp;

use crate::logo::{self, Logo, LogoChoice};
use crate::settings::{self, Settings};

/// Nom de l'application : titre de la fenêtre et infobulle de l'icône de notification.
const APP_NAME: &str = "OpenDesktop";

/// Taille de l'icône donnée à eframe pour le démarrage, en pixels : il en tire
/// lui-même les tailles dont Windows a besoin.
const WINDOW_ICON_SIZE: u32 = 256;

/// Ouvre la fenêtre principale et rend la main quand l'application se ferme.
pub fn run() -> eframe::Result {
    let data_dir = settings::data_dir();
    let mut settings = Settings::load(&data_dir);
    let imported_logo = logo::load_imported(&data_dir);
    if settings.logo == LogoChoice::Imported && imported_logo.is_none() {
        // L'image importée a disparu : retour au logo par défaut.
        settings.logo = LogoChoice::default();
    }

    let icon = egui::IconData {
        rgba: Logo::new(settings.logo, imported_logo.as_ref()).rgba(WINDOW_ICON_SIZE),
        width: WINDOW_ICON_SIZE,
        height: WINDOW_ICON_SIZE,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_icon(icon)
            .with_inner_size([300.0, 200.0])
            .with_min_inner_size([280.0, 190.0]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| {
            Ok(Box::new(OpenDesktopApp::new(
                cc,
                data_dir,
                settings,
                imported_logo,
            )))
        }),
    )
}
