//! Mail (Mail.svelte, pane id `mail`): any number of IMAP/SMTP mailboxes
//! (RFC-005, `ewe-mail`). Not tied to the ewe account: the inbox a Nextcloud
//! provider gives you, one you host, a work account. This pane owns adding,
//! changing and removing them (ewe Mail and the shell's plugin only read).
//!
//! - Adding and changing happen in a sheet, email first: a complete address
//!   asks autoconfig for the servers (450 ms after the last key), which stay
//!   editable under "Servers"; once a server field is typed in, autoconfig
//!   stops overwriting them.
//! - The passwords go to `ewe-mail login` on stdin and from there to the
//!   keyring; they never reach ewe.conf, argv or a log ([`Secret`]'s `Debug`
//!   prints nothing of them).
//! - Removing asks first (an alert dialog naming the account); the unread
//!   check counts the unread mail in every account.
//!
//! State, messages and answers live here; `view::mail` draws them. The app
//! hands over with one message (`Message::Mail`), one ask (`Ask::Mail`) and
//! one shot step (`ShotStep::Mail`).

use std::fmt;
use std::time::Duration;

use ewe::iced::Task;
use serde_json::Value;

use crate::app::{self, Message, Pane, Say, SyncApp};
use crate::services::backend::{Answer, Cmd};

/// The field the add sheet starts in, and the change sheet's first open one.
pub const EMAIL_FIELD: &str = "mail-email";
pub const PASSWORD_FIELD: &str = "mail-password";

/// How long after the last key in Email the servers are looked up (the page's 450 ms).
const FIND_AFTER: Duration = Duration::from_millis(450); // ewe-lint: allow (a debounce, not a motion)

// ── what the back end answers ───────────────────────────────────────────────

/// A password typed into the sheet. `Debug` never shows it (messages and
/// commands derive `Debug`); it lives until the sheet closes and travels to
/// `ewe-mail` on stdin only.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Secret {
        Secret(s.into())
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Its bytes are zeroed when it goes (the sheet closes, a clone is dropped).
impl Drop for Secret {
    fn drop(&mut self) {
        crate::services::backend::forget(&mut self.0);
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.is_empty() {
            "Secret(empty)"
        } else {
            "Secret(…)"
        })
    }
}

/// A server's security (the sheet's two selects).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Security {
    #[default]
    Tls,
    Starttls,
}

impl Security {
    pub const ALL: [Security; 2] = [Security::Tls, Security::Starttls];

    pub fn read(s: &str) -> Security {
        if s == "starttls" {
            Security::Starttls
        } else {
            Security::Tls
        }
    }
    /// The word `ewe-mail` takes.
    pub fn as_str(self) -> &'static str {
        match self {
            Security::Tls => "tls",
            Security::Starttls => "starttls",
        }
    }
}

impl fmt::Display for Security {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Security::Tls => "TLS",
            Security::Starttls => "STARTTLS",
        })
    }
}

/// One account of `ewe-mail accounts` (stores.js `mailAccounts`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MailAccount {
    pub id: String,
    pub email: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub starttls: bool,
    pub user: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_security: String,
    pub smtp_user: String,
    /// its password is in the keyring
    pub keyring: bool,
}

fn port_of(v: &Value) -> u16 {
    // a number, or a number as text (the page read it with `Number(..)`)
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        .and_then(|n| u16::try_from(n).ok())
        .unwrap_or(0)
}

impl MailAccount {
    pub fn read(v: &Value) -> MailAccount {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        MailAccount {
            id: s("id"),
            email: s("email"),
            name: s("name"),
            host: s("host"),
            port: port_of(&v["port"]),
            starttls: v["starttls"].as_bool().unwrap_or(false),
            user: s("user"),
            smtp_host: s("smtp_host"),
            smtp_port: port_of(&v["smtp_port"]),
            smtp_security: s("smtp_security"),
            smtp_user: s("smtp_user"),
            keyring: v["keyring"].as_bool().unwrap_or(false),
        }
    }

    /// The account's name in a list: its address, else its user.
    pub fn label(&self) -> &str {
        if self.email.is_empty() {
            &self.user
        } else {
            &self.email
        }
    }

