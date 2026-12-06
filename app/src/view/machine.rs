//! Settings & apps (ThisMachine.svelte, pane id `machine`): this computer, and
//! its settings in the account — the backup, the last sync here, Auto-sync and
//! Restore. A two-computers conflict (or a sync error) comes first, under the
//! title; the page action (Back up / Sync now) steps aside while a conflict is
//! open. Words verbatim.
//!
//! The parts both 2b panes draw the page's way live here too ([`well`] with
//! the page's own dividers, [`kv_row`], [`alert`] with a body and wrapping
//! actions, the ghost danger button).

use ewe::iced::widget::button as iced_button;
use ewe::iced::{Pixels, widget::text::Wrapping};
use ewe::prelude::*;
use ewe::theme::{Button as BtnClass, Container, Text as TextClass};
use ewe::widget::{
    ButtonMetrics, Dialog, SkeletonShape, Well, badge, button, column, container,
    dialog as confirm, ellipsis, empty_state, list, list_in, row, rule, scrollable, skeleton,
    space, spinner, switch, text,
};

use crate::app::{Message, Pane, SyncApp};
use crate::machine::{Facts, Msg};
use crate::model::{self, Busy};
use crate::style;

const TITLE: &str = "Settings & apps";
const DESC: &str = "Your look, bar, displays, keyboard and the apps you use, kept in your account.";

fn msg(m: Msg) -> Message {
    Message::Machine(m)
}

pub fn view<'a>(app: &'a SyncApp, width: f32) -> Element<'a, Message> {
    let f = app.machine_facts();
    let signed_in = app.signed_in();
    let read = !app.sync.is_null();
    let now = model::now();
    let mut p = style::page(width).title(TITLE).description(DESC);
    if signed_in && read && f.conflict.is_none() {
        p = p.action(sync_action(app, &f));
    }
    // the first block under the header has no top margin (`.page >
    // .ewe-headerbar + *`)
    let mut first = true;
    if signed_in && read {
        if let Some(kind) = f.conflict {
            p = p.push(conflict(app, &f, kind, now));
            first = false;
        } else if !f.error.is_empty() {
            p = p.push(sync_error(app, &f));
            first = false;
        }
        if app.busy == Busy::Restore {
            p = p.push(alert(
                Tone::Info,
                "Restoring…",
                None,
                Some("The desktop re-themes and reloads as the settings land.".into()),
                None,
                Vec::new(),
            ));
            first = false;
        }
    }

    let dash = |v: &str| {
        if v.is_empty() {
            "—".to_string()
        } else {
            v.to_string()
        }
    };
    p = p.push(style::group(
        "This computer",
        well(vec![
            Part::Row(kv_row("Name", kv_text(dash(&app.me.name), false))),
            Part::Row(kv_row(
                "ewe version",
                kv_text(dash(&app.me.ewe_version), true),
            )),
        ]),
        first,
    ));

    if !signed_in {
        return p
            .push(style::group(
                "In your account",
                list([empty_state("cloud-off", "Not signed in")
                    .description(
                        "Sign in to keep your settings and apps in your account and bring them back on any computer.",
                    )
                    .compact()
                    .action(
                        button("Sign in")
                            .size(ControlSize::Sm)
                            .on_press(Message::Go(Pane::Account)),
                    )
                    .into()]),
                false,
            ))
            .into();
    }
    if !read {
        return p
            .push(style::group("In your account", skeleton_rows(3), false))
            .into();
    }

    let sync = &app.sync;
    let modified = sync["remote_modified"].clone();
    let backup = if f.has_remote {
        let at = model::fmt_time(&modified, now);
        if at.is_empty() || modified.as_str().is_some_and(str::is_empty) {
            format!("Saved by {}", f.saved_by)
        } else {
            format!("Saved by {} · {at}", f.saved_by)
        }
    } else {
        "None yet".to_string()
    };
    let synced = sync["local_synced_at"].clone();
    let last: Element<'a, Message> = if synced.as_str().is_some_and(|s| !s.is_empty()) {
        let s = ewe::theme::tokens().size;
        let mut r = row![kv_text(model::fmt_time(&synced, now), false)]
            .spacing(s.space_s)
            .align_y(Alignment::Center);
        if sync["in_sync"].as_bool() == Some(true) {
            r = r.push(badge("Up to date").tone(Tone::Success));
        }
        r.into()
    } else {
        kv_text("Never".to_string(), false)
    };
    let enabled = sync["enabled"].as_bool().unwrap_or(false);
    let mut parts = vec![
        Part::Row(kv_row("Backup", kv_text(backup, false))),
        Part::Row(kv_row("Last synced here", last)),
        Part::Divider,
        Part::Row(
            style::row("Auto-sync", width)
                .description(
                    "Back up whenever something changes; bring the account’s copy back at sign-in when it’s newer.",
                )
                .trailing(switch(enabled).on_toggle(|v| msg(Msg::Auto(v))))
                .into(),
        ),
    ];
    if f.conflict.is_none() && f.has_remote {
        parts.push(Part::Row(
            style::row("Restore from your account", width)
                .description("Replace this computer’s settings with the copy in your account.")
                .trailing(
                    button("Restore…")
                        .size(ControlSize::Sm)
                        .on_press(msg(Msg::AskRestore)),
                )
                .into(),
        ));
    }
    p.push(style::group("In your account", well(parts), false))
        .push(style::note(
            "Apps in your settings appear in Komble → For you after a restore. Nothing installs by itself.",
        ))
        .into()
}

