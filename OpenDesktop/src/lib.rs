//! OpenDesktop : application de bureau modulaire. Pour l'instant, un
//! autoclicker : clics automatiques à intervalle régulier.
//!
//! Chaque module a un rôle unique, ce qui permet d'en faire évoluer un sans
//! toucher aux autres :
//!
//! - [`config`] : réglages (intervalle, bouton de la souris) ;
//! - [`input`] : production des clics, derrière le trait [`input::ClickBackend`] ;
//! - [`clicker`] : moteur qui cadence les clics dans un thread dédié ;
//! - [`gui`] : interface graphique, qui pilote le moteur et affiche son état.

pub mod clicker;
pub mod config;
pub mod gui;
pub mod input;
