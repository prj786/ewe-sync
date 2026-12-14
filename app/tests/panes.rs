//! Phase 3: behaviour across the panes, now that every pane is in one window
//! — what a pane leaves behind when another comes up (0.18 unmounted it),
//! the order Esc answers in, the deep links a second launch brings, the
//! window closed and opened again (the process stays), and a window that
//! only reads because another ewe Sync keeps the folders. No task runs.

use std::sync::{Arc, Mutex};

use ewe::app::{App, Args};
use ewe::iced::keyboard::key::Named;
use ewe::test;
use ewe_sync::account::Msg as AccountMsg;
use ewe_sync::app::Pane;
use ewe_sync::folders::{self, Field, MenuFor, Msg};
use ewe_sync::machine::Msg as MachineMsg;
use ewe_sync::mail::Msg as MailMsg;
use ewe_sync::model::Busy;
use ewe_sync::services::backend::Backend;
use ewe_sync::services::mock::{Mock, Params};
use ewe_sync::{Message, SyncApp};

const PROJECTS: &str = "Projects|two-way";

fn up(app: &mut SyncApp, m: Message) {
    let core = test::core::<SyncApp>();
    let _ = app.update(&core, m);
}

fn args(v: &[&str]) -> Args {
    Args::parse(
        v.iter().map(|s| s.to_string()).collect(),
        std::path::PathBuf::from("/"),
    )
}

fn launch(app: &mut SyncApp, v: &[&str]) {
    let core = test::core::<SyncApp>();
    let _ = app.activate(&core, args(v));
}

fn mock(app: &mut SyncApp, query: &str) {
    app.backend = Some(Backend::Mock(Arc::new(Mutex::new(Mock::new(
        Params::parse(query),
    )))));
}

#[test]
fn a_pane_left_lets_go_of_its_sheet_dialogs_and_menus() {
    let mut app = folders::demo("");
    up(&mut app, Message::Folders(Msg::StartAdd));
    up(&mut app, Message::Folders(Msg::Details(PROJECTS.into())));
    up(&mut app, Message::Folders(Msg::AskStop(PROJECTS.into())));
    assert!(app.folders_page.editing.is_some());
    assert!(app.folders_page.confirm_remove.is_some());
    // the rail stays usable beside a sheet: another pane comes up
    up(&mut app, Message::Go(Pane::Mail));
    let st = &app.folders_page;
    assert!(st.editing.is_none() && st.confirm_remove.is_none());
    assert!(st.details.is_empty() && st.menu.is_none());
    // and back: Folders as a fresh page (0.18 mounted it again)
    up(&mut app, Message::Go(Pane::Folders));
    let core = test::core::<SyncApp>();
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(!ui.has_text("Add a folder"), "no sheet");
        assert!(!ui.has_text("Stop syncing Projects?"), "no dialog");
        assert!(ui.has_text("Projects"));
    }

    // a held menu goes too
    up(
        &mut app,
        Message::Folders(Msg::Menu(Some(MenuFor::Pair(PROJECTS.into())))),
    );
    up(&mut app, Message::Go(Pane::Overview));
    assert!(app.folders_page.menu.is_none());
}

#[test]
fn dialogs_of_settings_and_account_go_with_their_pane() {
    let mut app = SyncApp::demo("", Pane::Machine);
    up(&mut app, Message::Machine(MachineMsg::AskRestore));
    up(&mut app, Message::Machine(MachineMsg::Details));
    assert!(app.machine.confirm_restore);
    up(&mut app, Message::Go(Pane::Machines));
    assert!(!app.machine.confirm_restore && !app.machine.details);
    let core = test::core::<SyncApp>();
    assert!(!test::dark().app(&app, &core).has_text("Restore settings"));

    let mut app = SyncApp::demo("", Pane::Account);
    up(&mut app, Message::Account(AccountMsg::AskSignOut));
    assert!(app.account.confirm_sign_out);
    up(&mut app, Message::Go(Pane::Mail));
    assert!(!app.account.confirm_sign_out);
    assert!(!test::dark().app(&app, &core).has_text("Sign out of"));

    // signed out: a password typed and never sent leaves with the pane
    let mut app = SyncApp::demo("state=out", Pane::Account);
    up(
        &mut app,
        Message::Account(AccountMsg::Server("cloud.example.net".into())),
    );
    up(
        &mut app,
        Message::Account(AccountMsg::Password("not sent".into())),
    );
    up(&mut app, Message::Go(Pane::Overview));
    assert!(app.account.password.is_empty());
    assert_eq!(app.account.server, "cloud.example.net", "the address stays");
}

