//! Overview (Overview.svelte): everything the account keeps, on one page.
//! Signed out it says what signing in brings; on a new computer whose account
//! holds a backup it offers to bring everything back; on the first computer
//! it offers the folders worth keeping. Above everything else, "Needs you":
//! every open problem as one alert with the action that resolves it. Then the
//! account and what syncs on this computer, one row each. Words verbatim.

use ewe::iced::Pixels;
use ewe::iced::font::Weight;
use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::{
    Density, Rich, Thresholds, avatar, badge, button, card, checkbox, column, container,
    helper_line, inline_alert, meter, rich_text, row, span, spinner, switch,
};

use crate::app::{Message, Pane, SyncApp};
use crate::model::{self, Busy, Need};
use crate::style;

const SIGNED_IN: &str = "Everything your account keeps, and whether it’s up to date.";
const SIGNED_OUT: &str = "One account for everything that’s yours.";

pub fn view<'a>(app: &'a SyncApp, width: f32) -> Element<'a, Message> {
    let signed_in = app.signed_in();
    let welcome = app.welcome_shown();
    let mut p = style::page(width)
        .title("Overview")
        .description(if signed_in { SIGNED_IN } else { SIGNED_OUT });
    if signed_in && !welcome {
        p = p.action(sync_now(app));
    }
    let Some(cloud) = app.cloud.as_ref().filter(|c| c.signed_in) else {
        return p.push(promise()).into();
    };
    let now = model::now();

    // Needs you: the welcome card already asks the settings question
    let needs: Vec<Need> = app
        .needs()
        .into_iter()
        .filter(|n| !(matches!(n, Need::Settings { .. }) && welcome))
        .collect();
    if !needs.is_empty() || cloud.offline {
        p = p.push(needs_you(&needs, cloud.offline, now));
    }

    if welcome {
        p = p.push(style::accent_outline(welcome_card(app, now)));
    } else if model::is_first_machine(app.cloud.as_ref(), &app.sync, app.folders.as_ref())
        && !app.prefs.start_dismissed
    {
        p = p.push(style::accent_outline(first_card(app)));
    }

    p = p.push(account(app, width));
    p = p.push(style::group(
        "On this computer",
        on_this_computer(app, &needs, now, width),
        false,
    ));
    p.push(style::note("Every computer you sign in to gets the same things. Each one can turn any of them off for itself."))
        .into()
}

/// The page action: one Sync now for everything (busy keeps the accent).
fn sync_now<'a>(app: &SyncApp) -> Element<'a, Message> {
    if app.busy == Busy::Sync {
        button("Syncing…")
            .primary()
            .loading(true)
            .on_press(Message::SyncNow)
            .into()
    } else {
        button("Sync now")
            .primary()
            .icon("refresh-cw")
            .on_press_maybe((!app.passive()).then_some(Message::SyncNow))
            .into()
    }
}

/// One line of a card's list (`.promise__list`): an accent icon, the thing
/// in medium weight, then what it is.
fn promise_line<'a>(glyph: &'a str, strong: &str, rest: &str) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let c = &t.color;
    let words: Rich<'a, (), Message> = rich_text([
        span(strong.to_string())
            .font(ewe::font::sans(Weight::Medium))
            .color(ewe::theme::color(c.text_primary)),
        span(format!(" · {rest}")).color(ewe::theme::color(c.text_secondary)),
    ])
    .size(s.font_s)
    .line_height(Pixels(s.line_s));
    // the icon sits on the first line's middle
    let lift = (s.line_s - s.icon_sm) / 2.0;
    row![
        container(icon(glyph).px(s.icon_sm).class(TextClass::Accent)).padding(Padding {
            top: lift,
            ..Padding::ZERO
        }),
        words
    ]
    .spacing(s.space_s)
    .align_y(Alignment::Start)
    .into()
}

fn lines<'a>(items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    ewe::iced::widget::Column::with_children(items)
        .spacing(s.space_s)
        .into()
}

/// Signed out: what signing in brings.
fn promise<'a>() -> Element<'a, Message> {
    card()
        .in_pane(true)
        .accent_icon("cloud")
        .title("Sign in once. Everything follows.")
        .description(
            "Your settings, your apps, your passwords and your folders live in your own Nextcloud. \
             Sign in on any computer and they come back.",
        )
        .push(lines(vec![
            promise_line(
                "sliders-horizontal",
                "Settings & apps",
                "your look, bar, displays, keyboard and the apps you use",
            ),
            promise_line(
                "lock",
                "Passwords",
                "Safe keeps them encrypted in your account",
            ),
            promise_line(
                "folder",
                "Folders",
                "Documents, Desktop, any folder you choose",
            ),
        ]))
        .action(
            button("Sign in")
                .primary()
                .on_press(Message::Go(Pane::Account)),
        )
        .into()
}

