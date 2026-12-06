//! ewe Sync, the App: what the Svelte page kept in stores (App.svelte,
//! stores.js) and did in its handlers, as one state and one `update`.
//!
//! - The window exists only while it is on screen, as before: `--hidden`
//!   starts with none (libewe `App::start_hidden`), closing it leaves the
//!   process running (`exit_on_close` off) with the bar feed and the folder
//!   runner (`sync_core::Service`), and a second launch opens it again.
//! - Everything the page asked with `invoke` is a [`Cmd`] to the back end
//!   (`services::backend`), answered as [`Message::Answer`]; the back end's
//!   events (`folders-status`, `show`, the sign-in's URLs) arrive as
//!   [`Message::Event`].
//! - Phase 1 (docs/SYNC-LIBEWE.md) draws Overview and Computers; the other
//!   panes are their page headers until phase 2.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ewe::app::{App, Args, Core, Settings, Window};
use ewe::iced::widget::image;
use ewe::iced::{Size, Subscription, Task};
use ewe::widget::{NavGroup, NavItem, ToastEvent, Toasts, nav_order, nav_shortcuts, toast};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sync_core::folders::Pair;
use sync_core::{Event, Service};

use crate::folders::Shot as FolderShot;
use crate::model::{
    self, Browser, Busy, Cloud, Folders, Machine, Preview, Safe, Suggestion, ThisMachine,
};
use crate::services::backend::{Answer, Backend, Cmd};
use crate::services::launch::Launch;
use crate::services::mock::{Mock, Params};
use crate::services::{avatar, events};
use crate::{google, mail};

/// The sections of the rail, in its order (Ctrl+1 … Ctrl+7). The ids are
/// `ewe-sync --pane <id>`: public, they never change with the labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pane {
    Overview,
    Folders,
    /// "Settings & apps" (id `machine`)
    Machine,
    /// "Computers" (id `machines`)
    Machines,
    Account,
    Mail,
    Google,
}

impl Pane {
    pub const ALL: [Pane; 7] = [
        Pane::Overview,
        Pane::Folders,
        Pane::Machine,
        Pane::Machines,
        Pane::Account,
        Pane::Mail,
        Pane::Google,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Pane::Overview => "overview",
            Pane::Folders => "folders",
            Pane::Machine => "machine",
            Pane::Machines => "machines",
            Pane::Account => "account",
            Pane::Mail => "mail",
            Pane::Google => "google",
        }
    }

    /// A pane id, or one of the names the page accepted since 0.16.
    pub fn from_id(id: &str) -> Option<Pane> {
        match id {
            "computers" => Some(Pane::Machines),
            "settings" => Some(Pane::Machine),
            _ => Pane::ALL.into_iter().find(|p| p.id() == id),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Pane::Overview => "Overview",
            Pane::Folders => "Folders",
            Pane::Machine => "Settings & apps",
            Pane::Machines => "Computers",
            Pane::Account => "Account",
            Pane::Mail => "Mail",
            Pane::Google => "Google",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Pane::Overview => "house",
            Pane::Folders => "folder",
            Pane::Machine => "sliders-horizontal",
            Pane::Machines => "laptop",
            Pane::Account => "user",
            Pane::Mail => "mail",
            Pane::Google => "globe",
        }
    }
}

