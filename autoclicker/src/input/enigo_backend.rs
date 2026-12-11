//! Clics réels via la bibliothèque `enigo` (Windows, macOS, Linux).

use enigo::{Button, Direction, Enigo, Mouse, Settings};

use super::{BackendError, ClickBackend, MouseButton};

/// Envoie de vrais clics au système d'exploitation.
#[derive(Debug)]
pub struct EnigoBackend {
    enigo: Enigo,
}

impl EnigoBackend {
    /// Ouvre la connexion avec le système de saisie.
    pub fn new() -> Result<Self, BackendError> {
        let enigo =
            Enigo::new(&Settings::default()).map_err(|err| BackendError::Init(err.to_string()))?;
        Ok(Self { enigo })
    }
}

impl ClickBackend for EnigoBackend {
    fn click(&mut self, button: MouseButton) -> Result<(), BackendError> {
        let button = match button {
            MouseButton::Left => Button::Left,
            MouseButton::Right => Button::Right,
            MouseButton::Middle => Button::Middle,
        };
        self.enigo
            .button(button, Direction::Click)
            .map_err(|err| BackendError::Click(err.to_string()))
    }
}
