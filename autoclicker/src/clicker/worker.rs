//! Boucle du thread qui cadence les clics.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use super::{ClickerStatus, Command};
use crate::config::ClickerConfig;
use crate::input::{BackendError, ClickBackend};

/// Corps du thread : crée le backend puis traite les ordres jusqu'à l'arrêt.
pub(super) fn run<B, F, N>(
    make_backend: F,
    config: ClickerConfig,
    commands: Receiver<Command>,
    shared: Arc<Mutex<ClickerStatus>>,
    on_change: N,
) where
    B: ClickBackend,
    F: FnOnce() -> Result<B, BackendError>,
    N: Fn(),
{
    let publisher = Publisher { shared, on_change };
    match make_backend() {
        Ok(backend) => Worker {
            backend,
            config,
            commands,
            publisher,
            status: ClickerStatus::default(),
            cycle_start: None,
        }
        .run(),
        // Sans backend, aucun clic n'est possible : on signale l'erreur et le thread s'arrête.
        Err(err) => publisher.publish(&ClickerStatus {
            last_error: Some(err.to_string()),
            ..ClickerStatus::default()
        }),
    }
}

/// Recopie l'état dans la zone partagée, puis prévient l'interface.
struct Publisher<N> {
    shared: Arc<Mutex<ClickerStatus>>,
    on_change: N,
}

impl<N: Fn()> Publisher<N> {
    fn publish(&self, status: &ClickerStatus) {
        *self.shared.lock().unwrap_or_else(PoisonError::into_inner) = status.clone();
        (self.on_change)();
    }
}

struct Worker<B, N> {
    backend: B,
    config: ClickerConfig,
    commands: Receiver<Command>,
    publisher: Publisher<N>,
    /// État courant, publié après chaque événement.
    status: ClickerStatus,
    /// Début du cycle en cours (démarrage ou dernier clic) ; `None` à l'arrêt.
    cycle_start: Option<Instant>,
}

impl<B: ClickBackend, N: Fn()> Worker<B, N> {
    fn run(mut self) {
        loop {
            self.publish();
            let event = match self.next_click_at() {
                // À l'arrêt : on attend le prochain ordre, sans limite de temps.
                None => self
                    .commands
                    .recv()
                    .map_err(|_| RecvTimeoutError::Disconnected),
                // En marche : on attend un ordre, au plus tard jusqu'au prochain clic.
                Some(at) => self
                    .commands
                    .recv_timeout(at.saturating_duration_since(Instant::now())),
            };
            match event {
                Err(RecvTimeoutError::Timeout) => self.click(),
                Ok(Command::Start) => self.start(),
                Ok(Command::Stop) => self.stop(),
                Ok(Command::Toggle) => self.toggle(),
                Ok(Command::SetConfig(config)) => self.config = config,
                Ok(Command::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.stop();
        self.publish();
    }

    fn start(&mut self) {
        // Le premier clic n'arrive qu'après un intervalle complet : le temps
        // de placer le curseur sur la cible.
        if self.cycle_start.is_none() {
            self.cycle_start = Some(Instant::now());
        }
    }

    fn stop(&mut self) {
        self.cycle_start = None;
    }

    fn toggle(&mut self) {
        if self.cycle_start.is_some() {
            self.stop();
        } else {
            self.start();
        }
    }

    fn click(&mut self) {
        match self.backend.click(self.config.button) {
            Ok(()) => {
                self.status.click_count += 1;
                self.status.last_error = None;
            }
            // Une erreur ponctuelle n'arrête pas le moteur : elle est affichée
            // et le clic suivant est tenté normalement.
            Err(err) => self.status.last_error = Some(err.to_string()),
        }
        self.cycle_start = Some(Instant::now());
    }

    fn next_click_at(&self) -> Option<Instant> {
        self.cycle_start
            .map(|start| start + self.config.effective_interval())
    }

    fn publish(&mut self) {
        self.status.running = self.cycle_start.is_some();
        self.status.next_click_at = self.next_click_at();
        self.publisher.publish(&self.status);
    }
}
