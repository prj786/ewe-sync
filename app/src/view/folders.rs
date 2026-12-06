//! Folders (Folders.svelte): every folder connected to the account on this
//! computer — the ones ewe Sync keeps in step, the ones the Nextcloud app
//! still syncs (with a way to move them here) — what each needs right under
//! it, then the usual folders one click each and the whole account. Each row
//! keeps its actions in one ⋯ menu; the add / change sheet and the two
//! questions (stop syncing, take over) are [`sheet`] and [`dialog`], laid
//! over the window by `view::window`. Words verbatim.

use ewe::iced::Pixels;
use ewe::iced::widget::{
    Column, Row, button as iced_button, column, container, row, scrollable, text,
};
use ewe::prelude::*;
use ewe::theme::{Button as BtnClass, Container, Text as TextClass};
use ewe::widget::{
    Dialog, Menu, MenuAt, Placement, Sheet, alert_dialog, badge, button, ellipsis, empty_state,
    icon_button, inline_alert, list, list_row, menu, menu_at, menu_item, page,
};

use crate::app::{Message, Pane, SyncApp};
use crate::folders::{self as f, Keep, MenuFor, Msg};
use crate::model::{self, AppFolder, Busy, PairItem};
use crate::style;
use crate::view::layout::{auto_grid, trail_wrap};

/// Below this window width the page's rows let their trail drop under the
/// text (`@media (max-width: 480px)`).
pub const NARROW: f32 = 480.0;

fn ui(m: Msg) -> Message {
    Message::Folders(m)
}

pub fn view<'a>(app: &'a SyncApp, width: f32) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let st = &app.folders_page;
    let busy = app.busy != Busy::Idle;
    let mut p = page()
        .title("Folders")
        .description("Folders on this computer, kept in your account.");
    if !app.signed_in() {
        return p
            .push(style::group(
                "Your folders",
                list([empty_state("folder", "Not signed in")
                    .description(
                        "Sign in to keep folders in your account and on every computer you use.",
                    )
                    .compact()
                    .action(
                        button("Sign in")
                            .size(ControlSize::Sm)
                            .on_press(Message::Go(Pane::Account)),
                    )
                    .into()]),
                true,
            ))
            .into();
    }
    p = p.action(
        button("Add folder")
            .primary()
            .icon("folder-plus")
            .on_press_maybe((!busy).then_some(ui(Msg::StartAdd))),
    );
    let narrow = width < NARROW;
    let now = model::now();
    let items = f::items(app);
    let app_folders: &[AppFolder] = app
        .folders
        .as_ref()
        .map(|x| x.app.folders.as_slice())
        .unwrap_or_default();
    let count = items.len() + app_folders.len();

    let mut first = true;
    if !app_folders.is_empty() {
        let n = app_folders.len();
        let title = if n == 1 {
            "The Nextcloud app syncs a folder here".to_string()
        } else {
            format!("The Nextcloud app syncs {n} folders here")
        };
        let label = if st.taking_over {
            "Taking over…"
        } else {
            "Let ewe Sync take over"
        };
        p = p.push(
            inline_alert(Tone::Info, title)
                .description(format!(
                    "Two sync apps on one folder get in each other’s way. ewe Sync can take {} over: the same folders, \
                     nothing moves, one place to see them. The Nextcloud app closes and stops starting at login.",
                    if n == 1 { "it" } else { "them" }
                ))
                .action(
                    button(label)
                        .size(ControlSize::Sm)
                        .on_press_maybe((!busy).then_some(ui(Msg::AskTakeover))),
                ),
        );
        first = false;
    }

    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    if count == 0 {
        rows.push(
            empty_state("folder-sync", "No folders yet")
                .description(
                    "Add any folder. It stays where it is on this computer and appears on every computer you sign in to.",
                )
                .compact()
                .action(
                    button("Add folder")
                        .size(ControlSize::Sm)
                        .icon("folder-plus")
                        .on_press_maybe((!busy).then_some(ui(Msg::StartAdd))),
                )
                .into(),
        );
    }
    for it in items {
        rows.push(pair_item(app, it, narrow, now));
    }
    let running = app.folders.as_ref().is_some_and(|x| x.app.running);
    for af in app_folders {
        rows.push(app_item(af, running, narrow));
    }
    let title = if count > 0 {
        format!("Your folders · {count}")
    } else {
        "Your folders".to_string()
    };
    p = p.push(style::group(title, style::well(rows), first));

    let account = account_folder(app);
    if !st.suggestions.is_empty() || account.is_some() {
        let title = if st.suggestions.is_empty() {
            "Your whole account"
        } else {
            "Suggested"
        };
        p = p.push(style::group(title, suggested(app, account), false));
    }
    p = p.push(style::note(
        "Upload only and download only never delete anything. Files that changed in two places keep both copies until you choose.",
    ));
    let _ = s;

    let open = st.menu.as_ref().and_then(|m| {
        let built = match m {
            MenuFor::Pair(key) => pair_menu(app, key),
            MenuFor::App(local) => app_menu(app, local),
        };
        built.map(|menu| (MenuAt::Widget(f::menu_id(m)), menu))
    });
    menu_at(p, open)
        .on_close(ui(Msg::Menu(None)))
        .placement(Placement::BelowEnd)
        .into()
}

