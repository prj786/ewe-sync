//! Settings & apps and Account (phase 2b) under `ewe::test`: what the panes
//! show in the mock's states (devmock.js's queries), what a click, a key or a
//! typed field sends, and what `update` does with the answers. No task runs:
//! nothing is asked of any back end, no keyring, no server.

use ewe::app::App;
use ewe::iced::Size;
use ewe::test::{self, Named};
use ewe_sync::account::{Ask as AccountAsk, Msg as AccountMsg};
use ewe_sync::app::{Ask, Pane};
use ewe_sync::machine::{Ask as MachineAsk, Msg as MachineMsg};
use ewe_sync::model::Busy;
use ewe_sync::services::backend::Cmd;
use ewe_sync::services::mock::{Mock, Params};
use ewe_sync::view::account::{PASSWORD, SERVER};
use ewe_sync::{Message, SyncApp};
use serde_json::json;

fn machine(m: MachineMsg) -> Message {
    Message::Machine(m)
}

fn account(m: AccountMsg) -> Message {
    Message::Account(m)
}

// ── Settings & apps ─────────────────────────────────────────────────────────

#[test]
fn settings_shows_this_computer_and_its_backup() {
    let (app, core) = (SyncApp::demo("", Pane::Machine), test::core::<SyncApp>());
    let mut ui = test::dark().app(&app, &core);
    for words in [
        "Settings & apps",
        "Your look, bar, displays, keyboard and the apps you use, kept in your account.",
        "This computer",
        "desk-pc",
        "0.9.23",
        "In your account",
        "Saved by desk-pc · 2 h ago",
        "10 min ago",
        "Up to date",
        "Auto-sync",
        "Back up whenever something changes; bring the account’s copy back at sign-in when it’s newer.",
        "Restore from your account",
        "Restore…",
        "Sync now",
        "Apps in your settings appear in Komble → For you after a restore. Nothing installs by itself.",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    ui.click_text("Sync now");
    assert!(matches!(&ui.messages()[..], [Message::SyncNow]));
}

#[test]
fn two_computers_changed_the_settings() {
    let (app, core) = (
        SyncApp::demo("conflict=newer", Pane::Machine),
        test::core::<SyncApp>(),
    );
    let mut ui = test::light().app(&app, &core);
    assert!(ui.has_text("Two computers changed your settings"));
    assert!(ui.has_text(
        "work-pc saved newer settings 2 h ago. Choose which ones this computer keeps; nothing syncs until you do."
    ));
    // the decision first: no page action, no Restore row
    assert!(!ui.has_text("Sync now"));
    assert!(!ui.has_text("Restore from your account"));
    ui.click_text("Use work-pc’s settings…");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Machine(MachineMsg::AskRestore)]
    ));

    let (app, core) = (
        SyncApp::demo("conflict=newer", Pane::Machine),
        test::core::<SyncApp>(),
    );
    let mut ui = test::light().app(&app, &core);
    ui.click_text("Keep this computer’s settings");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Machine(MachineMsg::KeepMine)]
    ));
}

#[test]
fn the_account_already_has_settings() {
    let (app, core) = (
        SyncApp::demo("conflict=exists", Pane::Machine),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Your account already has settings"));
    assert!(ui.has_text(
        "Saved by desk-pc 2 h ago. This computer has never synced. Choose which settings to keep; nothing syncs until you do."
    ));
    assert!(ui.has_text("Use desk-pc’s settings…"));
    assert!(ui.has_text("Never"));
}

#[test]
fn this_computer_saved_another_copy() {
    let (app, core) = (
        SyncApp::demo("conflict=mine", Pane::Machine),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Your account has a different copy of these settings"));
    assert!(ui.has_text(
        "This computer saved it 2 h ago, but it isn’t the copy this computer last synced. Choose which one to keep."
    ));
    assert!(ui.has_text("Use the account’s copy…"));
    assert!(ui.has_text("Saved by this computer (desk-pc) · 2 h ago"));
}

#[test]
fn keeping_this_computer_s_settings_pushes_with_force() {
    let mut app = SyncApp::demo("conflict=newer", Pane::Machine);
    let core = test::core::<SyncApp>();
    let _ = app.update(&core, machine(MachineMsg::KeepMine));
    assert_eq!(app.busy, Busy::Sync);
    // busy: a second press does nothing
    let _ = app.update(&core, machine(MachineMsg::BackUp));
    assert_eq!(app.busy, Busy::Sync);
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::Machine(MachineAsk::BackUp { force: true }),
            Ok(json!({ "ok": true })),
        ),
    );
    assert_eq!(app.busy, Busy::Idle);
    assert_eq!(app.toasts.ids().count(), 1);
}

