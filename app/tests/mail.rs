//! Mail and Google (phase 2c) under `ewe::test`: what the panes show in the
//! mock's states, what a click or a key sends, and what `update` does with
//! the answers. No task runs, so nothing is asked of any back end.

use ewe::app::App;
use ewe::iced::keyboard::key::Named;
use ewe::test;
use ewe_sync::app::{Ask, Pane, scene};
use ewe_sync::google::{self, ClientState};
use ewe_sync::mail::{self, EMAIL_FIELD, Msg, PASSWORD_FIELD, Secret, Security};
use ewe_sync::view::mail::menu_id;
use ewe_sync::{Message, SyncApp};
use serde_json::json;
use sync_core::Event;

const SAM: &str = "imap:sam@example.net";

fn up(app: &mut SyncApp, m: Message) {
    let core = test::core::<SyncApp>();
    let _ = app.update(&core, m);
}

fn mail_answer(app: &mut SyncApp, ask: mail::Ask, v: serde_json::Value) {
    up(app, Message::Answer(Ask::Mail(ask), Ok(v)));
}

fn google_answer(app: &mut SyncApp, ask: google::Ask, v: serde_json::Value) {
    up(app, Message::Answer(Ask::Google(ask), Ok(v)));
}

// ── Mail ────────────────────────────────────────────────────────────────────

#[test]
fn mail_lists_the_accounts_and_offers_the_check() {
    let (app, core) = (SyncApp::demo("", Pane::Mail), test::core::<SyncApp>());
    let mut ui = test::dark().app(&app, &core);
    for words in [
        "Mail accounts",
        "Add account",
        "sam@example.net",
        "Sam · imap.example.net · smtp.example.net",
        "nino@example.org",
        "imap.example.org · smtp.example.org",
        "Unread",
        "Check that your accounts answer",
        "Counts the unread mail in every account.",
        "The unread count of every account shows in Quick settings, and Mail reads and sends from them. Whether new mail also notifies you is the bell on the Inbox page in Quick settings.",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    assert!(!ui.has_text("Password missing"));
    ui.click_text("Check mail");
    assert!(matches!(&ui.messages()[..], [Message::Mail(Msg::Check)]));
}

#[test]
fn no_account_offers_one_and_no_check() {
    let (app, core) = (
        SyncApp::demo("mail=out", Pane::Mail),
        test::core::<SyncApp>(),
    );
    let mut ui = test::light().app(&app, &core);
    assert!(ui.has_text("No mail account"));
    assert!(
        ui.has_text("Add the inbox your Nextcloud provider gives you, or any other mail server.")
    );
    assert!(!ui.has_text("Unread"));
    ui.click_text("Add account");
    assert!(matches!(&ui.messages()[..], [Message::Mail(Msg::Add)]));
}

#[test]
fn an_account_without_its_password_says_so() {
    let (app, core) = (
        SyncApp::demo("mail=many", Pane::Mail),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("work@acme.example"));
    assert!(ui.has_text("Sam at Acme · mail.acme.example"));
    assert!(ui.has_text("Password missing"));
}

#[test]
fn before_the_first_answer_it_is_looking() {
    let mut app = SyncApp::demo("", Pane::Mail);
    app.mail.accounts = None;
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Looking…"));
    assert!(!ui.has_text("Add account"));
}

#[test]
fn a_rows_menu_changes_the_account() {
    let (app, core) = (SyncApp::demo("", Pane::Mail), test::core::<SyncApp>());
    let mut ui = test::dark().app(&app, &core);
    assert!(!ui.has_text("Change…"));
    ui.click_id(menu_id(SAM));
    assert!(ui.has_text("Remove…"));
    ui.click_text("Change…");
    assert!(matches!(&ui.messages()[..], [Message::Mail(Msg::Edit(id))] if id == SAM));
}

#[test]
fn a_rows_menu_removes_the_account_by_keyboard() {
    let (app, core) = (SyncApp::demo("", Pane::Mail), test::core::<SyncApp>());
    let mut ui = test::dark().app(&app, &core);
    ui.click_id(menu_id("imap:nino@example.org"));
    // the menu's keys: Down to the second item (the divider is skipped), Enter
    ui.press(Named::ArrowDown);
    ui.press(Named::ArrowDown);
    ui.press(Named::Enter);
    let msgs = ui.messages();
    assert!(
        msgs.iter().any(
            |m| matches!(m, Message::Mail(Msg::AskRemove(id)) if id == "imap:nino@example.org")
        ),
        "{msgs:?}"
    );
}

#[test]
fn the_held_menu_is_the_same_menu() {
    let mut app = SyncApp::demo("", Pane::Mail);
    let _ = app.update(
        &test::core::<SyncApp>(),
        Message::Shot(ewe_sync::app::ShotStep::Mail(mail::Shot::Menu)),
    );
    assert_eq!(app.mail.menu.as_deref(), Some(SAM));
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    ui.click_text("Remove…");
    let msgs = ui.messages();
    assert!(matches!(&msgs[0], Message::Mail(Msg::AskRemove(id)) if id == SAM));
    assert!(matches!(msgs.last(), Some(Message::Mail(Msg::MenuClosed))));
}

#[test]
fn the_add_sheet_takes_the_address_first() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    for words in [
        "Add a mail account",
        "Email",
        "Password",
        "The password goes into the system keyring. Only the servers and the user sync with your settings.",
        "Name",
        "Servers",
        "Cancel",
        "Add",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    assert!(!ui.has_text("Incoming server"));
    ui.click_id(EMAIL_FIELD);
    ui.type_text("s");
    // Tab goes on to the password
    ui.tab();
    ui.type_text("p");
    ui.press(Named::Enter);
    let msgs = ui.messages();
    assert!(matches!(&msgs[0], Message::Mail(Msg::Email(e)) if e == "s"));
    assert!(matches!(&msgs[1], Message::Mail(Msg::Password(p)) if p.expose() == "p"));
    assert!(matches!(msgs.last(), Some(Message::Mail(Msg::Save))));
}

#[test]
fn esc_closes_the_sheet() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    ui.press(Named::Escape);
    assert!(matches!(&ui.messages()[..], [Message::Mail(Msg::Close)]));
    // and Close lets the passwords go
    up(&mut app, Message::Mail(Msg::Password(Secret::new("pw"))));
    up(&mut app, Message::Mail(Msg::Close));
    assert!(app.mail.form.is_none());
}