/// A `--shot=` scene: the pane, the mock's query (devmock.js's parameters),
/// and what to do once the window is drawn.
pub fn scene(name: &str) -> Option<(Pane, &'static str, Option<ShotStep>)> {
    Some(match name {
        "overview" => (Pane::Overview, "", None),
        "overview-out" => (Pane::Overview, "state=out", None),
        "overview-needs" => (
            Pane::Overview,
            "error=1&conflicts=3&conflict=newer&browser=error",
            None,
        ),
        "overview-offline" => (Pane::Overview, "offline=1", None),
        "overview-new" => (Pane::Overview, "scene=new", None),
        "overview-first" => (Pane::Overview, "scene=first", None),
        "overview-syncing" => (
            Pane::Overview,
            "slow=sync_everything",
            Some(ShotStep::SyncNow),
        ),
        "overview-toast" => (Pane::Overview, "", Some(ShotStep::Toggle)),
        "machines" => (Pane::Machines, "", None),
        "machines-empty" => (Pane::Machines, "machines=0", None),
        "machines-out" => (Pane::Machines, "state=out", None),
        "machines-loading" => (Pane::Machines, "slow=machines_list", None),
        "folders" => (Pane::Folders, "", None),
        // Folders (phase 2a): the reference recipe's states and clicks
        "folders-error" => (Pane::Folders, "error=1", None),
        "folders-app" => (Pane::Folders, "app=1", None),
        "folders-empty" => (Pane::Folders, "scene=first", None),
        "folders-out" => (Pane::Folders, "state=out", None),
        "folders-conflicts" => (Pane::Folders, "conflicts=5", None),
        "folders-menu" => (Pane::Folders, "", Some(ShotStep::Folders(FolderShot::Menu))),
        "folders-add" => (Pane::Folders, "", Some(ShotStep::Folders(FolderShot::Add))),
        "folders-stop" => (Pane::Folders, "", Some(ShotStep::Folders(FolderShot::Stop))),
        "folders-conflicts-all" => (
            Pane::Folders,
            "conflicts=5",
            Some(ShotStep::Folders(FolderShot::AllFiles)),
        ),
        "folders-details" => (
            Pane::Folders,
            "error=1",
            Some(ShotStep::Folders(FolderShot::Details)),
        ),
        "folders-takeover" => (
            Pane::Folders,
            "app=1",
            Some(ShotStep::Folders(FolderShot::Takeover)),
        ),
        "folders-change" => (
            Pane::Folders,
            "",
            Some(ShotStep::Folders(FolderShot::Change)),
        ),
        "folders-more" => (Pane::Folders, "", Some(ShotStep::Folders(FolderShot::More))),
        "folders-browse" => (
            Pane::Folders,
            "",
            Some(ShotStep::Folders(FolderShot::Browse)),
        ),
        "folders-browse-in" => (
            Pane::Folders,
            "",
            Some(ShotStep::Folders(FolderShot::BrowseIn)),
        ),
        "folders-addfolder" => (
            Pane::Folders,
            "",
            Some(ShotStep::Folders(FolderShot::AddFolder)),
        ),
        // phase 3: another ewe Sync keeps the folders, this window reads
        "folders-passive" => (Pane::Folders, "passive=1", None),
        "overview-passive" => (Pane::Overview, "passive=1", None),
        // ── Mail and Google (phase 2c) ──
        "mail" => (Pane::Mail, "", None),
        "mail-empty" => (Pane::Mail, "mail=out", None),
        "mail-many" => (Pane::Mail, "mail=many", None),
        "mail-loading" => (Pane::Mail, "slow=mail_accounts", None),
        "mail-add" => (Pane::Mail, "", mail_step(mail::Shot::Add)),
        "mail-add-servers" => (Pane::Mail, "", mail_step(mail::Shot::AddServers)),
        "mail-add-gmail" => (
            Pane::Mail,
            "",
            mail_step(mail::Shot::AddTyped("you@gmail.com")),
        ),
        "mail-add-error" => (Pane::Mail, "", mail_step(mail::Shot::AddEmpty)),
        "mail-add-smtp" => (Pane::Mail, "mail_fail=smtp", mail_step(mail::Shot::Signing)),
        "mail-signing" => (
            Pane::Mail,
            "slow=mail_login",
            mail_step(mail::Shot::Signing),
        ),
        "mail-menu" => (Pane::Mail, "", mail_step(mail::Shot::Menu)),
        "mail-change" => (Pane::Mail, "", mail_step(mail::Shot::Change)),
        "mail-remove" => (Pane::Mail, "", mail_step(mail::Shot::Remove)),
        "mail-checking" => (Pane::Mail, "slow=mail_unseen", mail_step(mail::Shot::Check)),
        "mail-unread" => (Pane::Mail, "", mail_step(mail::Shot::Check)),
        "mail-unread-none" => (Pane::Mail, "unseen=0", mail_step(mail::Shot::Check)),
        "mail-unread-error" => (Pane::Mail, "unseen=error", mail_step(mail::Shot::Check)),
        "google" => (Pane::Google, "", None),
        // ── Settings & apps, Account (phase 2b) ──
        "machine" => (Pane::Machine, "", None),
        "machine-newer" => (Pane::Machine, "conflict=newer", None),
        "machine-exists" => (Pane::Machine, "conflict=exists", None),
        "machine-mine" => (Pane::Machine, "conflict=mine", None),
        "machine-error" => (Pane::Machine, "syncerror=Host%20not%20found", None),
        "machine-details" => (
            Pane::Machine,
            "syncerror=Host%20not%20found",
            Some(ShotStep::Machine(crate::machine::Step::Details)),
        ),
        "machine-noprovider" => (Pane::Machine, "syncerror=no-provider", None),
        "machine-first" => (Pane::Machine, "scene=first", None),
        "machine-out" => (Pane::Machine, "state=out", None),
        "machine-loading" => (Pane::Machine, "slow=conf_sync_status", None),
        "machine-restore" => (
            Pane::Machine,
            "",
            Some(ShotStep::Machine(crate::machine::Step::AskRestore)),
        ),
        "machine-newer-restore" => (
            Pane::Machine,
            "conflict=newer",
            Some(ShotStep::Machine(crate::machine::Step::AskRestore)),
        ),
        "machine-restoring" => (
            Pane::Machine,
            "slow=conf_restore",
            Some(ShotStep::Machine(crate::machine::Step::Restore)),
        ),
        "machine-backing" => (
            Pane::Machine,
            "scene=first&slow=conf_push",
            Some(ShotStep::Machine(crate::machine::Step::BackUp)),
        ),
        "account" => (Pane::Account, "", None),
        "account-out" => (Pane::Account, "state=out", None),
        "account-keyring" => (Pane::Account, "state=out&keyring=locked", None),
        "account-unavailable" => (Pane::Account, "state=out&keyring=unavailable", None),
        "account-refused" => (Pane::Account, "state=out&reason=keyring", None),
        "account-revoked" => (Pane::Account, "state=out&reason=revoked", None),
        "account-offline" => (Pane::Account, "offline=1", None),
        "account-signout" => (
            Pane::Account,
            "",
            Some(ShotStep::Account(crate::account::Step::AskSignOut)),
        ),
        "account-signingout" => (
            Pane::Account,
            "slow=cloud_logout",
            Some(ShotStep::Account(crate::account::Step::SignOut)),
        ),
        "account-reset" => (
            Pane::Account,
            "state=out&keyring=locked",
            Some(ShotStep::Account(crate::account::Step::ResetKeyring)),
        ),
        "account-empty" => (
            Pane::Account,
            "state=out",
            Some(ShotStep::Account(crate::account::Step::SignInEmpty)),
        ),
        "account-wrong" => (
            Pane::Account,
            "state=out&login=wrong",
            Some(ShotStep::Account(crate::account::Step::SignIn)),
        ),
        "account-signing" => (
            Pane::Account,
            "state=out&slow=cloud_login",
            Some(ShotStep::Account(crate::account::Step::SignIn)),
        ),
        "account-browser" => (
            Pane::Account,
            "state=out&slow=cloud_login",
            Some(ShotStep::Account(crate::account::Step::Browser)),
        ),
        "google-out" => (Pane::Google, "google=out", None),
        "google-invalid" => (Pane::Google, "google=out&gclient=invalid", None),
        "google-ready" => (Pane::Google, "google=ready", None),
        "google-waiting" => (
            Pane::Google,
            "google=ready&slow=google_login",
            Some(ShotStep::Google(google::Shot::Connect)),
        ),
        "google-error" => (
            Pane::Google,
            "google=ready&google_fail=1",
            Some(ShotStep::Google(google::Shot::Connect)),
        ),
        "google-read" => (Pane::Google, "gmail=read", None),
        "google-none" => (Pane::Google, "gmail=none", None),
        "google-scope" => (Pane::Google, "gmailstate=scope", None),
        _ => return None,
    })
}

