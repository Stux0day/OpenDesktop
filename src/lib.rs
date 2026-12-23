//! OpenDesktop : application de bureau modulaire. Pour l'instant, un
//! autoclicker : clics automatiques à intervalle régulier.
//!
//! Chaque module a un rôle unique, ce qui permet d'en faire évoluer un sans
//! toucher aux autres :
//!
//! - [`config`] : réglages (intervalle, bouton de la souris) ;
//! - [`input`] : production des clics, derrière le trait [`input::ClickBackend`] ;
//! - [`clicker`] : moteur qui cadence les clics dans un thread dédié ;
//! - [`logo`] : logos proposés et import d'une image comme logo ;
//! - [`settings`] : préférences conservées d'un lancement à l'autre ;
//! - [`gui`] : interface graphique, qui pilote le moteur et affiche son état.

pub mod clicker;
pub mod config;
pub mod gui;
pub mod input;
pub mod logo;
pub mod settings;

#[cfg(test)]
mod test_support {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::{env, fs, process};

    /// Dossier temporaire propre à un test, supprimé à la fin du test.
    pub struct TempDir(PathBuf);

    impl TempDir {
        pub fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let name = format!(
                "opendesktop-test-{}-{}",
                process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&path); // reste d'un test interrompu
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        pub fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}