#[test]
fn restore_asks_first() {
    let mut app = SyncApp::demo("", Pane::Machine);
    let core = test::core::<SyncApp>();
    {
        let mut ui = test::dark().app(&app, &core);
        ui.click_text("Restore…");
        assert!(matches!(
            &ui.messages()[..],
            [Message::Machine(MachineMsg::AskRestore)]
        ));
    }
    let _ = app.update(&core, machine(MachineMsg::AskRestore));
    assert!(app.machine.confirm_restore);
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Restore settings from desk-pc?"));
        assert!(ui.has_text(
            "This computer’s settings are replaced with the copy in your account. The current ones are kept as a backup next to it."
        ));
        ui.click_text("Restore settings");
        assert!(matches!(
            &ui.messages()[..],
            [Message::Machine(MachineMsg::Restore)]
        ));
    }
    {
        // Esc answers no
        let mut ui = test::dark().app(&app, &core);
        ui.press(Named::Escape);
        assert!(matches!(
            &ui.messages()[..],
            [Message::Machine(MachineMsg::CancelRestore)]
        ));
    }
    let _ = app.update(&core, machine(MachineMsg::Restore));
    assert!(!app.machine.confirm_restore);
    assert_eq!(app.busy, Busy::Restore);
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Restoring…"));
        assert!(ui.has_text("The desktop re-themes and reloads as the settings land."));
    }
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::Machine(MachineAsk::Restore),
            Ok(json!({ "ok": true, "apps": 3, "plugins": 1 })),
        ),
    );
    assert_eq!(app.busy, Busy::Idle);
    assert_eq!(app.toasts.ids().count(), 1);
}

#[test]
fn a_sync_error_says_why_and_shows_the_details() {
    let mut app = SyncApp::demo("syncerror=Host%20not%20found", Pane::Machine);
    let core = test::core::<SyncApp>();
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Your settings didn’t sync: your server didn’t answer"));
        assert!(ui.has_text("It syncs again when the server answers."));
        assert!(!ui.has_text("Host not found"));
        ui.click_text("Details");
        assert!(matches!(
            &ui.messages()[..],
            [Message::Machine(MachineMsg::Details)]
        ));
    }
    let _ = app.update(&core, machine(MachineMsg::Details));
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Hide details"));
    assert!(ui.has_text("Host not found"));
    ui.click_text("Try again");
    assert!(matches!(&ui.messages()[..], [Message::SyncNow]));
}

#[test]
fn no_provider_leads_to_the_account() {
    let (app, core) = (
        SyncApp::demo("syncerror=no-provider", Pane::Machine),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    assert!(
        ui.has_text("Your settings didn’t sync: this computer isn’t connected to your account yet")
    );
    ui.click_text("Open Account");
    assert!(matches!(&ui.messages()[..], [Message::Go(Pane::Account)]));
}

#[test]
fn the_first_computer_backs_up() {
    let mut app = SyncApp::demo("scene=first", Pane::Machine);
    let core = test::core::<SyncApp>();
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("None yet"));
        assert!(ui.has_text("Never"));
        assert!(!ui.has_text("Restore from your account"));
        ui.click_text("Back up this computer");
        assert!(matches!(
            &ui.messages()[..],
            [Message::Machine(MachineMsg::BackUp)]
        ));
    }
    let _ = app.update(&core, machine(MachineMsg::BackUp));
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Backing up…"));
}

#[test]
fn signed_out_settings_offer_the_sign_in() {
    let (app, core) = (
        SyncApp::demo("state=out", Pane::Machine),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    // this computer is named signed out too
    assert!(ui.has_text("desk-pc"));
    assert!(ui.has_text("Not signed in"));
    assert!(!ui.has_text("Auto-sync"));
    assert!(!ui.has_text("Sync now"));
    ui.click_text("Sign in");
    assert!(matches!(&ui.messages()[..], [Message::Go(Pane::Account)]));
}

#[test]
fn auto_sync_writes_the_one_key() {
    let mut app = SyncApp::demo("", Pane::Machine);
    let core = test::core::<SyncApp>();
    let _ = app.update(&core, machine(MachineMsg::Auto(false)));
    // a failed write says so; a good one says nothing (the page's setAuto)
    let _ = app.update(
        &core,
        Message::Answer(Ask::Machine(MachineAsk::Auto), Ok(serde_json::Value::Null)),
    );
    assert_eq!(app.toasts.ids().count(), 0);
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::Machine(MachineAsk::Auto),
            Err("ewe-conf set sync.enabled failed".into()),
        ),
    );
    assert_eq!(app.toasts.ids().count(), 1);
}

