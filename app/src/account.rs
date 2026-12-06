//! Account (Account.svelte, pane id `account`): your own Nextcloud. Signed in:
//! who, where and how much room, and the rare, confirmed Sign out. Signed
//! out: the sign-in — server, name and password right here (ewe-cloud trades
//! the password once for this computer's own app password and keeps only
//! that, in the keyring), or the browser for two-step verification and single
//! sign-on (the `login-url` event: Open / Copy) — what blocks it (access
//! revoked, a locked or missing keyring) and where to get an account.
//!
//! Its state, its messages and what it does with the answers; the view is
//! `view::account`. The password lives only in this state while it is typed
//! and goes to the back end as a [`Secret`] (ewe-cloud's stdin); it is cleared
//! once the sign-in succeeds, and nothing here prints or saves it.

use ewe::app::{App, Core};
use ewe::iced::Task;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::app::{Ask as AppAsk, Message, Pane, Say, SyncApp};
use crate::machine::first_said;
use crate::model::Busy;
use crate::services::backend::{Answer, Backend, Cmd, Secret};

/// What this computer remembers for the sign-in form (the page's
/// localStorage `ewe-sync.lastServer` / `ewe-sync.lastUser`), in
/// `$XDG_STATE_HOME/<app id>/account.json`: an address and a name, never a
/// password.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountPrefs {
    pub last_server: String,
    pub last_user: String,
}

const PREFS: &str = "account";

/// The sign-up pages "No account yet?" lists: examples, not endorsements.
pub const PROVIDERS: [(&str, &str, &str, &str); 5] = [
    (
        "I run my own",
        "https://nextcloud.com/install/",
        "Any Nextcloud you administer",
        "server",
    ),
    (
        "Murena",
        "https://murena.io/signup",
        "The de-Googled cloud, free tier",
        "cloud",
    ),
    (
        "Disroot",
        "https://user.disroot.org/pages/signup",
        "Privacy-first, community run",
        "cloud",
    ),
    (
        "tab.digital",
        "https://tab.digital/",
        "Hosted Nextcloud, free tier",
        "cloud",
    ),
    (
        "Infomaniak",
        "https://www.infomaniak.com/en/ksuite",
        "Swiss, free kSuite",
        "cloud",
    ),
];

/// What the pane keeps between frames (the page's `$state`).
#[derive(Clone, Default, PartialEq)]
pub struct Account {
    pub server: String,
    pub user: String,
    /// typed, not yet sent; cleared after a sign-in that worked
    pub password: String,
    /// the browser flow is the one running
    pub via_browser: bool,
    /// the server wants the browser (two-step, single sign-on, a redirect)
    pub browser_hint: bool,
    /// under the password field ("" = none)
    pub error: String,
    /// the keyring was reset: next is signing out of the desktop
    pub reset_done: bool,
    /// "Sign out of …?" is up
    pub confirm_sign_out: bool,
    pub prefs: AccountPrefs,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("server", &self.server)
            .field("user", &self.user)
            .field("password", &Secret::new(String::new()))
            .field("via_browser", &self.via_browser)
            .field("error", &self.error)
            .field("confirm_sign_out", &self.confirm_sign_out)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub enum Msg {
    /// account.json was read.
    Loaded(AccountPrefs),
    Server(String),
    User(String),
    Password(String),
    /// Sign in (the button, or Enter in a field).
    SignIn,
    /// "Sign in with the browser instead".
    SignInBrowser,
    /// The browser flow's Cancel.
    Cancel,
    /// The browser flow's "Open the sign-in page".
    OpenLogin,
    /// The browser flow's "Copy the link".
    CopyLogin,
    /// A provider's row: its sign-up page in the browser.
    Provider(&'static str),
    ResetKeyring,
    /// "Sign out of the desktop now" (after a keyring reset).
    SessionLogout,
    /// "Sign out…": the dialog.
    AskSignOut,
    CancelSignOut,
    /// The dialog's "Sign out".
    SignOut,
}

impl std::fmt::Debug for Msg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // what is typed into the password field is never printed
            Msg::Password(_) => f.write_str("Password(…)"),
            Msg::Loaded(p) => f.debug_tuple("Loaded").field(p).finish(),
            Msg::Server(s) => f.debug_tuple("Server").field(s).finish(),
            Msg::User(s) => f.debug_tuple("User").field(s).finish(),
            Msg::Provider(s) => f.debug_tuple("Provider").field(s).finish(),
            Msg::SignIn => f.write_str("SignIn"),
            Msg::SignInBrowser => f.write_str("SignInBrowser"),
            Msg::Cancel => f.write_str("Cancel"),
            Msg::OpenLogin => f.write_str("OpenLogin"),
            Msg::CopyLogin => f.write_str("CopyLogin"),
            Msg::ResetKeyring => f.write_str("ResetKeyring"),
            Msg::SessionLogout => f.write_str("SessionLogout"),
            Msg::AskSignOut => f.write_str("AskSignOut"),
            Msg::CancelSignOut => f.write_str("CancelSignOut"),
            Msg::SignOut => f.write_str("SignOut"),
        }
    }
}

