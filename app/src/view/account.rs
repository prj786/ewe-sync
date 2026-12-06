//! Account (Account.svelte, pane id `account`): your own Nextcloud. Signed
//! in: who, where and how much room in one well, then the rare Sign out
//! (confirmed). Signed out: what blocks a sign-in (access revoked, the
//! keyring) under the title, the sign-in card — server, name and password,
//! or the browser — and where to get an account. Words verbatim.

use ewe::iced::Pixels;
use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::{
    AvatarSize, Dialog, Thresholds, alert_dialog, avatar, button, card, column, container, link,
    list_row, meter, row, section_header, spinner, text, text_field, tooltip,
};

use crate::account::{Msg, PROVIDERS};
use crate::app::{Message, Pane, SyncApp};
use crate::model::{self, Busy};
use crate::style;
use crate::view::machine::{Part, alert, danger_ghost, disabled_busy, kv_row, kv_text, well};

/// The sign-in fields' ids (tests click them; nothing else needs them).
pub const SERVER: &str = "account-server";
pub const USER: &str = "account-user";
pub const PASSWORD: &str = "account-password";

const TITLE: &str = "Account";
const DESC: &str = "Your own Nextcloud. It keeps your settings, folders, browser and passwords.";

fn msg(m: Msg) -> Message {
    Message::Account(m)
}

pub fn view<'a>(app: &'a SyncApp, width: f32) -> Element<'a, Message> {
    let p = style::page(width).title(TITLE).description(DESC);
    match app.cloud.as_ref().filter(|c| c.signed_in) {
        Some(c) => signed_in(app, c, p, width),
        None => signed_out(app, p, width),
    }
}

fn signed_in<'a>(
    app: &'a SyncApp,
    c: &'a model::Cloud,
    mut p: ewe::widget::Page<'a, Message>,
    width: f32,
) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let mut first = true;
    if c.offline {
        let reason = if c.reason.is_empty() {
            String::new()
        } else {
            format!(" {}", c.reason)
        };
        p = p.push(alert(
            Tone::Neutral,
            "Your server didn’t answer",
            Some("cloud-off"),
            Some(format!("Showing what was known at the last check.{reason}")),
            None,
            Vec::new(),
        ));
        first = false;
    }

    // who: the picture (or the initial), the name, the address
    let name = c.name().to_string();
    let initial = if name.is_empty() { "?" } else { name.as_str() }
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_default();
    let mut face = avatar(name.clone()).size(AvatarSize::Lg);
    face = match &app.avatar {
        Some(h) => face.image(h.clone()),
        None => face.label(initial),
    };
    let sub = if c.email.is_empty() {
        c.user.clone()
    } else {
        c.email.clone()
    };
    let who = list_row(name)
        .description(sub)
        .wrap(true)
        .leading(face)
        .density(ewe::widget::Density::Tall);
    let mut parts = vec![
        Part::Row(who.into()),
        Part::Divider,
        Part::Row(kv_row("Server", kv_text(c.host(), true))),
        Part::Row(kv_row("Signed in as", kv_text(c.user.clone(), false))),
    ];
    if let Some(q) = c.quota.filter(|q| q.total > 0.0) {
        let pct = q.relative.round().clamp(0.0, 100.0);
        let words = format!(
            "{} of {} used · {} free",
            model::fmt_bytes(q.used),
            model::fmt_bytes(q.total),
            model::fmt_bytes(q.total - q.used)
        );
        // the page: warning from 80 %, danger from 95 % (whole percents;
        // libewe's thresholds are "above")
        let m = meter(words, pct as f32)
            .icon("cloud")
            .value_text(format!("{pct}%"))
            .thresholds(Thresholds::high(79.5, 94.5));
        parts.push(Part::Divider);
        // `.ewe-row--block`: the row's padding, the meter across it
        parts.push(Part::Row(
            container(m)
                .padding(Padding::from([s.space_xs, s.space_s]))
                .width(Length::Fill)
                .into(),
        ));
    }
    p = p.push(style::group("Your account", well(parts), first));

    let out = danger_ghost(
        if app.busy == Busy::SignOut {
            "Signing out…"
        } else {
            "Sign out…"
        },
        "log-out",
        app.busy == Busy::SignOut,
        ControlSize::Sm,
        msg(Msg::AskSignOut),
    );
    p.push(style::group(
        "This computer",
        well(vec![Part::Row(
            style::row("Sign out of this computer", width)
                .description(
                    "Syncing stops here. Your files and settings stay on this computer and in your account.",
                )
                .trailing(out)
                .into(),
        )]),
        false,
    ))
    .push(style::note(
        "This computer appears in your Nextcloud under Settings → Security as “ewe”. Revoking it there signs this computer out.",
    ))
    .into()
}

