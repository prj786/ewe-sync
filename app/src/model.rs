//! What the window knows, as the back end answered it, and the pure logic the
//! Svelte page kept in `src/lib/stores.js`: the one list of problems
//! ("attention"), the counts on the rail, the state line under your name, the
//! words for a folder's or the settings' error, and the formats (sizes, "2 min
//! ago"). Every function here is a port of the store of the same name; the
//! tests pin the same answers.

use serde::Deserialize;
use serde_json::Value;
use sync_core::folders::Pair;

// ── what the back end answers ───────────────────────────────────────────────

/// `ewe-cloud status`.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Cloud {
    pub ok: bool,
    pub signed_in: bool,
    pub offline: bool,
    pub server: String,
    pub user: String,
    pub login_name: String,
    pub display_name: String,
    pub email: String,
    pub quota: Option<Quota>,
    pub keyring: bool,
    pub keyring_state: String,
    pub keyring_locked: bool,
    pub reason: String,
    pub error: String,
}

impl Cloud {
    /// The name people know: the display name, else the user.
    pub fn name(&self) -> &str {
        if self.display_name.is_empty() {
            &self.user
        } else {
            &self.display_name
        }
    }
    /// The server without its scheme and trailing slashes ("cloud.example.net").
    pub fn host(&self) -> String {
        self.server
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_string()
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Quota {
    pub used: f64,
    pub total: f64,
    pub relative: f64,
}

/// The folder runner's snapshot (`folders_list`, the `folders-status` event).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Folders {
    pub pairs: Vec<PairItem>,
    pub auto: bool,
    pub syncing: bool,
    pub conflicts: u64,
    pub errors: u64,
    pub app: AppSide,
    pub account_folder: Value,
    pub takeover: Value,
    /// which sync tools are installed: `{nextcloudcmd, rclone}`
    pub engines: Value,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PairItem {
    pub key: String,
    pub name: String,
    pub state: String,
    pub running: bool,
    pub paused: bool,
    pub offline: bool,
    pub last_run: u64,
    pub last_ok: bool,
    pub last_error: String,
    pub conflicts: Vec<String>,
    pub local_effective: String,
    pub pair: Option<Pair>,
}

/// The Nextcloud desktop app's side of the snapshot.
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppSide {
    pub running: bool,
    pub folders: Vec<AppFolder>,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppFolder {
    pub local: String,
    pub remote: String,
    pub paused: bool,
    pub name: String,
}

/// ewe Browser's sync as ewe Sync reads it (`browser_status`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Browser {
    pub installed: bool,
    pub on: bool,
    pub state: Option<String>,
    pub last_sync: Value,
    pub error: Option<String>,
}

/// ewe Safe's place and sync state (`safe_status`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Safe {
    pub installed: bool,
    pub answered: Option<bool>,
    pub set_up: bool,
    pub place: Value,
    pub state: Value,
    pub last: Value,
}

/// One computer in the account's registry (`machines_list`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub last_seen: Value,
    pub ewe_version: String,
    pub apps_count: Option<u64>,
}

/// This computer (`this_machine`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct ThisMachine {
    pub id: String,
    pub name: String,
    /// shown on Settings & apps
    pub ewe_version: String,
}

/// What a restore would bring back (`restore_preview`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Preview {
    pub exists: bool,
    pub machine: Value,
    pub modified: Value,
    pub folders: Vec<PreviewFolder>,
    pub apps: u64,
    pub browser: bool,
    pub safe: bool,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct PreviewFolder {
    pub name: String,
    pub size: Option<f64>,
}

/// A user folder worth keeping, on the first computer (`folders_suggest`).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Suggestion {
    pub kind: String,
    pub name: String,
    pub local: String,
    pub remote: String,
    pub in_account: bool,
    pub remote_size: Option<f64>,
    pub exclude: Vec<String>,
    /// filled in by `folder_size`: (bytes, more than that)
    #[serde(skip)]
    pub size: Option<(f64, bool)>,
    #[serde(skip)]
    pub picked: bool,
}

