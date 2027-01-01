//! Google (Google.svelte, pane id `google`): the OPTIONAL extra beside the
//! ewe account (RFC-005) — Gmail in Quick settings and Drive as a folder,
//! never settings sync.
//!
//! ewe ships NO Google client, on purpose (workspace rule 7): this pane leads
//! with the person's own client file — make one in Google's console, save it
//! where ewe looks, and whether the one saved there is usable. There is
//! nothing to connect until that file is valid. Connecting runs `ewe-auth
//! login` (PKCE with a loopback redirect); its consent URL arrives as the
//! back end's `google-consent-url` event while the browser step waits. The
//! tokens stay with `ewe-auth` and the keyring: this pane never sees them.
//!
//! State, messages and answers live here; `view::google` draws them. The app
//! hands over with one message (`Message::Google`), one ask (`Ask::Google`)
//! and one shot step (`ShotStep::Google`).

use ewe::iced::Task;
use ewe::iced::widget::image;
use serde_json::{Value, json};

use crate::app::{self, Message, Say, SyncApp};
use crate::services::avatar;
use crate::services::backend::{Answer, Cmd};

/// Where the person makes their client.
pub const CONSOLE: &str = "https://console.cloud.google.com/apis/credentials";

/// Where ewe looks for the client file when the back end has not said.
pub const DEFAULT_PATH: &str = "~/.config/ewe/oauth-client.json";

/// `google_client_info`: the person's own OAuth client file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Client {
    pub path: String,
    pub exists: bool,
    pub valid: bool,
}

/// What the client file is: the page's `clientState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientState {
    Valid,
    Invalid,
    Missing,
}

impl Client {
    pub fn read(v: &Value) -> Client {
        Client {
            path: v["path"].as_str().unwrap_or("").to_string(),
            exists: v["exists"].as_bool().unwrap_or(false),
            valid: v["valid"].as_bool().unwrap_or(false),
        }
    }
}

/// The Google pane's state (the component's and the `google`/`gclient` stores).
#[derive(Debug, Clone, Default)]
pub struct GooglePane {
    /// `google_client_info`; None until it answers (or when it failed)
    pub client: Option<Client>,
    /// `ewe-auth status`; None until it answers
    pub status: Option<Value>,
    /// a connect or a disconnect is under way
    pub working: bool,
    /// why the last connect failed ("Couldn't connect Google")
    pub error: String,
    /// the profile picture (its URL, its pixels)
    pub picture: Option<(String, image::Handle)>,
    picture_asked: String,
}

impl GooglePane {
    /// The client file's full path (the back end's, else where ewe looks).
    pub fn full_path(&self) -> String {
        self.client
            .as_ref()
            .map(|c| c.path.clone())
            .filter(|p| !p.is_empty())
            .unwrap_or_else(|| DEFAULT_PATH.to_string())
    }

    /// The path as people read it: `~/.config/…` (stores.js `tildePath`).
    pub fn path(&self) -> String {
        tilde(&self.full_path())
    }

    pub fn client_state(&self) -> ClientState {
        match &self.client {
            Some(c) if c.valid => ClientState::Valid,
            Some(c) if c.exists => ClientState::Invalid,
            _ => ClientState::Missing,
        }
    }

    pub fn signed_in(&self) -> bool {
        self.status
            .as_ref()
            .is_some_and(|s| s["signed_in"].as_bool() == Some(true))
    }
}

/// "~/Documents" for a path in a home folder (stores.js `tildePath`).
pub fn tilde(p: &str) -> String {
    let Some(rest) = p.strip_prefix("/home/") else {
        return p.to_string();
    };
    match rest.find('/') {
        Some(i) if i > 0 => format!("~{}", &rest[i..]),
        None if !rest.is_empty() => "~".to_string(),
        _ => p.to_string(),
    }
}

/// The Gmail line: unread, or why there is no count.
pub fn gmail_line(status: &Value) -> String {
    match status["mail_state"].as_str() {
        Some("scope") => "No mail permission: disconnect and connect again".to_string(),
        Some("ok") => format!("{} unread", status["mail_unread"].as_u64().unwrap_or(0)),
        Some(s) if !s.is_empty() => s.to_string(),
        _ => "—".to_string(),
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    /// "Create a Desktop client" / "Open the Google Cloud console".
    OpenConsole,
    /// The copy button beside the path.
    CopyPath,
    Connect,
    /// Cancel while the browser step waits.
    CancelWait,
    Disconnect,
    /// Disconnect, then connect again: the new consent asks for the mail permission.
    Reconnect,
    /// "Open the sign-in page".
    OpenConsent,
    /// "Copy the link".
    CopyConsent,
    /// The connect error's dismiss.
    DismissError,
    /// The profile picture, decoded off the UI thread.
    Picture(String, Option<image::Handle>),
}

/// What an answer to the Google pane answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Client,
    Status,
    Login,
    Logout,
    /// the logout before a reconnect
    Reconnect,
    Picture(String),
    /// an opened page (nothing to show unless it failed)
    Opened,
}