/// A scene's step, as the reference recipe's `click=` did it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotStep {
    /// Press Sync now (with `slow=sync_everything`: the busy button).
    SyncNow,
    /// Turn the first switch (Settings & apps) off: its toast.
    Toggle,
    /// A Settings & apps step (phase 2b).
    Machine(crate::machine::Step),
    /// An Account step (phase 2b).
    Account(crate::account::Step),
    Mail(mail::Shot),
    Google(google::Shot),
    /// A Folders click (phase 2a).
    Folders(FolderShot),
}

fn mail_step(s: mail::Shot) -> Option<ShotStep> {
    Some(ShotStep::Mail(s))
}

/// What this computer remembers for Overview (the page's localStorage):
/// "Not now" on the welcome card (per backup) and on the first-computer card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverviewPrefs {
    /// the backup's `remote_modified` the welcome card was dismissed for
    pub restore_dismissed: String,
    pub start_dismissed: bool,
}

const PREFS: &str = "overview";

/// A toast's tone (stores.js `toast`): info, success, warning, danger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Info,
    Success,
    Warning,
    Danger,
}

/// What a [`Message::Answer`] answers (with the context the reply needs).
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Cloud,
    Sync,
    Browser,
    Safe,
    Folders,
    Machines,
    Me,
    Avatar,
    SyncNow,
    ConfSet {
        what: &'static str,
        on: bool,
    },
    Retry(String),
    Preview(String),
    Restore,
    Suggest,
    Size(String),
    StartSyncing(Vec<String>),
    BackUp,
    OpenSafe,
    /// nothing to show (the Sync now after Start syncing)
    Quiet,
    /// Settings & apps (phase 2b)
    Machine(crate::machine::Ask),
    /// Account (phase 2b)
    Account(crate::account::Ask),
    Mail(mail::Ask),
    Google(google::Ask),
}

#[derive(Debug, Clone)]
pub enum Message {
    /// The live back end is up (built off the UI thread: it reads its state file).
    Started(Backend),
    /// The rail, Ctrl+1 … Ctrl+7, a row or an alert's button.
    Go(Pane),
    /// Read the account, the one file and what else the account carries.
    Refresh,
    /// The back end answered.
    Answer(Ask, Answer),
    /// The back end spoke.
    Event(Event),
    /// The account's picture, decoded off the UI thread.
    Avatar(Option<image::Handle>),
    PrefsLoaded(OverviewPrefs),
    SyncNow,
    /// A switch on Overview: the ewe.conf key, on/off, its name in the toast.
    SetConf(&'static str, bool, &'static str),
    OpenSafe,
    /// Overview → Folders, bringing that folder's problem into view.
    OpenFolder(String),
    /// "Try again" on a folder that could not sync: (key, name).
    Retry(String, String),
    BringBack,
    NotNow,
    Pick(String, bool),
    StartSyncing,
    SkipStart,
    LoadMachines,
    BackUp,
    Toast(ToastEvent),
    Shot(ShotStep),
    /// Settings & apps (phase 2b)
    Machine(crate::machine::Msg),
    /// Account (phase 2b)
    Account(crate::account::Msg),
    /// The Mail pane (`crate::mail`).
    Mail(mail::Msg),
    /// The Google pane (`crate::google`).
    Google(google::Msg),
    /// The Folders pane (phase 2a): its own messages.
    Folders(crate::folders::Msg),
}

pub struct SyncApp {
    pub backend: Option<Backend>,
    pub launch: Launch,
    pub pane: Pane,
    pub nav: Vec<NavGroup<Pane>>,
    pub cloud: Option<Cloud>,
    /// `ewe-conf sync-status`; Null = not read (or signed out)
    pub sync: Value,
    pub browser: Option<Browser>,
    pub safe: Option<Safe>,
    pub folders: Option<Folders>,
    pub avatar: Option<image::Handle>,
    avatar_asked: bool,
    pub busy: Busy,
    pub preview: Option<Preview>,
    preview_asked: String,
    pub prefs: OverviewPrefs,
    pub suggestions: Vec<Suggestion>,
    suggest_asked: bool,
    pub machines: Vec<Machine>,
    pub machines_loaded: bool,
    pub machines_loading: bool,
    pub me: ThisMachine,
    /// a folder handed over by `--add-folder`, waiting for the Folders pane
    pub pending_add: Option<String>,
    /// Overview → Folders: the folder whose problem to show
    pub focus_folder: Option<String>,
    /// the sign-in's browser step (`login-url`), Google's consent page
    pub login_url: String,
    pub consent_url: String,
    pub toasts: Toasts<Message>,
    /// a window is on screen (refreshes stop while there is none)
    pub shown: bool,
    /// Settings & apps (phase 2b)
    pub machine: crate::machine::Machine,
    /// Account (phase 2b)
    pub account: crate::account::Account,
    pub mail: mail::MailPane,
    pub google: google::GooglePane,
    /// the Folders pane's own state (phase 2a)
    pub folders_page: crate::folders::State,
}

impl SyncApp {
    /// The app with this back end, nothing asked yet (tests, shots, init).
    pub fn new(backend: Option<Backend>, launch: Launch) -> SyncApp {
        SyncApp {
            backend,
            pane: launch.pane.unwrap_or(Pane::Overview),
            pending_add: launch.add_folder.clone(),
            launch,
            nav: nav(&[]),
            cloud: None,
            sync: Value::Null,
            browser: None,
            safe: None,
            folders: None,
            avatar: None,
            avatar_asked: false,
            busy: Busy::Idle,
            preview: None,
            preview_asked: String::new(),
            prefs: OverviewPrefs::default(),
            suggestions: Vec::new(),
            suggest_asked: false,
            machines: Vec::new(),
            machines_loaded: false,
            machines_loading: false,
            me: ThisMachine::default(),
            focus_folder: None,
            login_url: String::new(),
            consent_url: String::new(),
            toasts: Toasts::new().with_limit(1),
            shown: false,
            machine: Default::default(),
            account: Default::default(),
            mail: mail::MailPane::default(),
            google: google::GooglePane::default(),
            folders_page: crate::folders::State::default(),
        }
    }