/// Read a JSON answer into a typed value; a shape we do not know is the default.
pub fn read<T: for<'de> Deserialize<'de> + Default>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap_or_default()
}

// ── the settings-sync conflict ──────────────────────────────────────────────

/// "remote-newer" | "remote-exists" | None for an `ewe-conf sync-status` reply
/// (stores.js `conflictOf`, the same function the bar's state machine uses).
pub fn conflict_of(s: &Value) -> Option<&'static str> {
    sync_core::bar::conflict_of(s)
}

fn s_str<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// A JSON value that JavaScript would call truthy (a string, a number, true).
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

// ── one place for problems ──────────────────────────────────────────────────

/// Everything that needs the person (stores.js `attention`): Overview's "Needs
/// you", the counts on the rail and the state line under your name. Each item
/// names the pane that resolves it.
#[derive(Debug, Clone, PartialEq)]
pub enum Need {
    Conflict {
        key: String,
        name: String,
        files: Vec<String>,
    },
    Error {
        key: String,
        name: String,
        raw: String,
    },
    Settings {
        conflict: &'static str,
        machine: String,
        mine: Option<bool>,
        when: String,
    },
    SettingsError {
        raw: String,
    },
    Browser {
        raw: String,
    },
}

impl Need {
    /// The pane id that resolves it.
    pub fn route(&self) -> &'static str {
        match self {
            Need::Conflict { .. } | Need::Error { .. } => "folders",
            Need::Settings { .. } | Need::SettingsError { .. } => "machine",
            Need::Browser { .. } => "overview",
        }
    }
    pub fn is_decision(&self) -> bool {
        matches!(self, Need::Conflict { .. } | Need::Settings { .. })
    }
}

pub fn attention(
    cloud: Option<&Cloud>,
    sync: &Value,
    folders: Option<&Folders>,
    browser: Option<&Browser>,
) -> Vec<Need> {
    let mut out = Vec::new();
    let Some(c) = cloud.filter(|c| c.signed_in) else {
        return out;
    };
    for p in folders.map(|f| f.pairs.as_slice()).unwrap_or_default() {
        if !p.conflicts.is_empty() {
            out.push(Need::Conflict {
                key: p.key.clone(),
                name: p.name.clone(),
                files: p.conflicts.clone(),
            });
        } else if p.state == "error" {
            out.push(Need::Error {
                key: p.key.clone(),
                name: p.name.clone(),
                raw: p.last_error.clone(),
            });
        }
    }
    if let Some(conflict) = conflict_of(sync) {
        out.push(Need::Settings {
            conflict,
            machine: s_str(sync, "remote_machine").to_string(),
            mine: sync.get("remote_is_this_machine").and_then(Value::as_bool),
            when: s_str(sync, "remote_modified").to_string(),
        });
    } else if let Some(e) = sync
        .get("error")
        .and_then(Value::as_str)
        .filter(|e| !e.is_empty())
        && e != "nothing-synced"
        && e != "not-signed-in"
        && !c.offline
    {
        out.push(Need::SettingsError { raw: e.to_string() });
    }
    if let Some(b) = browser
        && b.installed
        && b.on
        && b.state.as_deref() == Some("error")
    {
        out.push(Need::Browser {
            raw: b.error.clone().unwrap_or_default(),
        });
    }
    out
}

/// The tone of a count or a line: a decision waits (warning) or something failed (danger).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Muted,
    Warning,
    Danger,
}

/// Per pane id: how many things there need you, and the tone (stores.js `navCounts`).
pub fn nav_counts(needs: &[Need]) -> Vec<(&'static str, usize, Tone)> {
    let mut out: Vec<(&'static str, usize, Tone)> = Vec::new();
    for it in needs {
        let route = it.route();
        if route == "overview" {
            continue;
        }
        let failed = matches!(it, Need::Error { .. } | Need::SettingsError { .. });
        match out.iter_mut().find(|(r, _, _)| *r == route) {
            Some(e) => {
                e.1 += 1;
                if failed {
                    e.2 = Tone::Danger;
                }
            }
            None => out.push((route, 1, if failed { Tone::Danger } else { Tone::Warning })),
        }
    }
    out
}

/// The dot on the rail's avatar: none, away (a decision), busy (a failure), offline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    None,
    Away,
    Busy,
    Offline,
}

