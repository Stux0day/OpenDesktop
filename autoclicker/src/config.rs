//! Réglages de l'autoclicker.

use std::time::Duration;

use crate::input::MouseButton;

/// Réglages du moteur de clics.
///
/// Pour ajouter un réglage (position fixe, nombre de clics…), ajouter un champ
/// ici puis l'utiliser dans `clicker/worker.rs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClickerConfig {
    /// Délai entre deux clics.
    pub interval: Duration,
    /// Bouton de la souris utilisé.
    pub button: MouseButton,
}

impl ClickerConfig {
    /// Intervalle par défaut : 30 secondes.
    pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(30);
    /// Intervalle minimal, pour ne jamais inonder le système de clics.
    pub const MIN_INTERVAL: Duration = Duration::from_millis(10);
    /// Intervalle maximal (24 h), qui garde le calcul des échéances sans débordement.
    pub const MAX_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

    /// Intervalle réellement appliqué, ramené entre [`Self::MIN_INTERVAL`]
    /// et [`Self::MAX_INTERVAL`].
    pub fn effective_interval(&self) -> Duration {
        self.interval.clamp(Self::MIN_INTERVAL, Self::MAX_INTERVAL)
    }
}

impl Default for ClickerConfig {
    fn default() -> Self {
        Self {
            interval: Self::DEFAULT_INTERVAL,
            button: MouseButton::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_a_left_click_every_30_seconds() {
        let config = ClickerConfig::default();
        assert_eq!(config.interval, Duration::from_secs(30));
        assert_eq!(config.button, MouseButton::Left);
    }

    #[test]
    fn effective_interval_stays_within_bounds() {
        let effective = |interval| {
            ClickerConfig {
                interval,
                ..ClickerConfig::default()
            }
            .effective_interval()
        };
        assert_eq!(effective(Duration::ZERO), ClickerConfig::MIN_INTERVAL);
        assert_eq!(effective(Duration::MAX), ClickerConfig::MAX_INTERVAL);
        assert_eq!(effective(Duration::from_secs(5)), Duration::from_secs(5));
    }
}
