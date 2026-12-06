//! The panes phase 2 builds (docs/SYNC-LIBEWE.md): Folders, Settings & apps,
//! Account, Mail, Google. Until then each shows its page header, words as the
//! old page had them, so the rail and the deep links (`--pane <id>`) work.

use ewe::prelude::*;
use ewe::widget::page;

use crate::app::{Message, Pane};

pub fn view<'a>(pane: Pane, _signed_in: bool) -> Element<'a, Message> {
    let (title, desc) = match pane {
        Pane::Folders => ("Folders", "Folders on this computer, kept in your account."),
        Pane::Machine => (
            "Settings & apps",
            "Your look, bar, displays, keyboard and the apps you use, kept in your account.",
        ),
        Pane::Account => (
            "Account",
            "Your own Nextcloud. It keeps your settings, folders, browser and passwords.",
        ),
        Pane::Mail => (
            "Mail",
            "Any mailbox: the inbox your Nextcloud provider gives you, one you host, or a work account. Add as many as you like.",
        ),
        Pane::Google => (
            "Google",
            "Optional: Gmail in Quick settings and Drive as a folder. Settings sync never uses Google.",
        ),
        Pane::Overview | Pane::Machines => ("", ""),
    };
    page().title(title).description(desc).into()
}
