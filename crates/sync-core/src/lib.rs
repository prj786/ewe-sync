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
    /// catches up shortly after), on the back end's runtime.
    pub fn start(&self) {
        self.bar.start();
        let runner = self.runner.clone();
        rt::spawn(async move { runner.start().await });
    }
}