    /// "imap.example.net · smtp.example.net", one host when both are the same.
    pub fn servers(&self) -> String {
        if self.host == self.smtp_host {
            self.host.clone()
        } else {
            format!("{} · {}", self.host, self.smtp_host)
        }
    }

    /// The line under the address: the From name, then the servers.
    pub fn sub(&self) -> String {
        if self.name.is_empty() {
            self.servers()
        } else {
            format!("{} · {}", self.name, self.servers())
        }
    }
}

/// `{ok, accounts}` → the accounts (an answer that is not ok, none).
pub fn read_accounts(v: &Value) -> Vec<MailAccount> {
    if v["ok"].as_bool() == Some(false) {
        return Vec::new();
    }
    v["accounts"]
        .as_array()
        .map(|a| a.iter().map(MailAccount::read).collect())
        .unwrap_or_default()
}

/// What `ewe-mail login` is given: the page's `mailLogin(host, port, user,
/// password, starttls, extra)`. The passwords are [`Secret`]s.
#[derive(Debug, Clone, PartialEq)]
pub struct Login {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: Secret,
    pub starttls: bool,
    pub email: String,
    pub name: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_security: Security,
    pub smtp_user: String,
    pub smtp_password: Secret,
}

impl Login {
    /// The optional half, as sync-core takes it.
    pub fn extra(&self) -> sync_core::accounts::MailExtra {
        sync_core::accounts::MailExtra {
            email: Some(self.email.clone()),
            name: Some(self.name.clone()),
            smtp_host: Some(self.smtp_host.clone()),
            smtp_port: Some(self.smtp_port),
            smtp_security: Some(self.smtp_security.as_str().to_string()),
            smtp_user: Some(self.smtp_user.clone()),
            smtp_password: Some(self.smtp_password.expose().to_string()),
        }
    }
}

/// `/^[^@\s]+@[^@\s]+\.[^@\s]+$/`: an address worth asking autoconfig about.
pub fn valid_email(e: &str) -> bool {
    let Some((local, domain)) = e.split_once('@') else {
        return false;
    };
    let plain = |s: &str| !s.is_empty() && !s.contains('@') && !s.contains(char::is_whitespace);
    plain(local)
        && plain(domain)
        && domain
            .rsplit_once('.')
            .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
}

/// `/@(gmail|googlemail)\.com$/i`
pub fn is_gmail(e: &str) -> bool {
    let e = e.to_ascii_lowercase();
    e.ends_with("@gmail.com") || e.ends_with("@googlemail.com")
}

/// A port field: digits only, at most five (the page's `type="number"`).
fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).take(5).collect()
}

// ── the state ───────────────────────────────────────────────────────────────

/// The add/change sheet (the page's `open` and its fields).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Form {
    /// the account being changed (its id), or None when adding
    pub editing: Option<String>,
    pub email: String,
    pub password: Secret,
    pub name: String,
    pub host: String,
    pub port: String,
    pub security: Security,
    pub smtp_host: String,
    pub smtp_port: String,
    pub smtp_security: Security,
    pub smtp_user: String,
    pub smtp_password: Secret,
    /// the sign-in name on the incoming server
    pub user: String,
    pub servers: bool,
    /// the servers were edited by hand: autoconfig stops overwriting them
    pub touched: bool,
    /// autoconfig's note ("Gmail needs an app password…")
    pub note: String,
    pub finding: bool,
    pub error: String,
    /// the address autoconfig was last asked about
    asked: String,
    /// the last key in Email (the look-up's debounce)
    seq: u64,
}

impl Form {
    fn add() -> Form {
        Form {
            port: "993".into(),
            smtp_port: "465".into(),
            ..Form::default()
        }
    }

    fn edit(a: &MailAccount) -> Form {
        Form {
            editing: Some(a.id.clone()),
            email: a.email.clone(),
            name: a.name.clone(),
            host: a.host.clone(),
            port: (if a.port == 0 { 993 } else { a.port }).to_string(),
            security: if a.starttls {
                Security::Starttls
            } else {
                Security::Tls
            },
            smtp_host: a.smtp_host.clone(),
            smtp_port: (if a.smtp_port == 0 { 465 } else { a.smtp_port }).to_string(),
            smtp_security: Security::read(&a.smtp_security),
            smtp_user: if !a.smtp_user.is_empty() && a.smtp_user != a.user {
                a.smtp_user.clone()
            } else {
                String::new()
            },
            user: a.user.clone(),
            touched: true,
            ..Form::default()
        }
    }