/// The page action: Back up this computer (never synced) or Sync now. Busy
/// keeps the accent and the click does nothing (the page's `aria-disabled`).
fn sync_action<'a>(app: &SyncApp, f: &Facts) -> Element<'a, Message> {
    let busy = app.busy == Busy::Sync;
    if f.never_synced {
        let b = if busy {
            button("Backing up…").loading(true)
        } else {
            button("Back up this computer").icon("arrow-up")
        };
        b.primary().on_press(msg(Msg::BackUp)).into()
    } else {
        let b = if busy {
            button("Syncing…").loading(true)
        } else {
            button("Sync now").icon("refresh-cw")
        };
        b.primary()
            .on_press_maybe((!app.passive()).then_some(Message::SyncNow))
            .into()
    }
}

/// The decision: whose settings this computer keeps.
fn conflict<'a>(
    app: &SyncApp,
    f: &Facts,
    kind: &str,
    now: jiff::Timestamp,
) -> Element<'a, Message> {
    let modified = &app.sync["remote_modified"];
    let at = match model::fmt_time(modified, now) {
        t if t.is_empty() => String::new(),
        t => format!(" {t}"),
    };
    let title = if kind == "remote-exists" {
        "Your account already has settings"
    } else if f.mine == Some(true) {
        "Your account has a different copy of these settings"
    } else {
        "Two computers changed your settings"
    };
    let body = if kind == "remote-exists" {
        format!(
            "Saved by {}{at}. This computer has never synced. Choose which settings to keep; nothing syncs until you do.",
            f.saved_by
        )
    } else if f.mine == Some(true) {
        format!(
            "This computer saved it{at}, but it isn’t the copy this computer last synced. Choose which one to keep."
        )
    } else if f.mine.is_none() && !f.other.is_empty() && f.other == app.me.name {
        format!(
            "“{}” saved newer settings{at}. That is this computer’s name, but another computer may share it. Choose which settings to keep.",
            f.other
        )
    } else {
        let who = if f.other.is_empty() {
            "Another computer"
        } else {
            f.other.as_str()
        };
        format!(
            "{who} saved newer settings{at}. Choose which ones this computer keeps; nothing syncs until you do."
        )
    };
    let sm = ControlSize::Sm;
    let mut actions: Vec<Element<'a, Message>> = Vec::new();
    if f.has_remote {
        actions.push(
            button(f.use_label.clone())
                .size(sm)
                .on_press(msg(Msg::AskRestore))
                .into(),
        );
    }
    actions.push(
        button("Keep this computer’s settings")
            .size(sm)
            .on_press(msg(Msg::KeepMine))
            .into(),
    );
    alert(Tone::Warning, title, None, Some(body), None, actions)
}

