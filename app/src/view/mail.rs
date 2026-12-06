//! Mail (Mail.svelte): the accounts with their ⋯ menu, the unread check, the
//! add/change sheet and the remove dialog. Words verbatim.

use ewe::iced::widget::{Id, button as iced_button, container, row, text};
use ewe::iced::{Pixels, font::Weight};
use ewe::prelude::*;
use ewe::theme::{Button as BtnClass, Text as TextClass};
use ewe::widget::{
    Density, Dialog, MenuAt, Placement, Sheet, alert_dialog, badge, button, empty_state,
    icon_button, inline_alert, list, menu, menu_at, menu_button, menu_item, select, sheet, spinner,
    text_field,
};

use crate::app::{Message, Pane, SyncApp};
use crate::mail::{EMAIL_FIELD, Form, MailAccount, Msg, PASSWORD_FIELD, Security};
use crate::style;
use crate::view::accounts;

fn mail(m: Msg) -> Message {
    Message::Mail(m)
}

/// The id of a row's ⋯ (the scene's menu opens under it).
pub fn menu_id(account: &str) -> Id {
    Id::from(format!("mail-menu-{account}"))
}

pub fn view<'a>(app: &'a SyncApp, width: f32) -> Element<'a, Message> {
    let m = &app.mail;
    let sm = ControlSize::Sm;
    let add = || {
        button("Add account")
            .icon("plus")
            .size(sm)
            .on_press(mail(Msg::Add))
    };
    let mut p = style::page(width).title("Mail").description(
        "Any mailbox: the inbox your Nextcloud provider gives you, one you host, or a work account. Add as many as you like.",
    );

    let known = m.accounts.as_deref();
    let has = known.is_some_and(|a| !a.is_empty());
    let body: Element<'a, Message> = match known {
        None => list([style::row("Looking…", width).tile("mail").into()]),
        Some([]) => list([empty_state("mail", "No mail account")
            .description(
                "Add the inbox your Nextcloud provider gives you, or any other mail server.",
            )
            .compact()
            .action(add())
            .into()]),
        Some(all) => style::well(all.iter().map(|a| account_row(a, m.working, width))),
    };
    p = p.push(accounts::group(
        "Mail accounts",
        has.then(|| add().into()),
        body,
        true,
    ));

    if has {
        p = p.push(unread(app, width));
    }
    p = p.push(style::note(
        "The unread count of every account shows in Quick settings, and ewe Mail reads and sends from them. Whether new mail also notifies you is the bell on the Inbox page in Quick settings.",
    ));

    // the row's menu the app holds (a scene): the same menu, under its ⋯
    let held = m
        .menu
        .as_ref()
        .and_then(|id| m.account(id))
        .map(|a| (MenuAt::Widget(menu_id(&a.id)), account_menu(a, m.working)));
    menu_at(p, held)
        .on_close(mail(Msg::MenuClosed))
        .placement(Placement::BelowEnd)
        .into()
}

fn account_row<'a>(a: &MailAccount, working: bool, width: f32) -> Element<'a, Message> {
    let mut r = style::row(a.label().to_string(), width)
        .tile("mail")
        .description(a.sub());
    if !a.keyring {
        r = r.trailing(badge("Password missing").tone(Tone::Warning));
    }
    // the menu end-aligned under its ⋯, over the row (Menu.svelte's place)
    let more = menu_button(
        icon_button("ellipsis", format!("{} actions", a.label())).size(ControlSize::Sm),
        account_menu(a, working),
    )
    .placement(Placement::BelowEnd);
    r.trailing(container(more).id(menu_id(&a.id))).into()
}

/// A row's ⋯: change it, or remove it (last, after a divider).
fn account_menu<'a>(a: &MailAccount, working: bool) -> ewe::widget::Menu<'a, Message> {
    menu()
        .item(
            menu_item("Change…")
                .icon("sliders-horizontal")
                .disabled(working)
                .on_press(mail(Msg::Edit(a.id.clone()))),
        )
        .divider()
        .item(
            menu_item("Remove…")
                .icon("x")
                .danger()
                .disabled(working)
                .on_press(mail(Msg::AskRemove(a.id.clone()))),
        )
}

