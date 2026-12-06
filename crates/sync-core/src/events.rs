//! What the back end says while it works. The Tauri app turned these into
//! window events (`app.emit(name, payload)`); the libewe app turns them into
//! messages. The names are the old event names:
//!
//! - `folders-status` — the folder runner's snapshot changed (payload: the
//!   snapshot, what `folders_list` answers)
//! - `login-url` — the sign-in's browser step is waiting (payload: the URL)
//! - `google-consent-url` — Google's consent page is waiting (payload: the URL)
//! - `show` — something asks for the window, on a pane (payload:
//!   `{"pane": "folders"}`): the conflict notification's "Choose which to keep"

use std::sync::Arc;

use serde_json::Value;

/// One thing the back end said.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub name: &'static str,
    pub payload: Value,
}

impl Event {
    pub fn new(name: &'static str, payload: Value) -> Event {
        Event { name, payload }
    }
}

/// Where events go. Called from any thread; must not block.
pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

/// An [`Emit`] that drops everything (tests, `--check`).
pub fn noop() -> Emit {
    Arc::new(|_| {})
}
