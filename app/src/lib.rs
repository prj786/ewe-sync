//! ewe Sync on libewe (docs/SYNC-LIBEWE.md). The back end is `ewe-sync-core`;
//! this crate is the window: the rail, the panes, the toasts, and the
//! resident process (`--hidden`) that keeps the bar feed and the folder
//! runner going with no window.
//!
//! - [`app`]: the [`SyncApp`] — state, [`Message`], `update`, the runtime hooks
//!   (hidden start, second launches, window closed) and the `--shot=` scenes.
//! - [`model`]: the back end's answers as types, and the page's pure logic
//!   (stores.js): the problems list, the rail's counts and state line, words.
//! - [`folders`]: the Folders pane's state, messages and words (its view is
//!   `view::folders`).
//! - [`view`]: the rail, Overview, Computers, and the panes phase 2 fills.
//! - [`services`]: the back end (live or mock), its events, launch flags,
//!   the account picture, the guard against a second runner.
//!
//! Words are English only, copied verbatim from the Svelte page, which had no
//! other language: no Fluent catalogue until ewe Sync gets a second language.

pub mod account;
pub mod app;
pub mod folders;
pub mod google;
pub mod machine;
pub mod mail;
pub mod model;
pub mod services;
pub mod style;
pub mod trace;
pub mod view;

pub use app::{Message, SyncApp};
