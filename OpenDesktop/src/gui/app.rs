//! Contenu de la fenêtre principale.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};

use super::tray::{Tray, TrayAction};
use crate::clicker::{Clicker, ClickerStatus};
use crate::config::ClickerConfig;
use crate::input::EnigoBackend;

/// Fréquence de mise à jour du compte à rebours pendant les clics.
const COUNTDOWN_REFRESH: Duration = Duration::from_millis(200);

/// Fenêtre principale : pilote le moteur et affiche son état.
pub struct OpenDesktopApp {
    config: ClickerConfig,
    clicker: Clicker,
    /// Icône de notification, ou `None` si elle n'a pas pu être créée :
    /// la fenêtre se réduit alors normalement dans la barre des tâches.
    tray: Option<Tray>,
    /// La fenêtre était réduite au passage précédent : sert à repérer l'instant
    /// où elle vient de l'être.
    was_minimized: bool,
}

impl OpenDesktopApp {
    /// Crée l'application et lance le moteur, à l'arrêt.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = ClickerConfig::default();
        let ctx = cc.egui_ctx.clone();
        // Redessine la fenêtre dès que le moteur change d'état (clic, erreur…).
        let clicker = Clicker::spawn(config.clone(), EnigoBackend::new, move || {
            ctx.request_repaint();
        });
        let tray = Tray::new(&cc.egui_ctx)
            .inspect_err(|err| eprintln!("icône de notification indisponible : {err}"))
            .ok();
        Self {
            config,
            clicker,
            tray,
            was_minimized: false,
        }
    }

    /// Traite les demandes faites depuis l'icône de notification.
    fn handle_tray_actions(&mut self, ctx: &egui::Context) {
        while let Some(action) = self.tray.as_ref().and_then(Tray::next_action) {
            match action {
                TrayAction::Show => self.restore_from_tray(ctx),
                TrayAction::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    // La fermeture est traitée au passage suivant, même fenêtre masquée.
                    ctx.request_repaint();
                }
            }
        }
    }

    /// Réduire la fenêtre la range dans la zone de notification, hors de la barre
    /// des tâches : le moteur continue de cliquer.
    fn minimize_to_tray(&mut self, ctx: &egui::Context) {
        let minimized = ctx.input(|i| i.viewport().minimized).unwrap_or(false);
        let just_minimized = minimized && !self.was_minimized;
        self.was_minimized = minimized;

        if just_minimized
            && let Some(tray) = &self.tray
            && tray.set_visible(true).is_ok()
        {
            // Une fenêtre masquée n'apparaît plus dans la barre des tâches.
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
    }

    /// Ré-affiche la fenêtre et retire l'icône de la zone de notification.
    fn restore_from_tray(&self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        if let Some(tray) = &self.tray {
            let _ = tray.set_visible(false);
        }
    }
}

impl eframe::App for OpenDesktopApp {
    // Appelée avant chaque affichage, et aussi quand la fenêtre est masquée.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray_actions(ctx);
        self.minimize_to_tray(ctx);
    }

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