/// "Needs you": one alert per open problem, each with what resolves it.
fn needs_you<'a>(needs: &[Need], offline: bool, now: jiff::Timestamp) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let sm = ControlSize::Sm;
    let mut col = ewe::iced::widget::Column::new().spacing(s.space_s);
    if needs.len() > 1 {
        col = col.push(
            container(
                styled(Type::Overline, format!("Needs you · {}", needs.len()))
                    .class(TextClass::Muted),
            )
            .padding(Padding::from([0.0, s.space_s])),
        );
    }
    if offline {
        col = col.push(inline_alert(Tone::Neutral, "Offline").icon("cloud-off").description(
            "Your server didn’t answer, so this shows what was known at the last check. Everything syncs again when it answers.",
        ));
    }
    for it in needs {
        let alert = match it {
            Need::Conflict { key, name, files } => {
                let (file, _) =
                    model::conflict_file(files.first().map(String::as_str).unwrap_or(""));
                let body = if files.len() == 1 {
                    format!(
                        "{file} was edited on this computer and somewhere else. Both copies are kept until you choose one."
                    )
                } else {
                    format!(
                        "{} files were edited on this computer and somewhere else. Both copies of each are kept until you choose.",
                        files.len()
                    )
                };
                inline_alert(Tone::Warning, format!("{name} changed in two places"))
                    .description(body)
                    .action(
                        button(if files.len() == 1 {
                            "Choose a copy"
                        } else {
                            "Choose copies"
                        })
                        .size(sm)
                        .on_press(Message::OpenFolder(key.clone())),
                    )
            }
            Need::Error { key, name, raw } => {
                let e = model::folder_error(raw);
                inline_alert(Tone::Danger, format!("Couldn’t sync {name}: {}", e.reason))
                    .icon("circle-alert")
                    .description(e.hint)
                    .action(
                        button("Try again")
                            .size(sm)
                            .on_press(Message::Retry(key.clone(), name.clone())),
                    )
                    .action(
                        button("See details")
                            .size(sm)
                            .ghost()
                            .on_press(Message::OpenFolder(key.clone())),
                    )
            }
            Need::Waiting { key, name, message } => {
                inline_alert(Tone::Warning, format!("Sync {name} here?"))
                    .description(message.clone())
                    .action(
                        button("See the folder")
                            .size(sm)
                            .on_press(Message::OpenFolder(key.clone())),
                    )
            }
            Need::Settings {
                conflict,
                machine,
                mine,
                when,
            } => {
                let who = model::settings_who(machine, *mine);
                let at = if when.is_empty() {
                    String::new()
                } else {
                    format!(" {}", model::fmt_time(&when.clone().into(), now))
                };
                let (title, body) = if *conflict == "remote-exists" {
                    (
                        "Your account already has settings",
                        format!(
                            "Saved by {who}{at}. Choose which settings this computer keeps; nothing syncs until you do."
                        ),
                    )
                } else {
                    let who = if who == "this computer" {
                        "This computer".to_string()
                    } else {
                        who
                    };
                    (
                        "Two computers changed your settings",
                        format!(
                            "{who} saved newer settings{at}. Choose which ones to keep; nothing syncs until you do."
                        ),
                    )
                };
                inline_alert(Tone::Warning, title).description(body).action(
                    button("Choose settings")
                        .size(sm)
                        .on_press(Message::Go(Pane::Machine)),
                )
            }
            Need::SettingsError { raw } => {
                let (reason, hint) = model::settings_error(raw);
                inline_alert(Tone::Danger, format!("Your settings didn’t sync: {reason}"))
                    .icon("circle-alert")
                    .description(hint)
                    .action(button("Try again").size(sm).on_press(Message::SyncNow))
                    .action(
                        button("See details")
                            .size(sm)
                            .ghost()
                            .on_press(Message::Go(Pane::Machine)),
                    )
            }
        };
        col = col.push(alert);
    }
    col.into()
}

