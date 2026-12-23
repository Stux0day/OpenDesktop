//! Préférences de l'utilisateur, conservées d'un lancement à l'autre dans le
//! fichier `settings.json` du dossier de données ([`data_dir`]).

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use serde::{Deserialize, Serialize};

use crate::logo::LogoChoice;

/// Fichier des préférences, dans le dossier de données.
const FILE_NAME: &str = "settings.json";

/// Dossier des données de l'application : `%APPDATA%\OpenDesktop` sous
/// Windows, `~/.config/opendesktop` ailleurs.
pub fn data_dir() -> PathBuf {
    if let Some(app_data) = env::var_os("APPDATA") {
        return PathBuf::from(app_data).join("OpenDesktop");
    }
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(env::temp_dir)
        .join("opendesktop")
}

/// Préférences de l'utilisateur.
///
/// Pour ajouter une préférence, ajouter un champ ici : un fichier enregistré
/// par une version précédente, qui ne l'a pas, lui donne sa valeur par défaut.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Logo de la fenêtre et de la zone de notification.
    pub logo: LogoChoice,
}

impl Settings {
    /// Préférences enregistrées dans `dir`, ou celles par défaut si le fichier
    /// manque ou ne se lit pas.
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join(FILE_NAME))
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default()
    }

    /// Enregistre les préférences dans `dir`, créé au besoin.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let json = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        fs::create_dir_all(dir)?;
        fs::write(dir.join(FILE_NAME), json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn defaults_when_nothing_is_saved() {
        let dir = TempDir::new();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        assert_eq!(Settings::default().logo, LogoChoice::Green);
    }

    #[test]
    fn saved_settings_are_found_at_next_launch() {
        let dir = TempDir::new();
        // Le dossier n'existe pas encore au premier enregistrement.
        let data_dir = dir.path().join("OpenDesktop");
        let settings = Settings {
            logo: LogoChoice::Blue,
        };
        settings.save(&data_dir).unwrap();
        assert_eq!(Settings::load(&data_dir), settings);
        let json = fs::read_to_string(data_dir.join(FILE_NAME)).unwrap();
        assert!(json.contains(r#""logo": "blue""#), "{json}");
    }

    #[test]
    fn unreadable_or_incomplete_files_give_defaults() {
        let dir = TempDir::new();
        fs::write(dir.path().join(FILE_NAME), "{ pas du JSON").unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
        fs::write(dir.path().join(FILE_NAME), "{}").unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
    }
}