    /// The window in a mock state, everything already read (tests and
    /// previews: no task runs, nothing is asked). `query` is the mock's
    /// (devmock.js's parameters).
    pub fn demo(query: &str, pane: Pane) -> SyncApp {
        let mut mock = Mock::new(Params::parse(query));
        let mut get = |c: Cmd| mock.answer(&c).and_then(Result::ok);
        let mut app = SyncApp::new(
            None,
            Launch {
                pane: Some(pane),
                ..Launch::default()
            },
        );
        app.cloud = get(Cmd::CloudStatus).map(|v| model::read(&v));
        if app.signed_in() {
            app.sync = get(Cmd::SyncStatus).unwrap_or(Value::Null);
            app.browser = get(Cmd::BrowserStatus).map(|v| model::read(&v));
            app.safe = get(Cmd::SafeStatus).map(|v| model::read(&v));
            app.me = get(Cmd::ThisMachine)
                .map(|v| model::read(&v))
                .unwrap_or_default();
            if let Some(v) = get(Cmd::MachinesList) {
                app.machines = model::read(&v);
                model::sort_machines(&mut app.machines, &app.me);
                app.machines_loaded = true;
            }
            if model::is_new_machine(app.cloud.as_ref(), &app.sync) {
                app.preview = get(Cmd::RestorePreview).map(|v| model::read(&v));
            }
        }
        app.folders = get(Cmd::FoldersList).map(|v| model::read(&v));
        // Settings & apps names this computer signed in or out
        if app.me.name.is_empty() {
            app.me = get(Cmd::ThisMachine)
                .map(|v| model::read(&v))
                .unwrap_or_default();
        }
        // Mail and Google, as their panes read them
        app.mail.accounts = get(Cmd::MailAccounts).map(|v| mail::read_accounts(&v));
        app.google.client = get(Cmd::GoogleClientInfo).map(|v| google::Client::read(&v));
        app.google.status = get(Cmd::GoogleStatus);
        app.shown = true;
        app.renav();
        app
    }

    /// Ask the back end; the answer comes back as `Message::Answer(ask, …)`.
    pub(crate) fn ask(&self, cmd: Cmd, ask: Ask) -> Task<Message> {
        match &self.backend {
            Some(b) => b.call(cmd).map(move |a| Message::Answer(ask.clone(), a)),
            None => Task::none(),
        }
    }

    /// Everything the problems list is made of.
    pub fn needs(&self) -> Vec<model::Need> {
        model::attention(
            self.cloud.as_ref(),
            &self.sync,
            self.folders.as_ref(),
            self.browser.as_ref(),
        )
    }

    /// Another ewe Sync keeps the folders (`Backend::passive`): this window
    /// reads them; what would change or run them is off and refused.
    pub fn passive(&self) -> bool {
        self.backend.as_ref().is_some_and(Backend::passive)
    }

    pub fn signed_in(&self) -> bool {
        self.cloud.as_ref().is_some_and(|c| c.signed_in)
    }

    /// Rebuild the rail's counts after anything they read changed.
    pub(crate) fn renav(&mut self) {
        let counts = model::nav_counts(&self.needs());
        self.nav = nav(&counts);
    }

    /// App.svelte's `refresh`: the account, then (signed in) the one file, the
    /// browser and Safe.
    pub(crate) fn refresh(&self) -> Task<Message> {
        let google = if self.pane == Pane::Google {
            self.google_read()
        } else {
            Task::none()
        };
        Task::batch([self.ask(Cmd::CloudStatus, Ask::Cloud), google])
    }

    /// The page's toast (Toasts.svelte): one at a time (a new one replaces
    /// the last), the tone's glyph, always a close button; 5 s, or `secs`.
    pub(crate) fn say(&mut self, message: impl Into<String>, tone: Say, secs: Option<u64>) {
        use ewe::theme::Tone as T;
        let (glyph, t) = match tone {
            Say::Info => ("info", T::Neutral),
            Say::Success => ("circle-check", T::Success),
            Say::Warning => ("triangle-alert", T::Warning),
            Say::Danger => ("circle-alert", T::Danger),
        };
        let mut b = toast(message.into()).icon(glyph).tone(t).close_button(true);
        if let Some(s) = secs {
            b = b.timeout(Duration::from_secs(s));
        }
        self.toasts.push(b);
    }

    fn toast(&mut self, message: impl Into<String>, tone: model::Tone) {
        let say = match tone {
            model::Tone::Muted => Say::Info,
            model::Tone::Warning => Say::Warning,
            model::Tone::Danger => Say::Danger,
        };
        self.say(message, say, None);
    }

    fn toast_ok(&mut self, message: impl Into<String>) {
        self.say(message, Say::Success, None);
    }