/// The settings didn't sync: why, what to do, and what the server said.
fn sync_error<'a>(app: &SyncApp, f: &Facts) -> Element<'a, Message> {
    let (reason, hint) = model::settings_error(&f.error);
    let sm = ControlSize::Sm;
    let mut actions: Vec<Element<'a, Message>> = vec![
        button("Try again")
            .size(sm)
            .on_press(Message::SyncNow)
            .into(),
    ];
    if f.error == "no-provider" {
        actions.push(
            button("Open Account")
                .size(sm)
                .on_press(Message::Go(Pane::Account))
                .into(),
        );
    } else {
        actions.push(
            button(if app.machine.details {
                "Hide details"
            } else {
                "Details"
            })
            .size(sm)
            .ghost()
            .on_press(msg(Msg::Details))
            .into(),
        );
    }
    let log = app.machine.details.then(|| error_log(f.error.clone()));
    alert(
        Tone::Danger,
        format!("Your settings didn’t sync: {reason}"),
        Some("circle-alert"),
        Some(hint.to_string()),
        log,
        actions,
    )
}

/// "Restore settings from …?" — the account's copy replaces this computer's;
/// the current one is kept as a backup beside it.
pub fn dialog<'a>(app: &'a SyncApp) -> Option<Dialog<'a, Message>> {
    if app.pane != Pane::Machine || !app.machine.confirm_restore {
        return None;
    }
    let f = app.machine_facts();
    let title = if f.mine == Some(true) || f.other.is_empty() {
        "Restore settings from your account?".to_string()
    } else {
        format!("Restore settings from {}?", f.other)
    };
    Some(
        confirm(title)
            .icon("arrow-down")
            .description(
                "This computer’s settings are replaced with the copy in your account. The current ones are kept as a backup next to it.",
            )
            .secondary_action("Cancel", msg(Msg::CancelRestore))
            .primary_action("Restore settings", msg(Msg::Restore)),
    )
}

// ── the page's parts (both 2b panes) ────────────────────────────────────────

/// One thing in a list well: a row, or the page's explicit
/// `.ewe-list__divider` (a well here has dividers only where the page put one).
pub enum Part<'a> {
    Row(Element<'a, Message>),
    Divider,
}

/// A list well with the page's dividers: rows sit `space-xxs` apart (`.ewe-list
/// > * + .ewe-row`), a divider is 1px `border-subtle` with `space-xxs` around it
/// and `space-s` in from the sides.
pub fn well<'a>(parts: Vec<Part<'a>>) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    for part in parts {
        match part {
            Part::Row(r) => items.push(if items.is_empty() {
                r
            } else {
                container(r)
                    .padding(Padding {
                        top: s.space_xxs,
                        ..Padding::ZERO
                    })
                    .into()
            }),
            Part::Divider => items.push(
                container(rule::horizontal(t.shape.border_1))
                    .padding(Padding {
                        top: s.space_xxs,
                        bottom: s.space_xxs,
                        left: s.space_s,
                        right: s.space_s,
                    })
                    .into(),
            ),
        }
    }
    list_in(Well::InPane, false, items)
}

