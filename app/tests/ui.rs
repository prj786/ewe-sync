//! Sync's window under `ewe::test`: what the views show in the mock's
//! states, what a click sends, and what `update` does with an answer or an
//! event. No task runs, so nothing is asked of any back end.

use ewe::app::App;
use ewe::test;
use ewe_sync::app::{Ask, Pane};
use ewe_sync::{Message, SyncApp};
use serde_json::json;
use sync_core::Event;

#[test]
fn overview_shows_the_account_and_what_it_keeps() {
    let pin = test::dark();
    let (app, core) = (SyncApp::demo("", Pane::Overview), test::core::<SyncApp>());
    let mut ui = pin.app(&app, &core);
    for words in [
        "Everything your account keeps, and whether it’s up to date.",
        "Projects changed in two places",
        "plan.md was edited on this computer and somewhere else. Both copies are kept until you choose one.",
        "cloud.example.net · signed in",
        "On this computer",
        "Up to date · 10 min ago",
        "Kept by Safe · up to date · 30 min ago",
        "Documents, Projects, Pictures · 1 needs a decision",
        "Every computer you sign in to gets the same things. Each one can turn any of them off for itself.",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
}

#[test]
fn an_alert_leads_to_the_pane_that_resolves_it() {
    let pin = test::dark();
    let (app, core) = (SyncApp::demo("", Pane::Overview), test::core::<SyncApp>());
    let mut ui = pin.app(&app, &core);
    ui.click_text("Choose a copy");
    assert!(matches!(&ui.messages()[..], [Message::OpenFolder(k)] if k == "Projects|two-way"));
}

#[test]
fn every_problem_is_one_alert() {
    let pin = test::light();
    let q = "error=1&conflicts=3&conflict=newer";
    let (app, core) = (SyncApp::demo(q, Pane::Overview), test::core::<SyncApp>());
    let mut ui = pin.app(&app, &core);
    for words in [
        "Needs you · 3",
        "Couldn’t sync Documents: your account is full",
        "3 files were edited on this computer and somewhere else. Both copies of each are kept until you choose.",
        "Two computers changed your settings",
        "3 things need you",
    ] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    ui.click_text("Try again");
    assert!(
        matches!(&ui.messages()[..], [Message::Retry(k, n)] if k == "Documents|two-way" && n == "Documents")
    );
}

#[test]
fn the_rail_counts_what_needs_you() {
    let app = SyncApp::demo("error=1&conflict=newer", Pane::Overview);
    let items = &app.nav[0].items;
    let folders = items.iter().find(|i| i.id == Pane::Folders).unwrap();
    // a conflict and a failure: danger wins
    assert_eq!(folders.badge.as_deref(), Some("2"));
    assert_eq!(folders.badge_tone, Some(ewe::theme::Tone::Danger));
    let machine = items.iter().find(|i| i.id == Pane::Machine).unwrap();
    assert_eq!(
        (machine.badge.as_deref(), machine.badge_tone),
        (Some("1"), Some(ewe::theme::Tone::Warning))
    );
    assert!(
        items
            .iter()
            .find(|i| i.id == Pane::Overview)
            .unwrap()
            .badge
            .is_none()
    );
}

#[test]
fn signed_out_offers_the_sign_in() {
    let pin = test::dark();
    let (app, core) = (
        SyncApp::demo("state=out", Pane::Overview),
        test::core::<SyncApp>(),
    );
    let mut ui = pin.app(&app, &core);
    assert!(ui.has_text("Sign in once. Everything follows."));
    assert!(ui.has_text(
        "Your settings, your apps, your passwords and your folders live in your own Nextcloud. Sign in on any computer and they come back."
    ));
    assert!(ui.has_text("Not signed in"));
    assert!(!ui.has_text("Sync now"));
    ui.click_text("Sign in");
    assert!(matches!(&ui.messages()[..], [Message::Go(Pane::Account)]));
}

#[test]
fn a_new_computer_is_welcomed_back() {
    let pin = test::dark();
    let (app, core) = (
        SyncApp::demo("scene=new", Pane::Overview),
        test::core::<SyncApp>(),
    );
    let mut ui = pin.app(&app, &core);
    assert!(ui.has_text("Welcome back"));
    assert!(ui.has_text("Not now"));
    // the welcome card asks the settings question: no alert for it, no Sync now
    assert!(!ui.has_text("Your account already has settings"));
    assert!(!ui.has_text("Sync now"));
    ui.click_text("Bring everything back");
    assert!(matches!(&ui.messages()[..], [Message::BringBack]));
}

/// ewe Browser is retired (Web, the browser since ewe 0.54, has no
/// account sync yet): no Overview state names it or its bookmarks, and
/// nothing sends people to Komble for it.
#[test]
fn no_overview_offers_the_retired_browser() {
    for (scene, query) in [
        ("overview", ""),
        ("overview-needs", "error=1&conflicts=3&conflict=newer"),
        ("overview-offline", "offline=1"),
        ("overview-new", "scene=new"),
        ("overview-first", "scene=first"),
        ("overview-out", "state=out"),
    ] {
        let pin = test::dark();
        let (app, core) = (
            SyncApp::demo(query, Pane::Overview),
            test::core::<SyncApp>(),
        );
        let mut ui = pin.app(&app, &core);
        assert!(ui.has_text("Overview"), "{scene}: drawn");
        // the row's and the promise's title, the welcome line's, the alert's
        for words in [
            "ewe Browser",
            "ewe Browser couldn’t sync",
            "ewe Browser isn’t installed. Find it in Komble.",
        ] {
            assert!(!ui.has_text(words), "{scene}: still says {words:?}");
        }
    }
}

#[test]
fn the_rail_goes_to_a_pane() {
    let pin = test::dark();
    let (app, core) = (SyncApp::demo("", Pane::Overview), test::core::<SyncApp>());
    let mut ui = pin.app(&app, &core);
    ui.click_text("Computers");
    assert!(matches!(&ui.messages()[..], [Message::Go(Pane::Machines)]));
}

#[test]
fn computers_lists_this_one_first() {
    let pin = test::light();
    let (app, core) = (SyncApp::demo("", Pane::Machines), test::core::<SyncApp>());
    let mut ui = pin.app(&app, &core);
    assert!(ui.has_text("Your computers · 2"));
    assert!(ui.has_text("This computer"));
    assert!(ui.has_text("Saved the latest settings"));
    assert!(ui.has_text("work-pc"));
    assert_eq!(app.machines[0].name, "desk-pc");
}

#[test]
fn no_computers_yet_offers_a_back_up() {
    let pin = test::dark();
    let (app, core) = (
        SyncApp::demo("machines=0", Pane::Machines),
        test::core::<SyncApp>(),
    );
    let mut ui = pin.app(&app, &core);
    assert!(ui.has_text("No computers yet"));
    ui.click_text("Back up this computer");
    assert!(matches!(&ui.messages()[..], [Message::BackUp]));
}

#[test]
fn the_runner_s_snapshot_updates_the_window() {
    let mut app = SyncApp::demo("", Pane::Overview);
    let core = test::core::<SyncApp>();
    let mut snap = serde_json::to_value(json!({
        "pairs": [{ "key": "A|two-way", "name": "A", "state": "error", "last_error": "Host not found" }],
        "auto": true
    }))
    .unwrap();
    let _ = app.update(
        &core,
        Message::Event(Event::new("folders-status", snap.take())),
    );
    let folders = app.nav[0]
        .items
        .iter()
        .find(|i| i.id == Pane::Folders)
        .unwrap();
    assert_eq!(folders.badge_tone, Some(ewe::theme::Tone::Danger));
    // the conflict notification's "Choose which to keep" opens Folders
    let _ = app.update(
        &core,
        Message::Event(Event::new("show", json!({ "pane": "folders" }))),
    );
    assert_eq!(app.pane, Pane::Folders);
}

#[test]
fn a_folder_that_waits_for_a_yes_is_on_the_overview() {
    let pin = test::dark();
    let (app, core) = (
        SyncApp::demo("waiting=1", Pane::Overview),
        test::core::<SyncApp>(),
    );
    let mut ui = pin.app(&app, &core);
    assert!(ui.has_text("Sync nvim here?"));
    ui.click_text("See the folder");
    assert!(matches!(&ui.messages()[..], [Message::OpenFolder(k)] if k == "nvim|two-way"));
}

#[test]
fn signing_out_elsewhere_clears_the_one_file() {
    let mut app = SyncApp::demo("", Pane::Overview);
    let core = test::core::<SyncApp>();
    let _ = app.update(
        &core,
        Message::Answer(Ask::Cloud, Ok(json!({ "ok": true, "signed_in": false }))),
    );
    assert!(!app.signed_in());
    assert!(app.sync.is_null());
    assert!(app.needs().is_empty());
}

#[test]
fn a_toggle_says_what_it_did() {
    let mut app = SyncApp::demo("", Pane::Overview);
    let core = test::core::<SyncApp>();
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::ConfSet {
                what: "Settings & apps",
                on: false,
            },
            Ok(serde_json::Value::Null),
        ),
    );
    // one toast (its words are rich text: "**Settings & apps** stays…")
    assert_eq!(app.toasts.ids().count(), 1);
    let _ = app.update(
        &core,
        Message::Answer(
            Ask::ConfSet {
                what: "Settings & apps",
                on: true,
            },
            Ok(serde_json::Value::Null),
        ),
    );
    // a new one replaces it, as the page's did
    assert_eq!(app.toasts.ids().count(), 1);
}