fn signed_out<'a>(
    app: &'a SyncApp,
    mut p: ewe::widget::Page<'a, Message>,
    width: f32,
) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let sm = ControlSize::Sm;
    let mut first = true;
    if app.cloud.as_ref().is_some_and(|c| c.reason == "revoked") {
        p = p.push(alert(
            Tone::Warning,
            "Access was revoked",
            None,
            Some(
                "This computer’s access was revoked on the server. Sign in again to continue."
                    .into(),
            ),
            None,
            Vec::new(),
        ));
        first = false;
    }
    if app.keyring_trouble() {
        let state = app
            .cloud
            .as_ref()
            .map(|c| c.keyring_state.as_str())
            .unwrap_or("");
        let words = match state {
            "locked" => {
                "Your keyring is locked. An “Unlock keyring” prompt will appear: answer it with your login password. If it keeps rejecting that password, reset the keyring."
            }
            "unavailable" => {
                "No keyring is running. gnome-keyring must be installed and started for this session."
            }
            _ => {
                "The keyring refused the last sign-in. Reset it, sign out of the desktop and back in, then sign in here again."
            }
        };
        let action = if app.account.reset_done {
            button("Sign out of the desktop now")
                .size(sm)
                .on_press(msg(Msg::SessionLogout))
        } else {
            button("Reset the keyring")
                .size(sm)
                .on_press(msg(Msg::ResetKeyring))
        };
        p = p.push(alert(
            Tone::Warning,
            "The keyring needs attention",
            None,
            Some(words.into()),
            None,
            vec![action.into()],
        ));
        first = false;
    }

    // the sign-in card (a group with no heading and no well)
    let top = if first { 0.0 } else { s.space_md - s.space_s };
    p = p.push(container(sign_in_card(app)).padding(Padding {
        top,
        ..Padding::ZERO
    }));

    let providers = PROVIDERS.iter().map(|(name, url, note, glyph)| {
        Part::Row(
            style::row(*name, width)
                .description(*note)
                .tile(glyph)
                .trailing(icon("external-link").class(TextClass::Secondary))
                .on_press(msg(Msg::Provider(url)))
                .into(),
        )
    });
    // a divider between every two providers
    let mut parts = Vec::new();
    for (i, part) in providers.enumerate() {
        if i > 0 {
            parts.push(Part::Divider);
        }
        parts.push(part);
    }
    let head = container(
        section_header("No account yet?").description(
            "ewe Sync can’t create one: only a server’s own sign-up page can. Pick one, sign up in the browser, then come back and sign in.",
        ),
    )
    .width(Length::Fill);
    p.push(
        column![head, well(parts)]
            .spacing(s.space_s)
            .padding(Padding {
                top: s.space_md - s.space_s,
                ..Padding::ZERO
            }),
    )
    .push(style::note("Examples, not endorsements."))
    .into()
}

