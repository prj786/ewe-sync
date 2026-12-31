//! Folders (Folders.svelte, FolderForm.svelte, RemotePicker.svelte): what
//! the page kept in its own state, its handlers, and the words it computed.
//! The view is `view::folders`.
//!
//! - The list: every connected folder with its state and one ⋯ menu (open,
//!   sync now, pause, change, stop syncing), the Nextcloud app's folders with
//!   a way to move them here, conflicts and errors right under their folder.
//! - Suggested: the usual folders, one click each, and the whole account.
//! - The sheet beside the list (add / change one folder): the folder here
//!   (typed, or Choose… through the portal), the folder in the account
//!   (typed, or Browse… — a second step with its own back arrow), how they
//!   keep in step, and More options.
//! - `ewe-sync --add-folder <path>` opens the sheet filled in.
//!
//! Everything the app holds for this pane is [`State`]; it talks to the rest
//! of the app through one message, `Message::Folders(Msg)`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use ewe::app::Core;
use ewe::iced::Task;
use ewe::iced::widget::text_editor;
use serde::Deserialize;
use serde_json::Value;
use sync_core::folders::Pair;

use crate::app::{Message, Pane, Say, SyncApp};
use crate::model::{self, Busy, PairItem, Suggestion};
use crate::services::backend::{Answer, Cmd};

// ── state ───────────────────────────────────────────────────────────────────

/// The pane's own state (Folders.svelte's `$state`s).
#[derive(Default)]
pub struct State {
    /// The sheet: adding (no index) or changing a folder.
    pub editing: Option<Editing>,
    /// What the back end said when saving failed (shown in the sheet).
    pub form_error: String,
    /// Suggested folders (`folders_suggest`), and each one's size here.
    pub suggestions: Vec<Suggestion>,
    pub sizes: HashMap<String, (f64, bool)>,
    /// "Stop syncing …?": the folder's key and name.
    pub confirm_remove: Option<(String, String)>,
    /// "Let Sync take over?"
    pub confirm_takeover: bool,
    /// The takeover runs (its button says "Taking over…").
    pub taking_over: bool,
    /// Folders whose engine words are shown (Details), and whose conflicts
    /// are all listed (Show all).
    pub details: HashSet<String>,
    pub all_files: HashSet<String>,
    /// The open ⋯ menu.
    pub menu: Option<MenuFor>,
}

/// Whose ⋯ menu is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuFor {
    /// A folder Sync keeps (its key).
    Pair(String),
    /// A folder the Nextcloud app syncs (its local path).
    App(String),
}

/// The sheet's folder.
pub struct Editing {
    /// The folder being changed (its key), or None for a new one.
    pub key: Option<String>,
    /// Its name ("Change Projects").
    pub name: String,
    pub form: Form,
}

/// How a pair keeps in step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    TwoWay,
    Upload,
    Download,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::TwoWay, Mode::Upload, Mode::Download];
    pub fn id(self) -> &'static str {
        match self {
            Mode::TwoWay => "two-way",
            Mode::Upload => "upload",
            Mode::Download => "download",
        }
    }
    pub fn from_id(id: &str) -> Mode {
        match id {
            "upload" => Mode::Upload,
            "download" => Mode::Download,
            _ => Mode::TwoWay,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Mode::TwoWay => "Both ways",
            Mode::Upload => "Upload only",
            Mode::Download => "Download only",
        }
    }
    pub fn help(self) -> &'static str {
        match self {
            Mode::TwoWay => {
                "Changes on this computer and in your account meet: edit, add, rename or delete on either side."
            }
            Mode::Upload => {
                "Copies this computer’s files to your account. Nothing is ever deleted, and changes in the account stay there."
            }
            Mode::Download => {
                "Copies your account’s files here. Nothing is ever deleted, and changes here stay here."
            }
        }
    }
}

/// When a pair runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Change,
    Interval,
    Login,
}

impl Trigger {
    pub const ALL: [Trigger; 3] = [Trigger::Change, Trigger::Interval, Trigger::Login];
    pub fn id(self) -> &'static str {
        match self {
            Trigger::Change => "change",
            Trigger::Interval => "interval",
            Trigger::Login => "login",
        }
    }
    pub fn from_id(id: &str) -> Trigger {
        match id {
            "interval" => Trigger::Interval,
            "login" => Trigger::Login,
            _ => Trigger::Change,
        }
    }
}

impl std::fmt::Display for Trigger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Trigger::Change => "As soon as something changes",
            Trigger::Interval => "Every few minutes",
            Trigger::Login => "Once, when you sign in",
        })
    }
}

/// The add / change form (FolderForm.svelte).
pub struct Form {
    pub local: String,
    pub remote: String,
    pub mode: Mode,
    pub trigger: Trigger,
    /// minutes, as typed
    pub interval: String,
    pub exclude: text_editor::Content,
    pub hidden: bool,
    /// More options is open.
    pub more: bool,
    /// The account picker is the sheet's step.
    pub browsing: bool,
    /// The account folder was typed or picked: it no longer follows the
    /// local folder's name.
    pub remote_touched: bool,
    /// How big the local folder is: (bytes, files, more than that).
    pub local_size: Option<(f64, u64, bool)>,
    size_ticket: u64,
    pub picker: Picker,
}

