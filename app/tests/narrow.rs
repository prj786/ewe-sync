//! The narrow tier (phase 2d, app.css `@media (max-width: 480px)`): below
//! 480px the page gives back its side padding, a row's wide trailing part
//! drops under its text, an alert's actions wrap; above it nothing moves.
//! Plus the small parity items of 2d: the browser alert's tooltip, rich text
//! that tests can read.

use std::time::Duration;

use ewe::iced::{Event, Point, Rectangle, Size, mouse};
use ewe::test;
use ewe_sync::app::Pane;
use ewe_sync::{SyncApp, style};

const NARROW: Size = Size::new(420.0, 720.0);
/// the account's free space as the row writes it (a no-break space before
/// each unit, as `model::fmt_bytes` writes them)
const FREE: &str = "4.1\u{a0}GB free of 5.4\u{a0}GB";
/// compact rail (< 720px) but not narrow: the same rail as at 420
const COMPACT: Size = Size::new(600.0, 720.0);

fn bounds(ui: &mut test::Ui<'_, ewe_sync::Message>, words: &str) -> Rectangle {
    ui.raw()
        .find(words)
        .unwrap_or_else(|_| panic!("{words:?} on screen"))
        .bounds()
}

#[test]
fn the_tier_starts_below_480() {
    assert!(style::narrow(420.0));
    assert!(style::narrow(479.0));
    assert!(!style::narrow(480.0));
    assert!(!style::narrow(600.0));
}

#[test]
fn a_narrow_page_gives_back_its_sides() {
    let title_x = |size: Size| {
        let pin = test::dark();
        let (app, core) = (
            SyncApp::demo("", Pane::Overview),
            test::core_sized::<SyncApp>(size),
        );
        let mut ui = pin.app(&app, &core);
        bounds(&mut ui, "Overview").x
    };
    let s = ewe::theme::tokens().size;
    // 24px sides at 600, 16px at 420: the title moves 8px to the left
    let gained = title_x(COMPACT) - title_x(NARROW);
    assert!((gained - s.space_s).abs() < 0.5, "{gained}");
}

#[test]
fn narrow_overview_drops_the_wide_trails_under_their_rows() {
    let pin = test::dark();
    let (app, core) = (
        SyncApp::demo("", Pane::Overview),
        test::core_sized::<SyncApp>(NARROW),
    );
    let mut ui = pin.app(&app, &core);
    // Passwords: "Open ewe Safe ›" under the text, at the row's start
    let title = bounds(&mut ui, "Passwords");
    let desc = bounds(&mut ui, "Kept by ewe Safe · up to date · 30 min ago");
    let open = bounds(&mut ui, "Open ewe Safe");
    assert!(open.y > desc.y + desc.height, "{open:?} under {desc:?}");
    assert!(open.x < title.x, "at the row's start: {open:?}");
    // the account's free space under the name (rich text, read by has_text)
    let host = bounds(&mut ui, "cloud.example.net · signed in");
    let free = bounds(&mut ui, FREE);
    assert!(free.y > host.y + host.height, "{free:?} under {host:?}");
    assert!(ui.has_text("4.1\u{a0}GB free"), "the bold span on its own");
    // the switches stay beside their text: the rows keep one line each
    let settings = bounds(&mut ui, "Settings & apps");
    let browser = bounds(&mut ui, "ewe Browser");
    assert!(browser.y - settings.y < 3.0 * ewe::theme::tokens().size.control_lg);
}

#[test]
fn wide_enough_nothing_folds() {
    for size in [COMPACT, test::SIZE] {
        let pin = test::light();
        let (app, core) = (
            SyncApp::demo("", Pane::Overview),
            test::core_sized::<SyncApp>(size),
        );
        let mut ui = pin.app(&app, &core);
        let title = bounds(&mut ui, "Passwords");
        let open = bounds(&mut ui, "Open ewe Safe");
        assert!(
            open.x > title.x && open.y < title.y + title.height + title.height,
            "{size:?}: beside the text: {open:?} vs {title:?}"
        );
        let name = bounds(&mut ui, "Sam");
        let free = bounds(&mut ui, FREE);
        assert!(free.x > name.x, "{size:?}: the meter at the end: {free:?}");
    }
}