/// The rail's state line under your name (stores.js `statusLine`).
#[derive(Debug, Clone, PartialEq)]
pub struct StatusLine {
    pub word: String,
    pub tone: Tone,
    pub dot: Dot,
}

pub fn status_line(
    cloud: Option<&Cloud>,
    busy: Busy,
    folders: Option<&Folders>,
    needs: &[Need],
) -> StatusLine {
    let line = |w: &str, tone, dot| StatusLine {
        word: w.to_string(),
        tone,
        dot,
    };
    let Some(c) = cloud.filter(|c| c.signed_in) else {
        return line("Not signed in", Tone::Muted, Dot::Offline);
    };
    if c.offline {
        return line("Offline", Tone::Muted, Dot::Offline);
    }
    if !needs.is_empty() {
        let decide = needs.iter().all(Need::is_decision);
        let failed = needs.iter().all(|i| !i.is_decision());
        let n = needs.len();
        let word = if decide {
            format!("{n} need{} a decision", if n == 1 { "s" } else { "" })
        } else if failed {
            if n == 1 {
                "1 thing couldn’t sync".to_string()
            } else {
                format!("{n} things couldn’t sync")
            }
        } else {
            format!("{n} things need you")
        };
        let (tone, dot) = if failed {
            (Tone::Danger, Dot::Busy)
        } else {
            (Tone::Warning, Dot::Away)
        };
        return StatusLine { word, tone, dot };
    }
    let running = folders.is_some_and(|f| f.syncing || f.pairs.iter().any(|p| p.running));
    if matches!(busy, Busy::Sync | Busy::Restore) || running {
        return line("Syncing…", Tone::Muted, Dot::None);
    }
    line("Up to date", Tone::Muted, Dot::None)
}

/// What the window is doing (stores.js `busy`): one thing at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Busy {
    #[default]
    Idle,
    Sync,
    Restore,
    Folders,
    /// Account: a sign-in in flight (the page's "signin")
    SignIn,
    /// Account: signing out (the page's "logout")
    SignOut,
}

// ── plain words for what the engines say ────────────────────────────────────

/// A folder's last error in plain words (stores.js `folderError`): the reason
/// that follows "Couldn’t sync Documents: …" and what to do.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    pub kind: &'static str,
    pub reason: &'static str,
    pub hint: &'static str,
}

pub fn folder_error(raw: &str) -> Words {
    let l = raw.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| l.contains(x));
    let w = |kind, reason, hint| Words { kind, reason, hint };
    if has(&[
        "insufficient storage",
        "quota",
        " 507",
        "(507",
        "not enough space in your account",
    ]) {
        return w(
            "full",
            "your account is full",
            "Make room in your account, then try again.",
        );
    }
    if has(&["no space left on device"]) {
        return w(
            "disk",
            "this computer’s disk is full",
            "Free up some space here, then try again.",
        );
    }
    if has(&[
        "401",
        "unauthorized",
        "authentication",
        "wrong password",
        "app password",
        "not signed in",
    ]) {
        return w(
            "signin",
            "your account needs you to sign in again",
            "Sign in on the Account page, then try again.",
        );
    }
    if has(&[
        "the nextcloud app is syncing",
        "nextcloud app already syncs",
    ]) {
        return w(
            "app",
            "the Nextcloud app syncs it too",
            "Two sync apps on one folder get in each other’s way. Let ewe Sync take it over, or quit the Nextcloud app.",
        );
    }
    if has(&["can’t sync into itself", "can't sync into itself"]) {
        return w(
            "mount",
            "it’s inside your whole account",
            "Pick a folder outside it, or change this one.",
        );
    }
    if has(&["is not installed", "not found in path", "command not found"]) {
        return w(
            "tool",
            "a sync tool is missing",
            "Install it with Komble, then try again. Details name it.",
        );
    }
    if has(&[
        "host not found",
        "connection refused",
        "network is unreachable",
        "network unreachable",
        "timed out",
        "temporary failure in name resolution",
        "could not resolve",
        "no route to host",
        "can’t be reached",
    ]) {
        return w(
            "offline",
            "your server didn’t answer",
            "It syncs again when the server answers.",
        );
    }
    if has(&[
        "permission denied",
        "operation not permitted",
        "read-only file system",
    ]) {
        return w(
            "permission",
            "some files can’t be read or written here",
            "Check who owns the folder, then try again. Details name the file.",
        );
    }
    if has(&[
        "not found",
        "404",
        "doesn’t exist",
        "does not exist",
        "isn’t in your account",
    ]) {
        return w(
            "missing",
            "the folder isn’t there any more",
            "Change the folder, or stop syncing it.",
        );
    }
    w(
        "other",
        "the sync stopped with an error",
        "Try again. If it keeps failing, Details has what the sync engine said.",
    )
}