impl Form {
    /// The form for `initial` (or a new, empty one), as FolderForm's
    /// `$effect.pre` filled it.
    pub fn new(initial: Option<&Pair>, is_new: bool) -> Form {
        let p = initial.cloned().unwrap_or_else(|| Pair {
            remote: String::new(),
            local: String::new(),
            mode: "two-way".into(),
            trigger: "change".into(),
            interval: 10,
            exclude: Vec::new(),
            hidden: false,
        });
        Form {
            remote_touched: !is_new || !p.remote.is_empty(),
            more: p.trigger != "change" || !p.exclude.is_empty() || p.hidden,
            local: p.local,
            remote: p.remote,
            mode: Mode::from_id(&p.mode),
            trigger: Trigger::from_id(&p.trigger),
            interval: p.interval.to_string(),
            exclude: text_editor::Content::with_text(&p.exclude.join("\n")),
            hidden: p.hidden,
            browsing: false,
            local_size: None,
            size_ticket: 0,
            picker: Picker::default(),
        }
    }

    /// The local folder changed: the account folder follows its name until
    /// it is typed.
    pub fn set_local(&mut self, v: String) {
        if !self.remote_touched {
            let n = last_segment(&v);
            self.remote = if n == "~" { String::new() } else { n };
        }
        self.local = v;
    }

    /// What Save sends (the old `save()`), or None while there is no local folder.
    pub fn pair(&self) -> Option<Pair> {
        let local = self.local.trim();
        if local.is_empty() {
            return None;
        }
        let exclude = self
            .exclude
            .text()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        Some(Pair {
            remote: self.remote.trim().to_string(),
            local: local.to_string(),
            mode: self.mode.id().into(),
            trigger: self.trigger.id().into(),
            interval: self
                .interval
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|n| *n > 0)
                .unwrap_or(10),
            exclude,
            hidden: self.hidden,
        })
    }
}

/// The account picker (RemotePicker.svelte): where it is, what is there.
#[derive(Default)]
pub struct Picker {
    pub path: String,
    pub loading: bool,
    /// The account's free space (the top's listing says it).
    pub free: Option<f64>,
    pub listing: Option<Listing>,
    pub error: String,
    ticket: u64,
}

/// `remote_list`: a folder in the account.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Listing {
    pub path: String,
    pub free: Option<f64>,
    pub items: Vec<RemoteItem>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct RemoteItem {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: f64,
}

/// Which copy of a conflicted file stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Mine,
    Theirs,
}

impl Keep {
    fn id(self) -> &'static str {
        match self {
            Keep::Mine => "mine",
            Keep::Theirs => "theirs",
        }
    }
}

// ── messages ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum Msg {
    /// The back end answered.
    Answer(Ask, Answer),
    /// Add folder (the page action, the empty state).
    StartAdd,
    /// Open or close a ⋯ menu.
    Menu(Option<MenuFor>),
    /// Open a folder in the file manager (a connected one, or the account).
    Open(String),
    /// Sync now / Try again: (key, name).
    SyncNow(String, String),
    /// Pause or resume on this computer (key).
    Pause(String),
    /// Sync it here: yes to a folder another computer added (key).
    Allow(String),
    /// Change… (key).
    Change(String),
    /// Stop syncing… (key): asks first.
    AskStop(String),
    Stop,
    CancelStop,
    /// A conflicted file: (key, path, which copy stays).
    Resolve(String, String, Keep),
    /// Details / Hide details (key).
    Details(String),
    /// Show all N / Show fewer (key).
    AllFiles(String),
    /// Let Sync take over…: asks first.
    AskTakeover,
    Takeover,
    CancelTakeover,
    /// A suggested folder's Add (its local path).
    QuickAdd(String),
    /// The sheet.
    Form(Field),
    /// The folder the portal's chooser returned.
    Picked(Option<PathBuf>),
    /// The local folder stopped changing: ask its size (ticket).
    SizeDue(u64),
}

/// What changes in the sheet.
#[derive(Debug, Clone)]
pub enum Field {
    Local(String),
    Remote(String),
    /// Choose… (the portal's folder chooser)
    Choose,
    /// Browse… your account (the picker step)
    Browse,
    /// The picker's back arrow (and Esc on it)
    Back,
    Mode(Mode),
    /// More options
    More,
    Trigger(Trigger),
    Interval(String),
    Exclude(text_editor::Action),
    Hidden(bool),
    Save,
    /// Cancel, the close button, Esc
    Cancel,
    /// The picker: open this folder of the account
    Go(String),
    /// The picker: use the folder it is on
    Use,
}

/// What an answer answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    List,
    Suggest,
    Size(String),
    FormSize(u64),
    /// Saving the list: the toast on success, whether the sheet saved it.
    Set {
        done: String,
        from_sheet: bool,
    },
    Run(String),
    Pause {
        name: String,
        was_paused: bool,
    },
    Allow(String),
    Resolve {
        file: String,
        keep: Keep,
    },
    Takeover,
    Open,
    Remote(u64, String),
}

/// The `--shot=` steps of this pane (what the reference recipe clicked).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// The Projects ⋯ menu.
    Menu,
    /// The page's Add folder: the empty sheet.
    Add,
    /// Documents ⋯ → Stop syncing…
    Stop,
    /// Projects' Show all N.
    AllFiles,
    /// Documents' Details.
    Details,
    /// The Nextcloud app alert's Let Sync take over.
    Takeover,
    /// Projects ⋯ → Change…
    Change,
    /// Add folder → More options.
    More,
    /// Add folder → Browse… (the account's top).
    Browse,
    /// … → Documents.
    BrowseIn,
    /// `ewe-sync --add-folder /home/sam/Work` (the devmock's `add=`).
    AddFolder,
}