/// What a back-end answer of this pane answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// `cloud_login`; `user` is remembered after a password sign-in.
    Login {
        browser: bool,
        user: String,
    },
    AfterSignIn,
    Logout,
    AfterSignOut,
    KeyringReset,
    SessionLogout,
}

/// A `--shot=` scene's step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Sign out…: the dialog.
    AskSignOut,
    /// Sign out…, then the dialog's Sign out (with `slow=cloud_logout`:
    /// Signing out…).
    SignOut,
    /// Reset the keyring.
    ResetKeyring,
    /// Sign in with nothing typed.
    SignInEmpty,
    /// Type an address, a name and a (fake) password, then Sign in.
    SignIn,
    /// Type an address, then Sign in with the browser; the sign-in page's
    /// address arrives (`login-url`).
    Browser,
}

fn msg(m: Msg) -> Message {
    Message::Account(m)
}

impl SyncApp {
    /// account.json, off the UI thread (not for the mock: a shot starts with
    /// an empty form, as a fresh WebView did).
    pub(crate) fn account_load(&self) -> Task<Message> {
        ewe::desktop::blocking(|| ewe::desktop::app_state().load_or_default::<AccountPrefs>(PREFS))
            .map(|p| msg(Msg::Loaded(p)))
    }

    fn account_save(&self) -> Task<Message> {
        if self.backend.as_ref().is_none_or(Backend::is_mock) {
            return Task::none();
        }
        let p = self.account.prefs.clone();
        ewe::desktop::blocking(move || {
            let _ = ewe::desktop::app_state().save(PREFS, &p);
        })
        .discard()
    }

    /// The sign-in is over (worked or not): the form is the form again.
    fn signed_in_done(&mut self) {
        self.busy = Busy::Idle;
        self.login_url.clear();
        self.account.via_browser = false;
    }

    /// Open a web page with the person's browser (never from the mock).
    fn account_open(&self, url: String) -> Task<Message> {
        if self.backend.as_ref().is_none_or(Backend::is_mock) {
            return Task::none();
        }
        // the page's openUrl: a failure said nothing there either
        ewe::desktop::open(url).discard()
    }

    /// Account.svelte's `signIn(browser)`.
    fn sign_in(&mut self, browser: bool) -> Task<Message> {
        if self.busy != Busy::Idle {
            return Task::none();
        }
        let a = &mut self.account;
        a.error.clear();
        a.browser_hint = false;
        self.login_url.clear();
        let mut server = a.server.trim().to_string();
        if server.is_empty() {
            a.error = "Enter your server’s address, then sign in.".into();
            return Task::none();
        }
        let name = a.user.trim().to_string();
        if !browser && name.is_empty() {
            a.error = "Enter your username or email.".into();
            return Task::none();
        }
        if !browser && a.password.is_empty() {
            a.error = "Enter your password.".into();
            return Task::none();
        }
        if !server.contains("://") {
            server = format!("https://{server}");
        }
        a.prefs.last_server = server.clone();
        a.via_browser = browser;
        let cmd = if browser {
            Cmd::CloudLogin {
                server,
                user: None,
                password: None,
            }
        } else {
            Cmd::CloudLogin {
                server,
                user: Some(name.clone()),
                password: Some(Secret::new(a.password.clone())),
            }
        };
        self.busy = Busy::SignIn;
        Task::batch([
            self.account_save(),
            self.ask(
                cmd,
                AppAsk::Account(Ask::Login {
                    browser,
                    user: name,
                }),
            ),
        ])
    }