/// "Unread": the check, then what it found.
fn unread<'a>(app: &'a SyncApp, width: f32) -> Element<'a, Message> {
    let m = &app.mail;
    let sm = ControlSize::Sm;
    let body: Element<'a, Message> = match &m.unseen {
        Some(u) if u["ok"].as_bool() != Some(false) => {
            let items = u["list"].as_array().cloned().unwrap_or_default();
            if items.is_empty() {
                list([empty_state("circle-check", "No unread mail")
                    .description("Everything has been read.")
                    .compact()
                    .into()])
            } else {
                style::well(items.into_iter().map(|it| {
                    let subject = it["subject"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("(no subject)")
                        .to_string();
                    style::row(subject, width)
                        .description(it["from"].as_str().unwrap_or("").to_string())
                        .density(Density::Dense)
                        .into()
                }))
            }
        }
        Some(u) => {
            let why = u["message"]
                .as_str()
                .or(u["error"].as_str())
                .unwrap_or("")
                .to_string();
            list([inline_alert(Tone::Danger, "Couldn’t check mail")
                .icon("circle-alert")
                .description(why)
                .into()])
        }
        None => {
            let check = if m.checking {
                button("Checking…")
                    .size(sm)
                    .loading(true)
                    .on_press(mail(Msg::Check))
            } else {
                button("Check mail").size(sm).on_press(mail(Msg::Check))
            };
            list([style::row("Check that your accounts answer", width)
                .description("Counts the unread mail in every account.")
                .trailing(check)
                .into()])
        }
    };
    let again = m.unseen.is_some().then(|| {
        button("Check again")
            .ghost()
            .size(sm)
            .on_press(mail(Msg::Check))
            .into()
    });
    accounts::group("Unread", again, body, false)
}

/// The add/change sheet (only on the Mail pane).
pub fn sheet_of(app: &SyncApp) -> Option<Sheet<'_, Message>> {
    if app.pane != Pane::Mail {
        return None;
    }
    let f = app.mail.form.as_ref()?;
    Some(form_sheet(f, app.mail.working))
}

fn form_sheet<'a>(f: &'a Form, working: bool) -> Sheet<'a, Message> {
    let s = ewe::theme::tokens().size;
    let sm = ControlSize::Sm;
    let editing = f.editing.is_some();
    let open = !working;
    let mut sh = sheet(if editing {
        "Change mail account"
    } else {
        "Add a mail account"
    })
    .on_close(mail(Msg::Close))
    // the page's sheet closed with Esc and its close button only: a form
    // half typed is not lost to a stray click beside it
    .close_on_outside_click(false);

    sh = sh.push(
        text_field("you@example.org", &f.email)
            .label("Email")
            .id(EMAIL_FIELD)
            .on_input_maybe((open && !editing).then_some(|v| mail(Msg::Email(v)))),
    );
    if f.is_gmail() {
        sh = sh.push(
            inline_alert(Tone::Info, "Gmail works best through the Google page")
                .description("No app password needed there, and ewe Mail can send.")
                .action(
                    button("Open the Google page")
                        .size(sm)
                        .on_press(mail(Msg::OpenGoogle)),
                ),
        );
    }
    // libewe draws a disabled field's value as plain text, `secure` or not:
    // while the sign-in runs the passwords show as dots
    let shown = |p: &crate::mail::Secret| {
        if open {
            p.expose().to_string()
        } else {
            "•".repeat(p.expose().chars().count())
        }
    };
    let mut password = text_field("", shown(&f.password))
        .label("Password")
        .secure(true)
        .id(PASSWORD_FIELD)
        .on_input_maybe(open.then_some(|v| mail(Msg::Password(crate::mail::Secret::new(v)))))
        .on_submit(mail(Msg::Save));
    password = if f.error.is_empty() {
        password.helper(
            "The password goes into the system keyring. Only the servers and the user sync with your settings.",
        )
    } else {
        password.error(f.error.clone())
    };
    sh = sh.push(password);
    if !f.note.is_empty() {
        sh = sh.push(accounts::info_note(f.note.clone()));
    }
    sh = sh.push(
        text_field("Shown on mail you send", &f.name)
            .label("Name")
            .on_input_maybe(open.then_some(|v| mail(Msg::Name(v)))),
    );
    sh = sh.push(servers_toggle(f));
    if f.servers {
        let port_w = 4.0 * s.control_md;
        let grid = |wide: Element<'a, Message>, port: Element<'a, Message>| {
            row![wide, port]
                .spacing(s.space_s + s.space_xs)
                .align_y(Alignment::Start)
        };
        sh = sh.push(grid(
            text_field("imap.example.org", &f.host)
                .label("Incoming server")
                .on_input_maybe(open.then_some(|v| mail(Msg::Host(v))))
                .width(Length::Fill)
                .into(),
            text_field("", &f.port)
                .label("Port")
                .mono(true)
                .on_input_maybe(open.then_some(|v| mail(Msg::Port(v))))
                .width(port_w)
                .into(),
        ));
        sh = sh.push(
            select(&Security::ALL[..], Some(f.security))
                .label("Incoming security")
                .on_change(|v| mail(Msg::Security(v)))
                .disabled(working),
        );
        let user_hint = if f.email.is_empty() {
            "you@example.org"
        } else {
            f.email.as_str()
        };
        sh = sh.push(
            text_field(user_hint, &f.user)
                .label("User")
                .on_input_maybe(open.then_some(|v| mail(Msg::User(v)))),
        );
        sh = sh.push(grid(
            text_field("smtp.example.org", &f.smtp_host)
                .label("Outgoing server")
                .on_input_maybe(open.then_some(|v| mail(Msg::SmtpHost(v))))
                .width(Length::Fill)
                .into(),
            text_field("", &f.smtp_port)
                .label("Port")
                .mono(true)
                .on_input_maybe(open.then_some(|v| mail(Msg::SmtpPort(v))))
                .width(port_w)
                .into(),
        ));
        sh = sh.push(
            select(&Security::ALL[..], Some(f.smtp_security))
                .label("Outgoing security")
                .on_change(|v| mail(Msg::SmtpSecurity(v)))
                .disabled(working),
        );
        sh = sh.push(
            text_field("Same as the incoming user", &f.smtp_user)
                .label("Outgoing user")
                .on_input_maybe(open.then_some(|v| mail(Msg::SmtpUser(v)))),
        );
        sh = sh.push(
            text_field("Same as above", shown(&f.smtp_password))
                .label("Outgoing password")
                .secure(true)
                .helper("Only if the outgoing server wants a different one.")
                .on_input_maybe(
                    open.then_some(|v| mail(Msg::SmtpPassword(crate::mail::Secret::new(v)))),
                ),
        );
    }
    let go = if working {
        button("Signing in…")
            .primary()
            .loading(true)
            .on_press(mail(Msg::Save))
    } else {
        button(if editing { "Save" } else { "Add" })
            .primary()
            .on_press(mail(Msg::Save))
    };
    sh.footer(
        button("Cancel")
            .ghost()
            .on_press_maybe(open.then_some(mail(Msg::Close))),
    )
    .footer(go)
}