fn ui(m: Msg) -> Message {
    Message::Folders(m)
}

/// Ask the back end; the answer comes back as `Msg::Answer(ask, …)`.
fn call(app: &SyncApp, cmd: Cmd, ask: Ask) -> Task<Message> {
    match &app.backend {
        Some(b) => b.call(cmd).map(move |a| ui(Msg::Answer(ask.clone(), a))),
        None => Task::none(),
    }
}

fn later(d: Duration, m: Msg) -> Task<Message> {
    Task::perform(
        sync_core::rt::run(async move { tokio::time::sleep(d).await }),
        |_| (),
    )
    .map(move |_| ui(m.clone()))
}

// ── the pane ────────────────────────────────────────────────────────────────

/// The pane came up (Folders.svelte's `onMount`): read the list and the
/// suggestions; hand over a waiting `--add-folder` and Overview's "Choose a
/// copy" / "See details".
pub fn shown(app: &mut SyncApp) -> Task<Message> {
    let mut tasks = vec![
        call(app, Cmd::FoldersList, Ask::List),
        call(app, Cmd::FoldersSuggest, Ask::Suggest),
    ];
    tasks.push(take_pending(app));
    tasks.push(take_focus(app));
    Task::batch(tasks)
}

/// The pane went off screen (`SyncApp::leave`): the sheet, the questions,
/// the menu, Details and Show all go, as Folders.svelte's state did when it
/// unmounted. The suggestions and their sizes stay (they are read again when
/// the pane comes back); a takeover under way keeps its button's words.
pub fn leave(app: &mut SyncApp) {
    let st = &mut app.folders_page;
    st.editing = None;
    st.form_error.clear();
    st.confirm_remove = None;
    st.confirm_takeover = false;
    st.details.clear();
    st.all_files.clear();
    st.menu = None;
}

/// Two spellings of one folder: `~` expanded, `.`, doubled and trailing
/// slashes gone. Lexical only — the UI thread does no I/O, so a folder
/// reached through a symbolic link still reads as another one (the back
/// end's layout check refuses the overlap when it is saved).
pub fn same_folder(a: &str, b: &str) -> bool {
    let norm = |p: &str| -> PathBuf { sync_core::folders::expand_local(p).components().collect() };
    norm(a) == norm(b)
}

/// `ewe-sync --add-folder <path>`: the sheet, filled in — once the list is
/// known (a folder already in the account says so instead).
pub fn take_pending(app: &mut SyncApp) -> Task<Message> {
    if app.pane != Pane::Folders || app.folders.is_none() {
        return Task::none();
    }
    let Some(p) = app.pending_add.take() else {
        return Task::none();
    };
    let local = tilde_path(&p);
    let name = last_segment(&local);
    if items(app)
        .iter()
        .any(|it| same_folder(&it.local_effective, &p))
    {
        app.say(
            format!("**{name}** is already in your account"),
            Say::Info,
            None,
        );
        return Task::none();
    }
    let pair = Pair {
        remote: name,
        local,
        mode: "two-way".into(),
        trigger: "change".into(),
        interval: 10,
        exclude: Vec::new(),
        hidden: false,
    };
    open_sheet(app, None, String::new(), Some(&pair))
}

/// Overview → this folder's alert: its details open, the keyboard on its
/// first choice, scrolled into view.
fn take_focus(app: &mut SyncApp) -> Task<Message> {
    if app.pane != Pane::Folders {
        return Task::none();
    }
    let Some(key) = app.focus_folder.take() else {
        return Task::none();
    };
    app.folders_page.details.insert(key.clone());
    ewe::focus::to(attach_id(&key))
}

/// The id of the first button under a folder (Overview's alerts focus it).
pub fn attach_id(key: &str) -> ewe::iced::widget::Id {
    ewe::iced::widget::Id::from(format!("folder-attach-{key}"))
}

/// The id of a ⋯ button (its menu opens under it).
pub fn menu_id(of: &MenuFor) -> ewe::iced::widget::Id {
    ewe::iced::widget::Id::from(match of {
        MenuFor::Pair(k) => format!("folder-menu-{k}"),
        MenuFor::App(l) => format!("folder-app-menu-{l}"),
    })
}

pub fn items(app: &SyncApp) -> &[PairItem] {
    app.folders
        .as_ref()
        .map(|f| f.pairs.as_slice())
        .unwrap_or_default()
}

fn pairs(app: &SyncApp) -> Vec<Pair> {
    items(app).iter().filter_map(|it| it.pair.clone()).collect()
}

fn busy(app: &SyncApp) -> bool {
    app.busy != Busy::Idle
}

/// What changes the folders or runs them: refused (and said) while another
/// Sync keeps them — the view has these off already; a key or a scene
/// still lands here.
fn writes(msg: &Msg) -> bool {
    matches!(
        msg,
        Msg::StartAdd
            | Msg::SyncNow(..)
            | Msg::Pause(_)
            | Msg::Allow(_)
            | Msg::Change(_)
            | Msg::AskStop(_)
            | Msg::Stop
            | Msg::Resolve(..)
            | Msg::AskTakeover
            | Msg::Takeover
            | Msg::QuickAdd(_)
            | Msg::Form(Field::Save)
    )
}

fn open_sheet(
    app: &mut SyncApp,
    key: Option<String>,
    name: String,
    pair: Option<&Pair>,
) -> Task<Message> {
    let mut form = Form::new(pair, key.is_none());
    form.size_ticket = 1;
    let ask = if form.local.trim().is_empty() {
        Task::none()
    } else {
        later(Duration::from_millis(400), Msg::SizeDue(1))
    };
    app.folders_page.editing = Some(Editing { key, name, form });
    app.folders_page.form_error.clear();
    ask
}

