//! Computers (Machines.svelte, pane id `machines`): every computer that keeps
//! its settings in this account, from the machine registry — which one this
//! is, which one saved the settings every computer gets, when each was seen.

use ewe::iced::widget::Column;
use ewe::prelude::*;
use ewe::widget::{
    Density, SkeletonShape, badge, button, container, empty_state, icon_button, list, list_row,
    page, row, skeleton,
};

use crate::app::{Message, Pane, SyncApp};
use crate::model::{self, Busy};
use crate::style;

pub fn view<'a>(app: &'a SyncApp) -> Element<'a, Message> {
    let signed_in = app.signed_in();
    let mut p = page()
        .title("Computers")
        .description("The computers signed in to your account. Each one gets the newest settings any of them saved.");
    if signed_in {
        p = p.action(
            icon_button("refresh-cw", "Refresh")
                .variant(ewe::theme::IconVariant::Secondary)
                .size(ControlSize::Md)
                .on_press_maybe((!app.machines_loading).then_some(Message::LoadMachines)),
        );
    }
    let title = if signed_in && !app.machines.is_empty() {
        format!("Your computers · {}", app.machines.len())
    } else {
        "Your computers".to_string()
    };
    let body: Element<'a, Message> = if !signed_in {
        list([empty_state("laptop", "Not signed in")
            .description("Sign in to see the computers that share your account.")
            .compact()
            .action(
                button("Sign in")
                    .size(ControlSize::Sm)
                    .on_press(Message::Go(Pane::Account)),
            )
            .into()])
    } else if !app.machines_loaded && app.machines.is_empty() {
        skeleton_rows(2)
    } else if app.machines.is_empty() {
        let back_up = button("Back up this computer")
            .size(ControlSize::Sm)
            .icon("arrow-up");
        let back_up = if app.busy == Busy::Sync {
            back_up.loading(true)
        } else {
            back_up
        };
        list([empty_state("laptop", "No computers yet")
            .description(
                "A computer joins this list when it backs up its settings. This one hasn’t yet.",
            )
            .compact()
            .action(back_up.on_press(Message::BackUp))
            .into()])
    } else {
        let now = model::now();
        let latest = app.sync["remote_machine"].as_str().unwrap_or("");
        style::well(app.machines.iter().map(|m| {
            let me = model::is_me(m, &app.me);
            let mut r = list_row(m.name.clone())
                .wrap(true)
                .description(model::machine_line(m, now))
                .tile("laptop")
                .active(me)
                .density(Density::Tall);
            if !latest.is_empty() && latest == m.name {
                r = r.trailing(badge("Saved the latest settings"));
            }
            if me {
                r = r.trailing(badge("This computer").tone(Tone::Accent));
            }
            r.into()
        }))
    };
    p.push(style::group(title, body, true)).into()
}

/// Loading rows (Skeleton card) in the shape of the rows that replace them:
/// a tile, a title and a line under it.
fn skeleton_rows<'a>(n: usize) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let widths = [0.6, 0.92, 0.4];
    let rows = (0..n).map(|i| {
        let texts = Column::new()
            .push(skeleton(SkeletonShape::Title).fraction(widths[i % 3]))
            .push(skeleton(SkeletonShape::Text).fraction(widths[(i + 1) % 3]))
            .width(Length::Fill);
        container(
            row![
                skeleton(SkeletonShape::Block)
                    .width(s.control_lg)
                    .height(s.control_lg),
                texts
            ]
            .spacing(s.space_s + s.space_xs)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([s.space_xs, s.space_s]))
        .into()
    });
    list(rows)
}
