//! ewe Sync's back end, with no UI toolkit (docs/SYNC-LIBEWE.md).
//!
//! Moved out of the Tauri app's `src-tauri/src` as it was: the account
//! (`cloud`), the one file and the machine registry, the folder runner
//! (`folders`, `remote`, `ncapp`), what the account carries (`overview`), the
//! other accounts (`accounts`), the bar's state machine (`bar`) and the ewe
//! tools it drives (`tools`). Nothing here knows a window: what the Tauri app
//! emitted as events goes through an [`Emit`] callback, and every background
//! task runs on this crate's own runtime ([`rt`]), so the same code serves the
//! Tauri app (until the switch) and the libewe app.

pub mod accounts;
pub mod bar;
pub mod cloud;
pub mod events;
pub mod folders;
pub mod ncapp;
pub mod overview;
pub mod remote;
pub mod rt;
pub mod tools;

use std::sync::Arc;

pub use events::{Emit, Event};

/// The resident half of ewe Sync: the bar's state machine and the folder
/// runner, for the life of the process (`ewe-sync --hidden` is only this).
pub struct Service {
    pub bar: Arc<bar::Bar>,
    pub runner: Arc<folders::Runner>,
    pub emit: Emit,
}

impl Service {
    /// Build it; nothing runs until [`Service::start`].
    pub fn new(emit: Emit) -> Arc<Service> {
        let bar = bar::Bar::new();
        let runner = folders::Runner::new(emit.clone(), Some(bar.clone()));
        Arc::new(Service { bar, runner, emit })
    }

    /// Start the bar's poll and the folder runner's triggers (every folder
    /// catches up shortly after), on the back end's runtime — unless another
    /// process already runs them (`false`): two runners on one folder would
    /// run the sync engine twice at once, and two bar feeds would fight.
    pub fn start(&self) -> bool {
        if !runner_lock() {
            self.stay_passive();
            return false;
        }
        self.bar.start();
        let runner = self.runner.clone();
        rt::spawn(async move { runner.start().await });
        true
    }
}

impl Service {
    /// Another process keeps the folders and feeds the bar (it holds the
    /// runner lock, or it is the installed ewe Sync): this one only reads.
    /// The bar is muted, the runner reads the list and that process's state
    /// file but runs and writes nothing ([`folders::PASSIVE`]).
    pub fn stay_passive(&self) {
        self.bar.mute();
        self.runner.set_passive();
        let runner = self.runner.clone();
        rt::spawn(async move { runner.reload(false).await });
    }

    /// See [`Service::stay_passive`].
    pub fn passive(&self) -> bool {
        self.runner.passive()
    }
}

/// One folder runner per user: an exclusive lock on
/// `~/.local/state/ewe/ewe-sync.lock`, held for the life of the process (the
/// kernel lets it go when the process ends, however it ends). A lock that
/// cannot be taken for another reason (no state folder) does not stop the
/// runner: it ran without one until 0.18.
fn runner_lock() -> bool {
    static HELD: std::sync::OnceLock<std::fs::File> = std::sync::OnceLock::new();
    if HELD.get().is_some() {
        return true;
    }
    let path = tools::state_dir().join("ewe-sync.lock");
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
    else {
        return true;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = HELD.set(file);
            true
        }
        Err(std::fs::TryLockError::WouldBlock) => false,
        Err(_) => true,
    }
}
