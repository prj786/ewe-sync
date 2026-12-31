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
    // ── Settings & apps, Account (phase 2b) ──
    /// `cloud_login`: no user and password = the browser flow (Login Flow
    /// v2); with both, the password goes to ewe-cloud on stdin
    CloudLogin {
        server: String,
        user: Option<String>,
        password: Option<Secret>,
    },
    CloudLogout,
    KeyringReset,
    SessionLogout,
    AfterSignIn,
    AfterSignOut,
    ConfRestore,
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
    // Folders (phase 2a)
    FoldersPause(String, bool),
    /// yes to a folder another computer added: (key, the path shown)
    FoldersAllow(String, String),
    /// (key, the conflict copy's path, "mine" | "theirs")
    FoldersResolve(String, String, String),
    FoldersTakeover,
    FolderOpen(String),
    RemoteList(String),
}

impl Cmd {
    /// The page's name for it (the mock's `slow=<name>` matches it).
    pub fn name(&self) -> &'static str {
        match self {
            Cmd::CloudStatus => "cloud_status",
            Cmd::CloudAvatar => "cloud_avatar",
            Cmd::SyncStatus => "conf_sync_status",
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
            Cmd::CloudLogin { .. } => "cloud_login",
            Cmd::CloudLogout => "cloud_logout",
            Cmd::KeyringReset => "keyring_reset",
            Cmd::SessionLogout => "session_logout",
            Cmd::AfterSignIn => "after_sign_in",
            Cmd::AfterSignOut => "after_sign_out",
            Cmd::ConfRestore => "conf_restore",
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
            // Folders (phase 2a)
            Cmd::FoldersPause(..) => "folders_pause",
            Cmd::FoldersAllow(..) => "folders_allow",
            Cmd::FoldersResolve(..) => "folders_resolve",
            Cmd::FoldersTakeover => "folders_takeover",
            Cmd::FolderOpen(_) => "folder_open",
            Cmd::RemoteList(_) => "remote_list",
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

    /// Another process keeps the folders (`Service::stay_passive`; the mock:
    /// `passive=1`): this window reads, and the actions that would change or
    /// run them are off.
    pub fn passive(&self) -> bool {
        match self {
            Backend::Live(svc) => svc.passive(),
            Backend::Mock(m) => m.lock().is_ok_and(|m| m.passive()),
        }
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
        Cmd::CloudLogin {
            server,
            user,
            password,
        } => cloud::cloud_login(&svc.emit, server, user, password.map(Secret::reveal)).await,
        Cmd::CloudLogout => cloud::cloud_logout().await,
        Cmd::KeyringReset => cloud::keyring_reset().await,
        Cmd::SessionLogout => unit(cloud::session_logout().await),
        Cmd::AfterSignIn => unit(overview::after_sign_in(&svc).await),
        Cmd::AfterSignOut => unit(overview::after_sign_out(&svc).await),
        Cmd::ConfRestore => cloud::conf_restore().await,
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
        // Folders (phase 2a)
        Cmd::FoldersPause(key, paused) => folders::folders_pause(&svc.runner, key, paused).await,
        Cmd::FoldersAllow(key, local) => folders::folders_allow(&svc.runner, key, local).await,
        Cmd::FoldersResolve(key, path, keep) => {
            folders::folders_resolve(&svc.runner, key, path, keep).await
        }
        Cmd::FoldersTakeover => folders::folders_takeover(&svc.runner).await,
        Cmd::FolderOpen(path) => unit(folders::folder_open(&svc.runner, path).await),
        Cmd::RemoteList(path) => folders::remote_list(&svc.runner, path).await,
    }
}

/// A password on its way to ewe-cloud's stdin (Account's sign-in): never
/// printed (`Debug` says `Secret(…)`), its bytes zeroed when it goes. It is
/// never written anywhere but the tool's stdin (rule 2: secrets live in the
/// keyring, which ewe-cloud fills with the app password it gets back).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Secret {
        Secret(s.into())
    }
    /// The words, for the one place that sends them.
    pub fn reveal(mut self) -> String {
        std::mem::take(&mut self.0)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        forget(&mut self.0);
    }
}

/// Let go of a password: its bytes zeroed (volatile writes — a plain fill of
/// a buffer about to be freed is a dead store the optimiser may drop), then
/// emptied. A cleared `String` keeps its bytes as they were. Both secrets'
/// `Drop` and the sign-in form's field use it.
pub fn forget(password: &mut String) {
    zeroize::Zeroize::zeroize(password);
}

#[cfg(test)]
mod tests {
    use super::forget;

    #[test]
    fn a_forgotten_password_leaves_zeros_behind() {
        let mut p = String::from("hunter2");
        let (at, cap) = (p.as_ptr(), p.capacity());
        forget(&mut p);
        assert!(p.is_empty());
        assert_eq!(p.capacity(), cap, "the same buffer, still ours");
        // SAFETY: the buffer is still allocated (owned by `p`, capacity kept)
        let left = unsafe { std::slice::from_raw_parts(at, 7) };
        assert_eq!(left, &[0u8; 7], "zeroed, not only shortened");
    }
}
