//! The add / change sheet (FolderForm.svelte) and its second step, the
//! account picker (RemotePicker.svelte): the folder on this computer (typed,
//! or Choose… — the portal's folder chooser), the folder in the account
//! (typed, or Browse… — walk the account, back arrow to return; a new name is
//! created on the first sync), how they keep in step, and under More
//! options when it runs, what it skips and hidden files. Words verbatim.

use ewe::iced::Pixels;
use ewe::iced::widget::{Column, button as iced_button, container, row, text};
use ewe::prelude::*;
use ewe::theme::{Button as BtnClass, Container, Text as TextClass};
use ewe::widget::{
    Segment, Sheet, Well, button, checkbox, field, helper_line, inline_alert, list_in, list_row,
    segmented, select, sheet, spinner, text_field, textarea,
};

use crate::app::{Message, SyncApp};
use crate::folders::{Editing, Field, Mode, Msg, Trigger};
use crate::model::{self, Busy};

fn form(m: Field) -> Message {
    Message::Folders(Msg::Form(m))
}

pub fn form_sheet<'a>(app: &'a SyncApp) -> Option<Sheet<'a, Message>> {
    let e = app.folders_page.editing.as_ref()?;
    let is_new = e.key.is_none();
    let busy = app.busy != Busy::Idle || app.passive();
    let fm = &e.form;
    if fm.browsing {
        return Some(picker(e));
    }
    let title = if is_new {
        "Add a folder".to_string()
    } else {
        format!(
            "Change {}",
            if e.name.is_empty() {
                "folder"
            } else {
                e.name.as_str()
            }
        )
    };
    let s = ewe::theme::tokens().size;
    let mut sh = sheet(title)
        .on_close(form(Field::Cancel))
        .close_on_outside_click(false);

    // the folder on this computer
    let size = fm.local_size.map(|(bytes, files, more)| {
        format!(
            "{}{} in {files} file{}",
            if more { "More than " } else { "" },
            model::fmt_bytes(bytes),
            if files == 1 { "" } else { "s" }
        )
    });
    sh = sh.push(
        field(
            row![
                // a path in mono; its hint in sans (`.ewe-mono::placeholder`)
                text_field("A folder, like ~/Documents", fm.local.clone())
                    .mono(!fm.local.is_empty())
                    .on_input(|v| form(Field::Local(v))),
                button("Choose…")
                    .icon("folder-open")
                    .on_press(form(Field::Choose)),
            ]
            .spacing(s.space_s)
            .align_y(Alignment::Center),
        )
        .label("Folder on this computer")
        .helper_maybe(size),
    );

    // the folder in the account
    sh = sh.push(
        field(
            row![
                text_field("Empty: your whole account", fm.remote.clone())
                    .mono(!fm.remote.is_empty())
                    .on_input(|v| form(Field::Remote(v))),
                button("Browse…")
                    .icon("cloud")
                    .on_press(form(Field::Browse)),
            ]
            .spacing(s.space_s)
            .align_y(Alignment::Center),
        )
        .label("Folder in your account")
        .helper("A name that isn’t in your account yet is created on the first sync."),
    );

    // how they keep in step
    sh = sh.push(
        field(
            segmented(Mode::ALL.map(|m| Segment::new(m, m.label())), fm.mode)
                .on_change(|m| form(Field::Mode(m)))
                .block(true)
                .accent(true),
        )
        .label("Keep in step")
        .helper(fm.mode.help()),
    );

    sh = sh.push(more_toggle(fm.more));
    if fm.more {
        let when = select(&Trigger::ALL[..], Some(fm.trigger))
            .on_change(|t| form(Field::Trigger(t)))
            .label("When to sync");
        let grid: Element<'a, Message> = if fm.trigger == Trigger::Interval {
            row![
                container(when).width(Length::Fill),
                text_field("", fm.interval.clone())
                    .mono(true)
                    .label("Minutes")
                    .on_input(|v| form(Field::Interval(v)))
                    .width(4.0 * s.control_md),
            ]
            .spacing(s.space_s + s.space_xs)
            .into()
        } else {
            when.into()
        };
        sh = sh.push(grid);
        sh = sh.push(
            textarea(&fm.exclude)
                .label("Skip")
                .optional(true)
                .placeholder("node_modules\n*.tmp")
                .helper("One name or pattern per line. These never sync.")
                .mono(!fm.exclude.text().trim().is_empty())
                // `rows="3"`: three lines, then it scrolls
                .min_rows(3)
                .max_rows(3)
                .on_action(|a| form(Field::Exclude(a))),
        );
        if fm.mode == Mode::TwoWay {
            sh = sh.push(
                checkbox("Include hidden files", fm.hidden)
                    .description("Files and folders whose name starts with a dot.")
                    .on_toggle(|v| form(Field::Hidden(v))),
            );
        }
    }

    // a sync tool that isn't installed
    let engines = app.folders.as_ref().map(|f| &f.engines);
    let missing = |name: &str| engines.is_some_and(|e| e[name].as_bool() == Some(false));
    if fm.mode == Mode::TwoWay && missing("nextcloudcmd") {
        sh = sh.push(
            inline_alert(Tone::Warning, "A sync tool is missing").description(
                "Both ways needs the nextcloud-client package. Install it with Komble.",
            ),
        );
    } else if fm.mode != Mode::TwoWay && missing("rclone") {
        sh = sh.push(
            inline_alert(Tone::Warning, "A sync tool is missing")
                .description("Upload only and download only need rclone. Install it with Komble."),
        );
    }
    let error = &app.folders_page.form_error;
    if !error.is_empty() {
        sh = sh.push(
            inline_alert(
                Tone::Danger,
                if is_new {
                    "Couldn’t add the folder"
                } else {
                    "Couldn’t save the folder"
                },
            )
            .icon("circle-alert")
            .description(error.clone()),
        );
    }

    let has_local = !fm.local.trim().is_empty();
    let label = if is_new { "Start syncing" } else { "Save" };
    let save = button(label)
        .primary()
        .loading(busy && app.busy == Busy::Folders)
        .on_press_maybe((has_local && !busy).then(|| form(Field::Save)));
    Some(
        sh.footer(button("Cancel").ghost().on_press(form(Field::Cancel)))
            .footer(save),
    )
}