/// "Servers": a link with a caret that opens the server fields; the
/// look-up's spinner, or the incoming server while they are closed.
fn servers_toggle<'a>(f: &'a Form) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let glyph = if f.servers {
        "chevron-down"
    } else {
        "chevron-right"
    };
    let mut r = row![
        icon(glyph).px(s.font_md * 0.95),
        text("Servers")
            .size(s.font_md)
            .line_height(Pixels(s.line_md))
            .font(ewe::font::sans(Weight::Medium)),
    ]
    .spacing(s.space_s)
    .align_y(Alignment::Center);
    if f.finding {
        r = r.push(spinner().size(IconSize::Sm));
    } else if !f.host.is_empty() && !f.servers {
        r = r.push(
            text(f.host.clone())
                .size(s.font_md)
                .line_height(Pixels(s.line_md))
                .class(TextClass::Muted),
        );
    }
    let on = mail(Msg::ToggleServers);
    let b = iced_button(r)
        .padding(0)
        .class(BtnClass::Link { quiet: false })
        .on_press(on.clone());
    // `align-self: flex-start`: as wide as its words
    container(
        ewe::focus::focusable(b)
            .on_activate(on)
            .ring(ewe::focus::Ring::Outside)
            .radius(ewe::theme::tokens().shape.border_2),
    )
    .into()
}

/// The remove dialog (only on the Mail pane).
pub fn dialog_of(app: &SyncApp) -> Option<Dialog<'_, Message>> {
    if app.pane != Pane::Mail {
        return None;
    }
    let a = app.mail.confirm.as_ref()?;
    Some(
        alert_dialog(format!("Remove {}?", a.label()))
            .icon("x")
            .description(
                "The account leaves ewe Mail and Quick settings, here and on your other computers once your settings sync, and its password leaves this computer’s keyring. The mailbox itself stays on the server.",
            )
            .secondary_action("Cancel", mail(Msg::CancelRemove))
            .primary_action("Remove account", mail(Msg::Remove)),
    )
}