#[test]
fn an_address_brings_its_servers() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    up(
        &mut app,
        Message::Mail(Msg::Email("nino@example.org".into())),
    );
    // the debounce ran out for the last key: the look-up starts
    let f = app.mail.form.clone().unwrap();
    assert!(!f.finding);
    // an older key's timer does nothing
    up(&mut app, Message::Mail(Msg::Find(0)));
    assert!(!app.mail.form.as_ref().unwrap().finding);
    up(&mut app, Message::Mail(Msg::Find(1)));
    assert!(app.mail.form.as_ref().unwrap().finding);
    mail_answer(
        &mut app,
        mail::Ask::Autoconfig("nino@example.org".into()),
        json!({ "ok": true, "imap": { "host": "imap.example.org", "port": 993, "security": "tls" },
                "smtp": { "host": "smtp.example.org", "port": 587, "security": "starttls" },
                "user": "local", "note": "" }),
    );
    let f = app.mail.form.as_ref().unwrap();
    assert!(!f.finding);
    assert_eq!(f.host, "imap.example.org");
    assert_eq!(
        (f.smtp_port.as_str(), f.smtp_security),
        ("587", Security::Starttls)
    );
    assert_eq!(f.user, "nino");
    // the servers stay closed, their summary shows
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("imap.example.org"));
    assert!(!ui.has_text("Incoming server"));
}

#[test]
fn typed_servers_are_never_overwritten() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    up(
        &mut app,
        Message::Mail(Msg::Host("mail.example.org".into())),
    );
    up(
        &mut app,
        Message::Mail(Msg::Email("nino@example.org".into())),
    );
    up(&mut app, Message::Mail(Msg::Find(1)));
    let f = app.mail.form.as_ref().unwrap();
    assert!(!f.finding, "no look-up once a server was typed");
    assert_eq!(f.host, "mail.example.org");
}

