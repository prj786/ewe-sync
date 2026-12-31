//! The Folders pane (phase 2a) under `ewe::test`: what it shows in the mock's
//! states, what each click and key sends, and what `update` does with it and
//! with the back end's answers. No task runs, so nothing is asked of any back
//! end (the answers are handed in as the mock would give them).

use ewe::app::App;
use ewe::iced::keyboard::key::Named;
use ewe::test;
use ewe_sync::app::Pane;
use ewe_sync::folders::{self, Ask, Field, Keep, MenuFor, Mode, Msg};
use ewe_sync::model::Busy;
use ewe_sync::{Message, SyncApp};
use serde_json::json;

const PROJECTS: &str = "Projects|two-way";
const DOCUMENTS: &str = "Documents|two-way";

fn ui(m: Msg) -> Message {
    Message::Folders(m)
}

fn run(app: &mut SyncApp, m: Msg) {
    let core = test::core::<SyncApp>();
    let _ = app.update(&core, ui(m));
}

fn the_folders(msgs: &[Message]) -> Vec<&Msg> {
    msgs.iter()
        .filter_map(|m| match m {
            Message::Folders(f) => Some(f),
            _ => None,
        })
        .collect()
}

/// The mock's oldest conflict, as the app writes its day: "Oct 31" during 2026,
/// "Oct 31, 2026" after it.
fn oct_31() -> String {
    let copy = folders::conflict_info("notes/plan (conflicted copy 2026-10-31 153000).md");
    let words = folders::when_words(copy.when, jiff::Timestamp::now());
    assert!(words.starts_with("Oct 31"), "{words}");
    words
}