    /// Answers that change what the views read come here.
    fn answered(&mut self, core: &Core, ask: Ask, answer: Answer) -> Task<Message> {
        match ask {
            Ask::Cloud => {
                let c: Cloud = match &answer {
                    Ok(v) => model::read(v),
                    Err(e) => Cloud {
                        error: e.clone(),
                        ..Cloud::default()
                    },
                };
                let signed_in = c.signed_in;
                self.cloud = Some(c);
                let mut tasks = Vec::new();
                if signed_in {
                    tasks.push(self.ask(Cmd::SyncStatus, Ask::Sync));
                    tasks.push(self.ask(Cmd::BrowserStatus, Ask::Browser));
                    tasks.push(self.ask(Cmd::SafeStatus, Ask::Safe));
                    if self.avatar.is_none() && !self.avatar_asked {
                        self.avatar_asked = true;
                        tasks.push(self.ask(Cmd::CloudAvatar, Ask::Avatar));
                    }
                    if self.pane == Pane::Machines && !self.machines_loaded {
                        tasks.push(self.load_machines());
                    }
                } else {
                    self.sync = Value::Null;
                    self.avatar = None;
                    self.avatar_asked = false;
                }
                self.renav();
                Task::batch(tasks)
            }
            Ask::Sync => {
                self.sync = answer.unwrap_or_else(|e| json!({ "ok": false, "error": e }));
                self.renav();
                self.overview_asks()
            }
            Ask::Browser => {
                self.browser = answer.ok().map(|v| model::read(&v));
                self.renav();
                Task::none()
            }
            Ask::Safe => {
                self.safe = answer.ok().map(|v| model::read(&v));
                Task::none()
            }
            Ask::Folders => {
                if let Ok(v) = answer {
                    self.folders = Some(model::read(&v));
                    self.renav();
                }
                self.overview_asks()
            }
            Ask::Avatar => match answer {
                Ok(v) if v["ok"].as_bool() == Some(true) => {
                    let url = v["path"].as_str().unwrap_or("").to_string();
                    ewe::desktop::blocking(move || avatar::decode(&url)).map(Message::Avatar)
                }
                _ => Task::none(),
            },
            Ask::Machines => {
                self.machines_loading = false;
                match answer {
                    Ok(v) => {
                        self.machines = model::read(&v);
                        model::sort_machines(&mut self.machines, &self.me);
                        self.machines_loaded = true;
                    }
                    Err(e) if e != "not-signed-in" => self.toast(e, model::Tone::Danger),
                    Err(_) => {}
                }
                Task::none()
            }
            Ask::Me => {
                if let Ok(v) = answer {
                    self.me = model::read(&v);
                    model::sort_machines(&mut self.machines, &self.me);
                }
                Task::none()
            }
            Ask::SyncNow => {
                self.busy = Busy::Idle;
                match answer {
                    Ok(r) if r["ok"].as_bool() == Some(true) => {
                        let changed = r["changed"].as_array().is_some_and(|a| !a.is_empty());
                        self.toast_ok(if changed {
                            "Synced. Changes from your other computers are here."
                        } else {
                            "Everything is up to date"
                        });
                    }
                    Ok(r)
                        if matches!(
                            r["error"].as_str(),
                            Some("remote-newer" | "remote-exists")
                        ) =>
                    {
                        // the decision (whose settings to keep) lives on Settings & apps
                        let msg = if r["error"] == "remote-exists" {
                            "Your account already has settings. Choose which ones this computer keeps."
                        } else if r["remote_is_this_machine"].as_bool() == Some(true) {
                            "Your account has a different copy of these settings. Choose which one to keep."
                        } else {
                            "Two computers changed your settings. Choose which ones to keep."
                        };
                        self.toast(msg, model::Tone::Warning);
                        let enter = self.go(Pane::Machine);
                        return Task::batch([enter, self.refresh()]);
                    }
                    Ok(r) => {
                        let m = r["message"]
                            .as_str()
                            .or(r["error"].as_str())
                            .unwrap_or("Couldn’t sync. Try again.");
                        self.toast(m.to_string(), model::Tone::Danger);
                    }
                    Err(e) => self.toast(e, model::Tone::Danger),
                }
                self.refresh()
            }
            Ask::ConfSet { what, on } => {
                match answer {
                    Ok(_) => self.toast(
                        format!(
                            "**{what}** {}",
                            if on {
                                "syncs on this computer"
                            } else {
                                "stays on this computer"
                            }
                        ),
                        model::Tone::Muted,
                    ),
                    Err(e) => self.toast(e, model::Tone::Danger),
                }
                self.refresh()
            }
            Ask::Retry(name) => {
                match answer {
                    Ok(r) if r["ok"].as_bool() == Some(true) => {
                        self.toast_ok(format!("**{name}** synced"))
                    }
                    Ok(_) => {}
                    Err(e) => {
                        let why = model::folder_error(&e).reason;
                        self.say(
                            format!("Couldn’t sync **{name}**: {why}"),
                            Say::Danger,
                            Some(8),
                        );
                    }
                }
                self.refresh()
            }
            Ask::Preview(stamp) => {
                self.preview = answer.ok().map(|v| model::read(&v));
                self.preview_asked = stamp;
                Task::none()
            }
            Ask::Restore => {
                self.busy = Busy::Idle;
                match answer {
                    Ok(r) if r["ok"].as_bool() == Some(true) => {
                        let n = |k: &str| r[k].as_u64().unwrap_or(0);
                        let mut bits = Vec::new();
                        if n("plugins") > 0 {
                            let p = n("plugins");
                            bits.push(format!(
                                "{p} plugin{} back",
                                if p == 1 { " is" } else { "s are" }
                            ));
                        }
                        if n("apps") > 0 {
                            let a = n("apps");
                            bits.push(format!(
                                "{a} app{} wait in Komble",
                                if a == 1 { "" } else { "s" }
                            ));
                        }
                        if n("folders") > 0 {
                            bits.push("your folders are coming down".into());
                        }
                        let said = if bits.len() > 2 {
                            let last = bits.pop().unwrap_or_default();
                            format!("{}, and {last}", bits.join(", "))
                        } else {
                            bits.join(", and ")
                        };
                        let text = if said.is_empty() {
                            "Welcome back.".to_string()
                        } else {
                            format!("Welcome back. {said}.")
                        };
                        self.say(text, Say::Success, Some(9));
                    }
                    Ok(r) => {
                        let m = ["message", "error", "apply_stderr"]
                            .iter()
                            .find_map(|k| r[*k].as_str().filter(|s| !s.is_empty()))
                            .unwrap_or("Couldn’t bring everything back. Try again.");
                        self.toast(m.to_string(), model::Tone::Danger);
                    }
                    Err(e) => self.toast(e, model::Tone::Danger),
                }
                self.preview = None;
                self.refresh()
            }
            Ask::Suggest => {
                let items: Vec<Suggestion> = answer
                    .ok()
                    .and_then(|v| serde_json::from_value(v["items"].clone()).ok())
                    .unwrap_or_default();
                // Documents and Desktop are what people mean by "my files"
                self.suggestions = items
                    .into_iter()
                    .map(|mut s| {
                        s.picked = s.kind == "documents" || s.kind == "desktop";
                        s
                    })
                    .collect();
                let asks: Vec<Task<Message>> = self
                    .suggestions
                    .iter()
                    .map(|s| self.ask(Cmd::FolderSize(s.local.clone()), Ask::Size(s.local.clone())))
                    .collect();
                Task::batch(asks)
            }
            Ask::Size(local) => {
                if let Ok(v) = answer
                    && let Some(s) = self.suggestions.iter_mut().find(|s| s.local == local)
                {
                    s.size = Some((
                        v["bytes"].as_f64().unwrap_or(0.0),
                        v["more"].as_bool().unwrap_or(false),
                    ));
                }
                Task::none()
            }
            Ask::StartSyncing(added) => {
                self.busy = Busy::Idle;
                match answer {
                    Ok(v) => {
                        // the page: the folders first (when any were picked),
                        // then Sync now, then the toast
                        let then_sync = if added.is_empty() {
                            Task::none()
                        } else {
                            self.folders = Some(model::read(&v));
                            self.renav();
                            self.ask(Cmd::SyncEverything, Ask::Quiet)
                        };
                        let text = if added.is_empty() {
                            "Your settings are backed up".to_string()
                        } else {
                            let verb = if added.len() == 1 { "is" } else { "are" };
                            format!("{} {verb} now in your account", added.join(", "))
                        };
                        self.toast_ok(text);
                        self.prefs.start_dismissed = true;
                        Task::batch([then_sync, self.save_prefs(), self.refresh()])
                    }
                    Err(e) => {
                        self.say(e, Say::Danger, Some(8));
                        self.refresh()
                    }
                }
            }
            Ask::BackUp => {
                self.busy = Busy::Idle;
                match answer {
                    Ok(r) if r["ok"].as_bool() == Some(true) => {
                        self.toast_ok("This computer’s settings are backed up")
                    }
                    Ok(r)
                        if matches!(
                            r["error"].as_str(),
                            Some("remote-newer" | "remote-exists")
                        ) =>
                    {
                        self.toast(
                            "Your account already has settings. Choose which ones this computer keeps.",
                            model::Tone::Warning,
                        );
                        let enter = self.go(Pane::Machine);
                        return Task::batch([enter, self.refresh()]);
                    }
                    Ok(r) => {
                        let m = r["message"]
                            .as_str()
                            .or(r["error"].as_str())
                            .unwrap_or("Couldn’t back up. Try again.");
                        self.toast(m.to_string(), model::Tone::Danger);
                    }
                    Err(e) => self.toast(e, model::Tone::Danger),
                }
                self.load_machines()
            }
            Ask::OpenSafe => {
                if let Err(e) = answer {
                    self.toast(e, model::Tone::Danger);
                }
                Task::none()
            }
            Ask::Quiet => {
                let _ = core;
                Task::none()
            }
            Ask::Machine(a) => self.machine_answered(a, answer),
            Ask::Account(a) => self.account_answered(a, answer),
            Ask::Mail(a) => self.mail_answered(a, answer),
            Ask::Google(a) => self.google_answered(a, answer),
        }
    }

