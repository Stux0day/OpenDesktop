//! Contenu de la fenêtre principale.

use std::env;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText};
use image::RgbaImage;

use super::logo_screen::{LogoAction, LogoScreen};
use super::tray::{Tray, TrayAction};
use super::window_icon::WindowIcon;
use crate::clicker::{Clicker, ClickerStatus};
use crate::config::ClickerConfig;
use crate::input::EnigoBackend;
use crate::logo::{self, ExeIconUpdater, Logo, LogoChoice};
use crate::settings::Settings;

/// Fréquence de mise à jour du compte à rebours pendant les clics.
const COUNTDOWN_REFRESH: Duration = Duration::from_millis(200);

/// Écran affiché dans la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// Bouton Démarrer/Arrêter et état des clics.
    Clicker,
    /// Choix du logo.
    Logo,
}

/// Fenêtre principale : pilote le moteur, affiche son état et permet de
/// changer de logo.
pub struct OpenDesktopApp {
    config: ClickerConfig,
    clicker: Clicker,
    /// Icône de notification, ou `None` si elle n'a pas pu être créée :
    /// la fenêtre se réduit alors normalement dans la barre des tâches.
    tray: Option<Tray>,
    /// La fenêtre était réduite au passage précédent : sert à repérer l'instant
    /// où elle vient de l'être.
    was_minimized: bool,
    screen: Screen,
    /// Dossier des préférences et de l'image importée.
    data_dir: PathBuf,
    /// Préférences, enregistrées à chaque changement.
    settings: Settings,
    /// Dernière image importée comme logo, s'il y en a une.
    imported_logo: Option<RgbaImage>,
    logo_screen: LogoScreen,
    window_icon: WindowIcon,
    /// Icône du fichier .exe, mise à jour en arrière-plan, ou `None` si
    /// l'exe est introuvable.
    exe_icon: Option<ExeIconUpdater>,
}