/// The ⋯ button of a row; its menu opens under it.
fn menu_trigger<'a>(of: MenuFor, name: &str) -> Element<'a, Message> {
    let id = f::menu_id(&of);
    container(
        icon_button("ellipsis", format!("{name} actions"))
            .size(ControlSize::Sm)
            .on_press(ui(Msg::Menu(Some(of)))),
    )
    .id(id)
    .into()
}

/// A row of the list: its tile, name and line, then `trail` — beside the text,
/// or under it in a narrow window.
fn folder_row<'a>(
    title: String,
    line: String,
    tile: &'a str,
    selected: bool,
    trail: Vec<Element<'a, Message>>,
    narrow: bool,
) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    if !narrow {
        let mut r = list_row(title)
            .wrap(true)
            .description(line)
            .tile(tile)
            .selected(selected);
        for e in trail {
            r = r.trailing(e);
        }
        return r.into();
    }
    // `.page .ewe-row { flex-wrap: wrap }`: the tile and the text keep at
    // least 6 × control-md for the text, else the trail drops under them
    let gap = s.space_s + s.space_xs;
    let lead = container(icon(tile).class(if selected {
        TextClass::Accent
    } else {
        TextClass::Primary
    }))
    .center(s.control_lg)
    .class(Container::Tile { accent: selected });
    let texts = column![
        styled(Type::Body, title)
            .class(TextClass::Primary)
            .width(Length::Fill),
        styled(Type::Caption, line)
            .class(TextClass::Muted)
            .width(Length::Fill),
    ]
    .width(Length::Fill);
    let main = row![lead, texts].spacing(gap).align_y(Alignment::Center);
    let trail = Row::with_children(trail)
        .spacing(s.space_s)
        .align_y(Alignment::Center);
    let body = trail_wrap(main, trail, s.control_lg + gap + 6.0 * s.control_md, gap);
    iced_button(container(body).width(Length::Fill))
        .padding(Padding::from([s.space_xs, s.space_s]))
        .width(Length::Fill)
        .class(if selected {
            BtnClass::Row { selected: true }
        } else {
            BtnClass::Plain
        })
        .into()
}

/// A folder ewe Sync keeps, and what it needs under it.
fn pair_item<'a>(
    app: &'a SyncApp,
    it: &'a PairItem,
    narrow: bool,
    now: jiff::Timestamp,
) -> Element<'a, Message> {
    let mode = it.pair.as_ref().map(|p| p.mode.as_str()).unwrap_or("");
    let tile = match mode {
        "upload" => "cloud-upload",
        "download" => "cloud-download",
        _ => "folder",
    };
    let selected = app
        .folders_page
        .editing
        .as_ref()
        .is_some_and(|e| e.key.as_deref() == Some(it.key.as_str()));
    let (word, tone) = f::state_badge(&it.state);
    let r = folder_row(
        it.name.clone(),
        f::subline(it, now),
        tile,
        selected,
        vec![
            badge(word).tone(tone).into(),
            menu_trigger(MenuFor::Pair(it.key.clone()), &it.name),
        ],
        narrow,
    );
    match attachment(app, it, now) {
        Some(a) => column![r, a].into(),
        None => r,
    }
}