// ── Account ─────────────────────────────────────────────────────────────────

#[test]
fn the_account_says_who_where_and_how_much_room() {
    let (app, core) = (SyncApp::demo("", Pane::Account), test::core::<SyncApp>());
    let mut ui = test::dark().app(&app, &core);
    for words in [
        "Account",
        "Your own Nextcloud. It keeps your settings, folders, browser and passwords.",
        "Your account",
        "sam@example.net",
        "Server",
        "cloud.example.net",
        "Signed in as",
        "sam",
        "1.3\u{a0}GB of 5.4\u{a0}GB used · 4.1\u{a0}GB free",
        "24%",
        "Sign out of this computer",
        "Syncing stops here. Your files and settings stay on this computer and in your account.",
        "This computer appears in your Nextcloud under Settings → Security as “ewe”. Revoking it there signs this computer out.",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    ui.click_text("Sign out…");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Account(AccountMsg::AskSignOut)]
    ));
}

#[test]
fn sign_out_asks_then_signs_out() {
    let mut app = SyncApp::demo("", Pane::Account);
    let core = test::core::<SyncApp>();
    let _ = app.update(&core, account(AccountMsg::AskSignOut));
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Sign out of cloud.example.net?"));
        assert!(ui.has_text(
            "Folders, settings, ewe Browser and ewe Safe stop syncing on this computer. Nothing is deleted: your files stay here and in your account, and everything picks up again when you sign in."
        ));
        ui.click_text("Sign out");
        assert!(matches!(
            &ui.messages()[..],
            [Message::Account(AccountMsg::SignOut)]
        ));
    }
    {
        let mut ui = test::dark().app(&app, &core);
        ui.press(Named::Escape);
        assert!(matches!(
            &ui.messages()[..],
            [Message::Account(AccountMsg::CancelSignOut)]
        ));
    }
    let _ = app.update(&core, account(AccountMsg::SignOut));
    assert!(!app.account.confirm_sign_out);
    assert_eq!(app.busy, Busy::SignOut);
    assert!(test::dark().app(&app, &core).has_text("Signing out…"));
    // ewe-cloud logout, then the sign-out's other half, then the toast
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::Account(AccountAsk::Logout),
            Ok(json!({ "ok": true, "revoked": true })),
        ),
    );
    assert_eq!(app.busy, Busy::SignOut);
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::Account(AccountAsk::AfterSignOut),
            Ok(serde_json::Value::Null),
        ),
    );
    assert_eq!(app.busy, Busy::Idle);
    assert!(app.avatar.is_none());
    assert_eq!(app.toasts.ids().count(), 1);
}

#[test]
fn signed_out_the_form_and_the_providers() {
    let (app, core) = (
        SyncApp::demo("state=out", Pane::Account),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    for words in [
        "Sign in to your Nextcloud",
        "Self-hosted or from a provider. Your password goes to your server once, which gives this computer its own app password; the password itself is never kept.",
        "Server address",
        "Username or email",
        "Password",
        "Sign in",
        "Sign in with the browser instead",
        "No account yet?",
        "ewe Sync can’t create one: only a server’s own sign-up page can. Pick one, sign up in the browser, then come back and sign in.",
        "I run my own",
        "Any Nextcloud you administer",
        "Murena",
        "Disroot",
        "tab.digital",
        "Infomaniak",
        "Examples, not endorsements.",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    ui.click_text("Murena");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Account(AccountMsg::Provider(
            "https://murena.io/signup"
        ))]
    ));
}

#[test]
fn typing_into_the_form_and_enter_signs_in() {
    let (app, core) = (
        SyncApp::demo("state=out", Pane::Account),
        test::core::<SyncApp>(),
    );
    let mut ui = test::dark().app(&app, &core);
    ui.click_id(SERVER);
    ui.type_text("c");
    ui.click_id(PASSWORD);
    ui.type_text("x");
    ui.press(Named::Enter);
    let m = ui.messages();
    assert!(
        m.iter()
            .any(|m| matches!(m, Message::Account(AccountMsg::Server(v)) if v == "c"))
    );
    assert!(
        m.iter()
            .any(|m| matches!(m, Message::Account(AccountMsg::Password(v)) if v == "x"))
    );
    assert!(matches!(
        m.last(),
        Some(Message::Account(AccountMsg::SignIn))
    ));
}

