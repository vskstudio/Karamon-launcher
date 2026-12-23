use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::{GameError, RepairReport};
use crate::shared::game_instance::GameInstance;
use crate::shared::locked::locked;

type Shared = Arc<OnceLock<Result<RepairReport, Arc<GameError>>>>;

/// A game folder and what happens in it, so that two operations never overlap.
#[derive(Debug)]
pub struct InstanceSession {
    /// The game folder.
    pub instance: GameInstance,
    turn: Mutex<()>,
    pending: Mutex<HashMap<&'static str, Shared>>,
    games: AtomicUsize,
}

#[derive(Debug)]
pub(crate) struct RunningGame(Arc<InstanceSession>);

impl Drop for RunningGame {
    fn drop(&mut self) {
        self.0.games.fetch_sub(1, Ordering::SeqCst);
    }
}

impl InstanceSession {
    pub(crate) fn new(instance: GameInstance) -> Self {
        Self {
            instance,
            turn: Mutex::new(()),
            pending: Mutex::new(HashMap::new()),
            games: AtomicUsize::new(0),
        }
    }

    pub(crate) fn game_running(&self) -> bool {
        self.games.load(Ordering::SeqCst) > 0
    }

    pub(super) fn other_games_running(&self) -> bool {
        self.games.load(Ordering::SeqCst) > 1
    }

    pub(crate) fn game_started(self: Arc<Self>) -> RunningGame {
        self.games.fetch_add(1, Ordering::SeqCst);
        RunningGame(self)
    }

    pub(crate) fn exclusive<T>(&self, operation: impl FnOnce() -> T) -> T {
        let _turn = locked(&self.turn);
        operation()
    }

    pub(crate) fn while_game_closed<T, E: From<GameError>>(
        &self,
        refusal: &'static str,
        operation: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.exclusive(|| {
            if self.game_running() {
                return Err(GameError::GameRunning(refusal).into());
            }
            operation()
        })
    }

    pub(super) fn joined(
        &self,
        name: &'static str,
        start: impl FnOnce() -> Result<RepairReport, GameError>,
    ) -> Result<RepairReport, GameError> {
        let shared = Arc::clone(locked(&self.pending).entry(name).or_default());
        let outcome = shared.get_or_init(|| {
            let outcome = start().map_err(Arc::new);
            locked(&self.pending).remove(name);
            outcome
        });
        outcome.clone().map_err(GameError::Joined)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::thread;
    use std::time::Duration;

    use super::*;

    fn session() -> Arc<InstanceSession> {
        Arc::new(InstanceSession::new(GameInstance::new("/jeu")))
    }

    #[test]
    fn a_running_game_refuses_the_operation_until_it_ends() {
        let session = session();
        let game = Arc::clone(&session).game_started();
        let refused = session.while_game_closed("Ferme Minecraft.", || Ok::<(), GameError>(()));
        assert!(matches!(
            refused,
            Err(GameError::GameRunning("Ferme Minecraft."))
        ));
        drop(game);
        session
            .while_game_closed("Ferme Minecraft.", || Ok::<(), GameError>(()))
            .unwrap();
    }

    #[test]
    fn a_second_request_joins_the_running_one() {
        let session = session();
        let runs = AtomicUsize::new(0);
        let both = Barrier::new(2);
        thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    both.wait();
                    session.joined("sync", || {
                        runs.fetch_add(1, Ordering::SeqCst);
                        thread::sleep(Duration::from_millis(200));
                        Ok(RepairReport::default())
                    })
                });
            }
        });
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        session
            .joined("sync", || Err(GameError::NoMainClass))
            .unwrap_err();
        session
            .joined("sync", || Ok(RepairReport::default()))
            .unwrap();
    }
}