#[test]
fn a_dialog_never_shows_over_another_pane() {
    // whatever set the flag, the dialog belongs to its pane's view
    let mut app = SyncApp::demo("", Pane::Overview);
    app.machine.confirm_restore = true;
    app.account.confirm_sign_out = true;
    let core = test::core::<SyncApp>();
    let mut ui = test::dark().app(&app, &core);
    assert!(!ui.has_text("Restore settings"));
    assert!(!ui.has_text("Sign out of"));
}

#[test]
fn esc_answers_the_dialog_then_the_sheet_then_nothing() {
    let core = test::core::<SyncApp>();
    let mut app = folders::demo("");
    up(&mut app, Message::Folders(Msg::StartAdd));
    // the page beside the sheet is live: a row's Stop syncing… asks over it
    up(&mut app, Message::Folders(Msg::AskStop(PROJECTS.into())));
    {
        let mut ui = test::dark().app(&app, &core);
        ui.press(Named::Escape);
        let msgs = ui.messages();
        assert!(
            matches!(&msgs[..], [Message::Folders(Msg::CancelStop)]),
            "the dialog first: {msgs:?}"
        );
    }
    up(&mut app, Message::Folders(Msg::CancelStop));
    assert!(app.folders_page.editing.is_some(), "the sheet stays");
    {
        let mut ui = test::dark().app(&app, &core);
        ui.press(Named::Escape);
        let msgs = ui.messages();
        assert!(
            matches!(&msgs[..], [Message::Folders(Msg::Form(Field::Cancel))]),
            "then the sheet: {msgs:?}"
        );
    }
    up(&mut app, Message::Folders(Msg::Form(Field::Cancel)));
    assert!(app.folders_page.editing.is_none());
    let mut ui = test::dark().app(&app, &core);
    ui.press(Named::Escape);
    let msgs = ui.messages();
    assert!(msgs.is_empty(), "then nothing: {msgs:?}");
}

#[test]
fn every_pane_is_a_deep_link() {
    for (id, pane) in [
        ("overview", Pane::Overview),
        ("folders", Pane::Folders),
        ("machine", Pane::Machine),
        ("machines", Pane::Machines),
        ("account", Pane::Account),
        ("mail", Pane::Mail),
        ("google", Pane::Google),
    ] {
        for v in [vec!["--pane", id], vec![&*format!("--pane={id}")]] {
            let mut app = SyncApp::demo("", Pane::Account);
            launch(&mut app, &v.iter().map(|s| &**s).collect::<Vec<_>>());
            assert_eq!(app.pane, pane, "{v:?}");
        }
    }
    // no pane, or one 0.18's parse_deep_link refused (its page's own names
    // `computers` / `settings` were for its URL hash, never the flag): the
    // window comes up where it was
    let mut app = SyncApp::demo("", Pane::Mail);
    for v in [
        &[][..],
        &["--pane", "nope"],
        &["--pane", "computers"],
        &["--pane=settings"],
    ] {
        launch(&mut app, v);
        assert_eq!(app.pane, Pane::Mail, "{v:?}");
    }
    // a second --hidden shows the window as it is (the runtime raises it)
    launch(&mut app, &["--hidden"]);
    assert_eq!(app.pane, Pane::Mail);
}

#[test]
fn a_second_launch_moving_panes_closes_the_last_ones_sheet() {
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(MailMsg::Add));
    assert!(app.mail.form.is_some());
    launch(&mut app, &["--pane", "machines"]);
    assert_eq!(app.pane, Pane::Machines);
    assert!(app.mail.form.is_none(), "the password typed goes with it");
}

