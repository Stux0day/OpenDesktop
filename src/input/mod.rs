//! Production des clics de souris.
//!
//! Le moteur ne dépend que du trait [`ClickBackend`] : on peut changer de
//! bibliothèque, viser une autre plateforme ou utiliser un faux backend dans
//! les tests sans toucher au reste du code.

mod enigo_backend;

use std::fmt;

pub use enigo_backend::EnigoBackend;

/// Bouton de la souris.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MouseButton {
    /// Bouton gauche.
    #[default]
    Left,
    /// Bouton droit.
    Right,
    /// Bouton du milieu (molette).
    Middle,
}

/// Erreur d'un backend de clics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    /// Le backend n'a pas pu démarrer.
    Init(String),
    /// Un clic n'a pas pu être envoyé.
    Click(String),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Init(reason) => write!(f, "initialisation des clics impossible : {reason}"),
            Self::Click(reason) => write!(f, "clic impossible : {reason}"),
        }
    }
}

impl std::error::Error for BackendError {}

/// Façon de produire un clic.
pub trait ClickBackend {
    /// Clique (appui puis relâchement) avec `button`, à la position actuelle du curseur.
    fn click(&mut self, button: MouseButton) -> Result<(), BackendError>;
}