/// The `--shot=google-*` scenes' steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shot {
    /// "Connect", and the consent page's URL arrives (with `slow=google_login`)
    Connect,
}

fn google(m: Msg) -> Message {
    Message::Google(m)
}

impl SyncApp {
    fn google_ask(&self, cmd: Cmd, ask: Ask) -> Task<Message> {
        self.ask(cmd, app::Ask::Google(ask))
    }

    /// Read the client file and the connection (the page's refresh did both).
    pub(crate) fn google_read(&self) -> Task<Message> {
        Task::batch([
            self.google_ask(Cmd::GoogleClientInfo, Ask::Client),
            self.google_ask(Cmd::GoogleStatus, Ask::Status),
        ])
    }

    /// After a connect or a disconnect: the page's `refresh()` (the window's
    /// refresh reads Google itself while the pane is up).
    fn google_refresh(&self) -> Task<Message> {
        if self.pane == crate::app::Pane::Google {
            self.refresh()
        } else {
            Task::batch([self.google_read(), self.refresh()])
        }
    }

    /// The Google pane came up (the page's mount): no error, nothing waiting
    /// on screen, and a fresh read.
    pub(crate) fn google_enter(&mut self) -> Task<Message> {
        self.google.working = false;
        self.google.error.clear();
        self.google_read()
    }

    pub(crate) fn google_update(&mut self, msg: Msg) -> Task<Message> {
        match msg {
            Msg::OpenConsole => self.google_open(CONSOLE.to_string()),
            Msg::CopyPath => {
                self.say("Copied the path", Say::Success, None);
                ewe::iced::clipboard::write(self.google.full_path())
            }
            Msg::Connect => self.google_connect(),
            Msg::CancelWait => {
                // the page only stopped waiting: a late answer still lands
                self.google.working = false;
                Task::none()
            }
            Msg::Disconnect => {
                self.google.working = true;
                self.google_ask(Cmd::GoogleLogout, Ask::Logout)
            }
            Msg::Reconnect => {
                if self.google.working {
                    return Task::none();
                }
                self.google_ask(Cmd::GoogleLogout, Ask::Reconnect)
            }
            Msg::OpenConsent => match self.consent_url.clone() {
                u if u.is_empty() => Task::none(),
                u => self.google_open(u),
            },
            Msg::CopyConsent => match self.consent_url.clone() {
                u if u.is_empty() => Task::none(),
                u => ewe::iced::clipboard::write(u),
            },
            Msg::DismissError => {
                self.google.error.clear();
                Task::none()
            }
            Msg::Picture(url, handle) => {
                if let Some(h) = handle {
                    self.google.picture = Some((url, h));
                }
                Task::none()
            }
        }
    }

    fn google_connect(&mut self) -> Task<Message> {
        if self.google.working {
            return Task::none();
        }
        self.google.error.clear();
        self.consent_url.clear();
        self.google.working = true;
        self.google_ask(Cmd::GoogleLogin, Ask::Login)
    }

    /// A web page in the person's browser (the page's `openUrl`); the mock
    /// opens nothing.
    fn google_open(&self, url: String) -> Task<Message> {
        if self.backend.as_ref().is_some_and(|b| b.is_mock()) {
            return Task::none();
        }
        ewe::desktop::open(url).map(|r| {
            google_answer(
                Ask::Opened,
                r.map(|()| Value::Null).map_err(|e| e.to_string()),
            )
        })
    }