/// A new computer whose account holds a backup: "Welcome back".
fn welcome_card<'a>(app: &'a SyncApp, now: jiff::Timestamp) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let preview = app.preview.as_ref().filter(|p| p.exists);
    let desc = match preview {
        Some(p) => format!(
            "Your account has everything from “{}”, saved {}. Bring it to this computer?",
            p.machine
                .as_str()
                .filter(|m| !m.is_empty())
                .unwrap_or("your other computer"),
            model::fmt_time(&p.modified, now)
        ),
        None => "Your account has a backup from another computer. Bring it to this computer?"
            .to_string(),
    };
    let body: Element<'a, Message> = match preview {
        Some(p) => {
            let mut items = vec![promise_line(
                "check",
                "Settings and look",
                "theme, bar, displays, keyboard, shortcuts",
            )];
            if p.apps > 0 {
                let what = format!("{} app{}", p.apps, if p.apps == 1 { "" } else { "s" });
                items.push(promise_line(
                    "check",
                    &what,
                    "waiting in Komble; nothing installs by itself",
                ));
            }
            if !p.folders.is_empty() {
                let bytes: f64 = p.folders.iter().filter_map(|f| f.size).sum();
                let names: Vec<&str> = p.folders.iter().map(|f| f.name.as_str()).collect();
                let what = format!(
                    "{} folder{}",
                    p.folders.len(),
                    if p.folders.len() == 1 { "" } else { "s" }
                );
                let size = if bytes > 0.0 {
                    format!(" · {} to download", model::fmt_bytes(bytes))
                } else {
                    String::new()
                };
                items.push(promise_line(
                    "check",
                    &what,
                    &format!("{}{size}", names.join(", ")),
                ));
            }
            if p.safe {
                items.push(promise_line(
                    "check",
                    "Passwords",
                    "in Safe, after you unlock it",
                ));
            }
            lines(items)
        }
        None => row![
            spinner().size(IconSize::Sm),
            styled(Type::Body, "Reading what’s in your account…").class(TextClass::Secondary)
        ]
        .spacing(s.space_s)
        .align_y(Alignment::Center)
        .into(),
    };
    let busy = app.busy != Busy::Idle;
    let bring = if app.busy == Busy::Restore {
        button("Bringing it back…")
            .primary()
            .loading(true)
            .on_press(Message::BringBack)
    } else {
        button("Bring everything back")
            .primary()
            .on_press_maybe((!app.passive()).then_some(Message::BringBack))
    };
    card()
        .in_pane(true)
        .accent_icon("cloud-download")
        .title("Welcome back")
        .description(desc)
        .push(body)
        .action(
            button("Not now")
                .ghost()
                .on_press_maybe((!busy).then_some(Message::NotNow)),
        )
        .action(bring)
        .into()
}

/// The first computer: choose the folders to keep.
fn first_card<'a>(app: &'a SyncApp) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let mut c = card()
        .in_pane(true)
        .accent_icon("sparkles")
        .title("Keep your files in your account")
        .description(
            "Pick the folders to keep. They stay right where they are on this computer, and appear on every computer \
             you sign in to. Your settings are backed up too.",
        );
    if !app.suggestions.is_empty() {
        let picks: Vec<Element<'a, Message>> = app
            .suggestions
            .iter()
            .map(|sg| {
                let size = match sg.size {
                    Some((bytes, more)) => format!(
                        " · {}{}",
                        if more { "more than " } else { "" },
                        model::fmt_bytes(bytes)
                    ),
                    None => String::new(),
                };
                let already = if sg.in_account {
                    " · already in your account"
                } else {
                    ""
                };
                let local = sg.local.clone();
                checkbox(sg.name.clone(), sg.picked)
                    .description(format!("{}{size}{already}", sg.local))
                    .on_toggle(move |v| Message::Pick(local.clone(), v))
                    .into()
            })
            .collect();
        c = c.push(ewe::iced::widget::Column::with_children(picks).spacing(s.space_s));
        // what the picked folders add to the account, against the free space
        let picked: f64 = app
            .suggestions
            .iter()
            .filter(|sg| sg.picked)
            .map(|sg| {
                (sg.size.map(|z| z.0).unwrap_or(0.0) - sg.remote_size.unwrap_or(0.0)).max(0.0)
            })
            .sum();
        let free = app
            .cloud
            .as_ref()
            .and_then(|c| c.quota)
            .filter(|q| q.total > 0.0)
            .map(|q| (q.total - q.used).max(0.0));
        if let Some(free) = free
            && picked > free
        {
            c = c.push(helper_line(
                format!(
                    "That’s about {}, and your account has {} free. Pick fewer folders, or make room in your account first.",
                    model::fmt_bytes(picked),
                    model::fmt_bytes(free)
                ),
                true,
            ));
        }
    }
    let busy = app.busy != Busy::Idle;
    let start = if app.busy == Busy::Folders {
        button("Starting…")
            .primary()
            .loading(true)
            .on_press(Message::StartSyncing)
    } else {
        button("Start syncing")
            .primary()
            .on_press_maybe((!app.passive()).then_some(Message::StartSyncing))
    };
    c.action(
        button("Not now")
            .ghost()
            .on_press_maybe((!busy).then_some(Message::SkipStart)),
    )
    .action(start)
    .into()
}