/// A folder the Nextcloud app syncs.
fn app_item<'a>(af: &'a AppFolder, running: bool, narrow: bool) -> Element<'a, Message> {
    let word = if af.paused {
        "Paused"
    } else if running {
        "Nextcloud app"
    } else {
        "App not running"
    };
    let remote = if af.remote.is_empty() {
        "your whole account"
    } else {
        af.remote.as_str()
    };
    folder_row(
        af.name.clone(),
        format!(
            "{} ↔ {remote} · the Nextcloud app",
            f::tilde_path(&af.local)
        ),
        "folder",
        false,
        vec![
            badge(word).into(),
            menu_trigger(MenuFor::App(af.local.clone()), &af.name),
        ],
        narrow,
    )
}

/// What a folder needs, right under it and lined up with its name
/// (`.row-attach`): its conflicts, or why it couldn't sync.
fn attachment<'a>(
    app: &'a SyncApp,
    it: &'a PairItem,
    now: jiff::Timestamp,
) -> Option<Element<'a, Message>> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let st = &app.folders_page;
    let busy = app.busy != Busy::Idle;
    let sm = ControlSize::Sm;
    let key = &it.key;
    let alert = if !it.conflicts.is_empty() {
        let keep = |path: &str, first: bool| -> Vec<Element<'a, Message>> {
            let mut mine = button("Keep this computer’s")
                .size(sm)
                .on_press(ui(Msg::Resolve(key.clone(), path.to_string(), Keep::Mine)));
            if first {
                mine = mine.id(f::attach_id(key));
            }
            vec![
                mine.into(),
                button("Keep the account’s")
                    .size(sm)
                    .on_press(ui(Msg::Resolve(
                        key.clone(),
                        path.to_string(),
                        Keep::Theirs,
                    )))
                    .into(),
            ]
        };
        let n = it.conflicts.len();
        if n == 1 {
            let c = f::conflict_info(&it.conflicts[0]);
            let place = if c.dir.is_empty() {
                String::new()
            } else {
                format!("In {}. ", c.dir)
            };
            let when = match c.when {
                Some(_) => format!(" ({})", f::when_words(c.when, now)),
                None => String::new(),
            };
            inline_alert(Tone::Warning, format!("{} changed in two places", c.file))
                .description(format!(
                    "{place}Edited here and in your account{when}. Both copies are kept until you choose."
                ))
                .action(wrapping(keep(&it.conflicts[0], true)))
        } else {
            let all = st.all_files.contains(key);
            let shown = if all { n } else { n.min(3) };
            let files = it.conflicts[..shown].iter().enumerate().map(|(i, path)| {
                let c = f::conflict_info(path);
                let meta: Vec<String> = [c.dir.clone(), f::when_words(c.when, now)]
                    .into_iter()
                    .filter(|w| !w.is_empty())
                    .collect();
                let words = column![
                    ellipsis(c.file)
                        .style(Type::BodyStrong)
                        .class(TextClass::Primary),
                    ellipsis(meta.join(" · "))
                        .style(Type::Caption)
                        .class(TextClass::Secondary),
                ]
                .width(Length::Fill);
                row![
                    words,
                    Row::with_children(keep(path, i == 0)).spacing(s.space_s)
                ]
                .spacing(s.space_s)
                .align_y(Alignment::Center)
                .into()
            });
            let mut inner = Column::new()
                .push(Column::with_children(files).spacing(s.space_s))
                .spacing(s.space_xxs + s.space_xs);
            if n > 3 {
                let label = if all {
                    "Show fewer".to_string()
                } else {
                    format!("Show all {n}")
                };
                inner = inner.push(
                    button(label)
                        .ghost()
                        .size(sm)
                        .on_press(ui(Msg::AllFiles(key.clone()))),
                );
            }
            inline_alert(Tone::Warning, format!("{n} files changed in two places"))
                .description(
                    "Each was edited here and in your account. Both copies of each are kept until you choose.",
                )
                .action(inner)
        }
    } else if it.state == "error" {
        let e = model::folder_error(&it.last_error);
        let open = st.details.contains(key);
        let mut actions: Vec<Element<'a, Message>> = vec![
            button("Try again")
                .size(sm)
                .id(f::attach_id(key))
                .on_press_maybe((!busy).then(|| ui(Msg::SyncNow(key.clone(), it.name.clone()))))
                .into(),
        ];
        let app_folders = app
            .folders
            .as_ref()
            .is_some_and(|x| !x.app.folders.is_empty());
        if e.kind == "app" && app_folders {
            actions.push(
                button("Let ewe Sync take over…")
                    .size(sm)
                    .on_press(ui(Msg::AskTakeover))
                    .into(),
            );
        } else if e.kind == "signin" {
            actions.push(
                button("Open Account")
                    .size(sm)
                    .on_press(Message::Go(Pane::Account))
                    .into(),
            );
        }
        actions.push(
            button(if open { "Hide details" } else { "Details" })
                .ghost()
                .size(sm)
                .on_press(ui(Msg::Details(key.clone())))
                .into(),
        );
        let mut inner = Column::new().spacing(s.space_xxs + s.space_xs);
        if open {
            // `.error-log`: the engine's own words, mono, at most ten lines
            let log = text(it.last_error.clone())
                .font(ewe::font::MONO)
                .size(s.font_xs)
                .line_height(Pixels(s.line_xs))
                .class(TextClass::Secondary)
                .width(Length::Fill);
            inner = inner
                .push(container(scrollable(log).width(Length::Fill)).max_height(10.0 * s.line_xs));
        }
        inline_alert(Tone::Danger, format!("Couldn’t sync: {}", e.reason))
            .icon("circle-alert")
            .description(e.hint)
            .action(inner.push(wrapping(actions)))
    } else {
        return None;
    };
    // row padding + tile + the row's gap: the alert starts under the name
    let inset = 2.0 * s.space_s + s.space_xs + s.control_lg;
    Some(
        container(alert)
            .padding(Padding {
                top: 0.0,
                right: s.space_s,
                bottom: s.space_s,
                left: inset,
            })
            .into(),
    )
}