    /// Overview's own reads once the one file is known: the restore preview
    /// on a new computer, the suggested folders on the first.
    fn overview_asks(&mut self) -> Task<Message> {
        let mut tasks = Vec::new();
        if model::is_new_machine(self.cloud.as_ref(), &self.sync) {
            let stamp = self.sync["remote_modified"]
                .as_str()
                .unwrap_or("")
                .to_string();
            if self.preview_asked != stamp || self.preview.is_none() {
                self.preview_asked = stamp.clone();
                tasks.push(self.ask(Cmd::RestorePreview, Ask::Preview(stamp)));
            }
        }
        if model::is_first_machine(self.cloud.as_ref(), &self.sync, self.folders.as_ref())
            && !self.prefs.start_dismissed
            && !self.suggest_asked
        {
            self.suggest_asked = true;
            tasks.push(self.ask(Cmd::FoldersSuggest, Ask::Suggest));
        }
        Task::batch(tasks)
    }

    fn load_machines(&mut self) -> Task<Message> {
        if !self.signed_in() {
            return Task::none();
        }
        self.machines_loading = true;
        Task::batch([
            self.ask(Cmd::ThisMachine, Ask::Me),
            self.ask(Cmd::MachinesList, Ask::Machines),
        ])
    }

    /// The welcome card is up (a new computer, not dismissed for this backup).
    pub fn welcome_shown(&self) -> bool {
        model::is_new_machine(self.cloud.as_ref(), &self.sync)
            && !(self.prefs.restore_dismissed
                == self.sync["remote_modified"].as_str().unwrap_or("")
                && !self.prefs.restore_dismissed.is_empty())
    }

    fn save_prefs(&self) -> Task<Message> {
        if self.backend.as_ref().is_some_and(Backend::is_mock) {
            return Task::none();
        }
        let p = self.prefs.clone();
        ewe::desktop::blocking(move || {
            let _ = ewe::desktop::app_state().save(PREFS, &p);
        })
        .discard()
    }

    /// The window came up: read everything (the page did on mount).
    fn on_show(&mut self) -> Task<Message> {
        let was_shown = std::mem::replace(&mut self.shown, true);
        let mut tasks = vec![self.refresh(), self.ask(Cmd::FoldersList, Ask::Folders)];
        if self.pane == Pane::Machines {
            tasks.push(self.load_machines());
        }
        if self.pane == Pane::Machine {
            tasks.push(self.machine_enter());
        }
        // Mail and Google start fresh when the window comes up, not on a
        // second call for the same window (`Started` and `window_opened`)
        if !was_shown {
            tasks.push(self.accounts_entered(None));
        }
        if self.pane == Pane::Folders {
            tasks.push(crate::folders::shown(self));
        }
        Task::batch(tasks)
    }

    /// Every change of pane goes through here (the rail, Ctrl+1 … 7, a second
    /// launch's `--pane`, the conflict notification, an answer that leads
    /// elsewhere): the pane left lets go of what it held for the moment
    /// ([`Self::leave`]), the pane come up reads what it shows (the page's
    /// `onMount`).
    pub(crate) fn go(&mut self, pane: Pane) -> Task<Message> {
        let was = std::mem::replace(&mut self.pane, pane);
        if was != pane {
            self.leave(was);
        }
        if pane == Pane::Machine {
            return self.machine_enter();
        }
        if pane == Pane::Folders {
            return crate::folders::shown(self);
        }
        if pane == Pane::Machines && self.signed_in() && !self.machines_loaded {
            return self.load_machines();
        }
        self.accounts_entered(Some(was))
    }

    /// The pane `was` went off screen (another pane came up, or the window
    /// closed): what its page held for the moment — a sheet, a dialog, a
    /// menu, a password half typed, Details opened — goes with it, as the
    /// page's component did when it unmounted (0.18 kept nothing of a pane it
    /// left). What is under way (a save, a sign-in) runs on and its answer
    /// still lands.
    pub(crate) fn leave(&mut self, was: Pane) {
        match was {
            Pane::Folders => crate::folders::leave(self),
            Pane::Machine => self.machine = crate::machine::Machine::default(),
            Pane::Account => self.account_leave(),
            Pane::Mail => self.mail_leave(),
            // Google clears its error when it comes up (`google_enter`)
            Pane::Google | Pane::Overview | Pane::Machines => {}
        }
    }

