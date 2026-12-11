//! Contenu de la fenêtre principale.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};

use crate::clicker::{Clicker, ClickerStatus};
use crate::config::ClickerConfig;
use crate::input::EnigoBackend;

/// Fréquence de mise à jour du compte à rebours pendant les clics.
const COUNTDOWN_REFRESH: Duration = Duration::from_millis(200);

/// Fenêtre principale : pilote le moteur et affiche son état.
pub struct AutoClickerApp {
    config: ClickerConfig,
    clicker: Clicker,
}

impl AutoClickerApp {
    /// Crée l'application et lance le moteur, à l'arrêt.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = ClickerConfig::default();
        let ctx = cc.egui_ctx.clone();
        // Redessine la fenêtre dès que le moteur change d'état (clic, erreur…).
        let clicker = Clicker::spawn(config.clone(), EnigoBackend::new, move || {
            ctx.request_repaint();
        });
        Self { config, clicker }
    }
}

impl eframe::App for AutoClickerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let status = self.clicker.status();

        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                if start_stop_button(ui, status.running).clicked() {
                    self.clicker.toggle();
                }
                ui.add_space(12.0);
                status_lines(ui, &status, &self.config);
            });
        });

        if status.running {
            ui.ctx().request_repaint_after(COUNTDOWN_REFRESH);
        }
    }
}

/// Bouton principal : vert pour démarrer, rouge pour arrêter.
fn start_stop_button(ui: &mut egui::Ui, running: bool) -> egui::Response {
    let (label, fill) = if running {
        ("Arrêter", Color32::from_rgb(192, 57, 43))
    } else {
        ("Démarrer", Color32::from_rgb(39, 174, 96))
    };
    let text = RichText::new(label)
        .size(20.0)
        .strong()
        .color(Color32::WHITE);
    ui.add(
        egui::Button::new(text)
            .fill(fill)
            .min_size(egui::vec2(180.0, 48.0)),
    )
}

/// Échéance du prochain clic, nombre de clics et éventuelle erreur.
fn status_lines(ui: &mut egui::Ui, status: &ClickerStatus, config: &ClickerConfig) {
    let schedule = match status.next_click_at {
        Some(at) => {
            let remaining = at.saturating_duration_since(Instant::now());
            format!(
                "Prochain clic dans {} s",
                remaining.as_millis().div_ceil(1000)
            )
        }
        None => format!("Un clic toutes les {} s", config.interval.as_secs()),
    };
    ui.label(schedule);
    ui.label(format!("Clics effectués : {}", status.click_count));
    if let Some(error) = &status.last_error {
        ui.colored_label(ui.visuals().error_fg_color, error.as_str());
    }
}