    pub fn is_gmail(&self) -> bool {
        is_gmail(self.email.trim())
    }

    pub fn valid_email(&self) -> bool {
        valid_email(self.email.trim())
    }
}

/// The Mail pane's state (the component's and its store's).
#[derive(Debug, Clone, Default)]
pub struct MailPane {
    /// `ewe-mail accounts`; None until the first answer ("Looking…")
    pub accounts: Option<Vec<MailAccount>>,
    pub form: Option<Form>,
    /// the account the remove dialog asks about
    pub confirm: Option<MailAccount>,
    /// a sign-in or a removal is under way
    pub working: bool,
    pub checking: bool,
    /// the unread check's answer (None: not checked since the pane came up)
    pub unseen: Option<Value>,
    /// a row's ⋯ menu held open by the app (`--shot=mail-menu`); the rows'
    /// own menu buttons keep theirs in the widget
    pub menu: Option<String>,
}

impl MailPane {
    pub fn account(&self, id: &str) -> Option<&MailAccount> {
        self.accounts.as_ref()?.iter().find(|a| a.id == id)
    }
}

// ── what happens ────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum Msg {
    /// "Add account": the empty sheet.
    Add,
    /// A row's ⋯ → "Change…": the sheet with that account.
    Edit(String),
    /// The sheet's Cancel, close button or Esc.
    Close,
    Email(String),
    Password(Secret),
    Name(String),
    ToggleServers,
    Host(String),
    Port(String),
    Security(Security),
    User(String),
    SmtpHost(String),
    SmtpPort(String),
    SmtpSecurity(Security),
    SmtpUser(String),
    SmtpPassword(Secret),
    /// Email's debounce ran out (the key it was for).
    Find(u64),
    /// "Add" / "Save", or Enter in Password.
    Save,
    /// A row's ⋯ → "Remove…": the dialog.
    AskRemove(String),
    CancelRemove,
    Remove,
    /// "Check mail" / "Check again".
    Check,
    /// The Gmail alert's "Open the Google page".
    OpenGoogle,
    /// The app-held menu closed.
    MenuClosed,
}

/// What an answer to the Mail pane answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Accounts,
    /// autoconfig for this address
    Autoconfig(String),
    /// a sign-in: was it a change, the address
    Login {
        editing: bool,
        addr: String,
    },
    /// a removal (the account's label)
    Logout(String),
    Unseen,
}

/// The `--shot=mail-*` scenes' steps (the reference recipe's clicks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// "Add account"
    Add,
    /// "Add account", then "Servers"
    AddServers,
    /// "Add account", then an address typed
    AddTyped(&'static str),
    /// "Add account", then "Add" with nothing filled in
    AddEmpty,
    /// "Add account", everything filled in, "Add" (with `slow=mail_login`)
    Signing,
    /// the first account's ⋯
    Menu,
    /// the first account's ⋯ → "Change…"
    Change,
    /// the first account's ⋯ → "Remove…"
    Remove,
    /// "Check mail"
    Check,
}

fn mail(m: Msg) -> Message {
    Message::Mail(m)
}

impl SyncApp {
    fn mail_ask(&self, cmd: Cmd, ask: Ask) -> Task<Message> {
        self.ask(cmd, app::Ask::Mail(ask))
    }

    /// The app's one hook for both panes: the window came up (`was` None:
    /// the page loaded), or the pane changed from `was`. Mail reads its
    /// accounts when it comes up; Google re-reads its file and connection,
    /// and the window reads them ahead on any other pane (the page's refresh
    /// did), so the Google page never opens on a guess.
    pub(crate) fn accounts_entered(&mut self, was: Option<Pane>) -> Task<Message> {
        let Some(was) = was else {
            let mail = if self.pane == Pane::Mail {
                self.mail_enter()
            } else {
                Task::none()
            };
            self.google.working = false;
            self.google.error.clear();
            // on Google, the window's refresh reads them
            let google = if self.pane == Pane::Google {
                Task::none()
            } else {
                self.google_read()
            };
            return Task::batch([mail, google]);
        };
        if was == self.pane {
            return Task::none();
        }
        match self.pane {
            Pane::Mail => self.mail_enter(),
            Pane::Google => self.google_enter(),
            _ => Task::none(),
        }
    }