/// Save the whole list (the old `savePairs`): one thing at a time.
fn save_pairs(
    app: &mut SyncApp,
    pairs: Vec<Pair>,
    done: String,
    from_sheet: bool,
) -> Task<Message> {
    // the list is the whole list: built from one not read yet, it would
    // drop every folder the account has (`[] + new`)
    if busy(app) || app.folders.is_none() {
        return Task::none();
    }
    app.busy = Busy::Folders;
    call(app, Cmd::FoldersSet(pairs), Ask::Set { done, from_sheet })
}

fn go_remote(app: &mut SyncApp, path: String) -> Task<Message> {
    let Some(e) = app.folders_page.editing.as_mut() else {
        return Task::none();
    };
    let p = &mut e.form.picker;
    p.loading = true;
    p.error.clear();
    p.ticket += 1;
    let t = p.ticket;
    call(app, Cmd::RemoteList(path.clone()), Ask::Remote(t, path))
}

/// What a change answers while the Sync from before the update still
/// keeps the folders (`services::guard`).
pub const UPDATING: &str =
    "Sync was updated. Log out and back in to finish, then change your folders.";

pub fn update(app: &mut SyncApp, core: &Core, msg: Msg) -> Task<Message> {
    let _ = core;
    if app.passive() && writes(&msg) {
        let why = if crate::services::guard::older_running() {
            UPDATING
        } else {
            sync_core::folders::PASSIVE
        };
        app.say(why, Say::Warning, None);
        return Task::none();
    }
    match msg {
        Msg::Answer(ask, answer) => answered(app, ask, answer),
        Msg::StartAdd => {
            if busy(app)
                || app
                    .folders_page
                    .editing
                    .as_ref()
                    .is_some_and(|e| e.key.is_none())
            {
                return Task::none();
            }
            open_sheet(app, None, String::new(), None)
        }
        Msg::Menu(m) => {
            app.folders_page.menu = m;
            Task::none()
        }
        Msg::Open(path) => call(app, Cmd::FolderOpen(path), Ask::Open),
        Msg::SyncNow(key, name) => call(app, Cmd::FoldersRun(key), Ask::Run(name)),
        Msg::Pause(key) => {
            let Some(it) = items(app).iter().find(|it| it.key == key) else {
                return Task::none();
            };
            let ask = Ask::Pause {
                name: it.name.clone(),
                was_paused: it.paused,
            };
            let paused = !it.paused;
            call(app, Cmd::FoldersPause(key, paused), ask)
        }
        Msg::Allow(key) => {
            let Some(it) = items(app).iter().find(|it| it.key == key) else {
                return Task::none();
            };
            // the yes is for the path on screen, not for what the list says later
            let (name, local) = (it.name.clone(), it.local_effective.clone());
            if busy(app) {
                return Task::none();
            }
            app.busy = Busy::Folders;
            call(app, Cmd::FoldersAllow(key, local), Ask::Allow(name))
        }
        Msg::Change(key) => {
            let Some(it) = items(app).iter().find(|it| it.key == key) else {
                return Task::none();
            };
            let (name, pair) = (it.name.clone(), it.pair.clone());
            open_sheet(app, Some(key), name, pair.as_ref())
        }
        Msg::AskStop(key) => {
            if let Some(it) = items(app).iter().find(|it| it.key == key) {
                app.folders_page.confirm_remove = Some((key, it.name.clone()));
            }
            Task::none()
        }
        Msg::CancelStop => {
            app.folders_page.confirm_remove = None;
            Task::none()
        }
        Msg::Stop => {
            let Some((key, name)) = app.folders_page.confirm_remove.take() else {
                return Task::none();
            };
            if app
                .folders_page
                .editing
                .as_ref()
                .is_some_and(|e| e.key.as_deref() == Some(key.as_str()))
            {
                app.folders_page.editing = None;
            }
            let rest = items(app)
                .iter()
                .filter(|it| it.key != key)
                .filter_map(|it| it.pair.clone())
                .collect();
            save_pairs(
                app,
                rest,
                format!("**{name}** stopped syncing. Its files stay where they are."),
                false,
            )
        }
        Msg::Resolve(key, path, keep) => {
            let file = conflict_info(&path).file;
            call(
                app,
                Cmd::FoldersResolve(key, path, keep.id().into()),
                Ask::Resolve { file, keep },
            )
        }
        Msg::Details(key) => {
            toggle(&mut app.folders_page.details, key);
            Task::none()
        }
        Msg::AllFiles(key) => {
            toggle(&mut app.folders_page.all_files, key);
            Task::none()
        }
        Msg::AskTakeover => {
            if !busy(app) {
                app.folders_page.confirm_takeover = true;
            }
            Task::none()
        }
        Msg::CancelTakeover => {
            app.folders_page.confirm_takeover = false;
            Task::none()
        }
        Msg::Takeover => {
            app.folders_page.confirm_takeover = false;
            if busy(app) {
                return Task::none();
            }
            app.busy = Busy::Folders;
            app.folders_page.taking_over = true;
            call(app, Cmd::FoldersTakeover, Ask::Takeover)
        }
        Msg::QuickAdd(local) => {
            if busy(app) {
                return Task::none();
            }
            let Some(s) = app
                .folders_page
                .suggestions
                .iter()
                .find(|s| s.local == local)
                .cloned()
            else {
                return Task::none();
            };
            let mut all = pairs(app);
            all.push(Pair {
                remote: s.remote,
                local: s.local,
                mode: "two-way".into(),
                trigger: "change".into(),
                interval: 10,
                exclude: s.exclude,
                hidden: false,
            });
            save_pairs(
                app,
                all,
                format!("**{}** now syncs with your account", s.name),
                false,
            )
        }
        Msg::Form(f) => form(app, f),
        Msg::Picked(Some(path)) => {
            let shown = tilde_path(&path.to_string_lossy());
            form(app, Field::Local(shown))
        }
        Msg::Picked(None) => Task::none(),
        Msg::SizeDue(t) => {
            let Some(e) = app.folders_page.editing.as_ref() else {
                return Task::none();
            };
            let l = e.form.local.trim().to_string();
            if t != e.form.size_ticket || l.is_empty() || l.contains("..") {
                return Task::none();
            }
            call(app, Cmd::FolderSize(l), Ask::FormSize(t))
        }
    }
}

