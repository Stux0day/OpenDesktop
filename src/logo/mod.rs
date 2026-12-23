//! Logo de l'application : icône de la fenêtre, de la barre des tâches, de la
//! zone de notification et du fichier .exe.
//!
//! L'utilisateur choisit l'une des cibles dessinées par le code
//! ([`LogoChoice::BUILT_IN`]) ou importe sa propre image ([`import`]).

mod exe_icon;
mod icon_resources;
mod import;
mod target;

use image::RgbaImage;
use image::imageops::{self, FilterType};
use serde::{Deserialize, Serialize};

pub use exe_icon::{ExeIconError, ExeIconUpdater};
pub use import::{EXTENSIONS, ImportError, import, load_imported};

/// Logo choisi par l'utilisateur, retenu dans les préférences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LogoChoice {
    /// Cible verte : le logo d'origine.
    #[default]
    Green,
    /// Cible bleue.
    Blue,
    /// Cible violette.
    Purple,
    /// Cible orange.
    Orange,
    /// Cible rouge.
    Red,
    /// Dernière image importée.
    Imported,
}

impl LogoChoice {
    /// Logos dessinés par le code, dans l'ordre d'affichage.
    pub const BUILT_IN: [Self; 5] = [
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Orange,
        Self::Red,
    ];

    /// Nom présenté à l'utilisateur.
    pub fn name(self) -> &'static str {
        match self {
            Self::Green => "Cible verte",
            Self::Blue => "Cible bleue",
            Self::Purple => "Cible violette",
            Self::Orange => "Cible orange",
            Self::Red => "Cible rouge",
            Self::Imported => "Image importée",
        }
    }

    /// Couleur de la cible, ou `None` pour l'image importée.
    fn target_color(self) -> Option<[u8; 3]> {
        match self {
            Self::Green => Some(target::DEFAULT_COLOR),
            Self::Blue => Some([41, 128, 185]),
            Self::Purple => Some([142, 68, 173]),
            Self::Orange => Some([230, 126, 34]),
            Self::Red => Some([192, 57, 43]), // celui du bouton « Arrêter »
            Self::Imported => None,
        }
    }
}

/// Image d'un logo, à décliner à chaque taille d'icône.
#[derive(Debug, Clone)]
pub enum Logo {
    /// Cible dessinée par le code, de cette couleur.
    Target([u8; 3]),
    /// Image importée, carrée (voir [`import`]).
    Image(RgbaImage),
}

impl Logo {
    /// Logo de `choice`. Sans image importée, [`LogoChoice::Imported`] donne
    /// le logo par défaut.
    pub fn new(choice: LogoChoice, imported: Option<&RgbaImage>) -> Self {
        match (choice.target_color(), imported) {
            (Some(color), _) => Self::Target(color),
            (None, Some(image)) => Self::Image(image.clone()),
            (None, None) => Self::new(LogoChoice::default(), None),
        }
    }

    /// Logo en `size` × `size` pixels.
    pub fn image(&self, size: u32) -> RgbaImage {
        match self {
            Self::Target(color) => target::image(*color, size),
            Self::Image(image) => imageops::resize(image, size, size, FilterType::Lanczos3),
        }
    }

    /// Pixels RGBA du logo en `size` × `size`, ligne par ligne.
    pub fn rgba(&self, size: u32) -> Vec<u8> {
        self.image(size).into_raw()
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    #[test]
    fn choices_are_saved_under_stable_names() {
        let saved = |choice| serde_json::to_string(&choice).unwrap();
        assert_eq!(saved(LogoChoice::Green), r#""green""#);
        assert_eq!(saved(LogoChoice::Imported), r#""imported""#);
        let read: LogoChoice = serde_json::from_str(r#""purple""#).unwrap();
        assert_eq!(read, LogoChoice::Purple);
    }

    #[test]
    fn every_built_in_logo_is_a_target() {
        for choice in LogoChoice::BUILT_IN {
            assert!(
                matches!(Logo::new(choice, None), Logo::Target(_)),
                "{choice:?}"
            );
        }
    }

    #[test]
    fn imported_choice_without_image_gives_the_default_logo() {
        let fallback = Logo::new(LogoChoice::Imported, None);
        let default = Logo::new(LogoChoice::default(), None);
        assert_eq!(fallback.image(16), default.image(16));
    }

    #[test]
    fn imported_image_is_scaled_to_the_requested_size() {
        let picture = RgbaImage::from_pixel(256, 256, Rgba([200, 30, 30, 255]));
        let logo = Logo::new(LogoChoice::Imported, Some(&picture));
        let icon = logo.image(16);
        assert_eq!(icon.dimensions(), (16, 16));
        assert_eq!(*icon.get_pixel(8, 8), Rgba([200, 30, 30, 255]));
        assert_eq!(logo.rgba(20).len(), 20 * 20 * 4);
    }
}