    /// The pane went off screen (`SyncApp::leave`): the sheet (and the
    /// password typed into it), the dialog and a held menu go now, not when
    /// the pane comes back.
    pub(crate) fn mail_leave(&mut self) {
        self.mail.form = None;
        self.mail.confirm = None;
        self.mail.menu = None;
    }

    /// The Mail pane came up (the page's mount): a fresh sheet and check,
    /// then the accounts. The list already known stays while they are read.
    pub(crate) fn mail_enter(&mut self) -> Task<Message> {
        let accounts = self.mail.accounts.take();
        self.mail = MailPane {
            accounts,
            ..MailPane::default()
        };
        self.mail_ask(Cmd::MailAccounts, Ask::Accounts)
    }

    pub(crate) fn mail_update(&mut self, msg: Msg) -> Task<Message> {
        let working = self.mail.working;
        let form = self.mail.form.as_mut();
        match msg {
            Msg::Add => {
                self.mail.form = Some(Form::add());
                ewe::focus::to(EMAIL_FIELD)
            }
            Msg::Edit(id) => {
                self.mail.menu = None;
                if let Some(a) = self.mail.account(&id).cloned() {
                    self.mail.form = Some(Form::edit(&a));
                    return ewe::focus::to(PASSWORD_FIELD);
                }
                Task::none()
            }
            Msg::Close => {
                // the passwords go with the sheet
                self.mail.form = None;
                Task::none()
            }
            Msg::Email(v) => {
                let Some(f) = form else { return Task::none() };
                if working || f.editing.is_some() {
                    return Task::none();
                }
                f.email = v;
                f.seq += 1;
                if !f.valid_email() || f.touched {
                    return Task::none();
                }
                let seq = f.seq;
                Task::perform(sync_core::rt::run(sleep(FIND_AFTER)), move |_| {
                    mail(Msg::Find(seq))
                })
            }
            Msg::Find(seq) => {
                let Some(f) = form else { return Task::none() };
                let addr = f.email.trim().to_string();
                if seq != f.seq || f.touched || f.editing.is_some() || addr == f.asked {
                    return Task::none();
                }
                f.asked = addr.clone();
                f.finding = true;
                self.mail_ask(Cmd::MailAutoconfig(addr.clone()), Ask::Autoconfig(addr))
            }
            Msg::Password(v) => edit(form, working, |f| f.password = v),
            Msg::Name(v) => edit(form, working, |f| f.name = v),
            Msg::ToggleServers => edit(form, false, |f| f.servers = !f.servers),
            Msg::Host(v) => edit(form, working, |f| {
                f.host = v;
                f.touched = true;
            }),
            Msg::Port(v) => edit(form, working, |f| {
                f.port = digits(&v);
                f.touched = true;
            }),
            // the port follows the security, unless it was typed
            Msg::Security(s) => edit(form, working, |f| {
                f.security = s;
                f.touched = true;
                match (s, f.port.as_str()) {
                    (Security::Starttls, "993") => f.port = "143".into(),
                    (Security::Tls, "143") => f.port = "993".into(),
                    _ => {}
                }
            }),
            Msg::User(v) => edit(form, working, |f| {
                f.user = v;
                f.touched = true;
            }),
            Msg::SmtpHost(v) => edit(form, working, |f| {
                f.smtp_host = v;
                f.touched = true;
            }),
            Msg::SmtpPort(v) => edit(form, working, |f| {
                f.smtp_port = digits(&v);
                f.touched = true;
            }),
            Msg::SmtpSecurity(s) => edit(form, working, |f| {
                f.smtp_security = s;
                f.touched = true;
                match (s, f.smtp_port.as_str()) {
                    (Security::Starttls, "465") => f.smtp_port = "587".into(),
                    (Security::Tls, "587") => f.smtp_port = "465".into(),
                    _ => {}
                }
            }),
            Msg::SmtpUser(v) => edit(form, working, |f| f.smtp_user = v),
            Msg::SmtpPassword(v) => edit(form, working, |f| f.smtp_password = v),
            Msg::Save => self.mail_save(),
            Msg::AskRemove(id) => {
                self.mail.menu = None;
                self.mail.confirm = self.mail.account(&id).cloned();
                Task::none()
            }
            Msg::CancelRemove => {
                self.mail.confirm = None;
                Task::none()
            }
            Msg::Remove => {
                let Some(a) = self.mail.confirm.take() else {
                    return Task::none();
                };
                self.mail.working = true;
                self.mail_ask(
                    Cmd::MailLogout(a.id.clone()),
                    Ask::Logout(a.label().to_string()),
                )
            }
            Msg::Check => {
                if self.mail.checking {
                    return Task::none();
                }
                self.mail.checking = true;
                self.mail_ask(Cmd::MailUnseen, Ask::Unseen)
            }
            Msg::OpenGoogle => {
                self.mail.form = None;
                self.go(Pane::Google)
            }
            Msg::MenuClosed => {
                self.mail.menu = None;
                Task::none()
            }
        }
    }