fn toggle(set: &mut HashSet<String>, key: String) {
    if !set.remove(&key) {
        set.insert(key);
    }
}

fn form(app: &mut SyncApp, f: Field) -> Task<Message> {
    let is_mock = app.backend.as_ref().is_some_and(|b| b.is_mock());
    let busy = busy(app);
    // what needs the whole app (the list, the back end) first
    match f {
        Field::Cancel => {
            app.folders_page.editing = None;
            app.folders_page.form_error.clear();
            return Task::none();
        }
        Field::Go(path) => return go_remote(app, path),
        Field::Save => return save_form(app, busy),
        _ => {}
    }
    let Some(e) = app.folders_page.editing.as_mut() else {
        return Task::none();
    };
    let form = &mut e.form;
    match f {
        Field::Local(v) => {
            form.set_local(v);
            form.local_size = None;
            form.size_ticket += 1;
            later(Duration::from_millis(400), Msg::SizeDue(form.size_ticket))
        }
        Field::Remote(v) => {
            form.remote_touched = true;
            form.remote = v;
            Task::none()
        }
        Field::Choose => {
            if is_mock {
                // the devmock's answer: no portal behind a shot
                return Task::done(ui(Msg::Picked(Some(PathBuf::from("/home/sam/Work")))));
            }
            let mut req = ewe::dialog::OpenRequest::new("Choose a folder to keep in your account");
            if form.local.starts_with('/') {
                req = req.folder(form.local.clone());
            }
            ewe::dialog::open_folder(req).map(|p| ui(Msg::Picked(p)))
        }
        Field::Browse => {
            form.browsing = true;
            form.picker = Picker::default();
            let start = form.remote.trim_matches('/').to_string();
            go_remote(app, start)
        }
        Field::Back => {
            form.browsing = false;
            Task::none()
        }
        Field::Mode(m) => {
            form.mode = m;
            Task::none()
        }
        Field::More => {
            form.more = !form.more;
            Task::none()
        }
        Field::Trigger(t) => {
            form.trigger = t;
            Task::none()
        }
        Field::Interval(v) => {
            form.interval = v.chars().filter(char::is_ascii_digit).take(4).collect();
            Task::none()
        }
        Field::Exclude(a) => {
            form.exclude.perform(a);
            Task::none()
        }
        Field::Hidden(v) => {
            form.hidden = v;
            Task::none()
        }
        Field::Use => {
            if !form.picker.loading {
                form.remote = form.picker.path.clone();
                form.remote_touched = true;
                form.browsing = false;
            }
            Task::none()
        }
        Field::Cancel | Field::Go(_) | Field::Save => Task::none(),
    }
}

/// Start syncing / Save: the list with this folder added or changed.
fn save_form(app: &mut SyncApp, busy: bool) -> Task<Message> {
    let Some(e) = app.folders_page.editing.as_ref() else {
        return Task::none();
    };
    if busy {
        return Task::none();
    }
    let Some(pair) = e.form.pair() else {
        return Task::none();
    };
    let at = e
        .key
        .as_deref()
        .and_then(|k| items(app).iter().position(|it| it.key == k));
    let name = last_segment(&pair.local);
    let mut all = pairs(app);
    let done = match at {
        Some(i) if i < all.len() => {
            all[i] = pair;
            format!("Saved **{name}**")
        }
        _ => {
            all.push(pair);
            format!("**{name}** now syncs with your account")
        }
    };
    save_pairs(app, all, done, true)
}