/// A key–value row in a well (KV.svelte, `.kv-row`): the key in `text-muted`
/// at its own width, the value at the right; at least `control-md` tall.
pub fn kv_row<'a>(key: &str, value: Element<'a, Message>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let k = text(key.to_string())
        .size(s.font_md)
        .line_height(Pixels(s.line_md))
        .wrapping(Wrapping::None)
        .class(TextClass::Muted);
    let v = container(value).align_right(Length::Fill);
    // a strut for the minimum height beside the content (iced has no min-height)
    let line = row![
        space().height(s.control_md - 2.0 * s.space_xs),
        row![k, v]
            .spacing(s.space_s + s.space_xs)
            .align_y(Alignment::Center)
            .width(Length::Fill),
    ]
    .align_y(Alignment::Center);
    container(line)
        .padding(Padding::from([s.space_xs, s.space_s]))
        .width(Length::Fill)
        .into()
}

/// A value in a key–value row: `font-size-s`, `text-primary`, one line that
/// ends in an ellipsis; technical values in Geist Mono.
pub fn kv_text<'a>(value: String, mono: bool) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let mut e = ellipsis(value)
        .size(s.font_s)
        .line_height(Pixels(s.line_s))
        .class(TextClass::Primary);
    if mono {
        e = e.font(ewe::font::MONO);
    }
    e.into()
}

/// An inline alert the page's way (Alert.svelte): the tone's glyph (or
/// `icon`), the title, the description, then anything else the page put in
/// the description (`body`: an error log), then the actions — which wrap onto
/// another line when the window is narrow (`.ewe-alert__actions { flex-wrap }`).
/// libewe's `inline_alert` has no body and no wrap (docs/SYNC-LIBEWE.md).
pub fn alert<'a>(
    tone: Tone,
    title: impl Into<String>,
    icon_name: Option<&'a str>,
    description: Option<String>,
    body: Option<Element<'a, Message>>,
    actions: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let title_class = if tone == Tone::Neutral {
        TextClass::Primary
    } else {
        TextClass::Tone(tone)
    };
    let mut col = column![styled(Type::BodyStrong, title.into()).class(title_class)]
        .spacing(s.space_xxs)
        .width(Length::Fill);
    // the body sits inside the description (`.ewe-alert__desc > pre`): only
    // its own `space-xs` above it
    let mut desc = column![].width(Length::Fill);
    if let Some(d) = description {
        desc = desc.push(styled(Type::Body, d).class(TextClass::Primary));
    }
    if let Some(b) = body {
        desc = desc.push(container(b).padding(Padding {
            top: s.space_xs,
            ..Padding::ZERO
        }));
    }
    col = col.push(desc);
    if !actions.is_empty() {
        col = col.push(
            container(
                ewe::iced::widget::Row::with_children(actions)
                    .spacing(s.space_s)
                    .align_y(Alignment::Center)
                    .wrap()
                    .vertical_spacing(s.space_s),
            )
            .padding(Padding {
                top: s.space_xs,
                ..Padding::ZERO
            }),
        );
    }
    let glyph = container(
        icon(icon_name.unwrap_or(ewe::widget::alert::default_icon(tone)))
            .class(TextClass::Tone(tone)),
    )
    .padding(Padding {
        top: t.shape.border_1,
        ..Padding::ZERO
    });
    let side = s.space_s + s.space_xs;
    container(
        row![glyph, col]
            .spacing(s.space_s)
            .align_y(Alignment::Start),
    )
    .padding(Padding {
        top: s.space_s,
        right: side,
        bottom: s.space_s,
        left: side,
    })
    .width(Length::Fill)
    .class(Container::Alert(tone))
    .into()
}

/// What the server or the tool said, under an error (`.ewe-alert .error-log`):
/// Geist Mono `font-size-xs` in `text-secondary`, at most ten lines, scrolling.
pub fn error_log<'a>(raw: String) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let words = text(raw)
        .font(ewe::font::MONO)
        .size(s.font_xs)
        .line_height(Pixels(s.line_xs))
        .class(TextClass::Secondary)
        .width(Length::Fill);
    container(scrollable(words).width(Length::Fill))
        .max_height(10.0 * s.line_xs)
        .width(Length::Fill)
        .into()
}