    /// Bring `pane` up from outside the window (a second launch, the
    /// conflict notification): through [`Self::go`] while the window is up;
    /// else only chosen, and the window's `on_show` reads it.
    fn show_pane(&mut self, pane: Pane) -> Task<Message> {
        if self.shown {
            return self.go(pane);
        }
        let was = std::mem::replace(&mut self.pane, pane);
        if was != pane {
            self.leave(was);
        }
        Task::none()
    }

    fn shot_step(&self) -> Option<ShotStep> {
        self.launch
            .shot
            .as_deref()
            .and_then(scene)
            .and_then(|(_, _, s)| s)
    }
}

/// The rail, with the counts of what needs you per pane.
pub fn nav(counts: &[(&'static str, usize, model::Tone)]) -> Vec<NavGroup<Pane>> {
    let items = Pane::ALL
        .into_iter()
        .map(|p| {
            let item = NavItem::new(p, p.label(), p.icon());
            match counts.iter().find(|(r, _, _)| *r == p.id()) {
                Some((_, n, tone)) => item.badge(n.to_string()).badge_tone(match tone {
                    model::Tone::Danger => ewe::theme::Tone::Danger,
                    _ => ewe::theme::Tone::Warning,
                }),
                None => item,
            }
        })
        .collect();
    vec![NavGroup::new(items)]
}

impl App for SyncApp {
    type Message = Message;
    // until the switch (phase 4) the libewe app lives beside the Tauri one
    const ID: &'static str = "ewe-sync-next";
    const NAME: &'static str = "ewe Sync";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    fn settings() -> Settings {
        Settings {
            // the window the Tauri app opened: 960 × 640, centred by Hyprland;
            // no minimum (a tiled window gets its tile, whatever it asks)
            size: Size::new(960.0, 640.0),
            min_size: None,
            // the process lives for the session: the bar feed and the folder
            // runner stay when the window closes
            exit_on_close: false,
            ..Settings::default()
        }
    }

    fn start_hidden(args: &Args) -> bool {
        Launch::parse(args).hidden
    }

    fn init(core: &Core) -> (Self, Task<Message>) {
        crate::trace::mark("init");
        let launch = Launch::parse(&core.args);
        if let Some(q) = launch.mock.clone() {
            // a shot or UI work: canned answers, nothing real behind them
            let mock = Backend::Mock(Arc::new(Mutex::new(Mock::new(Params::parse(&q)))));
            let mut app = SyncApp::new(Some(mock), launch);
            let mut tasks = vec![app.on_show()];
            if let Some(step) = app.shot_step() {
                tasks.push(
                    Task::perform(
                        sync_core::rt::run(tokio_sleep(Duration::from_millis(500))),
                        |_| (),
                    )
                    .map(move |_| Message::Shot(step)),
                );
            }
            return (app, Task::batch(tasks));
        }
        let app = SyncApp::new(None, launch);
        // the back end reads its state file and starts its triggers: off the
        // UI thread, then the window (if any) reads everything
        let start = Task::perform(
            sync_core::rt::run(async {
                let svc = Service::new(events::emitter());
                if let Some(pid) = crate::services::guard::other_ewe_sync() {
                    eprintln!(
                        "ewe-sync-next: ewe Sync is already running (pid {pid}); this one reads, its folder runner stays off"
                    );
                    svc.stay_passive();
                } else if !svc.start() {
                    eprintln!(
                        "ewe-sync-next: another process runs the folders; this one reads, its runner stays off"
                    );
                }
                svc
            }),
            |svc| Message::Started(Backend::Live(svc)),
        );
        let prefs = ewe::desktop::blocking(|| {
            ewe::desktop::app_state().load_or_default::<OverviewPrefs>(PREFS)
        })
        .map(Message::PrefsLoaded);
        let account = app.account_load();
        (app, Task::batch([start, prefs, account]))
    }

    fn update(&mut self, core: &Core, message: Message) -> Task<Message> {
        match message {
            Message::Started(backend) => {
                self.backend = Some(backend);
                if core.window.is_some() || !self.launch.hidden {
                    self.on_show()
                } else {
                    Task::none()
                }
            }
            Message::PrefsLoaded(p) => {
                self.prefs = p;
                Task::none()
            }
            Message::Go(pane) => self.go(pane),
            Message::Refresh => {
                if self.shown {
                    self.refresh()
                } else {
                    Task::none()
                }
            }
            Message::Answer(ask, answer) => self.answered(core, ask, answer),
            Message::Event(ev) => match ev.name {
                "folders-status" => {
                    self.folders = Some(model::read(&ev.payload));
                    self.renav();
                    Task::none()
                }
                "login-url" => {
                    self.login_url = ev.payload.as_str().unwrap_or("").to_string();
                    Task::none()
                }
                "google-consent-url" => {
                    self.consent_url = ev.payload.as_str().unwrap_or("").to_string();
                    Task::none()
                }
                // the conflict notification's "Choose which to keep"
                "show" => {
                    let pane = ev.payload["pane"]
                        .as_str()
                        .and_then(Pane::from_id)
                        .unwrap_or(self.pane);
                    let enter = self.show_pane(pane);
                    Task::batch([core.open_main_window(), enter])
                }
                _ => Task::none(),
            },
            Message::Avatar(h) => {
                self.avatar = h;
                Task::none()
            }
            // another ewe Sync keeps the folders: Sync now, Try again, Bring
            // everything back and Start syncing would run or write them
            Message::SyncNow | Message::Retry(..) | Message::BringBack | Message::StartSyncing
                if self.passive() =>
            {
                self.toast(sync_core::folders::PASSIVE, model::Tone::Warning);
                Task::none()
            }
            Message::SyncNow => {
                if self.busy != Busy::Idle {
                    return Task::none();
                }
                self.busy = Busy::Sync;
                self.ask(Cmd::SyncEverything, Ask::SyncNow)
            }
            Message::SetConf(key, on, what) => {
                self.ask(Cmd::ConfSet(key, json!(on)), Ask::ConfSet { what, on })
            }
            Message::OpenSafe => self.ask(Cmd::OpenSafe, Ask::OpenSafe),
            Message::OpenFolder(key) => {
                self.focus_folder = Some(key);
                self.go(Pane::Folders)
            }
            Message::Retry(key, name) => self.ask(Cmd::FoldersRun(key), Ask::Retry(name)),
            Message::BringBack => {
                if self.busy != Busy::Idle {
                    return Task::none();
                }
                self.busy = Busy::Restore;
                self.ask(Cmd::RestoreEverything, Ask::Restore)
            }
            Message::NotNow => {
                self.prefs.restore_dismissed = self.sync["remote_modified"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                self.save_prefs()
            }
            Message::Pick(local, on) => {
                if let Some(s) = self.suggestions.iter_mut().find(|s| s.local == local) {
                    s.picked = on;
                }
                Task::none()
            }
            Message::StartSyncing => {
                // the list is read first: pairs built from none would drop
                // every folder the account has
                if self.busy != Busy::Idle || self.folders.is_none() {
                    return Task::none();
                }
                self.busy = Busy::Folders;
                let mut pairs: Vec<Pair> = self
                    .folders
                    .as_ref()
                    .map(|f| f.pairs.iter().filter_map(|p| p.pair.clone()).collect())
                    .unwrap_or_default();
                let add: Vec<Pair> = self
                    .suggestions
                    .iter()
                    .filter(|s| s.picked)
                    .map(|s| Pair {
                        remote: s.remote.clone(),
                        local: s.local.clone(),
                        mode: "two-way".into(),
                        trigger: "change".into(),
                        interval: 10,
                        exclude: s.exclude.clone(),
                        hidden: false,
                    })
                    .collect();
                let names: Vec<String> = add.iter().map(|p| p.remote.clone()).collect();
                if add.is_empty() {
                    return self.ask(Cmd::SyncEverything, Ask::StartSyncing(names));
                }
                pairs.extend(add);
                self.ask(Cmd::FoldersSet(pairs), Ask::StartSyncing(names))
            }
            Message::SkipStart => {
                self.prefs.start_dismissed = true;
                self.save_prefs()
            }
            Message::LoadMachines => self.load_machines(),
            Message::BackUp => {
                if self.busy != Busy::Idle {
                    return Task::none();
                }
                self.busy = Busy::Sync;
                self.ask(Cmd::Push(false), Ask::BackUp)
            }
            Message::Toast(event) => match self.toasts.update(event) {
                Some(m) => Task::done(m),
                None => Task::none(),
            },
            // a step before the window is up waits for it: a sheet that
            // slides in before the first frame stays off the edge
            Message::Shot(step) if core.window.is_none() => Task::perform(
                sync_core::rt::run(tokio_sleep(Duration::from_millis(250))), // ewe-lint: allow (a shot's wait, not a motion)
                move |_| Message::Shot(step),
            ),
            Message::Shot(step) => match step {
                ShotStep::SyncNow => self.update(core, Message::SyncNow),
                ShotStep::Toggle => self.update(
                    core,
                    Message::SetConf("sync.enabled", false, "Settings & apps"),
                ),
                ShotStep::Machine(s) => self.machine_shot(core, s),
                ShotStep::Account(s) => self.account_shot(core, s),
                ShotStep::Mail(s) => self.mail_shot(s),
                ShotStep::Google(s) => self.google_shot(s),
                ShotStep::Folders(s) => crate::folders::shot(self, core, s),
            },
            Message::Machine(m) => self.machine_update(m),
            Message::Account(m) => self.account_update(m),
            Message::Mail(m) => self.mail_update(m),
            Message::Google(m) => self.google_update(m),
            Message::Folders(m) => crate::folders::update(self, core, m),
        }
    }

    fn view<'a>(&'a self, core: &'a Core) -> ewe::Element<'a, Message> {
        crate::view::window(self, core)
    }

    fn title(&self) -> String {
        Self::NAME.to_string()
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            events::subscription().map(Message::Event),
            nav_shortcuts(nav_order(&self.nav), Message::Go),
            self.toasts.subscription().map(Message::Toast),
        ];
        if self.shown {
            // what the page did while it was on screen: every 30 s, and when
            // the window comes back to the front
            subs.push(ewe::iced::time::every(Duration::from_secs(30)).map(|_| Message::Refresh));
            subs.push(ewe::iced::event::listen_with(|e, _, _| match e {
                ewe::iced::Event::Window(ewe::iced::window::Event::Focused) => {
                    Some(Message::Refresh)
                }
                _ => None,
            }));
        }
        Subscription::batch(subs)
    }

    /// A second launch: its pane or folder; the runtime has raised (or opened) the window.
    fn activate(&mut self, _core: &Core, args: Args) -> Task<Message> {
        let l = Launch::parse(&args);
        if l.add_folder.is_some() {
            self.pending_add = l.add_folder;
        }
        let pane = l.pane.unwrap_or(self.pane);
        let reload = self.shown && pane == Pane::Machines && self.machines_loaded;
        let enter = self.show_pane(pane);
        if reload {
            // back in front: Computers reads the list again
            return Task::batch([enter, self.load_machines()]);
        }
        enter
    }

    fn window_opened(&mut self, _core: &Core, _window: &Window) -> Task<Message> {
        crate::trace::mark("window");
        if self.backend.is_some() {
            self.on_show()
        } else {
            Task::none()
        }
    }

    fn window_closed(&mut self, core: &Core, _window: Window) -> Task<Message> {
        if core.windows.is_empty() {
            // the window is gone, the process stays (the bar, the folders):
            // nothing to read until it comes back, and the heap the window
            // used goes back to the system. The next window starts as a new
            // page did (0.18 built a new web view): on Overview, no sheet,
            // dialog or half-typed form of the last one, no toasts.
            self.shown = false;
            let was = std::mem::replace(&mut self.pane, Pane::Overview);
            self.leave(was);
            self.toasts = Toasts::new().with_limit(1);
            crate::services::trim::later();
        }
        Task::none()
    }
}

async fn tokio_sleep(d: Duration) {
    tokio::time::sleep(d).await;
}