    /// The page's `save()`: check what is needed, then sign in (ewe-mail
    /// tests both servers before it keeps anything).
    fn mail_save(&mut self) -> Task<Message> {
        if self.mail.working {
            return Task::none();
        }
        let Some(f) = self.mail.form.as_mut() else {
            return Task::none();
        };
        f.error.clear();
        if !f.valid_email() || f.password.is_empty() {
            f.error = "Enter the email address and the password.".into();
            return Task::none();
        }
        if f.host.trim().is_empty() || f.smtp_host.trim().is_empty() {
            f.servers = true;
            f.error = "Enter the incoming and the outgoing server.".into();
            return Task::none();
        }
        let addr = f.email.trim().to_string();
        let user = match f.user.trim() {
            "" => addr.clone(),
            u => u.to_string(),
        };
        let port = |p: &str, or: u16| p.parse().ok().filter(|n| *n != 0).unwrap_or(or);
        let login = Login {
            host: f.host.trim().to_string(),
            port: port(&f.port, 993),
            user: user.clone(),
            password: f.password.clone(),
            starttls: f.security == Security::Starttls,
            email: addr.clone(),
            name: f.name.trim().to_string(),
            smtp_host: f.smtp_host.trim().to_string(),
            smtp_port: port(&f.smtp_port, 465),
            smtp_security: f.smtp_security,
            smtp_user: match f.smtp_user.trim() {
                "" => user,
                u => u.to_string(),
            },
            smtp_password: f.smtp_password.clone(),
        };
        let editing = f.editing.is_some();
        self.mail.working = true;
        self.mail_ask(
            Cmd::MailLogin(Box::new(login)),
            Ask::Login { editing, addr },
        )
    }