/// A settings-sync error in plain words (stores.js `settingsError`).
pub fn settings_error(raw: &str) -> (&'static str, &'static str) {
    if raw == "no-provider" {
        return (
            "this computer isn’t connected to your account yet",
            "Sign out and sign in again on the Account page to connect it.",
        );
    }
    let f = folder_error(raw);
    if f.kind != "other" && f.kind != "missing" {
        return (f.reason, f.hint);
    }
    (
        "the last try failed",
        "Try again. If it keeps failing, Details has what the server said.",
    )
}

/// A conflict copy the engine left → the original's name and its folder
/// (stores.js `conflictInfo`; the date is not needed on Overview).
pub fn conflict_file(path: &str) -> (String, String) {
    let (dir, name) = match path.rfind('/') {
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    };
    let file = match sync_core::folders::conflict_original(name) {
        Some(original) => original,
        None => name.to_string(),
    };
    (file, dir.to_string())
}

/// The opening of a raw message: one line.
pub fn first_line(raw: &str) -> String {
    raw.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .to_string()
}

// ── formats ─────────────────────────────────────────────────────────────────

/// Bytes in the units people read (stores.js `fmtBytes`): 1000-based, one
/// decimal under 10, a no-break space before the unit.
pub fn fmt_bytes(n: f64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut n = if n.is_finite() { n } else { 0.0 };
    let mut i = 0;
    while n >= 1000.0 && i < U.len() - 1 {
        n /= 1000.0;
        i += 1;
    }
    let num = if n < 10.0 && i > 0 {
        format!("{n:.1}")
    } else {
        format!("{}", n.round() as i64)
    };
    format!("{num}\u{a0}{}", U[i])
}

/// A moment as the page wrote it (stores.js `fmtTime`): "now", "2 min ago",
/// "3 h ago", "yesterday", "Oct 29" ("Oct 29, 2025" in another year); "" when
/// unknown. `v` is an ISO string, epoch seconds or epoch milliseconds.
pub fn fmt_time(v: &Value, now: jiff::Timestamp) -> String {
    let Some(at) = timestamp(v) else {
        return match v {
            Value::String(s) if !s.is_empty() => s.clone(),
            _ => String::new(),
        };
    };
    let mins = ((now.as_millisecond() - at.as_millisecond()) as f64 / 60_000.0).round() as i64;
    if mins < 1 {
        return "now".into();
    }
    if mins < 60 {
        return format!("{mins} min ago");
    }
    let tz = jiff::tz::TimeZone::system();
    let d = tz.to_datetime(at).date();
    let today = tz.to_datetime(now).date();
    let hours = (mins as f64 / 60.0).round() as i64;
    if d == today || hours < 6 {
        return format!("{hours} h ago");
    }
    if today.yesterday().is_ok_and(|y| y == d) {
        return "yesterday".into();
    }
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let m = MONTHS[(d.month() - 1) as usize];
    if d.year() != today.year() {
        format!("{m} {}, {}", d.day(), d.year())
    } else {
        format!("{m} {}", d.day())
    }
}