fn answered(app: &mut SyncApp, ask: Ask, answer: Answer) -> Task<Message> {
    match ask {
        Ask::List => {
            if let Ok(v) = answer {
                app.folders = Some(model::read(&v));
                app.renav();
            }
            take_pending(app)
        }
        Ask::Suggest => {
            let items: Vec<Suggestion> = answer
                .ok()
                .and_then(|v| serde_json::from_value(v["items"].clone()).ok())
                .unwrap_or_default();
            let asks: Vec<Task<Message>> = items
                .iter()
                .filter(|s| !app.folders_page.sizes.contains_key(&s.local))
                .map(|s| {
                    call(
                        app,
                        Cmd::FolderSize(s.local.clone()),
                        Ask::Size(s.local.clone()),
                    )
                })
                .collect();
            app.folders_page.suggestions = items;
            Task::batch(asks)
        }
        Ask::Size(local) => {
            if let Ok(v) = answer {
                let z = (
                    v["bytes"].as_f64().unwrap_or(0.0),
                    v["more"].as_bool().unwrap_or(false),
                );
                app.folders_page.sizes.insert(local, z);
            }
            Task::none()
        }
        Ask::FormSize(t) => {
            if let (Ok(v), Some(e)) = (answer, app.folders_page.editing.as_mut())
                && e.form.size_ticket == t
            {
                e.form.local_size = Some((
                    v["bytes"].as_f64().unwrap_or(0.0),
                    v["files"].as_u64().unwrap_or(0),
                    v["more"].as_bool().unwrap_or(false),
                ));
            }
            Task::none()
        }
        Ask::Set { done, from_sheet } => {
            app.busy = Busy::Idle;
            match answer {
                Ok(v) => {
                    app.folders = Some(model::read(&v));
                    app.renav();
                    app.folders_page.form_error.clear();
                    app.say(done, Say::Success, None);
                    if from_sheet {
                        app.folders_page.editing = None;
                    }
                    call(app, Cmd::FoldersSuggest, Ask::Suggest)
                }
                Err(e) => {
                    if app.folders_page.editing.is_none() {
                        app.say(e.clone(), Say::Danger, Some(8));
                    }
                    app.folders_page.form_error = e;
                    Task::none()
                }
            }
        }
        Ask::Run(name) => {
            match answer {
                Ok(r) if r["ok"].as_bool() == Some(true) => {
                    app.say(format!("**{name}** synced"), Say::Success, None)
                }
                Ok(_) => {}
                Err(e) => {
                    let why = model::folder_error(&e).reason;
                    app.say(
                        format!("Couldn’t sync **{name}**: {why}"),
                        Say::Danger,
                        Some(8),
                    );
                }
            }
            Task::none()
        }
        Ask::Pause { name, was_paused } => {
            match answer {
                Ok(v) => {
                    app.folders = Some(model::read(&v));
                    app.renav();
                    let words = if was_paused {
                        format!("**{name}** syncs again")
                    } else {
                        format!("**{name}** is paused on this computer")
                    };
                    app.say(words, Say::Info, None);
                }
                Err(e) => app.say(e, Say::Danger, None),
            }
            Task::none()
        }
        Ask::Allow(name) => {
            app.busy = Busy::Idle;
            match answer {
                Ok(v) => {
                    app.folders = Some(model::read(&v));
                    app.renav();
                    app.say(
                        format!("**{name}** now syncs on this computer"),
                        Say::Success,
                        None,
                    );
                }
                Err(e) => app.say(e, Say::Danger, Some(8)),
            }
            Task::none()
        }
        Ask::Resolve { file, keep } => {
            match answer {
                Ok(v) => {
                    app.folders = Some(model::read(&v));
                    app.renav();
                    let words = match keep {
                        Keep::Mine => {
                            format!("Kept this computer’s **{file}**. It goes up on the next sync.")
                        }
                        Keep::Theirs => format!("Kept the account’s **{file}**"),
                    };
                    app.say(words, Say::Success, None);
                }
                Err(e) => app.say(e, Say::Danger, Some(8)),
            }
            Task::none()
        }
        Ask::Takeover => {
            app.busy = Busy::Idle;
            app.folders_page.taking_over = false;
            match answer {
                Ok(v) => {
                    app.folders = Some(model::read(&v));
                    app.renav();
                    app.say(
                        "Sync keeps these folders in step now. The Nextcloud app is closed and won’t start at login.",
                        Say::Success,
                        Some(9),
                    );
                }
                Err(e) => app.say(e, Say::Danger, Some(9)),
            }
            Task::none()
        }
        Ask::Open => {
            if let Err(e) = answer {
                app.say(e, Say::Danger, None);
            }
            Task::none()
        }
        Ask::Remote(t, asked) => {
            let Some(e) = app.folders_page.editing.as_mut() else {
                return Task::none();
            };
            let p = &mut e.form.picker;
            if p.ticket != t {
                return Task::none();
            }
            p.loading = false;
            match answer {
                Ok(v) => {
                    let l: Listing = model::read(&v);
                    p.path = l.path.clone();
                    if l.free.is_some() {
                        p.free = l.free;
                    }
                    p.listing = Some(l);
                    Task::none()
                }
                Err(err) => {
                    // a folder that is not there yet: show its parent
                    let retry = err.contains("isn’t in your account") && !asked.is_empty();
                    p.error = err;
                    if retry {
                        return go_remote(app, parent(&asked));
                    }
                    Task::none()
                }
            }
        }
    }
}

/// The pane in a mock state with its own reads done (the suggestions and
/// their sizes): tests and previews, no task runs.
pub fn demo(query: &str) -> SyncApp {
    use crate::services::mock::{Mock, Params};
    let mut app = SyncApp::demo(query, Pane::Folders);
    let mut mock = Mock::new(Params::parse(query));
    let items: Vec<Suggestion> = mock
        .answer(&Cmd::FoldersSuggest)
        .and_then(Result::ok)
        .and_then(|v| serde_json::from_value(v["items"].clone()).ok())
        .unwrap_or_default();
    for sg in &items {
        if let Some(Ok(v)) = mock.answer(&Cmd::FolderSize(sg.local.clone())) {
            let z = (
                v["bytes"].as_f64().unwrap_or(0.0),
                v["more"].as_bool().unwrap_or(false),
            );
            app.folders_page.sizes.insert(sg.local.clone(), z);
        }
    }
    app.folders_page.suggestions = items;
    app
}