#[test]
fn the_port_follows_the_security_unless_typed() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    up(&mut app, Message::Mail(Msg::Security(Security::Starttls)));
    up(
        &mut app,
        Message::Mail(Msg::SmtpSecurity(Security::Starttls)),
    );
    let f = app.mail.form.as_ref().unwrap();
    assert_eq!((f.port.as_str(), f.smtp_port.as_str()), ("143", "587"));
    up(&mut app, Message::Mail(Msg::Port("10993x".into())));
    up(&mut app, Message::Mail(Msg::Security(Security::Tls)));
    up(&mut app, Message::Mail(Msg::SmtpSecurity(Security::Tls)));
    let f = app.mail.form.as_ref().unwrap();
    assert_eq!((f.port.as_str(), f.smtp_port.as_str()), ("10993", "465"));
}

#[test]
fn saving_asks_for_what_is_missing() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    up(&mut app, Message::Mail(Msg::Save));
    let f = app.mail.form.as_ref().unwrap();
    assert_eq!(f.error, "Enter the email address and the password.");
    assert!(!app.mail.working);
    up(
        &mut app,
        Message::Mail(Msg::Email("sam@example.net".into())),
    );
    up(&mut app, Message::Mail(Msg::Password(Secret::new("pw"))));
    up(&mut app, Message::Mail(Msg::Save));
    let f = app.mail.form.as_ref().unwrap();
    assert_eq!(f.error, "Enter the incoming and the outgoing server.");
    assert!(f.servers, "the servers open to be typed");
    // the error shows under the password
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Enter the incoming and the outgoing server."));
    assert!(ui.has_text("Incoming server"));
    assert!(ui.has_text("Outgoing password"));
}

#[test]
fn a_sign_in_closes_the_sheet_or_says_why_not() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    for m in [
        Msg::Email("sam@example.net".into()),
        Msg::Password(Secret::new("pw")),
        Msg::Host("imap.example.net".into()),
        Msg::SmtpHost("smtp.example.net".into()),
    ] {
        up(&mut app, Message::Mail(m));
    }
    up(&mut app, Message::Mail(Msg::Save));
    assert!(app.mail.working);
    {
        // signing in: the field is off and shows dots, never the password
        let core = test::core::<SyncApp>();
        let mut ui = test::dark().app(&app, &core);
        assert!(!ui.has_text("pw"));
        assert!(ui.has_text("\u{2022}\u{2022}"));
    }
    // the outgoing server said no: the servers open, the words show
    mail_answer(
        &mut app,
        mail::Ask::Login {
            editing: false,
            addr: "sam@example.net".into(),
        },
        json!({ "ok": false, "error": "smtp-auth-failed", "message": "The outgoing server (smtp.example.net) rejected the login" }),
    );
    let f = app.mail.form.as_ref().unwrap();
    assert!(!app.mail.working);
    assert!(f.servers);
    assert_eq!(
        f.error,
        "The outgoing server (smtp.example.net) rejected the login"
    );
    // then it works
    up(&mut app, Message::Mail(Msg::Save));
    mail_answer(
        &mut app,
        mail::Ask::Login {
            editing: false,
            addr: "sam@example.net".into(),
        },
        json!({ "ok": true }),
    );
    assert!(app.mail.form.is_none());
    assert_eq!(app.toasts.ids().count(), 1, "Added **sam@example.net**");
}

#[test]
fn a_change_starts_from_the_account_and_keeps_its_address() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Edit(SAM.into())));
    let f = app.mail.form.as_ref().unwrap();
    assert_eq!(f.editing.as_deref(), Some(SAM));
    assert_eq!(f.name, "Sam");
    // the address can't change
    up(
        &mut app,
        Message::Mail(Msg::Email("other@example.net".into())),
    );
    assert_eq!(app.mail.form.as_ref().unwrap().email, "sam@example.net");
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Change mail account"));
    assert!(ui.has_text("Save"));
    ui.click_id(PASSWORD_FIELD);
    ui.type_text("x");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Mail(Msg::Password(_))]
    ));
}

