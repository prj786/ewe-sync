//! Settings & apps (ThisMachine.svelte, pane id `machine`): this computer's
//! desktop as one file (ewe.conf) — the look, the bar, displays, keyboard and
//! the apps — kept in the account. Its state, its messages and what it does
//! with the back end's answers; the view is `view::machine`.
//!
//! When two computers changed the file, the decision comes first: take the
//! account's copy (the restore dialog) or keep this computer's (`conf_push
//! --force`). Back up / Sync now is the page action; Restore… asks first.

use ewe::app::{App, Core};
use ewe::iced::Task;
use serde_json::{Value, json};

use crate::app::{Ask as AppAsk, Message, Say, SyncApp};
use crate::model::{self, Busy};
use crate::services::backend::{Answer, Cmd};

/// What the pane keeps between frames (the page's `$state`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Machine {
    /// "Restore settings from …?" is up
    pub confirm_restore: bool,
    /// the settings error's Details are open
    pub details: bool,
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// The page action on a computer that never synced: Back up this computer.
    BackUp,
    /// "Keep this computer's settings": push with `--force`.
    KeepMine,
    /// "Restore…" / "Use …'s settings…": the dialog.
    AskRestore,
    CancelRestore,
    /// The dialog's "Restore settings".
    Restore,
    /// The Auto-sync switch (`sync.enabled`).
    Auto(bool),
    /// Details / Hide details under a settings error.
    Details,
}

/// What a back-end answer of this pane answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    BackUp { force: bool },
    Restore,
    Auto,
}

/// A `--shot=` scene's step (what the reference recipe's `click=` did).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Details under the settings error.
    Details,
    /// Restore… (or Use …'s settings…): the dialog.
    AskRestore,
    /// Restore…, then the dialog's Restore settings (with `slow=conf_restore`:
    /// the Restoring… alert).
    Restore,
    /// Back up this computer (with `slow=conf_push`: Backing up…).
    BackUp,
}

fn msg(m: Msg) -> Message {
    Message::Machine(m)
}

/// The string a JavaScript `a || b || …` chain would pick from a reply.
pub(crate) fn first_said(r: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| r[*k].as_str().filter(|s| !s.is_empty()))
        .map(str::to_string)
}

impl SyncApp {
    /// The pane came on screen: who this computer is (the page read it on mount).
    pub(crate) fn machine_enter(&self) -> Task<Message> {
        self.ask(Cmd::ThisMachine, AppAsk::Me)
    }

    pub(crate) fn machine_update(&mut self, m: Msg) -> Task<Message> {
        match m {
            Msg::BackUp | Msg::KeepMine => {
                if self.busy != Busy::Idle {
                    return Task::none();
                }
                let force = matches!(m, Msg::KeepMine);
                self.busy = Busy::Sync;
                self.ask(Cmd::Push(force), AppAsk::Machine(Ask::BackUp { force }))
            }
            Msg::AskRestore => {
                if self.busy == Busy::Idle {
                    self.machine.confirm_restore = true;
                }
                Task::none()
            }
            Msg::CancelRestore => {
                self.machine.confirm_restore = false;
                Task::none()
            }
            Msg::Restore => {
                self.machine.confirm_restore = false;
                if self.busy != Busy::Idle {
                    return Task::none();
                }
                self.busy = Busy::Restore;
                self.ask(Cmd::ConfRestore, AppAsk::Machine(Ask::Restore))
            }
            Msg::Auto(on) => self.ask(
                Cmd::ConfSet("sync.enabled", json!(on)),
                AppAsk::Machine(Ask::Auto),
            ),
            Msg::Details => {
                self.machine.details = !self.machine.details;
                Task::none()
            }
        }
    }

    pub(crate) fn machine_answered(&mut self, ask: Ask, answer: Answer) -> Task<Message> {
        let ok = |r: &Value| r["ok"].as_bool() == Some(true);
        match ask {
            Ask::BackUp { force } => {
                self.busy = Busy::Idle;
                match answer {
                    Ok(r) if ok(&r) => self.say(
                        if force {
                            "Kept this computer’s settings. They are in your account now."
                        } else {
                            "Settings backed up"
                        },
                        Say::Success,
                        None,
                    ),
                    Ok(r) => self.say(
                        first_said(&r, &["message", "error"])
                            .unwrap_or_else(|| "Couldn’t back up. Try again.".into()),
                        Say::Danger,
                        None,
                    ),
                    Err(e) => self.say(e, Say::Danger, None),
                }
                self.refresh()
            }
            Ask::Restore => {
                self.busy = Busy::Idle;
                match answer {
                    Ok(r) if ok(&r) => {
                        let n = |k: &str| r[k].as_u64().unwrap_or(0);
                        let mut text = "Settings restored.".to_string();
                        let p = n("plugins");
                        if p > 0 {
                            text.push_str(&format!(
                                " {p} plugin{} back.",
                                if p == 1 { " is" } else { "s are" }
                            ));
                        }
                        if n("apps") > 0 {
                            text.push_str(&format!(" {} apps are listed in Komble.", n("apps")));
                        }
                        self.say(text, Say::Success, Some(8));
                    }
                    Ok(r) => self.say(
                        first_said(&r, &["message", "error", "apply_stderr"])
                            .unwrap_or_else(|| "Couldn’t restore. Try again.".into()),
                        Say::Danger,
                        None,
                    ),
                    Err(e) => self.say(e, Say::Danger, None),
                }
                self.refresh()
            }
            Ask::Auto => {
                if let Err(e) = answer {
                    self.say(e, Say::Danger, None);
                }
                self.refresh()
            }
        }
    }

