//! What the window asks the back end — the Tauri page's `invoke("…")` calls,
//! one [`Cmd`] each — answered by `sync-core` on its own runtime (`Live`), or by
//! the mock (`Mock`, the old `src/lib/devmock.js` in Rust) for `--shot=` scenes
//! and `--mock=`: the mock runs no tool, touches no file and no network.
//!
//! Every answer is a `Result<Value, String>`, the JSON the page got, so the
//! views read the live app and the mock the same way.

use std::sync::{Arc, Mutex};

use ewe::iced::Task;
use serde_json::Value;
use sync_core::folders::Pair;
use sync_core::{Service, accounts, cloud, folders, overview, rt};

use super::mock::Mock;

pub type Answer = Result<Value, String>;

/// One question to the back end (the page's command names).
#[derive(Debug, Clone)]
pub enum Cmd {
    CloudStatus,
    CloudAvatar,
    SyncStatus,
    BrowserStatus,
    SafeStatus,
    FoldersList,
    FoldersSet(Vec<Pair>),
    FoldersRun(String),
    FoldersSuggest,
    FolderSize(String),
    MachinesList,
    ThisMachine,
    ConfSet(&'static str, Value),
    Push(bool),
    OpenSafe,
    SyncEverything,
    RestorePreview,
    RestoreEverything,
    MailStatus,
    // ── Mail and Google (phase 2c: crate::mail, crate::google) ──
    MailAccounts,
    MailAutoconfig(String),
    /// the passwords inside are `Secret`s: never printed
    MailLogin(Box<crate::mail::Login>),
    MailLogout(String),
    MailUnseen,
    GoogleClientInfo,
    GoogleStatus,
    GoogleLogin,
    GoogleLogout,
    /// the Google profile's picture (an https URL) as a `data:` URL
    GooglePicture(String),
}

impl Cmd {
    /// The page's name for it (the mock's `slow=<name>` matches it).
    pub fn name(&self) -> &'static str {
        match self {
            Cmd::CloudStatus => "cloud_status",
            Cmd::CloudAvatar => "cloud_avatar",
            Cmd::SyncStatus => "conf_sync_status",
            Cmd::BrowserStatus => "browser_status",
            Cmd::SafeStatus => "safe_status",
            Cmd::FoldersList => "folders_list",
            Cmd::FoldersSet(_) => "folders_set",
            Cmd::FoldersRun(_) => "folders_run",
            Cmd::FoldersSuggest => "folders_suggest",
            Cmd::FolderSize(_) => "folder_size",
            Cmd::MachinesList => "machines_list",
            Cmd::ThisMachine => "this_machine",
            Cmd::ConfSet(..) => "conf_set_cmd",
            Cmd::Push(_) => "conf_push",
            Cmd::OpenSafe => "open_safe",
            Cmd::SyncEverything => "sync_everything",
            Cmd::RestorePreview => "restore_preview",
            Cmd::RestoreEverything => "restore_everything",
            Cmd::MailStatus => "mail_status",
            Cmd::MailAccounts => "mail_accounts",
            Cmd::MailAutoconfig(_) => "mail_autoconfig",
            Cmd::MailLogin(_) => "mail_login",
            Cmd::MailLogout(_) => "mail_logout",
            Cmd::MailUnseen => "mail_unseen",
            Cmd::GoogleClientInfo => "google_client_info",
            Cmd::GoogleStatus => "google_status",
            Cmd::GoogleLogin => "google_login",
            Cmd::GoogleLogout => "google_logout",
            Cmd::GooglePicture(_) => "google_picture",
        }
    }
}

/// Who answers.
#[derive(Clone)]
pub enum Backend {
    /// The real one: the resident service (bar feed + folder runner).
    Live(Arc<Service>),
    /// Canned answers (the dev mock), for shots and UI work.
    Mock(Arc<Mutex<Mock>>),
}

impl std::fmt::Debug for Backend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Backend::Live(_) => "Backend::Live",
            Backend::Mock(_) => "Backend::Mock",
        })
    }
}

impl Backend {
    pub fn is_mock(&self) -> bool {
        matches!(self, Backend::Mock(_))
    }

    /// Ask; the answer comes back as the task's output. Nothing runs until the
    /// task does (tests never run tasks).
    pub fn call(&self, cmd: Cmd) -> Task<Answer> {
        match self {
            Backend::Live(svc) => {
                let svc = svc.clone();
                Task::perform(rt::run(live(svc, cmd)), |a| a)
            }
            Backend::Mock(m) => {
                let answer = m.lock().ok().and_then(|mut m| m.answer(&cmd));
                match answer {
                    Some(a) => Task::done(a),
                    // `slow=<command>`: it never answers (the loading states)
                    None => Task::none(),
                }
            }
        }
    }
}

fn unit(r: Result<(), String>) -> Answer {
    r.map(|()| Value::Null)
}

async fn live(svc: Arc<Service>, cmd: Cmd) -> Answer {
    match cmd {
        Cmd::CloudStatus => cloud::cloud_status(&svc.bar).await,
        Cmd::CloudAvatar => cloud::cloud_avatar().await,
        Cmd::SyncStatus => cloud::conf_sync_status(&svc.bar).await,
        Cmd::BrowserStatus => overview::browser_status().await,
        Cmd::SafeStatus => overview::safe_status().await,
        Cmd::FoldersList => folders::folders_list(&svc.runner).await,
        Cmd::FoldersSet(pairs) => folders::folders_set(&svc.runner, pairs).await,
        Cmd::FoldersRun(key) => folders::folders_run(&svc.runner, key).await,
        Cmd::FoldersSuggest => folders::folders_suggest(&svc.runner).await,
        Cmd::FolderSize(path) => folders::folder_size(path).await,
        Cmd::MachinesList => cloud::machines_list().await,
        Cmd::ThisMachine => Ok(cloud::this_machine()),
        Cmd::ConfSet(key, value) => unit(cloud::conf_set_cmd(key.to_string(), value).await),
        Cmd::Push(force) => cloud::conf_push(Some(force)).await,
        Cmd::OpenSafe => unit(overview::open_safe()),
        Cmd::SyncEverything => overview::sync_everything(&svc).await,
        Cmd::RestorePreview => overview::restore_preview(&svc.runner).await,
        Cmd::RestoreEverything => overview::restore_everything(&svc).await,
        Cmd::MailStatus => accounts::mail_status().await,
        Cmd::MailAccounts => accounts::mail_accounts().await,
        Cmd::MailAutoconfig(email) => accounts::mail_autoconfig(email).await,
        Cmd::MailLogin(l) => {
            let extra = l.extra();
            let l = *l;
            accounts::mail_login(
                l.host,
                l.port,
                l.user,
                l.password.expose().to_string(),
                Some(l.starttls),
                Some(extra),
            )
            .await
        }
        Cmd::MailLogout(id) => accounts::mail_logout(Some(id)).await,
        Cmd::MailUnseen => accounts::mail_unseen().await,
        Cmd::GoogleClientInfo => accounts::google_client_info().await,
        Cmd::GoogleStatus => accounts::google_status().await,
        Cmd::GoogleLogin => accounts::google_login(&svc.emit).await,
        Cmd::GoogleLogout => accounts::google_logout().await,
        Cmd::GooglePicture(url) => accounts::google_picture(url).await,
    }
}
