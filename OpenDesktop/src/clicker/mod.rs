//! Moteur de l'autoclicker.
//!
//! Les clics sont cadencés dans un thread dédié : l'interface reste fluide et
//! un arrêt prend effet immédiatement, même au milieu d'une attente de 30 s.
//! [`Clicker`] envoie des ordres à ce thread et lit l'état qu'il publie.

mod worker;

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::config::ClickerConfig;
use crate::input::{BackendError, ClickBackend};

/// État du moteur, prêt à être affiché.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClickerStatus {
    /// Les clics automatiques sont actifs.
    pub running: bool,
    /// Moment prévu pour le prochain clic (`None` à l'arrêt).
    pub next_click_at: Option<Instant>,
    /// Nombre de clics réussis depuis le lancement.
    pub click_count: u64,
    /// Dernière erreur rencontrée.
    pub last_error: Option<String>,
}

/// Ordres traités par le thread du moteur.
enum Command {
    Start,
    Stop,
    Toggle,
    SetConfig(ClickerConfig),
    Shutdown,
}

/// Pilote le moteur. Le thread s'arrête quand le `Clicker` est détruit.
pub struct Clicker {
    commands: Sender<Command>,
    status: Arc<Mutex<ClickerStatus>>,
    worker: Option<JoinHandle<()>>,
}

impl Clicker {
    /// Lance le moteur dans un thread dédié. Rien n'est cliqué avant [`Self::start`].
    ///
    /// - `make_backend` crée le backend de clics. Il est appelé dans le thread
    ///   du moteur, si bien que le backend n'a pas besoin d'être `Send`.
    /// - `on_change` est appelé à chaque changement d'état, par exemple pour
    ///   demander à l'interface de se redessiner.
    ///
    /// # Panics
    ///
    /// Si le système refuse de créer le thread.
    pub fn spawn<B, F, N>(config: ClickerConfig, make_backend: F, on_change: N) -> Self
    where
        B: ClickBackend,
        F: FnOnce() -> Result<B, BackendError> + Send + 'static,
        N: Fn() + Send + 'static,
    {
        let (commands, receiver) = mpsc::channel();
        let status = Arc::new(Mutex::new(ClickerStatus::default()));
        let shared = Arc::clone(&status);
        let worker = thread::Builder::new()
            .name("clicker".to_owned())
            .spawn(move || worker::run(make_backend, config, receiver, shared, on_change))
            .expect("impossible de créer le thread du moteur");
        Self {
            commands,
            status,
            worker: Some(worker),
        }
    }

    /// Démarre les clics : le premier a lieu après un intervalle complet.
    pub fn start(&self) {
        self.send(Command::Start);
    }

    /// Arrête les clics.
    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    /// Démarre les clics s'ils sont arrêtés, les arrête sinon.
    pub fn toggle(&self) {
        self.send(Command::Toggle);
    }

    /// Remplace les réglages. Un nouvel intervalle s'applique au cycle en cours.
    pub fn set_config(&self, config: ClickerConfig) {
        self.send(Command::SetConfig(config));
    }

