//! Google (Google.svelte): the client file first (two steps: make it, save
//! it where ewe looks — and whether the one saved there is usable), then the
//! connection, which waits for that file. Words verbatim.

use ewe::iced::Pixels;
use ewe::iced::widget::{container, row, rule, text};
use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::{
    AvatarSize, Density, Well, avatar, badge, button, empty_state, icon_button, inline_alert, link,
    list, list_in, spinner, tooltip,
};

use crate::app::{Message, SyncApp};
use crate::google::{ClientState, Msg, gmail_line};
use crate::style;
use crate::view::accounts::{self, Step, kv, line, step_dot};

fn google(m: Msg) -> Message {
    Message::Google(m)
}

pub fn view<'a>(app: &'a SyncApp, width: f32) -> Element<'a, Message> {
    let narrow = style::narrow(width);
    let g = &app.google;
    let state = g.client_state();
    let mut p = style::page(width).title("Google").description(
        "Optional: Google Calendar, Gmail in Quick settings and Drive as a folder. Settings sync never uses Google.",
    );
    if state == ClientState::Invalid {
        p = p.push(
            inline_alert(Tone::Warning, "This file isn’t a Desktop client").description(
                "Download the client again from the console: pick Desktop app, then “Download JSON”, and save it as it is.",
            ),
        );
    }
    p = p.push(accounts::group(
        "Your Google client",
        None,
        client(app, narrow),
        state != ClientState::Invalid,
    ));
    p = p.push(accounts::group(
        "Connection",
        None,
        connection(app, narrow),
        false,
    ));
    if !g.error.is_empty() {
        p = p.push(
            inline_alert(Tone::Danger, "Couldn’t connect Google")
                .icon("circle-alert")
                .description(g.error.clone())
                .on_close(google(Msg::DismissError)),
        );
    }
    let mut note = "ewe ships no Google client of its own: you make one for yourself. A personal client needs no review; Google shows a warning once that you click through.".to_string();
    if g.signed_in() && state == ClientState::Valid {
        note.push_str(
            " A mail account set up on the Mail page comes before Gmail in Quick settings.",
        );
    }
    p.push(style::note(note)).into()
}

/// "Your Google client": make it, save it here.
fn client<'a>(app: &'a SyncApp, narrow: bool) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let g = &app.google;
    let state = g.client_state();
    let make = line("Create a Desktop client")
        .leading(
            step_dot(
                1,
                if state == ClientState::Missing {
                    Step::Current
                } else {
                    Step::Done
                },
            ),
            s.control_lg,
        )
        .description(
            "In the Google Cloud console, with the Calendar, Gmail and Drive APIs turned on.",
        )
        .trailing(style::trail("Open the console"))
        .trailing(icon("external-link").class(TextClass::Secondary))
        .on_press(google(Msg::OpenConsole))
        .narrow(narrow);
    let path = tooltip(
        text(g.path())
            .size(s.font_xs)
            .line_height(Pixels(s.line_xs))
            .font(ewe::font::MONO)
            .class(TextClass::Muted),
        g.full_path(),
    );
    let (dot, found) = match state {
        ClientState::Valid => (Step::Done, badge("Found").tone(Tone::Success)),
        ClientState::Invalid => (Step::Current, badge("Not usable").tone(Tone::Warning)),
        ClientState::Missing => (Step::Upcoming, badge("Missing").tone(Tone::Warning)),
    };
    let save = line("Save its file here")
        .leading(step_dot(2, dot), s.control_lg)
        .description_element(path)
        .trailing(found)
        .trailing(
            icon_button("copy", "Copy the path")
                .size(ControlSize::Sm)
                .on_press(google(Msg::CopyPath)),
        )
        .narrow(narrow);
    style::well([make.into(), save.into()])
}