    /// A scene's step, once the window is drawn.
    pub(crate) fn machine_shot(&mut self, core: &Core, step: Step) -> Task<Message> {
        match step {
            Step::Details => self.update(core, msg(Msg::Details)),
            Step::AskRestore => self.update(core, msg(Msg::AskRestore)),
            Step::Restore => {
                let _ = self.update(core, msg(Msg::AskRestore));
                self.update(core, msg(Msg::Restore))
            }
            Step::BackUp => self.update(core, msg(Msg::BackUp)),
        }
    }

    /// The page's own facts, derived as the Svelte page did.
    pub fn machine_facts(&self) -> Facts {
        Facts::of(&self.sync, &self.me)
    }
}

/// ThisMachine.svelte's `$derived`s.
#[derive(Debug, Clone, PartialEq)]
pub struct Facts {
    /// "remote-newer" | "remote-exists"
    pub conflict: Option<&'static str>,
    /// read, and never synced here (`local_synced_at` empty)
    pub never_synced: bool,
    /// who saved the backup: true/false from the machine id in its stamp;
    /// None when the stamp only has a host name
    pub mine: Option<bool>,
    /// the computer that saved the backup ("" = unknown)
    pub other: String,
    /// the account holds a backup
    pub has_remote: bool,
    /// "this computer (desk-pc)", "work-pc" or "another computer"
    pub saved_by: String,
    /// "Use the account’s copy…" or "Use work-pc’s settings…"
    pub use_label: String,
    /// the settings error worth showing ("" = none)
    pub error: String,
}

impl Facts {
    pub fn of(sync: &Value, me: &model::ThisMachine) -> Facts {
        let s = |k: &str| sync[k].as_str().unwrap_or("").to_string();
        let mine = sync["remote_is_this_machine"].as_bool();
        let other = s("remote_machine");
        let modified = s("remote_modified");
        let saved_by = if mine == Some(true) {
            let name = if !other.is_empty() {
                other.clone()
            } else if !me.name.is_empty() {
                me.name.clone()
            } else {
                "?".into()
            };
            format!("this computer ({name})")
        } else if other.is_empty() {
            "another computer".into()
        } else {
            other.clone()
        };
        let use_label = if mine == Some(true) || other.is_empty() {
            "Use the account’s copy…".to_string()
        } else {
            format!("Use {other}’s settings…")
        };
        let error = s("error");
        let error = if error == "nothing-synced" || error == "not-signed-in" {
            String::new()
        } else {
            error
        };
        let synced = sync["local_synced_at"]
            .as_str()
            .is_some_and(|v| !v.is_empty());
        Facts {
            conflict: model::conflict_of(sync),
            never_synced: !sync.is_null() && !synced,
            mine,
            has_remote: !other.is_empty() || !modified.is_empty(),
            other,
            saved_by,
            use_label,
            error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_saved_the_backup() {
        let me = model::ThisMachine {
            name: "desk-pc".into(),
            ..Default::default()
        };
        let f = Facts::of(
            &json!({"remote_machine": "work-pc", "remote_is_this_machine": false, "remote_modified": "x", "local_synced_at": "y"}),
            &me,
        );
        assert_eq!(f.saved_by, "work-pc");
        assert_eq!(f.use_label, "Use work-pc’s settings…");
        assert!(f.has_remote && !f.never_synced);
        let f = Facts::of(&json!({"remote_is_this_machine": true}), &me);
        assert_eq!(f.saved_by, "this computer (desk-pc)");
        assert_eq!(f.use_label, "Use the account’s copy…");
        assert!(!f.has_remote && f.never_synced);
        let f = Facts::of(&json!({"error": "nothing-synced"}), &me);
        assert_eq!(f.error, "");
        assert_eq!(f.saved_by, "another computer");
        assert!(!Facts::of(&Value::Null, &me).never_synced);
    }

    #[test]
    fn a_reply_says_what_went_wrong() {
        let r = json!({"ok": false, "message": "", "error": "remote-newer"});
        assert_eq!(
            first_said(&r, &["message", "error"]).as_deref(),
            Some("remote-newer")
        );
        assert_eq!(first_said(&json!({}), &["message"]), None);
    }
}