#[test]
fn gmail_points_to_the_google_page() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    up(&mut app, Message::Mail(Msg::Email("you@gmail.com".into())));
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Gmail works best through the Google page"));
    assert!(ui.has_text("No app password needed there, and Mail can send."));
    ui.click_text("Open the Google page");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Mail(Msg::OpenGoogle)]
    ));
    up(&mut app, Message::Mail(Msg::OpenGoogle));
    assert_eq!(app.pane, Pane::Google);
    assert!(app.mail.form.is_none());
}

#[test]
fn removing_asks_first() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::AskRemove(SAM.into())));
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Remove sam@example.net?"));
    assert!(ui.has_text("The account leaves Mail and Quick settings, here and on your other computers once your settings sync, and its password leaves this computer’s keyring. The mailbox itself stays on the server."));
    ui.click_text("Remove account");
    assert!(matches!(&ui.messages()[..], [Message::Mail(Msg::Remove)]));
    // Esc is Cancel
    let mut ui = test::dark().app(&app, &core);
    ui.press(Named::Escape);
    assert!(matches!(
        &ui.messages()[..],
        [Message::Mail(Msg::CancelRemove)]
    ));
    // removed: the toast, the check forgotten
    up(&mut app, Message::Mail(Msg::Remove));
    assert!(app.mail.working && app.mail.confirm.is_none());
    mail_answer(
        &mut app,
        mail::Ask::Logout("sam@example.net".into()),
        json!({ "ok": true }),
    );
    assert!(!app.mail.working);
    assert_eq!(app.toasts.ids().count(), 1);
}

#[test]
fn the_check_lists_the_unread_or_says_why_not() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Check));
    assert!(app.mail.checking);
    {
        let core = test::core::<SyncApp>();
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Checking…"));
    }
    mail_answer(
        &mut app,
        mail::Ask::Unseen,
        json!({ "ok": true, "unread": 2, "list": [
            { "subject": "Your app password was used", "from": "Nextcloud <no-reply@example.net>" },
            { "subject": "", "from": "" }
        ]}),
    );
    {
        let core = test::core::<SyncApp>();
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Your app password was used"));
        assert!(ui.has_text("Nextcloud <no-reply@example.net>"));
        assert!(ui.has_text("(no subject)"));
        ui.click_text("Check again");
        assert!(matches!(&ui.messages()[..], [Message::Mail(Msg::Check)]));
    }
    mail_answer(
        &mut app,
        mail::Ask::Unseen,
        json!({ "ok": true, "unread": 0, "list": [] }),
    );
    {
        let core = test::core::<SyncApp>();
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("No unread mail"));
        assert!(ui.has_text("Everything has been read."));
    }
    mail_answer(
        &mut app,
        mail::Ask::Unseen,
        json!({ "ok": false, "error": "imap-failed", "message": "imap.example.org didn’t answer" }),
    );
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Couldn’t check mail"));
    assert!(ui.has_text("imap.example.org didn’t answer"));
}

#[test]
fn coming_back_to_mail_starts_fresh() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    mail_answer(
        &mut app,
        mail::Ask::Unseen,
        json!({ "ok": true, "list": [] }),
    );
    up(&mut app, Message::Go(Pane::Overview));
    up(&mut app, Message::Go(Pane::Mail));
    assert!(app.mail.form.is_none());
    assert!(app.mail.unseen.is_none());
    // the list stays while it is read again
    assert_eq!(app.mail.accounts.as_ref().map(Vec::len), Some(2));
}

// ── Google ──────────────────────────────────────────────────────────────────