    /// The pane went off screen (`SyncApp::leave`): the page's component
    /// state goes as 0.18's did on unmount — the password typed and not sent,
    /// the error, the dialog, the keyring's next step. The address and the
    /// name stay (0.18 read them back from what it remembered). A browser
    /// sign-in under way keeps its waiting line.
    pub(crate) fn account_leave(&mut self) {
        let a = &mut self.account;
        crate::services::backend::forget(&mut a.password);
        a.error.clear();
        a.browser_hint = false;
        a.reset_done = false;
        a.confirm_sign_out = false;
        if self.busy != Busy::SignIn {
            a.via_browser = false;
        }
    }

    pub(crate) fn account_update(&mut self, m: Msg) -> Task<Message> {
        match m {
            Msg::Loaded(p) => {
                // a field already typed into keeps what was typed
                if self.account.server.is_empty() {
                    self.account.server = p.last_server.clone();
                }
                if self.account.user.is_empty() {
                    self.account.user = p.last_user.clone();
                }
                self.account.prefs = p;
                Task::none()
            }
            Msg::Server(v) => {
                self.account.server = v;
                Task::none()
            }
            Msg::User(v) => {
                self.account.user = v;
                Task::none()
            }
            Msg::Password(v) => {
                self.account.password = v;
                Task::none()
            }
            Msg::SignIn => self.sign_in(false),
            Msg::SignInBrowser => self.sign_in(true),
            Msg::Cancel => {
                // the page's Cancel: the form comes back; the tool's answer,
                // if it still comes, is taken as it comes
                if self.busy == Busy::SignIn {
                    self.busy = Busy::Idle;
                }
                self.login_url.clear();
                Task::none()
            }
            Msg::OpenLogin => self.account_open(self.login_url.clone()),
            Msg::CopyLogin => ewe::iced::clipboard::write(self.login_url.clone()),
            Msg::Provider(url) => self.account_open(url.to_string()),
            Msg::ResetKeyring => self.ask(Cmd::KeyringReset, AppAsk::Account(Ask::KeyringReset)),
            Msg::SessionLogout => self.ask(Cmd::SessionLogout, AppAsk::Account(Ask::SessionLogout)),
            Msg::AskSignOut => {
                if self.busy == Busy::Idle {
                    self.account.confirm_sign_out = true;
                }
                Task::none()
            }
            Msg::CancelSignOut => {
                self.account.confirm_sign_out = false;
                Task::none()
            }
            Msg::SignOut => {
                self.account.confirm_sign_out = false;
                if self.busy != Busy::Idle {
                    return Task::none();
                }
                self.busy = Busy::SignOut;
                self.ask(Cmd::CloudLogout, AppAsk::Account(Ask::Logout))
            }
        }
    }