#[test]
fn the_form_says_what_is_missing() {
    let mut app = SyncApp::demo("state=out", Pane::Account);
    let core = test::core::<SyncApp>();
    let _ = app.update(&core, account(AccountMsg::SignIn));
    assert!(
        test::dark()
            .app(&app, &core)
            .has_text("Enter your server’s address, then sign in.")
    );
    let _ = app.update(
        &core,
        account(AccountMsg::Server("cloud.example.net".into())),
    );
    let _ = app.update(&core, account(AccountMsg::SignIn));
    assert!(
        test::dark()
            .app(&app, &core)
            .has_text("Enter your username or email.")
    );
    let _ = app.update(&core, account(AccountMsg::User("sam".into())));
    let _ = app.update(&core, account(AccountMsg::SignIn));
    assert!(
        test::dark()
            .app(&app, &core)
            .has_text("Enter your password.")
    );
    // nothing was sent
    assert_eq!(app.busy, Busy::Idle);
}

#[test]
fn a_password_sign_in_then_overview() {
    let mut app = SyncApp::demo("state=out", Pane::Account);
    let core = test::core::<SyncApp>();
    for m in [
        AccountMsg::Server("cloud.example.net".into()),
        AccountMsg::User("sam".into()),
        AccountMsg::Password("not-a-real-password".into()),
        AccountMsg::SignIn,
    ] {
        let _ = app.update(&core, account(m));
    }
    assert_eq!(app.busy, Busy::SignIn);
    assert_eq!(app.account.prefs.last_server, "https://cloud.example.net");
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Signing in…"));
        // the field is off while it is sent, and still shows dots (phase 3:
        // the words showed in clear)
        assert!(!ui.has_text("not-a-real-password"), "the password in clear");
        assert!(ui.has_text(&"\u{2022}".repeat("not-a-real-password".len())));
    }
    // refused: the server's words under the password, the browser hinted
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::Account(AccountAsk::Login {
                browser: false,
                user: "sam".into(),
            }),
            Ok(json!({ "ok": false, "error": "unauthorized", "browser": true, "message": "Nextcloud didn't accept that username and password." })),
        ),
    );
    assert_eq!(app.busy, Busy::Idle);
    assert!(app.account.browser_hint);
    assert_eq!(app.account.password, "not-a-real-password");
    assert!(
        test::dark()
            .app(&app, &core)
            .has_text("Nextcloud didn't accept that username and password.")
    );
    // accepted: the password goes, the next steps run, then Overview
    let _ = app.update(&core, account(AccountMsg::SignIn));
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::Account(AccountAsk::Login {
                browser: false,
                user: "sam".into(),
            }),
            Ok(json!({ "ok": true, "display_name": "Sam", "user": "sam" })),
        ),
    );
    assert!(app.account.password.is_empty());
    assert_eq!(app.account.prefs.last_user, "sam");
    assert_eq!(app.busy, Busy::SignIn);
    assert_eq!(app.toasts.ids().count(), 1);
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::Account(AccountAsk::AfterSignIn),
            Ok(serde_json::Value::Null),
        ),
    );
    assert_eq!(app.busy, Busy::Idle);
    assert_eq!(app.pane, Pane::Overview);
}

#[test]
fn the_browser_flow_offers_open_and_copy() {
    let mut app = SyncApp::demo("state=out", Pane::Account);
    let core = test::core::<SyncApp>();
    let _ = app.update(
        &core,
        account(AccountMsg::Server("cloud.example.net".into())),
    );
    let _ = app.update(&core, account(AccountMsg::SignInBrowser));
    assert!(app.account.via_browser);
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text(
            "Waiting for the browser… Finish signing in on your server, then come back here."
        ));
        assert!(ui.has_text("Cancel"));
        assert!(!ui.has_text("Open the sign-in page"));
    }
    let _ = app.update(
        &core,
        Message::Event(sync_core::Event::new(
            "login-url",
            json!("https://cloud.example.net/login/v2/flow/0123"),
        )),
    );
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Open the sign-in page"));
        ui.click_text("Copy the link");
        assert!(matches!(
            &ui.messages()[..],
            [Message::Account(AccountMsg::CopyLogin)]
        ));
    }
    {
        let mut ui = test::dark().app(&app, &core);
        ui.click_text("Cancel");
        assert!(matches!(
            &ui.messages()[..],
            [Message::Account(AccountMsg::Cancel)]
        ));
    }
    let _ = app.update(&core, account(AccountMsg::Cancel));
    assert_eq!(app.busy, Busy::Idle);
    assert!(app.login_url.is_empty());
    assert!(
        test::dark()
            .app(&app, &core)
            .has_text("Sign in with the browser instead")
    );
}