/// The account: who, where, how much room.
fn account<'a>(app: &'a SyncApp, width: f32) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let c = app.cloud.as_ref().cloned().unwrap_or_default();
    let name = if c.name().is_empty() {
        "?".to_string()
    } else {
        c.name().to_string()
    };
    let mut face = avatar(name.clone()).px(s.control_xl);
    face = match &app.avatar {
        Some(h) => face.image(h.clone()),
        None => face.label(
            name.chars()
                .next()
                .map(|ch| ch.to_uppercase().to_string())
                .unwrap_or_default(),
        ),
    };
    let mut r = style::row(name, width)
        .active(true)
        .description(format!(
            "{} · {}",
            c.host(),
            if c.offline { "offline" } else { "signed in" }
        ))
        .leading(face)
        .density(Density::Tall);
    if let Some(q) = c.quota.filter(|q| q.total > 0.0) {
        let pct = q.relative.clamp(0.0, 100.0).round() as f32;
        let words: Rich<'a, (), Message> = rich_text([
            span(format!("{} free", model::fmt_bytes(q.total - q.used)))
                .font(ewe::font::sans(Weight::Medium))
                .color(ewe::theme::color(t.color.text_primary)),
            span(format!(" of {}", model::fmt_bytes(q.total)))
                .color(ewe::theme::color(t.color.text_muted)),
        ])
        .size(s.font_xs)
        .line_height(Pixels(s.line_xs));
        let quota = column![
            words,
            meter("Storage used", pct)
                .bare()
                .thresholds(Thresholds::high(80.0, 95.0)),
        ]
        .spacing(s.space_xs)
        .align_x(Alignment::End)
        .width(4.0 * s.control_2xl - s.space_s - s.space_xs);
        r = r.trailing(quota);
    }
    style::well([r.into()])
}

/// "On this computer": settings & apps, passwords, folders.
fn on_this_computer<'a>(
    app: &'a SyncApp,
    needs: &[Need],
    now: jiff::Timestamp,
    width: f32,
) -> Element<'a, Message> {
    let enabled = app
        .sync
        .get("enabled")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let settings = style::row("Settings & apps", width)
        .description(model::settings_text(&app.sync, now))
        .tile("sliders-horizontal")
        .trailing(
            switch(enabled).on_toggle_maybe(
                (!app.sync.is_null())
                    .then_some(|v| Message::SetConf("sync.enabled", v, "Settings & apps")),
            ),
        );
    let safe_text = model::safe_text(app.safe.as_ref(), now);
    let passwords = if app.safe.as_ref().is_some_and(|s| s.installed) {
        style::row("Passwords", width)
            .description(safe_text)
            .tile("lock")
            .trailing(style::trail("Open Safe"))
            .trailing(style::chevron())
            .on_press(Message::OpenSafe)
    } else {
        style::row("Passwords", width)
            .description(safe_text)
            .tile("lock")
    };
    let f = app.folders.as_ref();
    let folder_needs = needs.iter().filter(|n| n.route() == "folders").count();
    let mut folders = style::row("Folders", width)
        .description(model::folders_text(f, needs))
        .tile("folder")
        .on_press(Message::Go(Pane::Folders));
    if folder_needs > 0 {
        let failed = needs.iter().any(|n| matches!(n, Need::Error { .. }));
        folders = folders.trailing(badge(folder_needs.to_string()).tone(if failed {
            Tone::Danger
        } else {
            Tone::Warning
        }));
    } else if f.is_none_or(|f| f.pairs.is_empty() && f.app.folders.is_empty()) {
        folders = folders.trailing(style::trail("Choose folders"));
    }
    style::well([
        settings.into(),
        passwords.into(),
        folders.trailing(style::chevron()).into(),
    ])
}