    pub(crate) fn mail_answered(&mut self, ask: Ask, answer: Answer) -> Task<Message> {
        match ask {
            Ask::Accounts => {
                self.mail.accounts = Some(answer.map(|v| read_accounts(&v)).unwrap_or_default());
                Task::none()
            }
            Ask::Autoconfig(addr) => {
                let Some(f) = self.mail.form.as_mut() else {
                    return Task::none();
                };
                if addr != f.asked {
                    // an older look-up: the newer one keeps the spinner
                    return Task::none();
                }
                f.finding = false;
                let r = match answer {
                    Ok(r) if r["ok"].as_bool() == Some(true) => r,
                    // the fields stay empty; they can be typed
                    _ => return Task::none(),
                };
                if addr != f.email.trim() || f.touched {
                    return Task::none();
                }
                let s = |v: &Value| v.as_str().unwrap_or("").to_string();
                let p = |v: &Value, or: u16| match port_of(v) {
                    0 => or,
                    n => n,
                };
                f.note = s(&r["note"]);
                f.host = s(&r["imap"]["host"]);
                f.port = p(&r["imap"]["port"], 993).to_string();
                f.security = Security::read(r["imap"]["security"].as_str().unwrap_or("tls"));
                f.smtp_host = s(&r["smtp"]["host"]);
                f.smtp_port = p(&r["smtp"]["port"], 465).to_string();
                f.smtp_security = Security::read(r["smtp"]["security"].as_str().unwrap_or("tls"));
                f.user = if r["user"] == "local" {
                    addr.split('@').next().unwrap_or("").to_string()
                } else {
                    addr
                };
                if f.host.is_empty() {
                    // nothing to fill in: they are typed by hand
                    f.servers = true;
                }
                Task::none()
            }
            Ask::Login { editing, addr } => {
                self.mail.working = false;
                let failed = match answer {
                    Ok(r) if r["ok"].as_bool() == Some(true) => None,
                    Ok(r) => {
                        let words = |k: &str| r[k].as_str().filter(|s| !s.is_empty());
                        let msg = words("message")
                            .or(words("error"))
                            .unwrap_or("Couldn’t sign in to the mail server. Check the details and try again.")
                            .to_string();
                        let both = format!(
                            "{} {}",
                            r["error"].as_str().unwrap_or(""),
                            r["message"].as_str().unwrap_or("")
                        )
                        .to_lowercase();
                        Some((msg, both.contains("smtp") || both.contains("outgoing")))
                    }
                    Err(e) => Some((e, false)),
                };
                match failed {
                    None => {
                        self.mail.form = None;
                        self.say(
                            if editing {
                                format!("Updated **{addr}**")
                            } else {
                                format!("Added **{addr}**")
                            },
                            Say::Success,
                            None,
                        );
                        Task::batch([
                            self.mail_ask(Cmd::MailAccounts, Ask::Accounts),
                            self.refresh(),
                        ])
                    }
                    Some((msg, outgoing)) => {
                        if let Some(f) = self.mail.form.as_mut() {
                            f.error = msg;
                            if outgoing {
                                f.servers = true;
                            }
                        }
                        Task::none()
                    }
                }
            }
            Ask::Logout(label) => {
                self.mail.working = false;
                match answer {
                    Ok(r) if r["ok"].as_bool() == Some(false) => {
                        let m = r["message"]
                            .as_str()
                            .or(r["error"].as_str())
                            .unwrap_or("")
                            .to_string();
                        self.say(m, Say::Danger, None);
                    }
                    Ok(_) => self.say(format!("Removed **{label}**"), Say::Info, None),
                    Err(e) => {
                        self.say(e, Say::Danger, None);
                        return Task::none();
                    }
                }
                self.mail.unseen = None;
                Task::batch([
                    self.mail_ask(Cmd::MailAccounts, Ask::Accounts),
                    self.refresh(),
                ])
            }
            Ask::Unseen => {
                self.mail.checking = false;
                match answer {
                    Ok(r) => {
                        if r["ok"].as_bool() == Some(false) {
                            let m = r["message"]
                                .as_str()
                                .or(r["error"].as_str())
                                .unwrap_or("")
                                .to_string();
                            self.say(m, Say::Danger, None);
                        }
                        self.mail.unseen = Some(r);
                    }
                    Err(e) => self.say(e, Say::Danger, None),
                }
                Task::none()
            }
        }
    }

    /// A `--shot=mail-*` scene's step, as the reference recipe clicked it.
    pub(crate) fn mail_shot(&mut self, shot: Shot) -> Task<Message> {
        let first = self
            .mail
            .accounts
            .as_ref()
            .and_then(|a| a.first())
            .map(|a| a.id.clone())
            .unwrap_or_default();
        match shot {
            Shot::Add => self.mail_update(Msg::Add),
            Shot::AddServers => {
                let _ = self.mail_update(Msg::Add);
                self.mail_update(Msg::ToggleServers)
            }
            Shot::AddTyped(addr) => {
                let _ = self.mail_update(Msg::Add);
                let _ = self.mail_update(Msg::Email(addr.to_string()));
                // the look-up at once (no debounce in a still)
                let seq = self.mail.form.as_ref().map_or(0, |f| f.seq);
                self.mail_update(Msg::Find(seq))
            }
            Shot::AddEmpty => {
                let _ = self.mail_update(Msg::Add);
                self.mail_update(Msg::Save)
            }
            Shot::Signing => {
                let _ = self.mail_update(Msg::Add);
                for m in [
                    Msg::Email("sam@example.net".into()),
                    Msg::Password(Secret::new("a fake password")),
                    Msg::Host("imap.example.net".into()),
                    Msg::SmtpHost("smtp.example.net".into()),
                ] {
                    let _ = self.mail_update(m);
                }
                self.mail_update(Msg::Save)
            }
            Shot::Menu => {
                self.mail.menu = Some(first);
                Task::none()
            }
            Shot::Change => self.mail_update(Msg::Edit(first)),
            Shot::Remove => self.mail_update(Msg::AskRemove(first)),
            Shot::Check => self.mail_update(Msg::Check),
        }
    }
}