/// An alert's buttons, wrapping onto a second line when they don't fit
/// (`.page .ewe-alert__actions { flex-wrap: wrap }`).
fn wrapping<'a>(buttons: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    Row::with_children(buttons)
        .spacing(s.space_s)
        .align_y(Alignment::Center)
        .wrap()
        .into()
}

/// The whole account, when the snapshot says where it is: (path, state).
fn account_folder(app: &SyncApp) -> Option<(String, String)> {
    let af = &app.folders.as_ref()?.account_folder;
    let path = af["path"].as_str()?;
    Some((
        path.to_string(),
        af["state"].as_str().unwrap_or("off").to_string(),
    ))
}

/// Suggested: the usual folders, one click each, and the whole account.
fn suggested<'a>(app: &'a SyncApp, account: Option<(String, String)>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let st = &app.folders_page;
    let busy = app.busy != Busy::Idle;
    let mut cards: Vec<Element<'a, Message>> = st
        .suggestions
        .iter()
        .map(|sg| {
            let size = if sg.in_account {
                " · in your account".to_string()
            } else {
                match st.sizes.get(&sg.local) {
                    Some((bytes, more)) => format!(
                        " · {}{}",
                        if *more { "over " } else { "" },
                        model::fmt_bytes(*bytes)
                    ),
                    None => String::new(),
                }
            };
            card(
                f::kind_icon(&sg.kind),
                sg.name.clone(),
                format!("{}{size}", sg.local),
                Some(
                    button("Add")
                        .size(ControlSize::Sm)
                        .on_press_maybe((!busy).then(|| ui(Msg::QuickAdd(sg.local.clone()))))
                        .into(),
                ),
            )
        })
        .collect();
    if let Some((path, state)) = account {
        let desc = match state.as_str() {
            "mounted" => "Files download when opened",
            "synced" => "Synced to this computer",
            _ => "Not opened on this computer",
        };
        let open = (state != "off").then(|| {
            button("Open")
                .size(ControlSize::Sm)
                .on_press(ui(Msg::Open(path)))
                .into()
        });
        cards.push(card("cloud", "Whole account".into(), desc.into(), open));
    }
    auto_grid(cards, 7.0 * s.control_md, s.space_s).into()
}

/// One suggestion (`.suggest__item`): tile, name and what it is, its button.
fn card<'a>(
    glyph: &'a str,
    name: String,
    desc: String,
    action: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let tile = container(icon(glyph).class(TextClass::Primary))
        .center(s.control_lg)
        .class(Container::Tile { accent: false });
    let words = column![
        styled(Type::BodyStrong, name)
            .class(TextClass::Primary)
            .width(Length::Fill),
        text(desc)
            .size(s.font_xs)
            .line_height(Pixels(s.line_xs))
            .wrapping(ewe::iced::widget::text::Wrapping::WordOrGlyph)
            .class(TextClass::Muted)
            .width(Length::Fill),
    ]
    .width(Length::Fill);
    let mut line = row![tile, words]
        .spacing(s.space_s + s.space_xs)
        .align_y(Alignment::Center);
    if let Some(a) = action {
        line = line.push(a);
    }
    // `box-sizing: border-box`: the 1px outline takes room (iced's doesn't)
    let bw = ewe::theme::tokens().shape.border_1;
    container(line)
        .padding(Padding::from([s.space_s + bw, s.space_s + s.space_xs + bw]))
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .class(Container::List)
        .into()
}