/// "More options" (`button.ewe-link.more-toggle`): a caret and the words in
/// `text-secondary`, weight 500.
fn more_toggle<'a>(open: bool) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let words = text("More options")
        .size(s.font_md)
        .line_height(Pixels(s.line_md))
        .font(ewe::font::sans(ewe::iced::font::Weight::Medium));
    let content = row![
        icon(if open {
            "chevron-down"
        } else {
            "chevron-right"
        })
        .px(s.icon_sm),
        words
    ]
    .spacing(s.space_xxs)
    .align_y(Alignment::Center);
    let b = iced_button(content)
        .padding(0)
        .on_press(form(Field::More))
        .class(BtnClass::Link { quiet: true });
    ewe::focus::focusable(b)
        .on_activate(form(Field::More))
        .ring(ewe::focus::Ring::Outside)
        .into()
}

/// The second step: a folder in the account, picked by walking it.
fn picker<'a>(e: &'a Editing) -> Sheet<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let p = &e.form.picker;
    let mut sh = sheet("Choose a folder in your account")
        .on_close(form(Field::Cancel))
        .on_back(form(Field::Back))
        .close_on_outside_click(false);

    // where you are: the account's top, then each folder down to this one
    let crumbs: Vec<&str> = if p.path.is_empty() {
        Vec::new()
    } else {
        p.path.split('/').collect()
    };
    let crumb = |label: Element<'a, Message>, to: String| -> Element<'a, Message> {
        let b = iced_button(label)
            .padding(Padding::from([s.space_xxs, s.space_xs]))
            .on_press(form(Field::Go(to.clone())))
            .class(BtnClass::Crumb);
        ewe::focus::focusable(b)
            .on_activate(form(Field::Go(to)))
            .ring(ewe::focus::Ring::Outside)
            .radius(t.shape.slight)
            .into()
    };
    let words = |w: &str, current: bool| -> Element<'a, Message> {
        text(w.to_string())
            .size(s.font_s)
            .line_height(Pixels(s.line_s))
            .font(ewe::font::sans(if current {
                ewe::iced::font::Weight::Medium
            } else {
                ewe::iced::font::Weight::Normal
            }))
            .class(if current {
                TextClass::Primary
            } else {
                TextClass::Secondary
            })
            .into()
    };
    let top_current = crumbs.is_empty();
    let mut trail = ewe::iced::widget::Row::new()
        .spacing(s.space_xxs)
        .align_y(Alignment::Center)
        .push(crumb(
            row![
                icon("cloud").px(s.icon_sm).class(if top_current {
                    TextClass::Primary
                } else {
                    TextClass::Secondary
                }),
                words("Your account", top_current)
            ]
            .spacing(s.space_xxs)
            .align_y(Alignment::Center)
            .into(),
            String::new(),
        ));
    for (i, c) in crumbs.iter().enumerate() {
        let current = i + 1 == crumbs.len();
        trail = trail
            .push(icon("chevron-right").px(s.icon_sm).class(TextClass::Muted))
            .push(crumb(words(c, current), crumbs[..=i].join("/")));
    }
    let mut head = row![container(trail.wrap()).width(Length::Fill)]
        .spacing(s.space_s)
        .align_y(Alignment::Center);
    if p.loading {
        head = head.push(spinner().size(IconSize::Sm));
    }
    let mut body = Column::new().spacing(s.space_s).push(head);
    if !p.error.is_empty() {
        body = body.push(helper_line(p.error.clone(), true));
    }

    // the folders inside, then a few files greyed so you know where you are
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    if let Some(l) = &p.listing {
        let size = |n: f64, chevron: bool| -> Element<'a, Message> {
            let mut r = row![
                text(model::fmt_bytes(n))
                    .size(s.font_xs)
                    .line_height(Pixels(s.line_xs))
                    .class(TextClass::Muted)
            ]
            .spacing(s.space_xs)
            .align_y(Alignment::Center);
            if chevron {
                r = r.push(icon("chevron-right").class(TextClass::Muted));
            }
            r.into()
        };
        let dirs = l.items.iter().filter(|i| i.dir);
        let files: Vec<_> = l.items.iter().filter(|i| !i.dir).collect();
        for d in dirs {
            rows.push(
                list_row(d.name.clone())
                    .tile("folder")
                    .density(ewe::widget::Density::Dense)
                    .trailing(size(d.size, true))
                    .on_press(form(Field::Go(d.path.clone())))
                    .into(),
            );
        }
        for fl in files.iter().take(6) {
            let tile = container(icon("file-text").class(TextClass::Primary))
                .center(s.control_lg)
                .class(Container::Tile { accent: false });
            rows.push(
                list_row(fl.name.clone())
                    .leading(tile)
                    .density(ewe::widget::Density::Dense)
                    .disabled(true)
                    .trailing(size(fl.size, false))
                    .into(),
            );
        }
        let dim = |w: String| -> Element<'a, Message> {
            container(
                text(w)
                    .size(s.font_xs)
                    .line_height(Pixels(s.line_xs))
                    .class(TextClass::Disabled),
            )
            .padding(Padding::from([s.space_xxs, s.space_s]))
            .height(s.control_md)
            .center_y(s.control_md)
            .into()
        };
        if files.len() > 6 {
            rows.push(dim(format!("and {} more files", files.len() - 6)));
        }
        if l.items.is_empty() {
            rows.push(dim("This folder is empty.".into()));
        }
    }
    if !rows.is_empty() {
        // rows 2px apart, no dividers (`.ewe-list > * + .ewe-row`)
        let rows = rows.into_iter().enumerate().map(|(i, r)| {
            if i == 0 {
                r
            } else {
                container(r)
                    .padding(Padding {
                        top: s.space_xxs,
                        ..Padding::ZERO
                    })
                    .into()
            }
        });
        body = body.push(list_in(Well::InPane, false, rows));
    }
    sh = sh.push(body);

    // the footer: the free space at the top, and Use
    let name = p.path.rsplit('/').next().unwrap_or("").to_string();
    let label = if p.path.is_empty() {
        "Use the whole account".to_string()
    } else {
        format!("Use “{name}”")
    };
    if let Some(free) = p.free.filter(|f| *f >= 0.0 && p.path.is_empty()) {
        sh = sh.footer_start(
            text(format!("{} free in your account", model::fmt_bytes(free)))
                .size(s.font_xs)
                .line_height(Pixels(s.line_xs))
                .class(TextClass::Muted),
        );
    }
    sh.footer(
        button(label)
            .primary()
            .on_press_maybe((!p.loading).then(|| form(Field::Use))),
    )
}