    /// Dernier état publié par le moteur.
    pub fn status(&self) -> ClickerStatus {
        self.status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn send(&self, command: Command) {
        // L'envoi n'échoue que si le thread s'est arrêté (backend indisponible) :
        // l'erreur est alors déjà visible dans `status()`.
        let _ = self.commands.send(command);
    }
}

impl Drop for Clicker {
    fn drop(&mut self) {
        self.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::input::MouseButton;

    /// Backend factice : chaque clic réussit, sans toucher à la souris.
    struct FakeBackend;

    impl ClickBackend for FakeBackend {
        fn click(&mut self, _: MouseButton) -> Result<(), BackendError> {
            Ok(())
        }
    }

    /// Backend factice dont chaque clic échoue.
    struct FailingBackend;

    impl ClickBackend for FailingBackend {
        fn click(&mut self, _: MouseButton) -> Result<(), BackendError> {
            Err(BackendError::Click("refusé".to_owned()))
        }
    }

    fn every(interval_ms: u64) -> ClickerConfig {
        ClickerConfig {
            interval: Duration::from_millis(interval_ms),
            ..ClickerConfig::default()
        }
    }

    fn spawn_fake(config: ClickerConfig) -> Clicker {
        Clicker::spawn(config, || Ok(FakeBackend), || {})
    }

    /// Attend (2 s au plus) que l'état du moteur vérifie `condition`.
    fn wait_for(clicker: &Clicker, condition: impl Fn(&ClickerStatus) -> bool) -> ClickerStatus {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let status = clicker.status();
            if condition(&status) {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "délai dépassé, dernier état : {status:?}"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn does_not_click_before_start() {
        let clicker = spawn_fake(every(10));
        thread::sleep(Duration::from_millis(100));
        let status = clicker.status();
        assert!(!status.running);
        assert_eq!(status.click_count, 0);
    }

    #[test]
    fn first_click_comes_one_interval_after_start() {
        let clicker = spawn_fake(every(60_000));
        let before = Instant::now();
        clicker.start();
        let status = wait_for(&clicker, |s| s.running);
        assert_eq!(status.click_count, 0);
        assert!(status.next_click_at.unwrap() >= before + Duration::from_secs(60));
    }

    #[test]
    fn clicks_repeatedly_while_running() {
        let clicker = spawn_fake(every(10));
        clicker.start();
        wait_for(&clicker, |s| s.click_count >= 3);
    }

    #[test]
    fn stop_halts_the_clicks() {
        let clicker = spawn_fake(every(10));
        clicker.start();
        wait_for(&clicker, |s| s.click_count >= 1);
        clicker.stop();
        let stopped = wait_for(&clicker, |s| !s.running);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(clicker.status().click_count, stopped.click_count);
    }

    #[test]
    fn toggle_switches_between_running_and_stopped() {
        let clicker = spawn_fake(every(60_000));
        clicker.toggle();
        wait_for(&clicker, |s| s.running);
        clicker.toggle();
        wait_for(&clicker, |s| !s.running);
    }

    #[test]
    fn new_interval_applies_to_the_current_cycle() {
        let clicker = spawn_fake(every(60_000));
        clicker.start();
        wait_for(&clicker, |s| s.running);
        clicker.set_config(every(10));
        wait_for(&clicker, |s| s.click_count >= 1);
    }

    #[test]
    fn dropping_the_clicker_interrupts_the_wait() {
        let clicker = spawn_fake(every(60_000));
        clicker.start();
        wait_for(&clicker, |s| s.running);
        let before = Instant::now();
        drop(clicker);
        assert!(before.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn on_change_is_called_after_each_change() {
        let (notify, notifications) = mpsc::channel();
        let clicker = Clicker::spawn(
            every(60_000),
            || Ok(FakeBackend),
            move || {
                let _ = notify.send(());
            },
        );
        let next_notification = || {
            notifications
                .recv_timeout(Duration::from_secs(2))
                .expect("aucune notification reçue");
        };
        next_notification(); // état initial
        clicker.start();
        next_notification();
        assert!(clicker.status().running);
    }

    #[test]
    fn backend_failure_is_reported() {
        let clicker = Clicker::spawn(
            every(10),
            || Err::<FakeBackend, _>(BackendError::Init("indisponible".to_owned())),
            || {},
        );
        let status = wait_for(&clicker, |s| s.last_error.is_some());
        assert!(!status.running);
        clicker.start(); // thread arrêté : l'ordre est ignoré, sans panique
    }

    #[test]
    fn click_errors_are_reported_without_stopping() {
        let clicker = Clicker::spawn(every(10), || Ok(FailingBackend), || {});
        clicker.start();
        let status = wait_for(&clicker, |s| s.last_error.is_some());
        assert!(status.running);
        assert_eq!(status.click_count, 0);
    }
}