/// A folder's ⋯ menu.
fn pair_menu<'a>(app: &'a SyncApp, key: &str) -> Option<Menu<'a, Message>> {
    let it = f::items(app).iter().find(|it| it.key == key)?;
    let busy = app.busy != Busy::Idle;
    let k = it.key.clone();
    let pause = if it.paused {
        menu_item("Resume on this computer").icon("play")
    } else {
        menu_item("Pause on this computer").icon("pause")
    };
    Some(
        menu()
            .item(
                menu_item("Open folder")
                    .icon("folder-open")
                    .on_press(ui(Msg::Open(it.local_effective.clone()))),
            )
            .item(
                menu_item("Sync now")
                    .icon("refresh-cw")
                    .disabled(it.running || it.paused || busy)
                    .on_press(ui(Msg::SyncNow(k.clone(), it.name.clone()))),
            )
            .item(pause.disabled(busy).on_press(ui(Msg::Pause(k.clone()))))
            .item(
                menu_item("Change…")
                    .icon("sliders-horizontal")
                    .disabled(busy)
                    .on_press(ui(Msg::Change(k.clone()))),
            )
            .divider()
            .item(
                menu_item("Stop syncing…")
                    .icon("x")
                    .danger()
                    .disabled(busy)
                    .on_press(ui(Msg::AskStop(k))),
            ),
    )
}

/// The ⋯ menu of a folder the Nextcloud app syncs.
fn app_menu<'a>(app: &'a SyncApp, local: &str) -> Option<Menu<'a, Message>> {
    let af = app
        .folders
        .as_ref()?
        .app
        .folders
        .iter()
        .find(|a| a.local == local)?;
    let busy = app.busy != Busy::Idle;
    Some(
        menu()
            .item(
                menu_item("Open folder")
                    .icon("folder-open")
                    .on_press(ui(Msg::Open(af.local.clone()))),
            )
            .divider()
            .item(
                menu_item("Let ewe Sync take over…")
                    .icon("folder-sync")
                    .disabled(busy)
                    .on_press(ui(Msg::AskTakeover)),
            ),
    )
}

/// The pane's question over the window: stop syncing, or take over.
pub fn question<'a>(app: &'a SyncApp) -> Option<Dialog<'a, Message>> {
    let st = &app.folders_page;
    if let Some((_, name)) = &st.confirm_remove {
        return Some(
            alert_dialog(format!("Stop syncing {name}?"))
                .icon("x")
                .description(
                    "Nothing is deleted: the files stay on this computer and in your account. Your other computers stop syncing it too.",
                )
                .secondary_action("Cancel", ui(Msg::CancelStop))
                .primary_action("Stop syncing", ui(Msg::Stop)),
        );
    }
    if st.confirm_takeover {
        let app_folders: Vec<String> = app
            .folders
            .as_ref()
            .map(|x| {
                x.app
                    .folders
                    .iter()
                    .map(|a| f::tilde_path(&a.local))
                    .collect()
            })
            .unwrap_or_default();
        let verb = if app_folders.len() == 1 {
            "keeps"
        } else {
            "keep"
        };
        return Some(
            ewe::widget::dialog("Let ewe Sync take over?")
                .icon("folder-sync")
                .description(format!(
                    "The Nextcloud app closes and no longer starts at login. {} {verb} syncing through ewe Sync. \
                     Your files stay where they are; the first sync only compares them.",
                    app_folders.join(", ")
                ))
                .secondary_action("Cancel", ui(Msg::CancelTakeover))
                .primary_action("Take over", ui(Msg::Takeover)),
        );
    }
    None
}

/// The add / change sheet beside the list.
pub fn sheet<'a>(app: &'a SyncApp) -> Option<Sheet<'a, Message>> {
    crate::view::folder_form::form_sheet(app)
}