/// Change the sheet's fields (nothing while a sign-in is under way: the
/// page disabled them).
fn edit(form: Option<&mut Form>, working: bool, f: impl FnOnce(&mut Form)) -> Task<Message> {
    if let (Some(form), false) = (form, working) {
        f(form);
    }
    Task::none()
}

async fn sleep(d: Duration) {
    tokio::time::sleep(d).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_address_is_one_with_a_dot_after_the_at() {
        assert!(valid_email("sam@example.net"));
        assert!(valid_email(" sam@example.net ".trim()));
        assert!(!valid_email("sam@localhost"));
        assert!(!valid_email("sam@example."));
        assert!(!valid_email("sam example@example.net"));
        assert!(!valid_email("@example.net"));
        assert!(is_gmail("you@GMail.com"));
        assert!(is_gmail("you@googlemail.com"));
        assert!(!is_gmail("you@gmail.com.example.net"));
    }

    #[test]
    fn an_account_reads_as_the_page_wrote_it() {
        let a = MailAccount::read(&json!({
            "id": "imap:sam@example.net", "email": "sam@example.net", "name": "Sam",
            "host": "imap.example.net", "port": "993", "starttls": false, "user": "sam@example.net",
            "smtp_host": "smtp.example.net", "smtp_port": 465, "smtp_security": "tls", "keyring": true
        }));
        assert_eq!(a.port, 993);
        assert_eq!(a.label(), "sam@example.net");
        assert_eq!(a.sub(), "Sam · imap.example.net · smtp.example.net");
        let b = MailAccount::read(
            &json!({ "user": "nino", "host": "mail.example.org", "smtp_host": "mail.example.org" }),
        );
        assert_eq!((b.label(), b.sub().as_str()), ("nino", "mail.example.org"));
        assert!(!b.keyring);
        assert!(read_accounts(&json!({ "ok": false, "error": "x" })).is_empty());
    }

    #[test]
    fn a_change_starts_from_the_account() {
        let a = MailAccount {
            id: "imap:n@example.org".into(),
            email: "n@example.org".into(),
            host: "imap.example.org".into(),
            port: 143,
            starttls: true,
            user: "n".into(),
            smtp_host: "smtp.example.org".into(),
            smtp_port: 587,
            smtp_security: "starttls".into(),
            smtp_user: "n".into(),
            ..MailAccount::default()
        };
        let f = Form::edit(&a);
        assert_eq!(f.security, Security::Starttls);
        assert_eq!((f.port.as_str(), f.smtp_port.as_str()), ("143", "587"));
        // the outgoing user is shown only when it differs
        assert_eq!(f.smtp_user, "");
        assert!(f.touched);
        assert!(f.password.is_empty());
    }

    #[test]
    fn passwords_never_print() {
        let s = Secret::new("hunter2");
        assert!(!format!("{s:?}").contains("hunter2"));
        let m = Msg::Password(s.clone());
        assert!(!format!("{m:?}").contains("hunter2"));
        let l = Login {
            host: "imap.example.net".into(),
            port: 993,
            user: "sam".into(),
            password: s.clone(),
            starttls: false,
            email: "sam@example.net".into(),
            name: String::new(),
            smtp_host: "smtp.example.net".into(),
            smtp_port: 465,
            smtp_security: Security::Tls,
            smtp_user: "sam".into(),
            smtp_password: Secret::new("second"),
        };
        let printed = format!("{:?}", Cmd::MailLogin(Box::new(l.clone())));
        assert!(!printed.contains("hunter2") && !printed.contains("second"));
        assert_eq!(l.extra().smtp_password.as_deref(), Some("second"));
    }
}