fn timestamp(v: &Value) -> Option<jiff::Timestamp> {
    match v {
        Value::Number(n) => {
            let f = n.as_f64()?;
            if f == 0.0 {
                return None;
            }
            let ms = if f < 1e12 { f * 1000.0 } else { f };
            jiff::Timestamp::from_millisecond(ms as i64).ok()
        }
        Value::String(s) if !s.is_empty() => s.parse::<jiff::Timestamp>().ok(),
        _ => None,
    }
}

pub fn now() -> jiff::Timestamp {
    jiff::Timestamp::now()
}

// ── Overview's rows (Overview.svelte) ───────────────────────────────────────

/// "Settings & apps": the one file's state on this computer.
pub fn settings_text(sync: &Value, now: jiff::Timestamp) -> String {
    if sync.is_null() {
        return "Reading…".into();
    }
    match conflict_of(sync) {
        Some("remote-exists") => return "Your account has settings from another computer".into(),
        Some(_) => return "Needs a decision: two computers changed your settings".into(),
        None => {}
    }
    if !sync.get("enabled").is_some_and(truthy) {
        return "Off on this computer".into();
    }
    let at = sync.get("local_synced_at").cloned().unwrap_or(Value::Null);
    if !truthy(&at) {
        return "Not backed up yet".into();
    }
    format!("Up to date · {}", fmt_time(&at, now))
}

pub fn browser_text(b: Option<&Browser>, now: jiff::Timestamp) -> String {
    let what = "Bookmarks, history and open tabs";
    let Some(b) = b else { return what.into() };
    if !b.installed {
        return "ewe Browser isn’t installed. Find it in Komble.".into();
    }
    if !b.on {
        return format!("{what} · off on this computer");
    }
    match b.state.as_deref() {
        Some("syncing") => return format!("{what} · syncing…"),
        Some("error") => return format!("{what} · couldn’t sync"),
        _ => {}
    }
    if truthy(&b.last_sync) {
        return format!("{what} · up to date · {}", fmt_time(&b.last_sync, now));
    }
    format!("{what} · syncs when ewe Browser runs")
}

pub fn safe_text(s: Option<&Safe>, now: jiff::Timestamp) -> String {
    let Some(s) = s else {
        return "Kept by ewe Safe".into();
    };
    if !s.installed {
        return "ewe Safe isn’t installed. Find it in Komble.".into();
    }
    if s.answered == Some(false) {
        return "ewe Safe didn’t answer".into();
    }
    if !s.set_up {
        return "Set up ewe Safe to keep your passwords in your account".into();
    }
    if s.place.as_str() == Some("local") {
        return "Only on this computer. Move them to your account in ewe Safe.".into();
    }
    match s.state.as_str() {
        Some("in-sync") => {
            let last = if truthy(&s.last) {
                format!(" · {}", fmt_time(&s.last, now))
            } else {
                String::new()
            };
            format!("Kept by ewe Safe · up to date{last}")
        }
        Some(st) if !st.is_empty() => format!("Kept by ewe Safe · {}", st.replace('-', " ")),
        _ => "Kept by ewe Safe".into(),
    }
}