    pub(crate) fn account_answered(&mut self, ask: Ask, answer: Answer) -> Task<Message> {
        let ok = |r: &Value| r["ok"].as_bool() == Some(true);
        match ask {
            Ask::Login { browser, user } => {
                let mut tasks = Vec::new();
                if !browser && answer.is_ok() {
                    self.account.prefs.last_user = user;
                    tasks.push(self.account_save());
                }
                match answer {
                    Ok(r) if ok(&r) => {
                        crate::services::backend::forget(&mut self.account.password);
                        let who = first_said(&r, &["display_name", "user"]).unwrap_or_default();
                        self.say(format!("Signed in as **{who}**"), Say::Success, None);
                        // the same next steps as the shell's sign-in (your
                        // settings learn their account, auto-sync is on,
                        // ~/Nextcloud appears); then Overview, which offers to
                        // bring everything back or to choose the folders
                        tasks.push(self.refresh());
                        tasks.push(self.ask(Cmd::AfterSignIn, AppAsk::Account(Ask::AfterSignIn)));
                        return Task::batch(tasks);
                    }
                    Ok(r) => {
                        self.account.error =
                            first_said(&r, &["message", "error"]).unwrap_or_else(|| {
                                "Couldn’t sign in. Check the address and try again.".into()
                            });
                        self.account.browser_hint = !browser && truthy(&r["browser"]);
                    }
                    Err(e) => self.account.error = e,
                }
                self.signed_in_done();
                Task::batch(tasks)
            }
            Ask::AfterSignIn => {
                self.signed_in_done();
                self.pane = Pane::Overview;
                self.refresh()
            }
            Ask::Logout => match answer {
                // whatever ewe-cloud answered, the sign-out's other half runs
                Ok(_) => self.ask(Cmd::AfterSignOut, AppAsk::Account(Ask::AfterSignOut)),
                Err(e) => {
                    self.say(e, Say::Danger, None);
                    self.busy = Busy::Idle;
                    self.refresh()
                }
            },
            Ask::AfterSignOut => {
                self.avatar = None;
                self.say(
                    "Signed out. Your files stay on this computer.",
                    Say::Info,
                    None,
                );
                self.busy = Busy::Idle;
                self.refresh()
            }
            Ask::KeyringReset => {
                match answer {
                    Ok(r) if ok(&r) => {
                        self.account.reset_done = truthy(&r["relogin"]);
                        let said =
                            first_said(&r, &["message"]).unwrap_or_else(|| "Keyring reset".into());
                        self.say(said, Say::Info, Some(10));
                    }
                    Ok(r) => {
                        let said = first_said(&r, &["message", "error"]).unwrap_or_default();
                        self.say(said, Say::Danger, None);
                    }
                    Err(e) => self.say(e, Say::Danger, None),
                }
                Task::none()
            }
            Ask::SessionLogout => {
                if let Err(e) = answer {
                    self.say(e, Say::Danger, None);
                }
                Task::none()
            }
        }
    }

    /// A scene's step, once the window is drawn.
    pub(crate) fn account_shot(&mut self, core: &Core, step: Step) -> Task<Message> {
        let run = |app: &mut SyncApp, m: Msg| app.update(core, msg(m));
        match step {
            Step::AskSignOut => run(self, Msg::AskSignOut),
            Step::SignOut => {
                let _ = run(self, Msg::AskSignOut);
                run(self, Msg::SignOut)
            }
            Step::ResetKeyring => run(self, Msg::ResetKeyring),
            Step::SignInEmpty => run(self, Msg::SignIn),
            Step::SignIn => {
                let _ = run(self, Msg::Server("cloud.example.net".into()));
                let _ = run(self, Msg::User("sam".into()));
                let _ = run(self, Msg::Password("not-a-real-password".into()));
                run(self, Msg::SignIn)
            }
            Step::Browser => {
                let _ = run(self, Msg::Server("cloud.example.net".into()));
                let t = run(self, Msg::SignInBrowser);
                let _ = self.update(
                    core,
                    Message::Event(sync_core::Event::new(
                        "login-url",
                        json!("https://cloud.example.net/login/v2/flow/0123456789abcdef"),
                    )),
                );
                t
            }
        }
    }

    /// Account.svelte's `keyringTrouble`: locked, missing, or it refused.
    pub fn keyring_trouble(&self) -> bool {
        let Some(c) = self.cloud.as_ref() else {
            return false;
        };
        let state = if c.keyring_state.is_empty() {
            "ok"
        } else {
            c.keyring_state.as_str()
        };
        state == "locked" || state == "unavailable" || c.reason.starts_with("keyring")
    }
}

/// A JSON value JavaScript would call truthy.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_password_is_never_printed() {
        let m = Msg::Password("hunter2".into());
        assert_eq!(format!("{m:?}"), "Password(…)");
        let a = Account {
            password: "hunter2".into(),
            ..Account::default()
        };
        assert!(!format!("{a:?}").contains("hunter2"));
        let c = Cmd::CloudLogin {
            server: "https://cloud.example.net".into(),
            user: Some("sam".into()),
            password: Some(Secret::new("hunter2")),
        };
        assert!(!format!("{c:?}").contains("hunter2"));
    }

    #[test]
    fn the_providers_are_the_page_s() {
        assert_eq!(PROVIDERS.len(), 5);
        assert!(PROVIDERS.iter().all(|p| p.1.starts_with("https://")));
    }
}