#[test]
fn google_shows_the_client_and_the_account() {
    let (app, core) = (SyncApp::demo("", Pane::Google), test::core::<SyncApp>());
    let mut ui = test::dark().app(&app, &core);
    for words in [
        "Optional: Google Calendar, Gmail in Quick settings and Drive as a folder. Settings sync never uses Google.",
        "Your Google client",
        "Create a Desktop client",
        "In the Google Cloud console, with the Calendar, Gmail and Drive APIs turned on.",
        "Open the console",
        "Save its file here",
        "~/.config/ewe/oauth-client.json",
        "Found",
        "Connection",
        "Sam",
        "sam@example.net",
        "Gmail",
        "3 unread",
        "Gmail permission",
        "Read, organise and send",
        "Calendar permission",
        "Read, add and change events",
        "Drive folder",
        "~/Google Drive",
        "ewe ships no Google client of its own: you make one for yourself. A personal client needs no review; Google shows a warning once that you click through. A mail account set up on the Mail page comes before Gmail in Quick settings.",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    ui.click_text("Disconnect");
    ui.click_text("Open the console");
    let msgs = ui.messages();
    assert!(matches!(
        &msgs[..],
        [
            Message::Google(google::Msg::Disconnect),
            Message::Google(google::Msg::OpenConsole)
        ]
    ));
}

#[test]
fn without_a_client_file_there_is_nothing_to_connect() {
    let (app, core) = (
        SyncApp::demo("google=out", Pane::Google),
        test::core::<SyncApp>(),
    );
    assert_eq!(app.google.client_state(), ClientState::Missing);
    let mut ui = test::light().app(&app, &core);
    assert!(ui.has_text("Missing"));
    assert!(ui.has_text("Nothing to connect yet"));
    assert!(ui.has_text("Save your client file first. ewe looks for it at the path above."));
    assert!(
        !ui.has_text(
            "A mail account set up on the Mail page comes before Gmail in Quick settings."
        )
    );
    ui.click_text("Open the Google Cloud console");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Google(google::Msg::OpenConsole)]
    ));
}

#[test]
fn a_file_that_is_not_a_desktop_client_says_so() {
    let (app, core) = (
        SyncApp::demo("google=out&gclient=invalid", Pane::Google),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("This file isn’t a Desktop client"));
    assert!(ui.has_text("Download the client again from the console: pick Desktop app, then “Download JSON”, and save it as it is."));
    assert!(ui.has_text("Not usable"));
    assert!(ui.has_text("Nothing to connect yet"));
}

#[test]
fn connecting_waits_for_the_browser() {
    let mut app = SyncApp::demo("google=ready", Pane::Google);
    {
        let core = test::core::<SyncApp>();
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Not connected"));
        assert!(ui.has_text("Connect your Google account with your own client."));
        ui.click_text("Connect");
        assert!(matches!(
            &ui.messages()[..],
            [Message::Google(google::Msg::Connect)]
        ));
    }
    up(&mut app, Message::Google(google::Msg::Connect));
    assert!(app.google.working);
    up(
        &mut app,
        Message::Event(Event::new(
            "google-consent-url",
            json!("https://accounts.example.net/consent"),
        )),
    );
    {
        let core = test::core::<SyncApp>();
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Waiting for the browser…"));
        assert!(ui.has_text("Finish the consent in your browser, then come back here."));
        ui.click_text("Copy the link");
        ui.click_text("Open the sign-in page");
        ui.click_text("Cancel");
        let msgs = ui.messages();
        assert!(matches!(
            &msgs[..],
            [
                Message::Google(google::Msg::CopyConsent),
                Message::Google(google::Msg::OpenConsent),
                Message::Google(google::Msg::CancelWait)
            ]
        ));
    }
    // the consent was refused: why, and the link is gone
    google_answer(
        &mut app,
        google::Ask::Login,
        json!({ "ok": false, "error": "consent-denied", "message": "The consent page was closed before you allowed access." }),
    );
    assert!(!app.google.working);
    assert!(app.consent_url.is_empty());
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Couldn’t connect Google"));
    assert!(ui.has_text("The consent page was closed before you allowed access."));
}

#[test]
fn a_connect_that_works_says_so() {
    let mut app = SyncApp::demo("google=ready", Pane::Google);
    up(&mut app, Message::Google(google::Msg::Connect));
    google_answer(&mut app, google::Ask::Login, json!({ "ok": true }));
    assert!(!app.google.working);
    assert!(app.google.error.is_empty());
    assert_eq!(app.toasts.ids().count(), 1, "Google connected");
}