    pub(crate) fn google_answered(&mut self, ask: Ask, answer: Answer) -> Task<Message> {
        match ask {
            Ask::Client => {
                self.google.client = answer.ok().map(|v| Client::read(&v));
                Task::none()
            }
            Ask::Status => {
                self.google.status = answer.ok();
                self.google_picture()
            }
            Ask::Login => {
                let done = match answer {
                    Ok(r) if r["ok"].as_bool() == Some(true) => {
                        self.say("Google connected", Say::Success, None);
                        self.google_refresh()
                    }
                    Ok(r) => {
                        let words = |k: &str| r[k].as_str().filter(|s| !s.is_empty());
                        self.google.error = words("message")
                            .or(words("error"))
                            .unwrap_or("Couldn’t connect. Try again.")
                            .to_string();
                        Task::none()
                    }
                    Err(e) => {
                        self.google.error = e;
                        Task::none()
                    }
                };
                self.google.working = false;
                self.consent_url.clear();
                done
            }
            Ask::Logout => {
                self.google.working = false;
                match answer {
                    Ok(_) => {
                        self.say("Google disconnected", Say::Info, None);
                        self.google_refresh()
                    }
                    Err(e) => {
                        self.say(e, Say::Danger, None);
                        Task::none()
                    }
                }
            }
            Ask::Reconnect => match answer {
                Ok(_) => Task::batch([self.google_refresh(), self.google_connect()]),
                Err(e) => {
                    self.say(e, Say::Danger, None);
                    Task::none()
                }
            },
            Ask::Picture(url) => match answer {
                Ok(v) if v["ok"].as_bool() == Some(true) => {
                    let data = v["path"].as_str().unwrap_or("").to_string();
                    ewe::desktop::blocking(move || avatar::decode(&data))
                        .map(move |h| google(Msg::Picture(url.clone(), h)))
                }
                _ => Task::none(),
            },
            Ask::Opened => {
                if let Err(e) = answer {
                    self.say(e, Say::Danger, None);
                }
                Task::none()
            }
        }
    }

    /// The profile's picture, once per URL (the page drew `<img src>`).
    fn google_picture(&mut self) -> Task<Message> {
        let url = self
            .google
            .status
            .as_ref()
            .filter(|s| s["signed_in"].as_bool() == Some(true))
            .and_then(|s| s["profile"]["picture"].as_str())
            .unwrap_or("")
            .to_string();
        if url.is_empty() || url == self.google.picture_asked {
            return Task::none();
        }
        self.google.picture_asked = url.clone();
        self.google_ask(Cmd::GooglePicture(url.clone()), Ask::Picture(url))
    }

    /// A `--shot=google-*` scene's step.
    pub(crate) fn google_shot(&mut self, shot: Shot) -> Task<Message> {
        match shot {
            Shot::Connect => {
                let t = self.google_connect();
                // what ewe-auth prints while the browser step waits
                self.consent_url =
                    "https://accounts.example.net/o/oauth2/v2/auth?client_id=sam".into();
                t
            }
        }
    }
}

fn google_answer(ask: Ask, answer: Answer) -> Message {
    Message::Answer(app::Ask::Google(ask), answer)
}

/// The mock's `ewe-auth status` for a query (`google=out|ready`,
/// `gmail=read|none`, `gmailstate=scope`) — kept beside the pane it feeds.
/// The client is the person's own and may write events (`calendar=read|none`
/// changes that, in the mock).
pub fn mock_status(signed_in: bool, gmail: Option<&str>, state: Option<&str>) -> Value {
    if !signed_in {
        return json!({ "ok": true, "configured": true, "signed_in": false });
    }
    json!({
        "ok": true, "configured": true, "signed_in": true,
        "mail_state": state.unwrap_or("ok"), "mail_unread": 3,
        "mail": match gmail { Some("read") => "read", Some("none") => "none", _ => "full" },
        "client": "ewe", "calendar": "full",
        "scopes": ["openid", "email", "profile"],
        "profile": { "name": "Sam", "email": "sam@example.net" }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_read_from_home() {
        assert_eq!(
            tilde("/home/sam/.config/ewe/oauth-client.json"),
            "~/.config/ewe/oauth-client.json"
        );
        assert_eq!(tilde("/home/sam"), "~");
        assert_eq!(tilde("/etc/ewe/x.json"), "/etc/ewe/x.json");
        assert_eq!(tilde("~/.config/x"), "~/.config/x");
    }

    #[test]
    fn the_client_file_is_valid_invalid_or_missing() {
        let mut p = GooglePane::default();
        assert_eq!(p.client_state(), ClientState::Missing);
        assert_eq!(p.path(), DEFAULT_PATH);
        p.client = Some(Client {
            path: "/home/sam/.config/ewe/oauth-client.json".into(),
            exists: true,
            valid: false,
        });
        assert_eq!(p.client_state(), ClientState::Invalid);
        p.client.as_mut().unwrap().valid = true;
        assert_eq!(p.client_state(), ClientState::Valid);
    }

    #[test]
    fn the_gmail_line() {
        assert_eq!(gmail_line(&mock_status(true, None, None)), "3 unread");
        assert_eq!(
            gmail_line(&mock_status(true, None, Some("scope"))),
            "No mail permission: disconnect and connect again"
        );
        assert_eq!(gmail_line(&json!({})), "—");
        assert_eq!(gmail_line(&json!({ "mail_state": "offline" })), "offline");
    }
}