/// A `--shot=` step: what the reference recipe clicked, as messages.
pub fn shot(app: &mut SyncApp, core: &Core, s: Shot) -> Task<Message> {
    let first_key = |app: &SyncApp, name: &str| {
        items(app)
            .iter()
            .find(|it| it.name == name)
            .map(|it| it.key.clone())
            .unwrap_or_default()
    };
    let run = |app: &mut SyncApp, m: Msg| update(app, core, m);
    match s {
        Shot::Menu => {
            let k = first_key(app, "Projects");
            run(app, Msg::Menu(Some(MenuFor::Pair(k))))
        }
        Shot::Add => run(app, Msg::StartAdd),
        Shot::Stop => {
            let k = first_key(app, "Documents");
            run(app, Msg::AskStop(k))
        }
        Shot::AllFiles => {
            let k = first_key(app, "Projects");
            run(app, Msg::AllFiles(k))
        }
        Shot::Details => {
            let k = first_key(app, "Documents");
            run(app, Msg::Details(k))
        }
        Shot::Takeover => run(app, Msg::AskTakeover),
        Shot::Change => {
            let k = first_key(app, "Projects");
            run(app, Msg::Change(k))
        }
        Shot::More => Task::batch([run(app, Msg::StartAdd), run(app, Msg::Form(Field::More))]),
        Shot::Browse => Task::batch([run(app, Msg::StartAdd), run(app, Msg::Form(Field::Browse))]),
        Shot::BrowseIn => Task::batch([
            run(app, Msg::StartAdd),
            run(app, Msg::Form(Field::Browse)),
            run(app, Msg::Form(Field::Go("Documents".into()))),
        ]),
        Shot::AddFolder => {
            app.pending_add = Some("/home/sam/Work".into());
            take_pending(app)
        }
    }
}

// ── words (stores.js and the page's own) ────────────────────────────────────

/// A path under any /home/<name> as `~/…` (stores.js `tildePath`).
pub fn tilde_path(p: &str) -> String {
    if let Some(rest) = p.strip_prefix("/home/") {
        let (user, tail) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, ""),
        };
        if !user.is_empty() {
            return format!("~{tail}");
        }
    }
    p.to_string()
}

/// A path's last part, trailing slashes dropped ("~/Work/" → "Work").
pub fn last_segment(p: &str) -> String {
    p.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_string()
}

fn parent(p: &str) -> String {
    match p.rfind('/') {
        Some(i) => p[..i].to_string(),
        None => String::new(),
    }
}

/// A conflict copy the engine left (stores.js `conflictInfo`): the original's
/// name, its folder, and when the copy was made.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    pub file: String,
    pub dir: String,
    pub when: Option<jiff::Timestamp>,
}

pub fn conflict_info(path: &str) -> Conflict {
    let (dir, name) = match path.rfind('/') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    };
    let (file, when) = parse_copy(name).unwrap_or_else(|| (name.to_string(), None));
    Conflict {
        file,
        dir: dir.to_string(),
        when,
    }
}

/// `name (conflicted copy 2026-10-31 153000).md` (nextcloudcmd) or
/// `name_conflict-20261101-120000.txt` (rclone) → ("name.md", its local time).
fn parse_copy(name: &str) -> Option<(String, Option<jiff::Timestamp>)> {
    fn num(s: &str, at: usize, n: usize) -> Option<i64> {
        let d = s.get(at..at + n)?;
        d.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| d.parse().ok())
            .flatten()
    }
    let local = |y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64| {
        jiff::tz::TimeZone::system()
            .to_timestamp(jiff::civil::datetime(
                y as i16, mo as i8, d as i8, h as i8, mi as i8, s as i8, 0,
            ))
            .ok()
    };
    const NC: &str = " (conflicted copy ";
    if let Some(i) = name.rfind(NC) {
        let r = &name[i + NC.len()..];
        let ok = r.get(4..5) == Some("-") && r.get(7..8) == Some("-") && r.get(10..11) == Some(" ");
        if let (true, Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(s)) = (
            ok,
            num(r, 0, 4),
            num(r, 5, 2),
            num(r, 8, 2),
            num(r, 11, 2),
            num(r, 13, 2),
            num(r, 15, 2),
        ) && let Some(close) = r[17..].find(')')
        {
            let after = &r[17 + close + 1..];
            return Some((format!("{}{after}", &name[..i]), local(y, mo, d, h, mi, s)));
        }
    }
    const RC: &str = "_conflict-";
    if let Some(i) = name.rfind(RC) {
        let r = &name[i + RC.len()..];
        if let (true, Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(s)) = (
            r.get(8..9) == Some("-"),
            num(r, 0, 4),
            num(r, 4, 2),
            num(r, 6, 2),
            num(r, 9, 2),
            num(r, 11, 2),
            num(r, 13, 2),
        ) {
            return Some((
                format!("{}{}", &name[..i], &r[15..]),
                local(y, mo, d, h, mi, s),
            ));
        }
    }
    None
}

/// A moment as the page wrote it, for a conflict's copy.
pub fn when_words(when: Option<jiff::Timestamp>, now: jiff::Timestamp) -> String {
    when.map(|t| model::fmt_time(&Value::from(t.as_millisecond()), now))
        .unwrap_or_default()
}