#[test]
fn a_read_only_permission_offers_a_reconnect() {
    let (app, core) = (
        SyncApp::demo("gmail=read", Pane::Google),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Read only — reconnect to send"));
    ui.click_text("Reconnect");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Google(google::Msg::Reconnect)]
    ));
    let (app, core) = (
        SyncApp::demo("gmail=none&gmailstate=scope", Pane::Google),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("None — reconnect to read and send mail"));
    assert!(ui.has_text("No mail permission: disconnect and connect again"));
}

#[test]
fn a_calendar_that_can_only_read_offers_a_reconnect() {
    let (app, core) = (
        SyncApp::demo("calendar=read", Pane::Google),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Read only — Calendar can show events, not add them, until you reconnect"));
    // mail is full here, so this Reconnect is the calendar's
    ui.click_text("Reconnect");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Google(google::Msg::Reconnect)]
    ));
    let (app, core) = (
        SyncApp::demo("calendar=none", Pane::Google),
        test::core::<SyncApp>(),
    );
    let mut ui = test::light().app(&app, &core);
    assert!(ui.has_text("None — reconnect to see and add events"));
}

#[test]
fn copying_the_path_says_so() {
    let mut app = SyncApp::demo("", Pane::Google);
    up(&mut app, Message::Google(google::Msg::CopyPath));
    assert_eq!(app.toasts.ids().count(), 1);
}

// ── the scenes ──────────────────────────────────────────────────────────────

#[test]
fn every_mail_and_google_scene_has_its_pane() {
    for name in [
        "mail",
        "mail-empty",
        "mail-many",
        "mail-loading",
        "mail-add",
        "mail-add-servers",
        "mail-add-gmail",
        "mail-add-error",
        "mail-add-smtp",
        "mail-signing",
        "mail-menu",
        "mail-change",
        "mail-remove",
        "mail-checking",
        "mail-unread",
        "mail-unread-none",
        "mail-unread-error",
    ] {
        assert_eq!(scene(name).map(|s| s.0), Some(Pane::Mail), "{name}");
    }
    for name in [
        "google",
        "google-out",
        "google-invalid",
        "google-ready",
        "google-waiting",
        "google-error",
        "google-read",
        "google-none",
        "google-scope",
        "google-calendar-read",
    ] {
        assert_eq!(scene(name).map(|s| s.0), Some(Pane::Google), "{name}");
    }
}

#[test]
fn esc_answers_the_dialog_before_the_sheet() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Edit(SAM.into())));
    up(&mut app, Message::Mail(Msg::AskRemove(SAM.into())));
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    ui.press(Named::Escape);
    assert!(matches!(
        &ui.messages()[..],
        [Message::Mail(Msg::CancelRemove)]
    ));
}

#[test]
fn the_sheet_and_the_dialog_belong_to_mail() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(Msg::Add));
    // the rail stays usable beside the sheet: another pane hides it
    up(&mut app, Message::Go(Pane::Google));
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(!ui.has_text("Add a mail account"));
    assert!(ui.has_text("Your Google client"));
}

#[test]
fn a_second_look_at_the_same_window_keeps_the_sheet() {
    // `Started` and `window_opened` can both say the window is up: the
    // second must not close a sheet opened in between
    use ewe_sync::services::backend::Backend;
    use ewe_sync::services::mock::{Mock, Params};
    let mut app = SyncApp::demo("", Pane::Mail);
    app.backend = Some(Backend::Mock(std::sync::Arc::new(std::sync::Mutex::new(
        Mock::new(Params::parse("")),
    ))));
    up(&mut app, Message::Mail(Msg::Add));
    let core = test::core::<SyncApp>();
    let w = ewe::app::Window::new(
        ewe::iced::window::Id::unique(),
        "main",
        ewe::iced::Size::new(960.0, 640.0),
    );
    let _ = app.window_opened(&core, &w);
    assert!(app.mail.form.is_some());
    // a window that comes up again (closed, then opened) starts fresh
    app.shown = false;
    let _ = app.window_opened(&core, &w);
    assert!(app.mail.form.is_none());
}