/// Server, name, password, then Sign in beside the browser way in; while the
/// browser flow runs, what to do and the sign-in page's address.
fn sign_in_card<'a>(app: &'a SyncApp) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let a = &app.account;
    let busy = app.busy == Busy::SignIn;
    let error = (!a.error.is_empty()).then(|| a.error.clone());
    let fields = column![
        text_field("cloud.example.org", a.server.clone())
            .label("Server address")
            .id(SERVER)
            .disabled(busy)
            .on_input(|v| msg(Msg::Server(v)))
            .on_submit(msg(Msg::SignIn)),
        text_field("", a.user.clone())
            .label("Username or email")
            .id(USER)
            .disabled(busy)
            .on_input(|v| msg(Msg::User(v)))
            .on_submit(msg(Msg::SignIn)),
        text_field("", a.password.clone())
            .label("Password")
            .id(PASSWORD)
            .secure(true)
            .disabled(busy)
            .error_maybe(error)
            .on_input(|v| msg(Msg::Password(v)))
            .on_submit(msg(Msg::SignIn)),
    ]
    .spacing(s.space_s + s.space_xs);

    let actions: Vec<Element<'a, Message>> = if busy && !a.via_browser {
        vec![disabled_busy("Signing in…")]
    } else if busy {
        vec![button("Cancel").ghost().on_press(msg(Msg::Cancel)).into()]
    } else {
        vec![
            button("Sign in")
                .primary()
                .on_press(msg(Msg::SignIn))
                .into(),
            tooltip(
                link("Sign in with the browser instead").on_press(msg(Msg::SignInBrowser)),
                "For accounts with two-step verification or single sign-on",
            )
            .into(),
        ]
    };
    // `.signin-actions`: 24px apart, wrapping in a narrow window
    let actions = ewe::iced::widget::Row::with_children(actions)
        .spacing(s.space_md)
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(s.space_s);
    let form = column![fields, actions].spacing(s.space_s + s.space_xs);

    // `.ewe-appwin__pane .ewe-card`: surface-overlay, as Overview's cards
    let mut c = card()
        .in_pane(true)
        .accent_icon("cloud")
        .title("Sign in to your Nextcloud")
        .description(
            "Self-hosted or from a provider. Your password goes to your server once, which gives this computer its own app password; the password itself is never kept.",
        )
        .push(form);
    if busy && a.via_browser {
        c = c.push(
            row![
                spinner().size(IconSize::Sm),
                text("Waiting for the browser… Finish signing in on your server, then come back here.")
                    .size(s.font_md)
                    .line_height(Pixels(s.line_md))
                    .class(TextClass::Secondary)
                    .width(Length::Fill),
            ]
            .spacing(s.space_s)
            .align_y(Alignment::Center),
        );
        if !app.login_url.is_empty() {
            let links: Vec<Element<'a, Message>> = vec![
                link("Open the sign-in page")
                    .external()
                    .on_press(msg(Msg::OpenLogin))
                    .into(),
                link("Copy the link").on_press(msg(Msg::CopyLogin)).into(),
            ];
            c = c.push(
                ewe::iced::widget::Row::with_children(links)
                    .spacing(s.space_md)
                    .align_y(Alignment::Center)
                    .wrap()
                    .vertical_spacing(s.space_s),
            );
        }
    }
    c.into()
}

/// "Sign out of …?" — everything stops syncing here; nothing is deleted.
pub fn dialog<'a>(app: &'a SyncApp) -> Option<Dialog<'a, Message>> {
    if app.pane != Pane::Account || !app.account.confirm_sign_out {
        return None;
    }
    let host = app
        .cloud
        .as_ref()
        .map(model::Cloud::host)
        .unwrap_or_default();
    let title = format!(
        "Sign out of {}?",
        if host.is_empty() {
            "your account"
        } else {
            host.as_str()
        }
    );
    Some(
        alert_dialog(title)
            .icon("log-out")
            .description(
                "Folders, settings, ewe Browser and ewe Safe stop syncing on this computer. Nothing is deleted: your files stay here and in your account, and everything picks up again when you sign in.",
            )
            .secondary_action("Cancel", msg(Msg::CancelSignOut))
            .primary_action("Sign out", msg(Msg::SignOut)),
    )
}
