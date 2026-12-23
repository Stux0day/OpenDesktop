//! Écran « Logo » : choix parmi les cibles proposées, ou import d'une image.

use eframe::egui;
use image::RgbaImage;

use crate::logo::{Logo, LogoChoice};

/// Côté des miniatures à l'écran, en points.
const THUMBNAIL_SIZE: f32 = 32.0;

/// Côté des textures des miniatures, en pixels : nettes jusqu'à un écran à 200 %.
const TEXTURE_SIZE: u32 = 64;

/// Demande faite depuis l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogoAction {
    /// Revenir à l'écran principal.
    Back,
    /// Utiliser ce logo.
    Choose(LogoChoice),
    /// Importer une image, choisie dans la fenêtre d'ouverture de fichier.
    Import,
}

/// Miniatures des logos et message de l'écran.
pub struct LogoScreen {
    /// Cibles dessinées par le code, dans l'ordre d'affichage.
    built_in: Vec<(LogoChoice, egui::TextureHandle)>,
    /// Dernière image importée, s'il y en a une.
    imported: Option<egui::TextureHandle>,
    /// Échec du dernier changement de logo, affiché sous les boutons.
    error: Option<String>,
}

impl LogoScreen {
    pub fn new(ctx: &egui::Context, imported: Option<&RgbaImage>) -> Self {
        let built_in = LogoChoice::BUILT_IN
            .into_iter()
            .map(|choice| (choice, thumbnail(ctx, &Logo::new(choice, None))))
            .collect();
        let imported = imported.map(|image| thumbnail(ctx, &Logo::Image(image.clone())));
        Self {
            built_in,
            imported,
            error: None,
        }
    }

    /// Remplace la miniature de l'image importée.
    pub fn set_imported(&mut self, ctx: &egui::Context, image: &RgbaImage) {
        self.imported = Some(thumbnail(ctx, &Logo::Image(image.clone())));
    }

    /// Affiche `error` sous les boutons, ou plus rien avec `None`.
    pub fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }

    /// Miniature de `choice`, ou celle du logo par défaut si l'image importée manque.
    pub fn thumbnail(&self, choice: LogoChoice) -> &egui::TextureHandle {
        let default = &self.built_in[0].1;
        self.choices()
            .find(|(candidate, _)| *candidate == choice)
            .map_or(default, |(_, texture)| texture)
    }

    /// Logos proposés, avec leur miniature.
    fn choices(&self) -> impl Iterator<Item = (LogoChoice, &egui::TextureHandle)> {
        let built_in = self
            .built_in
            .iter()
            .map(|(choice, texture)| (*choice, texture));
        let imported = self
            .imported
            .iter()
            .map(|texture| (LogoChoice::Imported, texture));
        built_in.chain(imported)
    }

    /// Affiche l'écran, `current` étant le logo en place.
    pub fn ui(&self, ui: &mut egui::Ui, current: LogoChoice) -> Option<LogoAction> {
        let mut action = None;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Retour").clicked() {
                    action = Some(LogoAction::Back);
                }
                ui.heading("Logo");
            });
            ui.label("Icône de la fenêtre, de la barre des tâches et de la zone de notification.");
            ui.add_space(4.0);

            ui.horizontal_wrapped(|ui| {
                // Assez serré pour que les six logos tiennent sur une ligne.
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.spacing_mut().button_padding = egui::vec2(4.0, 4.0);
                let enabled = ui.is_enabled();
                for (choice, texture) in self.choices() {
                    let selected = choice == current;
                    let image = egui::Image::from_texture(texture)
                        .fit_to_exact_size(egui::Vec2::splat(THUMBNAIL_SIZE));
                    let response = ui
                        .add(egui::Button::selectable(selected, image))
                        .on_hover_text(choice.name());
                    // Le bouton n'a pas de texte : son nom pour les lecteurs d'écran.
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::Role::Button,
                            enabled,
                            selected,
                            choice.name(),
                        )
                    });
                    if response.clicked() && !selected {
                        action = Some(LogoAction::Choose(choice));
                    }
                }
            });
            ui.add_space(4.0);

            let import = ui
                .button("Importer une image…")
                .on_hover_text("PNG, JPEG, ICO, BMP, GIF ou WebP");
            if import.clicked() {
                action = Some(LogoAction::Import);
            }
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        });
        action
    }
}

/// Texture de la miniature de `logo`.
fn thumbnail(ctx: &egui::Context, logo: &Logo) -> egui::TextureHandle {
    let size = TEXTURE_SIZE as usize;
    let image = egui::ColorImage::from_rgba_unmultiplied([size, size], &logo.rgba(TEXTURE_SIZE));
    // Avec des mipmaps, la miniature reste nette même réduite à la taille du texte.
    let mut options = egui::TextureOptions::LINEAR;
    options.mipmap_mode = Some(egui::TextureFilter::Linear);
    ctx.load_texture("logo", image, options)
}