#[test]
fn the_keyring_in_the_way() {
    let mut app = SyncApp::demo("state=out&keyring=locked", Pane::Account);
    let core = test::core::<SyncApp>();
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("The keyring needs attention"));
        assert!(ui.has_text(
            "Your keyring is locked. An “Unlock keyring” prompt will appear: answer it with your login password. If it keeps rejecting that password, reset the keyring."
        ));
        ui.click_text("Reset the keyring");
        assert!(matches!(
            &ui.messages()[..],
            [Message::Account(AccountMsg::ResetKeyring)]
        ));
    }
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::Account(AccountAsk::KeyringReset),
            Ok(json!({ "ok": true, "moved": "", "relogin": true })),
        ),
    );
    assert!(app.account.reset_done);
    let mut ui = test::dark().app(&app, &core);
    ui.click_text("Sign out of the desktop now");
    assert!(matches!(
        &ui.messages()[..],
        [Message::Account(AccountMsg::SessionLogout)]
    ));

    for (q, words) in [
        (
            "state=out&keyring=unavailable",
            "No keyring is running. gnome-keyring must be installed and started for this session.",
        ),
        (
            "state=out&reason=keyring",
            "The keyring refused the last sign-in. Reset it, sign out of the desktop and back in, then sign in here again.",
        ),
        (
            "state=out&reason=revoked",
            "This computer’s access was revoked on the server. Sign in again to continue.",
        ),
    ] {
        let app = SyncApp::demo(q, Pane::Account);
        assert!(
            test::dark().app(&app, &core).has_text(words),
            "{q}: missing {words}"
        );
    }
}

#[test]
fn offline_shows_what_was_known() {
    let (app, core) = (
        SyncApp::demo("offline=1", Pane::Account),
        test::core::<SyncApp>(),
    );
    let mut ui = test::light().app(&app, &core);
    assert!(ui.has_text("Your server didn’t answer"));
    assert!(ui.has_text("Showing what was known at the last check."));
}

#[test]
fn narrow_panes_keep_every_control() {
    let core = test::core_sized::<SyncApp>(Size::new(420.0, 720.0));
    let app = SyncApp::demo("conflict=newer", Pane::Machine);
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Use work-pc’s settings…"));
    assert!(ui.has_text("Keep this computer’s settings"));
    let app = SyncApp::demo("state=out", Pane::Account);
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Sign in"));
    assert!(ui.has_text("Sign in with the browser instead"));
}

// ── the mock (devmock.js's answers) ─────────────────────────────────────────

#[test]
fn the_mock_signs_in_and_out() {
    let mut m = Mock::new(Params::parse("state=out&login=wrong"));
    let refused = m
        .answer(&Cmd::CloudLogin {
            server: "https://cloud.example.net".into(),
            user: Some("sam".into()),
            password: Some(ewe_sync::services::backend::Secret::new("x")),
        })
        .unwrap()
        .unwrap();
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["browser"], true);
    // the browser flow is never refused, and it signs the mock in
    let ok = m
        .answer(&Cmd::CloudLogin {
            server: "https://cloud.example.net".into(),
            user: None,
            password: None,
        })
        .unwrap()
        .unwrap();
    assert_eq!(ok["ok"], true);
    assert_eq!(ok["display_name"], "Sam");
    let now = m.answer(&Cmd::CloudStatus).unwrap().unwrap();
    assert_eq!(now["signed_in"], true);
    let _ = m.answer(&Cmd::CloudLogout);
    let now = m.answer(&Cmd::CloudStatus).unwrap().unwrap();
    assert_eq!(now["signed_in"], false);
    // slow=<name> never answers
    let mut slow = Mock::new(Params::parse("slow=cloud_login"));
    assert!(
        slow.answer(&Cmd::CloudLogin {
            server: "x".into(),
            user: None,
            password: None
        })
        .is_none()
    );
}