#[test]
fn narrow_computers_drop_their_badges_under_the_name() {
    let pin = test::dark();
    let (app, core) = (
        SyncApp::demo("", Pane::Machines),
        test::core_sized::<SyncApp>(NARROW),
    );
    let mut ui = pin.app(&app, &core);
    // desk-pc carries both badges: "Saved the latest settings", "This computer"
    let name = bounds(&mut ui, "desk-pc");
    let latest = bounds(&mut ui, "Saved the latest settings");
    let this = bounds(&mut ui, "This computer");
    assert!(latest.y > name.y + name.height, "{latest:?} under {name:?}");
    assert!(latest.x < name.x, "at the row's start: {latest:?}");
    assert!(
        (this.y - latest.y).abs() < 0.5 && this.x > latest.x,
        "{this:?}"
    );
}

#[test]
fn alerts_wrap_their_actions_when_they_do_not_fit() {
    let actions = |size: Size| {
        let pin = test::dark();
        let (app, core) = (
            SyncApp::demo("error=1", Pane::Overview),
            test::core_sized::<SyncApp>(size),
        );
        let mut ui = pin.app(&app, &core);
        (bounds(&mut ui, "Try again"), bounds(&mut ui, "See details"))
    };
    // at 420 both fit side by side (as 0.18 drew them)
    let (again, details) = actions(NARROW);
    assert!((again.y - details.y).abs() < 0.5 && details.x > again.x);
    // narrower, the second runs on to its own line instead of out of the alert
    let (again, details) = actions(Size::new(260.0, 720.0));
    assert!(
        details.y > again.y + again.height,
        "{details:?} under {again:?}"
    );
    assert!((details.x - again.x).abs() < 0.5, "{details:?}");
}

/// The frame with the pointer resting on the browser alert's sentence for
/// longer than a tooltip's delay.
fn hovered_frame(raw: Option<&str>, stem: &std::path::Path) -> String {
    let pin = test::dark();
    let mut app = SyncApp::demo("browser=error", Pane::Overview);
    app.browser.as_mut().expect("the mock's browser").error = raw.map(String::from);
    let core = test::core::<SyncApp>();
    let mut ui = pin.app(&app, &core);
    let at = bounds(
        &mut ui,
        "Try again to send this computer’s bookmarks, history and tabs to your account.",
    )
    .center();
    let moved = |p: Point| Event::Mouse(mouse::Event::CursorMoved { position: p });
    ui.point_at(at.x, at.y);
    ui.simulate([moved(at)]);
    std::thread::sleep(Duration::from_millis(600));
    ui.simulate([moved(Point::new(at.x + 1.0, at.y))]);
    ui.snapshot(stem).expect("a frame").hash
}

#[test]
fn the_browser_alert_shows_what_the_browser_said_on_hover() {
    let dir = std::env::temp_dir().join(format!("ewe-sync-tip-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // an error with no words has no tooltip: the frame is the plain alert
    let plain = hovered_frame(None, &dir.join("plain"));
    let tip = hovered_frame(
        Some("\n  The account didn’t accept the upload (HTTP 403).\nmore"),
        &dir.join("tip"),
    );
    assert_ne!(plain, tip, "hovering shows the error's first line");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn signed_out_the_promise_reads_by_its_bold_parts() {
    let pin = test::light();
    let (app, core) = (
        SyncApp::demo("state=out", Pane::Overview),
        test::core_sized::<SyncApp>(NARROW),
    );
    let mut ui = pin.app(&app, &core);
    for words in ["Settings & apps", "ewe Browser", "Passwords", "Folders"] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    assert!(ui.has_text("Passwords · ewe Safe keeps them encrypted in your account"));
}