/// A ghost button in `danger` (`.ewe-btn--ghost.danger-text`): `danger-subtle`
/// under the pointer, `text-disabled` when off. Busy shows a spinner and the
/// ongoing words, and the click does nothing (the page's `aria-disabled`).
pub fn danger_ghost<'a>(
    label: &str,
    icon_name: &'a str,
    loading: bool,
    size: ControlSize,
    on_press: Message,
) -> Element<'a, Message> {
    let m: ButtonMetrics = size.button();
    let words = text(label.to_string())
        .size(m.font_size)
        .line_height(Pixels(m.line_height))
        .font(ewe::font::sans(ewe::iced::font::Weight::Medium))
        .wrapping(Wrapping::None);
    let lead: Element<'a, Message> = if loading {
        // `.ewe-spinner--sm`: the accent arc
        spinner().size(size.icon_size()).into()
    } else {
        icon(icon_name).px(m.icon).into()
    };
    let content = row![lead, words].spacing(m.gap).align_y(Alignment::Center);
    let class = BtnClass::custom(move |th: &ewe::Theme, status| {
        use ewe::iced::widget::button::{Catalog, Status};
        // busy is not off: it keeps the look at rest (`aria-disabled`)
        let status = if loading { Status::Active } else { status };
        let c = th.colors();
        let mut st = <ewe::Theme as Catalog>::style(th, &BtnClass::Ghost, status);
        st.text_color = ewe::theme::color(match status {
            Status::Disabled => c.text_disabled,
            _ => c.danger,
        });
        if matches!(status, Status::Hovered | Status::Pressed) {
            st.background = Some(ewe::theme::bg(c.danger_subtle));
        }
        st
    });
    let b = iced_button(container(content).center_y(Length::Fill))
        .padding(Padding::from([0.0, m.padding_x]))
        .height(m.height)
        .class(class)
        .on_press_maybe((!loading).then_some(on_press.clone()));
    ewe::focus::focusable(b)
        .on_activate_maybe((!loading).then_some(on_press))
        .ring(ewe::focus::Ring::Outside)
        .radius(ewe::theme::tokens().shape.primary)
        .into()
}

/// A primary button that is off, with a spinner: the page's `<button
/// disabled>` with `ewe-spinner` (Signing in…). libewe's `loading` keeps the
/// variant's look; this is the disabled one.
pub fn disabled_busy<'a>(label: &str) -> Element<'a, Message> {
    let m: ButtonMetrics = ControlSize::Md.button();
    let words = text(label.to_string())
        .size(m.font_size)
        .line_height(Pixels(m.line_height))
        .font(ewe::font::sans(ewe::iced::font::Weight::Medium))
        .wrapping(Wrapping::None);
    // `.ewe-spinner--sm`: the accent arc, on the disabled button
    let content = row![spinner().size(ControlSize::Md.icon_size()), words]
        .spacing(m.gap)
        .align_y(Alignment::Center);
    iced_button(container(content).center_y(Length::Fill))
        .padding(Padding::from([0.0, m.padding_x]))
        .height(m.height)
        .class(BtnClass::Primary)
        .into()
}

/// Loading rows without a tile (SkelRows.svelte `tile={false}`): a title and
/// a line, the widths stepping 60 / 92 / 40 %, the page's dividers between.
fn skeleton_rows<'a>(n: usize) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let widths = [0.6, 0.92, 0.4];
    let mut parts = Vec::new();
    for i in 0..n {
        if i > 0 {
            parts.push(Part::Divider);
        }
        let texts = column![
            skeleton(SkeletonShape::Title).fraction(widths[i % 3]),
            skeleton(SkeletonShape::Text).fraction(widths[(i + 1) % 3]),
        ]
        .width(Length::Fill);
        parts.push(Part::Row(
            container(row![space().height(s.control_lg - 2.0 * s.space_xs), texts])
                .padding(Padding::from([s.space_xs, s.space_s]))
                .width(Length::Fill)
                .into(),
        ));
    }
    well(parts)
}
