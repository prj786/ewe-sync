//! The rail (Sidebar.svelte): the app's icon and the name, the sections with
//! a count when something there needs you, and in the footer who is signed
//! in with the state written under the name, then the version in Geist Mono.

use ewe::focus::{Ring, focusable};
use ewe::iced::widget::button as iced_button;
use ewe::prelude::*;
use ewe::theme::{Button as BtnClass, Text as TextClass};
use ewe::widget::{
    AvatarSize, Presence, avatar, column, container, ellipsis, row, side_nav, space, tooltip,
};

use crate::app::{Message, Pane, SyncApp};
use crate::model::{self, Dot};

pub fn view<'a>(app: &'a SyncApp, compact: bool) -> Element<'a, Message> {
    side_nav(&app.nav, app.pane)
        .on_select(Message::Go)
        .brand("Sync")
        .app("io.github.prj786.ewe-sync")
        .version(format!("Sync {}", env!("CARGO_PKG_VERSION")))
        .footer(who(app, compact))
        .compact(compact)
        .into()
}

/// The footer's button: the account's picture (or initial, or the user icon)
/// with a status dot, the name and the state line. A click opens Overview
/// (signed in) or Account.
fn who<'a>(app: &'a SyncApp, compact: bool) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let needs = app.needs();
    let line = model::status_line(app.cloud.as_ref(), app.busy, app.folders.as_ref(), &needs);
    let name = app
        .cloud
        .as_ref()
        .filter(|c| c.signed_in)
        .map(|c| c.name().to_string())
        .unwrap_or_default();

    let mut face = avatar(name.clone())
        .size(AvatarSize::Sm)
        .status(match line.dot {
            Dot::None => Presence::Online,
            Dot::Away => Presence::Away,
            Dot::Busy => Presence::Busy,
            Dot::Offline => Presence::Offline,
        });
    if name.is_empty() {
        // the user icon on the accent wash, as the page's plain `.ewe-avatar`
        face = face.icon("user").accent();
    } else if let Some(h) = &app.avatar {
        face = face.image(h.clone());
    } else {
        // the page's initial: the name's first letter, upper case
        face = face.label(
            name.chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_default(),
        );
    }

    let go = if app.signed_in() {
        Pane::Overview
    } else {
        Pane::Account
    };
    let content: Element<'a, Message> = if compact {
        container(face).center_x(Length::Fill).into()
    } else {
        let name_line = ellipsis(if name.is_empty() {
            "Not signed in".to_string()
        } else {
            name.clone()
        })
        .style(Type::BodyStrong)
        .width(Length::Fill);
        let mut texts = column![name_line].width(Length::Fill);
        if !name.is_empty() {
            let class = match line.tone {
                model::Tone::Warning => TextClass::Tone(Tone::Warning),
                model::Tone::Danger => TextClass::Tone(Tone::Danger),
                model::Tone::Muted => TextClass::Muted,
            };
            texts = texts.push(
                ellipsis(line.word.clone())
                    .style(Type::Caption)
                    .class(class)
                    .width(Length::Fill),
            );
        }
        row![face, texts]
            .spacing(s.space_s)
            .align_y(Alignment::Center)
            .into()
    };
    // `.who`: at least control-xl tall, xs × s inside, the rail item's hover
    let pad_y = s.space_xs;
    let pad_x = if compact { 0.0 } else { s.space_s };
    let inner =
        row![space().height(s.control_xl - 2.0 * pad_y), content].align_y(Alignment::Center);
    let b = iced_button(inner)
        .padding(Padding::from([pad_y, pad_x]))
        .width(Length::Fill)
        .class(BtnClass::Nav { selected: false })
        .on_press(Message::Go(go));
    let b = focusable(b)
        .on_activate(Message::Go(go))
        .ring(Ring::Inside)
        .radius(t.shape.secondary);
    if compact {
        let tip = if name.is_empty() {
            "Not signed in".to_string()
        } else {
            format!("{name} · {}", line.word)
        };
        tooltip(b, tip).into()
    } else {
        b.into()
    }
}
