//! Icône dans la zone de notification de Windows (à côté de l'horloge).
//!
//! Réduire la fenêtre la range ici, hors de la barre des tâches : l'icône
//! n'apparaît que dans ce cas. Un clic gauche dessus rouvre la fenêtre, et son
//! menu (clic droit) permet aussi de quitter.
//! Hors de Windows, [`Tray::new`] échoue et la fenêtre se réduit normalement.

use eframe::egui;

pub use platform::Tray;

/// Demande faite depuis l'icône de notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    /// Afficher la fenêtre.
    Show,
    /// Quitter l'application.
    Quit,
}

#[cfg(windows)]
mod platform {
    use std::sync::Arc;
    use std::sync::mpsc::{self, Receiver};

    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };

    use super::{TrayAction, egui};
    use crate::gui::{APP_NAME, window_icon};
    use crate::logo::Logo;

    /// Icône de notification, retirée quand cette valeur est détruite.
    pub struct Tray {
        icon: TrayIcon,
        actions: Receiver<TrayAction>,
    }

    impl Tray {
        /// Crée l'icône, masquée, avec `logo` pour image : [`Tray::set_visible`]
        /// l'affiche. `ctx` est réveillé à chaque action, même fenêtre masquée.
        pub fn new(ctx: &egui::Context, logo: &Logo) -> Result<Self, String> {
            let show = MenuItem::new("Afficher", true, None);
            let quit = MenuItem::new("Quitter", true, None);
            let menu = Menu::new();
            menu.append_items(&[&show, &PredefinedMenuItem::separator(), &quit])
                .map_err(|err| err.to_string())?;

            let tray_icon = TrayIconBuilder::new()
                .with_icon(icon(logo)?)
                .with_tooltip(APP_NAME)
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false) // le clic gauche affiche la fenêtre
                .build()
                .map_err(|err| err.to_string())?;
            tray_icon
                .set_visible(false)
                .map_err(|err| err.to_string())?;

            // Les événements arrivent par la boucle de messages de Windows : on les
            // traduit en actions, puis on réveille l'interface pour qu'elle les traite.
            let (sender, actions) = mpsc::channel();

            let (tx, wake) = (sender.clone(), ctx.clone());
            TrayIconEvent::set_event_handler(Some(move |event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let _ = tx.send(TrayAction::Show);
                    wake.request_repaint();
                }
            }));

            let (show_id, quit_id, wake) = (show.id().clone(), quit.id().clone(), ctx.clone());
            MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                let action = if event.id == show_id {
                    TrayAction::Show
                } else if event.id == quit_id {
                    TrayAction::Quit
                } else {
                    return;
                };
                let _ = sender.send(action);
                wake.request_repaint();
            })));

            Ok(Self {
                icon: tray_icon,
                actions,
            })
        }

        /// Affiche ou masque l'icône.
        pub fn set_visible(&self, visible: bool) -> Result<(), String> {
            self.icon
                .set_visible(visible)
                .map_err(|err| err.to_string())
        }

        /// Remplace l'image de l'icône par `logo`.
        pub fn set_logo(&self, logo: &Logo) -> Result<(), String> {
            self.icon
                .set_icon(Some(icon(logo)?))
                .map_err(|err| err.to_string())
        }

        /// Prochaine action en attente, s'il y en a une.
        pub fn next_action(&self) -> Option<TrayAction> {
            self.actions.try_recv().ok()
        }
    }

    /// Image de l'icône : `logo` à la taille des petites icônes de Windows.
    fn icon(logo: &Logo) -> Result<Icon, String> {
        let size = window_icon::small_icon_size();
        Icon::from_rgba(logo.rgba(size), size, size).map_err(|err| err.to_string())
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{TrayAction, egui};
    use crate::logo::Logo;

    /// Pas d'icône de notification sur ce système : ce type n'a aucune valeur.
    pub enum Tray {}

    impl Tray {
        pub fn new(_ctx: &egui::Context, _logo: &Logo) -> Result<Self, String> {
            Err("icône de notification disponible seulement sous Windows".to_owned())
        }

        pub fn set_visible(&self, _visible: bool) -> Result<(), String> {
            match *self {}
        }

        pub fn set_logo(&self, _logo: &Logo) -> Result<(), String> {
            match *self {}
        }

        pub fn next_action(&self) -> Option<TrayAction> {
            match *self {}
        }
    }
}