/// "Folders": their names, then what they need or how they are.
pub fn folders_text(f: Option<&Folders>, needs: &[Need]) -> String {
    let empty = Folders::default();
    let f = f.unwrap_or(&empty);
    let names: Vec<&str> = f
        .pairs
        .iter()
        .map(|p| p.name.as_str())
        .chain(f.app.folders.iter().map(|a| a.name.as_str()))
        .collect();
    if names.is_empty() {
        return "None yet. Choose the folders to keep.".into();
    }
    let list = if names.len() > 3 {
        format!("{} and {} more", names[..3].join(", "), names.len() - 3)
    } else {
        names.join(", ")
    };
    let conflicts = f.pairs.iter().filter(|p| !p.conflicts.is_empty()).count();
    let errors = f
        .pairs
        .iter()
        .filter(|p| p.conflicts.is_empty() && p.state == "error")
        .count();
    let folder_needs = needs.iter().filter(|n| n.route() == "folders").count();
    if conflicts > 0 && errors == 0 {
        return format!(
            "{list} · {conflicts} need{} a decision",
            if conflicts == 1 { "s" } else { "" }
        );
    }
    if errors > 0 && conflicts == 0 {
        return format!("{list} · {errors} couldn’t sync");
    }
    if folder_needs > 0 {
        return format!("{list} · {folder_needs} need you");
    }
    if f.pairs.iter().any(|p| p.running) {
        return format!("{list} · syncing…");
    }
    if !f.app.folders.is_empty() && f.pairs.is_empty() {
        return format!("{list} · synced by the Nextcloud app");
    }
    if !f.auto {
        return format!("{list} · paused");
    }
    format!("{list} · up to date")
}

/// A computer that never synced, and the account holds a backup: "Welcome back".
pub fn is_new_machine(cloud: Option<&Cloud>, sync: &Value) -> bool {
    cloud.is_some_and(|c| c.signed_in)
        && !sync.is_null()
        && !sync.get("local_synced_at").is_some_and(truthy)
        && conflict_of(sync) == Some("remote-exists")
}

/// The first computer: no backup in the account and no folders yet.
pub fn is_first_machine(cloud: Option<&Cloud>, sync: &Value, f: Option<&Folders>) -> bool {
    cloud.is_some_and(|c| c.signed_in)
        && !sync.is_null()
        && !sync.get("remote").is_some_and(truthy)
        // only once the list is known: "no folders yet" from a list not read
        // would offer to start one, and saving it would drop the rest
        && f.is_some_and(|f| f.pairs.is_empty() && f.app.folders.is_empty())
}

/// "Saved by this computer" / the other computer's name, for the settings alert.
pub fn settings_who(machine: &str, mine: Option<bool>) -> String {
    if mine == Some(true) {
        "this computer".into()
    } else if machine.is_empty() {
        "another computer".into()
    } else {
        machine.to_string()
    }
}

/// A computer's line on Computers: "ewe 0.9.23 · 24 apps · seen 2 min ago".
pub fn machine_line(m: &Machine, now: jiff::Timestamp) -> String {
    let v = if m.ewe_version.is_empty() {
        "?"
    } else {
        m.ewe_version.as_str()
    };
    let n = m.apps_count.unwrap_or(0);
    format!(
        "ewe {v} · {n} app{} · seen {}",
        if m.apps_count == Some(1) { "" } else { "s" },
        fmt_time(&m.last_seen, now)
    )
}