#[test]
fn add_folder_opens_folders_with_the_sheet_filled() {
    let mut app = SyncApp::demo("", Pane::Account);
    launch(&mut app, &["--add-folder", "/srv/work/Reports"]);
    assert_eq!(app.pane, Pane::Folders);
    let e = app.folders_page.editing.as_ref().expect("the sheet");
    assert_eq!(e.form.local, "/srv/work/Reports");
    // a folder already kept, spelled another way, says so instead
    let mut app = SyncApp::demo("", Pane::Overview);
    let projects = app.folders.as_ref().unwrap().pairs[0]
        .local_effective
        .clone();
    launch(&mut app, &["--add-folder", &format!("{projects}/")]);
    assert_eq!(app.pane, Pane::Folders);
    assert!(
        app.folders_page.editing.is_none(),
        "{projects}/ is already kept"
    );
}

#[test]
fn hidden_a_second_launch_only_chooses_the_pane() {
    // the window is opening (it was --hidden): its on_show reads the pane
    let mut app = SyncApp::demo("", Pane::Overview);
    app.shown = false;
    launch(
        &mut app,
        &["--pane", "folders", "--add-folder", "/srv/work/Reports"],
    );
    assert_eq!(app.pane, Pane::Folders);
    assert!(
        app.folders_page.editing.is_none(),
        "not before the window is up"
    );
    assert_eq!(app.pending_add.as_deref(), Some("/srv/work/Reports"));
}

#[test]
fn a_window_closed_and_opened_again_is_a_new_page() {
    let mut core = test::core::<SyncApp>();
    let mut app = SyncApp::demo("", Pane::Mail);
    up(&mut app, Message::Mail(MailMsg::Add));
    up(
        &mut app,
        Message::SetConf("sync.enabled", false, "Settings & apps"),
    );
    let w = ewe::app::Window::new(
        ewe::iced::window::Id::unique(),
        "main",
        ewe::iced::Size::new(960.0, 640.0),
    );
    // the runtime forgets the window before it tells the app
    core.windows.clear();
    core.window = None;
    let _ = app.window_closed(&core, w.clone());
    assert!(!app.shown);
    assert_eq!(app.pane, Pane::Overview, "0.18 built a new page: Overview");
    assert!(app.mail.form.is_none());
    // the bar click that opens it again: Overview, nothing of the last window
    let _ = app.window_opened(&core, &w);
    let mut ui = test::dark().app(&app, &core);
    assert!(ui.has_text("Overview"));
    assert!(!ui.has_text("Add a mail account"));
}

#[test]
fn a_window_that_only_reads_changes_nothing() {
    let core = test::core::<SyncApp>();
    let mut app = folders::demo("");
    mock(&mut app, "passive=1");
    assert!(app.passive());
    {
        let mut ui = test::dark().app(&app, &core);
        assert!(ui.has_text("Another ewe Sync keeps these folders"));
        assert!(ui.has_text("Projects"), "the list still reads");
        // Add folder is off
        ui.click_text("Add folder");
        let msgs = ui.messages();
        assert!(msgs.is_empty(), "{msgs:?}");
    }
    // a key or a scene still landing here is refused, and says why
    up(&mut app, Message::Folders(Msg::StartAdd));
    up(&mut app, Message::Folders(Msg::Pause(PROJECTS.into())));
    assert!(app.folders_page.editing.is_none());
    assert_eq!(app.busy, Busy::Idle);
    up(&mut app, Message::SyncNow);
    up(&mut app, Message::BringBack);
    assert_eq!(app.busy, Busy::Idle, "nothing ran");
    // Overview's Sync now is off too
    app.pane = Pane::Overview;
    let mut ui = test::dark().app(&app, &core);
    ui.click_text("Sync now");
    let msgs = ui.messages();
    assert!(
        !msgs.iter().any(|m| matches!(m, Message::SyncNow)),
        "{msgs:?}"
    );
}

#[test]
fn start_syncing_waits_for_the_folder_list() {
    // the review's case: the list not read yet, Start syncing would have
    // written the picked folders alone over the account's
    let mut app = SyncApp::demo("scene=first", Pane::Overview);
    app.folders = None;
    assert!(!ewe_sync::model::is_first_machine(
        app.cloud.as_ref(),
        &app.sync,
        app.folders.as_ref()
    ));
    up(&mut app, Message::StartSyncing);
    assert_eq!(app.busy, Busy::Idle, "nothing was saved");
}