impl OpenDesktopApp {
    /// Crée l'application et lance le moteur, à l'arrêt. `settings` et
    /// `imported_logo` sont ceux enregistrés dans `data_dir`.
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        data_dir: PathBuf,
        settings: Settings,
        imported_logo: Option<RgbaImage>,
    ) -> Self {
        let config = ClickerConfig::default();
        let ctx = cc.egui_ctx.clone();
        // Redessine la fenêtre dès que le moteur change d'état (clic, erreur…).
        let clicker = Clicker::spawn(config.clone(), EnigoBackend::new, move || {
            ctx.request_repaint();
        });
        let logo = Logo::new(settings.logo, imported_logo.as_ref());
        let tray = Tray::new(&cc.egui_ctx, &logo)
            .inspect_err(|err| eprintln!("icône de notification indisponible : {err}"))
            .ok();
        let logo_screen = LogoScreen::new(&cc.egui_ctx, imported_logo.as_ref());
        let ctx = cc.egui_ctx.clone();
        let exe_icon = env::current_exe()
            .and_then(|exe| ExeIconUpdater::spawn(exe, move || ctx.request_repaint()))
            .inspect_err(|err| eprintln!("icône de l'exe non suivie : {err}"))
            .ok();
        if let Some(exe_icon) = &exe_icon {
            // L'exe porte encore le logo d'origine s'il vient d'être téléchargé :
            // il prend celui des préférences. Rien n'est écrit s'il l'a déjà.
            exe_icon.request(logo, false);
        }
        Self {
            config,
            clicker,
            tray,
            was_minimized: false,
            screen: Screen::Clicker,
            data_dir,
            settings,
            imported_logo,
            logo_screen,
            window_icon: WindowIcon::default(),
            exe_icon,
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

    /// Affiche `screen` tout de suite, sans attendre un autre événement.
    fn show_screen(&mut self, ctx: &egui::Context, screen: Screen) {
        self.screen = screen;
        self.logo_screen.set_error(None);
        ctx.request_repaint();
    }

    /// Écran principal : bouton Démarrer/Arrêter, état des clics et accès au
    /// choix du logo. Renvoie `true` si l'utilisateur veut changer de logo.
    fn clicker_screen(&mut self, ui: &mut egui::Ui, status: &ClickerStatus) -> bool {
        let logo = self.logo_screen.thumbnail(self.settings.logo);
        let change_logo = egui::Panel::bottom("logo")
            .show(ui, |ui| {
                let icon =
                    egui::Image::from_texture(logo).fit_to_exact_size(egui::Vec2::splat(16.0));
                let button = egui::Button::image_and_text(icon, "Changer le logo")
                    .frame_when_inactive(false);
                ui.add(button).clicked()
            })
            .inner;

        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                if start_stop_button(ui, status.running).clicked() {
                    self.clicker.toggle();
                }
                ui.add_space(12.0);
                status_lines(ui, status, &self.config);
            });
        });
        change_logo
    }

    /// Applique `choice` à la fenêtre, à la zone de notification et au fichier
    /// .exe, puis l'enregistre pour les prochains lancements.
    fn set_logo(&mut self, choice: LogoChoice, frame: &eframe::Frame, ctx: &egui::Context) {
        self.settings.logo = choice;
        let logo = Logo::new(choice, self.imported_logo.as_ref());
        let window = self.window_icon.set(frame, ctx, &logo);
        let tray = self
            .tray
            .as_ref()
            .map_or(Ok(()), |tray| tray.set_logo(&logo));
        let saved = self.settings.save(&self.data_dir);

        let error = if let Err(err) = window.and(tray) {
            Some(format!("Logo non appliqué : {err}"))
        } else if let Err(err) = saved {
            Some(format!(
                "Logo non retenu pour le prochain lancement : {err}"
            ))
        } else {
            None
        };
        self.logo_screen.set_error(error);
        if let Some(exe_icon) = &self.exe_icon {
            // Un échec arrive plus tard, par `show_exe_icon_failure`.
            exe_icon.request(logo, true);
        }
        ctx.request_repaint();
    }

    /// Affiche l'échec d'un changement de l'icône du fichier .exe.
    fn show_exe_icon_failure(&mut self) {
        if let Some(failure) = self.exe_icon.as_ref().and_then(ExeIconUpdater::failure) {
            self.logo_screen.set_error(Some(format!(
                "Icône du fichier .exe non changée : {failure}"
            )));
        }
    }

    /// Fait choisir une image à l'utilisateur, puis en fait le logo.
    fn import_logo(&mut self, frame: &eframe::Frame, ctx: &egui::Context) {
        // Fenêtre d'ouverture du système, modale : l'interface attend qu'elle se
        // ferme, mais les clics automatiques continuent.
        let Some(path) = rfd::FileDialog::new()
            .set_title("Importer un logo")
            .add_filter("Images", &logo::EXTENSIONS)
            .set_parent(frame)
            .pick_file()
        else {
            return; // annulé
        };

        match logo::import(&path, &self.data_dir) {
            Ok(image) => {
                self.logo_screen.set_imported(ctx, &image);
                self.imported_logo = Some(image);
                self.set_logo(LogoChoice::Imported, frame, ctx);
            }
            Err(err) => {
                self.logo_screen
                    .set_error(Some(format!("Import impossible : {err}")));
                ctx.request_repaint();
            }
        }
    }
}

impl eframe::App for OpenDesktopApp {
    // Appelée avant chaque affichage, et aussi quand la fenêtre est masquée.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray_actions(ctx);
        self.minimize_to_tray(ctx);
        self.show_exe_icon_failure();
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let status = self.clicker.status();

        match self.screen {
            Screen::Clicker => {
                if self.clicker_screen(ui, &status) {
                    self.show_screen(&ctx, Screen::Logo);
                }
            }
            Screen::Logo => match self.logo_screen.ui(ui, self.settings.logo) {
                Some(LogoAction::Back) => self.show_screen(&ctx, Screen::Clicker),
                Some(LogoAction::Choose(choice)) => self.set_logo(choice, frame, &ctx),
                Some(LogoAction::Import) => self.import_logo(frame, &ctx),
                None => {}
            },
        }

        if status.running {
            ctx.request_repaint_after(COUNTDOWN_REFRESH);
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