/// This computer first, then the most recently seen (Machines.svelte `list`).
pub fn sort_machines(list: &mut [Machine], me: &ThisMachine) {
    let is_me = |m: &Machine| {
        if m.id.is_empty() {
            m.name == me.name
        } else {
            m.id == me.id
        }
    };
    let seen = |m: &Machine| match &m.last_seen {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    list.sort_by(|a, b| is_me(b).cmp(&is_me(a)).then_with(|| seen(b).cmp(&seen(a))));
}

pub fn is_me(m: &Machine, me: &ThisMachine) -> bool {
    if m.id.is_empty() {
        m.name == me.name
    } else {
        m.id == me.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(iso: &str) -> jiff::Timestamp {
        iso.parse().unwrap()
    }

    #[test]
    fn bytes_read_like_the_page() {
        assert_eq!(fmt_bytes(0.0), "0\u{a0}B");
        assert_eq!(fmt_bytes(1288490188.0), "1.3\u{a0}GB");
        assert_eq!(fmt_bytes(4080218931.0), "4.1\u{a0}GB");
        assert_eq!(fmt_bytes(52428800.0), "52\u{a0}MB");
        assert_eq!(fmt_bytes(999.0), "999\u{a0}B");
    }

    #[test]
    fn times_read_like_the_page() {
        let now = at("2026-12-06T15:00:00Z");
        assert_eq!(fmt_time(&json!(null), now), "");
        assert_eq!(fmt_time(&json!("2026-12-06T14:59:50Z"), now), "now");
        assert_eq!(fmt_time(&json!("2026-12-06T14:50:00Z"), now), "10 min ago");
        // epoch seconds and epoch milliseconds
        assert_eq!(fmt_time(&json!(now.as_second() - 120), now), "2 min ago");
        assert_eq!(
            fmt_time(&json!(now.as_millisecond() - 240_000), now),
            "4 min ago"
        );
        assert_eq!(fmt_time(&json!("2026-12-06T13:00:00Z"), now), "2 h ago");
        assert_eq!(
            fmt_time(&json!("2025-10-29T12:00:00Z"), now),
            "Oct 29, 2025"
        );
        assert_eq!(fmt_time(&json!("not a date"), now), "not a date");
    }

    #[test]
    fn folder_errors_in_plain_words() {
        assert_eq!(
            folder_error("Server replied \"507 Insufficient Storage\"").kind,
            "full"
        );
        assert_eq!(folder_error("Host not found").kind, "offline");
        assert_eq!(folder_error("rclone is not installed").kind, "tool");
        assert_eq!(folder_error("boom").kind, "other");
        assert_eq!(
            settings_error("no-provider").0,
            "this computer isn’t connected to your account yet"
        );
        assert_eq!(
            settings_error("Host not found").0,
            "your server didn’t answer"
        );
        assert_eq!(settings_error("weird").0, "the last try failed");
    }

    #[test]
    fn conflict_copies_name_their_original() {
        assert_eq!(
            conflict_file("notes/plan (conflicted copy 2026-10-31 153000).md"),
            ("plan.md".to_string(), "notes".to_string())
        );
        assert_eq!(
            conflict_file("todo_conflict-20261101-120000.txt"),
            ("todo.txt".to_string(), String::new())
        );
    }

    fn signed_in() -> Cloud {
        Cloud {
            signed_in: true,
            user: "sam".into(),
            display_name: "Sam".into(),
            ..Cloud::default()
        }
    }

    #[test]
    fn attention_counts_and_lines() {
        let c = signed_in();
        let f = Folders {
            pairs: vec![
                PairItem {
                    key: "A|two-way".into(),
                    name: "A".into(),
                    conflicts: vec!["x (conflicted copy 2026-01-01 000000).txt".into()],
                    ..Default::default()
                },
                PairItem {
                    key: "B|two-way".into(),
                    name: "B".into(),
                    state: "error".into(),
                    last_error: "507".into(),
                    ..Default::default()
                },
            ],
            auto: true,
            ..Default::default()
        };
        let sync = json!({"ok": true, "conflict": "remote-newer", "remote_machine": "work-pc", "remote_is_this_machine": false});
        let b = Browser {
            installed: true,
            on: true,
            state: Some("error".into()),
            ..Default::default()
        };
        let needs = attention(Some(&c), &sync, Some(&f), Some(&b));
        assert_eq!(needs.len(), 4);
        assert_eq!(
            nav_counts(&needs),
            vec![("folders", 2, Tone::Danger), ("machine", 1, Tone::Warning)]
        );
        let line = status_line(Some(&c), Busy::Idle, Some(&f), &needs);
        assert_eq!(
            line,
            StatusLine {
                word: "4 things need you".into(),
                tone: Tone::Warning,
                dot: Dot::Away
            }
        );
        // only decisions
        let only = &needs[..1];
        assert_eq!(
            status_line(Some(&c), Busy::Idle, None, only).word,
            "1 needs a decision"
        );
        // only failures
        let failed = &needs[1..2];
        assert_eq!(
            status_line(Some(&c), Busy::Idle, None, failed).word,
            "1 thing couldn’t sync"
        );
        // signed out: nothing needs you
        assert!(attention(None, &sync, Some(&f), Some(&b)).is_empty());
        assert_eq!(
            status_line(None, Busy::Idle, None, &[]).word,
            "Not signed in"
        );
        assert_eq!(
            status_line(Some(&c), Busy::Sync, None, &[]).word,
            "Syncing…"
        );
        assert_eq!(
            status_line(Some(&c), Busy::Idle, None, &[]).word,
            "Up to date"
        );
    }

    #[test]
    fn a_transport_error_while_offline_is_not_a_task() {
        let c = Cloud {
            offline: true,
            ..signed_in()
        };
        let sync = json!({"ok": false, "error": "Host not found"});
        assert!(attention(Some(&c), &sync, None, None).is_empty());
        let c = signed_in();
        assert_eq!(
            attention(Some(&c), &sync, None, None),
            vec![Need::SettingsError {
                raw: "Host not found".into()
            }]
        );
        assert!(
            attention(
                Some(&c),
                &json!({"ok": false, "error": "nothing-synced"}),
                None,
                None
            )
            .is_empty()
        );
    }

    #[test]
    fn overview_rows() {
        let now = at("2026-12-06T15:00:00Z");
        assert_eq!(settings_text(&Value::Null, now), "Reading…");
        assert_eq!(
            settings_text(
                &json!({"ok": true, "enabled": true, "local_synced_at": "2026-12-06T14:50:00Z"}),
                now
            ),
            "Up to date · 10 min ago"
        );
        assert_eq!(
            settings_text(
                &json!({"ok": true, "enabled": true, "local_synced_at": ""}),
                now
            ),
            "Not backed up yet"
        );
        assert_eq!(
            settings_text(&json!({"ok": true, "enabled": false}), now),
            "Off on this computer"
        );
        assert_eq!(
            settings_text(&json!({"ok": false, "error": "remote-exists"}), now),
            "Your account has settings from another computer"
        );
        assert_eq!(browser_text(None, now), "Bookmarks, history and open tabs");
        let b = Browser {
            installed: true,
            on: true,
            state: Some("idle".into()),
            last_sync: json!(now.as_millisecond() - 240_000),
            error: None,
        };
        assert_eq!(
            browser_text(Some(&b), now),
            "Bookmarks, history and open tabs · up to date · 4 min ago"
        );
        let s = Safe {
            installed: true,
            answered: Some(true),
            set_up: true,
            place: json!("nextcloud"),
            state: json!("in-sync"),
            last: json!("2026-12-06T14:30:00Z"),
        };
        assert_eq!(
            safe_text(Some(&s), now),
            "Kept by ewe Safe · up to date · 30 min ago"
        );
        let f = Folders {
            pairs: ["Documents", "Projects", "Pictures", "Music"]
                .iter()
                .map(|n| PairItem {
                    name: n.to_string(),
                    ..Default::default()
                })
                .collect(),
            auto: true,
            ..Default::default()
        };
        assert_eq!(
            folders_text(Some(&f), &[]),
            "Documents, Projects, Pictures and 1 more · up to date"
        );
        assert_eq!(
            folders_text(None, &[]),
            "None yet. Choose the folders to keep."
        );
    }

    #[test]
    fn this_computer_comes_first() {
        let me = ThisMachine {
            id: "b".into(),
            name: "desk-pc".into(),
            ..Default::default()
        };
        let mut l = vec![
            Machine {
                id: "a".into(),
                name: "work-pc".into(),
                last_seen: json!("2026-12-06T10:00:00Z"),
                ..Default::default()
            },
            Machine {
                id: "b".into(),
                name: "desk-pc".into(),
                last_seen: json!("2026-12-01T10:00:00Z"),
                ..Default::default()
            },
        ];
        sort_machines(&mut l, &me);
        assert_eq!(l[0].name, "desk-pc");
        assert!(is_me(&l[0], &me));
        let now = at("2026-12-06T15:00:00Z");
        let m = Machine {
            ewe_version: "0.9.23".into(),
            apps_count: Some(1),
            last_seen: json!("2026-12-06T14:58:00Z"),
            ..Default::default()
        };
        assert_eq!(machine_line(&m, now), "ewe 0.9.23 · 1 app · seen 2 min ago");
    }
}