/// A folder's line under its name (Folders.svelte `subline`): where it is,
/// where it goes, how, and when it last ran.
pub fn subline(it: &PairItem, now: jiff::Timestamp) -> String {
    let (remote, mode) = it
        .pair
        .as_ref()
        .map(|p| (p.remote.trim_matches('/').to_string(), p.mode.as_str()))
        .unwrap_or_default();
    let place = if remote.is_empty() {
        "your whole account".to_string()
    } else {
        remote
    };
    let (arrow, word) = match mode {
        "upload" => ("→", " · upload only"),
        "download" => ("←", " · download only"),
        _ => ("↔", ""),
    };
    let when = if it.state == "paused" && !it.paused {
        " · auto-sync is off".to_string()
    } else if !it.running && it.last_ok && it.last_run > 0 {
        format!(" · {}", model::fmt_time(&Value::from(it.last_run), now))
    } else {
        String::new()
    };
    format!(
        "{} {arrow} {place}{word}{when}",
        tilde_path(&it.local_effective)
    )
}

/// A folder's state badge: its words and tone.
pub fn state_badge(state: &str) -> (String, ewe::theme::Tone) {
    use ewe::theme::Tone as T;
    let (w, t) = match state {
        "synced" => ("Up to date", T::Success),
        "syncing" => ("Syncing…", T::Accent),
        "pending" => ("Waiting", T::Neutral),
        "paused" => ("Paused", T::Neutral),
        "offline" => ("Offline", T::Neutral),
        "error" => ("Couldn’t sync", T::Danger),
        "conflict" => ("Needs a decision", T::Warning),
        "waiting" => ("Needs your OK", T::Warning),
        other => return (other.to_string(), T::Neutral),
    };
    (w.to_string(), t)
}

/// A suggested folder's glyph.
pub fn kind_icon(kind: &str) -> &'static str {
    match kind {
        "desktop" => "monitor",
        "documents" => "file-text",
        "pictures" => "image",
        "music" => "music",
        "videos" => "video",
        "downloads" => "download",
        _ => "folder",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_the_same_however_it_is_spelled() {
        assert!(same_folder("/home/sam/Work", "/home/sam/Work/"));
        assert!(same_folder("/home/sam//Work/./", "/home/sam/Work"));
        let home = sync_core::tools::home().join("Work");
        assert!(same_folder("~/Work", &home.display().to_string()));
        assert!(!same_folder("/home/sam/Work", "/home/sam/Work2"));
        assert!(!same_folder("/home/sam/Work", "/home/sam"));
    }

    #[test]
    fn home_paths_read_with_a_tilde() {
        assert_eq!(tilde_path("/home/sam/Work"), "~/Work");
        assert_eq!(tilde_path("/home/sam"), "~");
        assert_eq!(tilde_path("/srv/data"), "/srv/data");
        assert_eq!(last_segment("~/Work/"), "Work");
        assert_eq!(last_segment("~"), "~");
    }

    #[test]
    fn conflict_copies_name_their_original() {
        let c = conflict_info("notes/plan (conflicted copy 2026-10-31 153000).md");
        assert_eq!((c.file.as_str(), c.dir.as_str()), ("plan.md", "notes"));
        let t = c.when.expect("a time");
        let z = jiff::tz::TimeZone::system().to_datetime(t);
        assert_eq!((z.month(), z.day(), z.hour(), z.minute()), (10, 31, 15, 30));
        let r = conflict_info("todo_conflict-20261101-120000.txt");
        assert_eq!((r.file.as_str(), r.dir.as_str()), ("todo.txt", ""));
        assert!(r.when.is_some());
        let plain = conflict_info("a/b/c.txt");
        assert_eq!((plain.file.as_str(), plain.when), ("c.txt", None));
    }

    #[test]
    fn a_new_folder_s_account_name_follows_the_local_one() {
        let mut f = Form::new(None, true);
        f.set_local("~/Work/".into());
        assert_eq!(f.remote, "Work");
        f.set_local("~".into());
        assert_eq!(f.remote, "");
        f.remote_touched = true;
        f.set_local("~/Other".into());
        assert_eq!(f.remote, "");
        // a change keeps its account folder
        let p = Pair {
            remote: "Photos".into(),
            local: "~/Pictures".into(),
            mode: "upload".into(),
            trigger: "interval".into(),
            interval: 30,
            exclude: vec!["*.tmp".into()],
            hidden: false,
        };
        let mut f = Form::new(Some(&p), false);
        assert!(f.more && f.remote_touched);
        f.set_local("~/Pics".into());
        assert_eq!(f.remote, "Photos");
        f.interval = "0".into();
        let out = f.pair().unwrap();
        assert_eq!((out.interval, out.mode.as_str()), (10, "upload"));
        assert_eq!(out.exclude, vec!["*.tmp".to_string()]);
    }

    #[test]
    fn a_folder_s_line_says_where_and_when() {
        let now = jiff::Timestamp::now();
        let it = PairItem {
            state: "paused".into(),
            paused: true,
            local_effective: "/home/sam/Pictures".into(),
            pair: Some(Pair {
                remote: "/Photos/".into(),
                local: "~/Pictures".into(),
                mode: "upload".into(),
                trigger: "change".into(),
                interval: 10,
                exclude: vec![],
                hidden: false,
            }),
            last_ok: true,
            last_run: (now.as_second() - 120) as u64,
            ..PairItem::default()
        };
        assert_eq!(
            subline(&it, now),
            "~/Pictures → Photos · upload only · 2 min ago"
        );
        let auto_off = PairItem {
            paused: false,
            ..it.clone()
        };
        assert_eq!(
            subline(&auto_off, now),
            "~/Pictures → Photos · upload only · auto-sync is off"
        );
    }
}