/// "Connection": nothing yet, the account, or Connect and its browser step.
fn connection<'a>(app: &'a SyncApp, narrow: bool) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let g = &app.google;
    let sm = ControlSize::Sm;
    if g.client_state() != ClientState::Valid {
        return list([empty_state("globe", "Nothing to connect yet")
            .description("Save your client file first. ewe looks for it at the path above.")
            .compact()
            .action(
                button("Open the Google Cloud console")
                    .trailing_icon("external-link")
                    .size(sm)
                    .on_press(google(Msg::OpenConsole)),
            )
            .into()]);
    }
    let status = g.status.clone().unwrap_or_default();
    if g.signed_in() {
        let profile = &status["profile"];
        let name = profile["name"]
            .as_str()
            .filter(|n| !n.is_empty())
            .unwrap_or("Google")
            .to_string();
        let email = profile["email"].as_str().unwrap_or("").to_string();
        let mut face = avatar(name.clone()).size(AvatarSize::Lg);
        let picture = profile["picture"].as_str().unwrap_or("");
        face = match &g.picture {
            Some((url, h)) if !picture.is_empty() && url == picture => face.image(h.clone()),
            _ => face.label(
                name.chars()
                    .next()
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "G".into()),
            ),
        };
        let mut rows: Vec<(bool, Element<'a, Message>)> = vec![(
            false,
            line(name)
                .leading(face, s.control_2xl)
                .description(email)
                .density(Density::Tall)
                .trailing(
                    button("Disconnect")
                        .size(sm)
                        .on_press_maybe((!g.working).then_some(google(Msg::Disconnect))),
                )
                .narrow(narrow)
                .into(),
        )];
        rows.push((true, kv("Gmail", gmail_line(&status), false)));
        let reconnect = || {
            button("Reconnect")
                .size(sm)
                .on_press_maybe((!g.working).then_some(google(Msg::Reconnect)))
        };
        match status["mail"].as_str().filter(|m| !m.is_empty()) {
            Some("full") => rows.push((
                true,
                kv("Gmail permission", "Read, organise and send", false),
            )),
            Some("read") => rows.push((
                true,
                line("Gmail permission")
                    .description("Read only — reconnect to send")
                    .density(Density::Dense)
                    .trailing(reconnect())
                    .narrow(narrow)
                    .into(),
            )),
            Some(_) => rows.push((
                true,
                line("Gmail permission")
                    .description("None — reconnect to read and send mail")
                    .density(Density::Dense)
                    .trailing(reconnect())
                    .narrow(narrow)
                    .into(),
            )),
            None => {}
        }
        // Calendar writes events only with a personal client that was granted
        // it; one connected before Calendar can still read
        if status["client"].as_str() != Some("shipped") {
            let missing = |words: &'static str| {
                line("Calendar permission")
                    .description(words)
                    .density(Density::Dense)
                    .trailing(reconnect())
                    .narrow(narrow)
                    .into()
            };
            match status["calendar"].as_str().filter(|c| !c.is_empty()) {
                Some("full") => rows.push((
                    true,
                    kv("Calendar permission", "Read, add and change events", false),
                )),
                Some("read") => rows.push((
                    true,
                    missing(
                        "Read only — Calendar can show events, not add them, until you reconnect",
                    ),
                )),
                Some(_) => rows.push((true, missing("None — reconnect to see and add events"))),
                None => {}
            }
        }
        rows.push((false, kv("Drive folder", "~/Google Drive", true)));
        return well_with(rows);
    }
    let waiting = g.working;
    let mut r = line(if waiting {
        "Waiting for the browser…"
    } else {
        "Not connected"
    })
    .tile("globe")
    .description(if waiting {
        "Finish the consent in your browser, then come back here."
    } else {
        "Connect your Google account with your own client."
    })
    .narrow(narrow);
    r = if waiting {
        r.trailing(spinner().size(IconSize::Sm)).trailing(
            button("Cancel")
                .ghost()
                .size(sm)
                .on_press(google(Msg::CancelWait)),
        )
    } else {
        r.trailing(
            button("Connect")
                .primary()
                .size(sm)
                .on_press(google(Msg::Connect)),
        )
    };
    let mut rows: Vec<(bool, Element<'a, Message>)> = vec![(false, r.into())];
    if waiting && !app.consent_url.is_empty() {
        // `.link-row--inset`: under the row, inside its sides
        let links = row![
            link("Open the sign-in page")
                .external()
                .on_press(google(Msg::OpenConsent)),
            link("Copy the link").on_press(google(Msg::CopyConsent)),
        ]
        .spacing(s.space_md)
        .align_y(Alignment::Center);
        rows.push((
            false,
            container(links)
                .padding(Padding {
                    top: s.space_xs,
                    right: s.space_s,
                    bottom: s.space_s,
                    left: s.space_s,
                })
                .into(),
        ));
    }
    well_with(rows)
}

/// A list well whose rows say themselves whether a divider comes before them
/// (`<div class="ewe-list__divider">` where the page wrote one), every row
/// after the first `space-xxs` lower (`.ewe-list > * + .ewe-row`).
fn well_with<'a>(rows: Vec<(bool, Element<'a, Message>)>) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    for (i, (divider, r)) in rows.into_iter().enumerate() {
        if i == 0 {
            items.push(r);
            continue;
        }
        if divider {
            items.push(
                container(rule::horizontal(t.shape.border_1))
                    .padding(Padding {
                        top: s.space_xxs,
                        bottom: s.space_xxs,
                        left: s.space_s,
                        right: s.space_s,
                    })
                    .into(),
            );
        }
        items.push(
            container(r)
                .padding(Padding {
                    top: s.space_xxs,
                    ..Padding::ZERO
                })
                .into(),
        );
    }
    list_in(Well::InPane, false, items)
}