#[test]
fn every_folder_shows_its_state_and_what_it_needs() {
    let pin = test::dark;
    let (app, core) = (folders::demo(""), test::core::<SyncApp>());
    let mut ui = pin().app(&app, &core);
    for words in [
        "Folders on this computer, kept in your account.",
        "Add folder",
        "Your folders · 3",
        "Documents",
        "~/Documents ↔ Documents · 2 min ago",
        "Up to date",
        "~/Projects ↔ Projects · 9 min ago",
        "Needs a decision",
        "~/Pictures → Photos · upload only · yesterday",
        "Paused",
        "plan.md changed in two places",
        &format!(
            "In notes. Edited here and in your account ({}). Both copies are kept until you choose.",
            oct_31()
        ),
        "Keep this computer’s",
        "Keep the account’s",
        "Suggested",
        "Desktop",
        "~/Desktop · 52\u{a0}MB",
        "~/Music · over 9.7\u{a0}GB",
        "Whole account",
        "Files download when opened",
        "Open",
        "Upload only and download only never delete anything. Files that changed in two places keep both copies until you choose.",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    // what is connected is not suggested
    assert!(!ui.has_text("~/Documents · in your account"));
    ui.click_text("Keep this computer’s");
    let msgs = ui.messages();
    assert!(matches!(
        the_folders(&msgs)[..],
        [Msg::Resolve(k, p, Keep::Mine)] if k == PROJECTS && p.starts_with("notes/plan (conflicted copy")
    ));
}

#[test]
fn the_menu_holds_a_folder_s_actions() {
    let pin = test::light;
    let mut app = folders::demo("");
    let core = test::core::<SyncApp>();
    {
        let mut ui = pin().app(&app, &core);
        ui.click_id(folders::menu_id(&MenuFor::Pair(PROJECTS.into())));
        let msgs = ui.messages();
        assert!(matches!(
            the_folders(&msgs)[..],
            [Msg::Menu(Some(MenuFor::Pair(k)))] if k == PROJECTS
        ));
    }
    run(&mut app, Msg::Menu(Some(MenuFor::Pair(PROJECTS.into()))));
    {
        let mut ui = pin().app(&app, &core);
        for words in [
            "Open folder",
            "Sync now",
            "Pause on this computer",
            "Change…",
            "Stop syncing…",
        ] {
            assert!(ui.has_text(words), "missing: {words}");
        }
        ui.click_text("Change…");
        let msgs = ui.messages();
        assert!(
            matches!(the_folders(&msgs)[..], [Msg::Change(k), Msg::Menu(None)] if k == PROJECTS)
        );
    }
    // Pictures is paused: its menu resumes it and has no Sync now to press
    run(
        &mut app,
        Msg::Menu(Some(MenuFor::Pair("Photos|upload".into()))),
    );
    let mut ui = pin().app(&app, &core);
    assert!(ui.has_text("Resume on this computer"));
    ui.click_text("Sync now");
    ui.click_text("Resume on this computer");
    let msgs = ui.messages();
    assert!(
        matches!(the_folders(&msgs)[..], [Msg::Pause(k), Msg::Menu(None)] if k == "Photos|upload")
    );
}

#[test]
fn change_opens_the_sheet_filled_in() {
    let pin = test::dark;
    let mut app = folders::demo("");
    run(&mut app, Msg::Change(PROJECTS.into()));
    let e = app.folders_page.editing.as_ref().expect("the sheet");
    assert_eq!(e.form.local, "~/Projects");
    assert_eq!(e.form.remote, "Projects");
    // Projects skips node_modules and target: More options is open
    assert!(e.form.more);
    let core = test::core::<SyncApp>();
    let mut ui = pin().app(&app, &core);
    for words in [
        "Change Projects",
        "Folder on this computer",
        "Folder in your account",
        "A name that isn’t in your account yet is created on the first sync.",
        "Keep in step",
        "Both ways",
        "Upload only",
        "Download only",
        "Changes on this computer and in your account meet: edit, add, rename or delete on either side.",
        "More options",
        "When to sync",
        "Skip",
        "One name or pattern per line. These never sync.",
        "Include hidden files",
        "Files and folders whose name starts with a dot.",
        "Cancel",
        "Save",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    ui.click_text("Upload only");
    ui.click_text("Include hidden files");
    ui.click_text("Save");
    let msgs = ui.messages();
    assert!(matches!(
        the_folders(&msgs)[..],
        [
            Msg::Form(Field::Mode(Mode::Upload)),
            Msg::Form(Field::Hidden(true)),
            Msg::Form(Field::Save)
        ]
    ));
}

#[test]
fn a_new_folder_takes_its_name_and_saves() {
    let pin = test::dark;
    let mut app = folders::demo("");
    let core = test::core::<SyncApp>();
    {
        let mut ui = pin().app(&app, &core);
        ui.click_text("Add folder");
        let msgs = ui.messages();
        assert!(matches!(the_folders(&msgs)[..], [Msg::StartAdd]));
    }
    run(&mut app, Msg::StartAdd);
    {
        let mut ui = pin().app(&app, &core);
        assert!(ui.has_text("Add a folder"));
        assert!(ui.has_text("Start syncing"));
        // nothing to save yet: Start syncing is off, More options is closed
        ui.click_text("Start syncing");
        assert!(!ui.has_text("When to sync"));
        ui.click_text("More options");
        ui.press(Named::Escape);
        let msgs = ui.messages();
        assert!(matches!(
            the_folders(&msgs)[..],
            [Msg::Form(Field::More), Msg::Form(Field::Cancel)]
        ));
    }
    run(&mut app, Msg::Form(Field::Local("~/Work/".into())));
    let f = &app.folders_page.editing.as_ref().unwrap().form;
    assert_eq!((f.local.as_str(), f.remote.as_str()), ("~/Work/", "Work"));
    run(&mut app, Msg::Form(Field::Save));
    assert_eq!(app.busy, Busy::Folders);
    // the back end's answer: the list with the new folder, a toast, the sheet gone
    let snapshot = json!({ "pairs": [{
        "key": "Work|two-way", "name": "Work", "state": "syncing", "running": true,
        "pair": { "remote": "Work", "local": "~/Work", "mode": "two-way", "trigger": "change", "interval": 10, "exclude": [] },
        "local_effective": "/home/sam/Work"
    }], "auto": true });
    run(
        &mut app,
        Msg::Answer(
            Ask::Set {
                done: "**Work** now syncs with your account".into(),
                from_sheet: true,
            },
            Ok(snapshot),
        ),
    );
    assert_eq!(app.busy, Busy::Idle);
    assert!(app.folders_page.editing.is_none());
    assert_eq!(app.toasts.ids().count(), 1);
    assert_eq!(folders::items(&app)[0].name, "Work");
}

#[test]
fn a_failed_save_says_why_in_the_sheet() {
    let pin = test::light;
    let mut app = folders::demo("");
    run(&mut app, Msg::StartAdd);
    run(&mut app, Msg::Form(Field::Local("~/Projects/src".into())));
    run(&mut app, Msg::Form(Field::Save));
    run(
        &mut app,
        Msg::Answer(
            Ask::Set {
                done: String::new(),
                from_sheet: true,
            },
            Err("~/Projects/src is inside ~/Projects, which already syncs".into()),
        ),
    );
    assert!(app.folders_page.editing.is_some());
    assert_eq!(app.toasts.ids().count(), 0);
    let core = test::core::<SyncApp>();
    let mut ui = pin().app(&app, &core);
    assert!(ui.has_text("Couldn’t add the folder"));
    assert!(ui.has_text("~/Projects/src is inside ~/Projects, which already syncs"));
}

#[test]
fn the_account_picker_walks_the_account() {
    let pin = test::dark;
    let mut app = folders::demo("");
    run(&mut app, Msg::StartAdd);
    run(&mut app, Msg::Form(Field::Browse));
    let top = json!({ "path": "", "free": 4080218931u64, "items": [
        { "name": "Documents", "path": "Documents", "dir": true, "size": 314572800u64 },
        { "name": "Photos", "path": "Photos", "dir": true, "size": 943718400u64 },
        { "name": "Readme.md", "path": "Readme.md", "dir": false, "size": 1024 }
    ]});
    run(
        &mut app,
        Msg::Answer(Ask::Remote(1, String::new()), Ok(top)),
    );
    let core = test::core::<SyncApp>();
    {
        let mut ui = pin().app(&app, &core);
        for words in [
            "Choose a folder in your account",
            "Your account",
            "Documents",
            "315\u{a0}MB",
            "Readme.md",
            "4.1\u{a0}GB free in your account",
            "Use the whole account",
        ] {
            assert!(ui.has_text(words), "missing: {words}");
        }
        ui.click_text("Photos");
        // Esc on the picker steps back to the form
        ui.press(Named::Escape);
        let msgs = ui.messages();
        assert!(matches!(
            the_folders(&msgs)[..],
            [Msg::Form(Field::Go(p)), Msg::Form(Field::Back)] if p == "Photos"
        ));
    }
    run(&mut app, Msg::Form(Field::Go("Documents".into())));
    // an answer to an older question is let go
    run(
        &mut app,
        Msg::Answer(
            Ask::Remote(1, String::new()),
            Ok(json!({ "path": "", "items": [] })),
        ),
    );
    let inside = json!({ "path": "Documents", "free": null, "items": [
        { "name": "2026", "path": "Documents/2026", "dir": true, "size": 734003200u64 }
    ]});
    run(
        &mut app,
        Msg::Answer(Ask::Remote(2, "Documents".into()), Ok(inside)),
    );
    {
        let mut ui = pin().app(&app, &core);
        assert!(ui.has_text("2026"));
        assert!(ui.has_text("Use “Documents”"));
        assert!(!ui.has_text("4.1\u{a0}GB free in your account"));
        ui.click_text("Use “Documents”");
        let msgs = ui.messages();
        assert!(matches!(the_folders(&msgs)[..], [Msg::Form(Field::Use)]));
    }
    run(&mut app, Msg::Form(Field::Use));
    let f = &app.folders_page.editing.as_ref().unwrap().form;
    assert!(!f.browsing);
    assert_eq!(f.remote, "Documents");
}

#[test]
fn stop_syncing_asks_first() {
    let pin = test::dark;
    let mut app = folders::demo("");
    run(&mut app, Msg::AskStop(DOCUMENTS.into()));
    let core = test::core::<SyncApp>();
    {
        let mut ui = pin().app(&app, &core);
        assert!(ui.has_text("Stop syncing Documents?"));
        assert!(ui.has_text(
            "Nothing is deleted: the files stay on this computer and in your account. Your other computers stop syncing it too."
        ));
        // Esc answers no
        ui.press(Named::Escape);
        ui.click_text("Stop syncing");
        let msgs = ui.messages();
        assert!(matches!(
            the_folders(&msgs)[..],
            [Msg::CancelStop, Msg::Stop]
        ));
    }
    run(&mut app, Msg::Stop);
    assert!(app.folders_page.confirm_remove.is_none());
    assert_eq!(app.busy, Busy::Folders);
}

#[test]
fn many_conflicts_list_three_then_all() {
    let pin = test::light;
    let mut app = folders::demo("conflicts=5");
    let core = test::core::<SyncApp>();
    {
        let mut ui = pin().app(&app, &core);
        for words in [
            "5 files changed in two places",
            "Each was edited here and in your account. Both copies of each are kept until you choose.",
            "plan.md",
            &format!("notes · {}", oct_31()),
            "report.odt",
            "budget.ods",
            "Show all 5",
        ] {
            assert!(ui.has_text(words), "missing: {words}");
        }
        assert!(!ui.has_text("todo.txt"));
        ui.click_text("Show all 5");
        let msgs = ui.messages();
        assert!(matches!(the_folders(&msgs)[..], [Msg::AllFiles(k)] if k == PROJECTS));
    }
    run(&mut app, Msg::AllFiles(PROJECTS.into()));
    let mut ui = pin().app(&app, &core);
    assert!(ui.has_text("todo.txt"));
    assert!(ui.has_text("Show fewer"));
}

#[test]
fn a_failed_folder_explains_and_shows_the_engine_s_words() {
    let pin = test::dark;
    let mut app = folders::demo("error=1");
    let core = test::core::<SyncApp>();
    {
        let mut ui = pin().app(&app, &core);
        assert!(ui.has_text("Couldn’t sync"));
        assert!(ui.has_text("Couldn’t sync: your account is full"));
        assert!(ui.has_text("Make room in your account, then try again."));
        ui.click_text("Try again");
        ui.click_text("Details");
        let msgs = ui.messages();
        assert!(matches!(
            the_folders(&msgs)[..],
            [Msg::SyncNow(k, n), Msg::Details(d)] if k == DOCUMENTS && n == "Documents" && d == DOCUMENTS
        ));
    }
    run(&mut app, Msg::Details(DOCUMENTS.into()));
    let raw = folders::items(&app)[0].last_error.clone();
    let mut ui = pin().app(&app, &core);
    assert!(ui.has_text("Hide details"));
    assert!(ui.has_text(&raw));
}

#[test]
fn a_folder_that_waits_asks_once_under_its_name() {
    const NVIM: &str = "nvim|two-way";
    let pin = test::dark;
    let mut app = folders::demo("waiting=1");
    let core = test::core::<SyncApp>();
    {
        let mut ui = pin().app(&app, &core);
        for words in [
            "~/.config/nvim ↔ nvim",
            "Needs your OK",
            "Sync nvim here?",
            "Another computer added this folder. It is a hidden one, so it waits for your OK here.",
        ] {
            assert!(ui.has_text(words), "missing: {words}");
        }
        ui.click_text("Sync it here");
        let msgs = ui.messages();
        assert!(matches!(the_folders(&msgs)[..], [Msg::Allow(k)] if k == NVIM));
    }
    // its menu has no Sync now to press
    run(&mut app, Msg::Menu(Some(MenuFor::Pair(NVIM.into()))));
    {
        let mut ui = pin().app(&app, &core);
        ui.click_text("Sync now");
        assert!(the_folders(&ui.messages()).is_empty());
    }
    run(&mut app, Msg::Allow(NVIM.into()));
    assert_eq!(app.busy, Busy::Folders);
    let after = json!({ "pairs": [{ "key": NVIM, "name": "nvim", "state": "syncing", "running": true,
        "local_effective": "/home/sam/.config/nvim" }] });
    run(&mut app, Msg::Answer(Ask::Allow("nvim".into()), Ok(after)));
    assert_eq!(app.busy, Busy::Idle);
    let mut ui = pin().app(&app, &core);
    assert!(!ui.has_text("Sync nvim here?"));
}

#[test]
fn the_nextcloud_app_s_folders_can_be_taken_over() {
    let pin = test::dark;
    let mut app = folders::demo("app=1");
    let core = test::core::<SyncApp>();
    {
        let mut ui = pin().app(&app, &core);
        for words in [
            "The Nextcloud app syncs a folder here",
            "Your folders · 1",
            "Nextcloud",
            "~/Nextcloud ↔ your whole account · the Nextcloud app",
            "Nextcloud app",
            "Synced to this computer",
        ] {
            assert!(ui.has_text(words), "missing: {words}");
        }
        ui.click_text("Let Sync take over");
        let msgs = ui.messages();
        assert!(matches!(the_folders(&msgs)[..], [Msg::AskTakeover]));
    }
    run(&mut app, Msg::AskTakeover);
    {
        let mut ui = pin().app(&app, &core);
        assert!(ui.has_text("Let Sync take over?"));
        assert!(ui.has_text(
            "The Nextcloud app closes and no longer starts at login. ~/Nextcloud keeps syncing through Sync. Your files stay where they are; the first sync only compares them."
        ));
        ui.click_text("Take over");
        let msgs = ui.messages();
        assert!(matches!(the_folders(&msgs)[..], [Msg::Takeover]));
    }
    run(&mut app, Msg::Takeover);
    assert!(app.folders_page.taking_over);
    {
        let mut ui = pin().app(&app, &core);
        assert!(ui.has_text("Taking over…"));
    }
    let after = json!({ "pairs": [{ "key": "|two-way", "name": "Nextcloud", "state": "syncing", "running": true,
        "pair": { "remote": "", "local": "~/Nextcloud", "mode": "two-way", "trigger": "change", "interval": 10, "exclude": [], "hidden": true },
        "local_effective": "/home/sam/Nextcloud" }], "app": { "running": false, "folders": [] } });
    run(&mut app, Msg::Answer(Ask::Takeover, Ok(after)));
    assert_eq!(app.busy, Busy::Idle);
    assert_eq!(app.toasts.ids().count(), 1);
    let mut ui = pin().app(&app, &core);
    assert!(!ui.has_text("The Nextcloud app syncs a folder here"));
    assert!(ui.has_text("~/Nextcloud ↔ your whole account"));
}

#[test]
fn a_suggestion_is_one_click() {
    let pin = test::light;
    let mut app = folders::demo("scene=first");
    let core = test::core::<SyncApp>();
    {
        let mut ui = pin().app(&app, &core);
        assert!(ui.has_text("Your folders"));
        assert!(ui.has_text("No folders yet"));
        assert!(ui.has_text("~/Documents · in your account"));
        ui.click_text("Add");
        let msgs = ui.messages();
        assert!(matches!(the_folders(&msgs)[..], [Msg::QuickAdd(l)] if l == "~/Desktop"));
    }
    run(&mut app, Msg::QuickAdd("~/Desktop".into()));
    assert_eq!(app.busy, Busy::Folders);
    // one thing at a time: a second Add waits for the first
    run(&mut app, Msg::QuickAdd("~/Music".into()));
    assert_eq!(app.busy, Busy::Folders);
}

#[test]
fn add_folder_from_the_file_manager_fills_the_sheet() {
    let mut app = folders::demo("");
    app.pending_add = Some("/home/sam/Work".into());
    let _ = folders::take_pending(&mut app);
    let e = app.folders_page.editing.as_ref().expect("the sheet");
    assert!(e.key.is_none());
    assert_eq!(
        (e.form.local.as_str(), e.form.remote.as_str()),
        ("~/Work", "Work")
    );
    // a folder already in the account says so instead
    let mut app = folders::demo("");
    app.pending_add = Some("/home/sam/Documents".into());
    let _ = folders::take_pending(&mut app);
    assert!(app.folders_page.editing.is_none());
    assert_eq!(app.toasts.ids().count(), 1);
}

#[test]
fn overview_s_alert_opens_the_folder_s_details() {
    let mut app = SyncApp::demo("error=1", Pane::Overview);
    let core = test::core::<SyncApp>();
    let _ = app.update(&core, Message::OpenFolder(DOCUMENTS.into()));
    assert_eq!(app.pane, Pane::Folders);
    assert!(app.folders_page.details.contains(DOCUMENTS));
    assert!(app.focus_folder.is_none());
}

#[test]
fn signed_out_offers_the_sign_in() {
    let pin = test::dark;
    let (app, core) = (folders::demo("state=out"), test::core::<SyncApp>());
    let mut ui = pin().app(&app, &core);
    assert!(ui.has_text("Not signed in"));
    assert!(ui.has_text("Sign in to keep folders in your account and on every computer you use."));
    assert!(!ui.has_text("Add folder"));
    assert!(!ui.has_text("Suggested"));
    ui.click_text("Sign in");
    assert!(matches!(&ui.messages()[..], [Message::Go(Pane::Account)]));
}

#[test]
fn answers_from_the_back_end_say_what_happened() {
    let mut app = folders::demo("");
    run(
        &mut app,
        Msg::Answer(
            Ask::Pause {
                name: "Projects".into(),
                was_paused: false,
            },
            Ok(json!({ "pairs": [], "auto": true })),
        ),
    );
    assert_eq!(app.toasts.ids().count(), 1);
    run(
        &mut app,
        Msg::Answer(
            Ask::Resolve {
                file: "plan.md".into(),
                keep: Keep::Theirs,
            },
            Ok(json!({ "pairs": [], "auto": true })),
        ),
    );
    assert_eq!(app.toasts.ids().count(), 1);
    // the suggestions' sizes come in one by one
    run(
        &mut app,
        Msg::Answer(
            Ask::Size("~/Videos".into()),
            Ok(json!({ "bytes": 1000.0, "files": 1, "more": false })),
        ),
    );
    assert_eq!(
        app.folders_page.sizes.get("~/Videos"),
        Some(&(1000.0, false))
    );
}

#[test]
fn a_narrow_window_keeps_every_word() {
    let pin = test::dark;
    let app = folders::demo("error=1");
    let core = test::core_sized::<SyncApp>(ewe::iced::Size::new(420.0, 720.0));
    let mut ui = pin().app(&app, &core);
    for words in [
        "Couldn’t sync",
        "Needs a decision",
        "Keep this computer’s",
        "Keep the account’s",
        "Try again",
        "Details",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
}
