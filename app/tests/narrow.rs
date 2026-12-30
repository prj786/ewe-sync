//! The narrow tier (phase 2d, app.css `@media (max-width: 480px)`): below
//! 480px the page gives back its side padding, a row's wide trailing part
//! drops under its text, an alert's actions wrap; above it nothing moves.
//! Plus the small parity items of 2d: rich text that tests can read.

use ewe::iced::{Rectangle, Size};
use ewe::test;
use ewe_sync::app::Pane;
use ewe_sync::{SyncApp, style};

const NARROW: Size = Size::new(420.0, 720.0);
/// the account's free space as the row writes it (a no-break space before
/// each unit, as `model::fmt_bytes` writes them)
const FREE: &str = "4.1\u{a0}GB free of 5.4\u{a0}GB";
/// narrow enough for every wide trail to drop (at 420 "Open Safe" fits beside
/// its text)
const NARROWER: Size = Size::new(380.0, 720.0);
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
        test::core_sized::<SyncApp>(NARROWER),
    );
    let mut ui = pin.app(&app, &core);
    // Passwords: "Open Safe ›" under the text, at the row's start
    let title = bounds(&mut ui, "Passwords");
    let desc = bounds(&mut ui, "Kept by Safe · up to date · 30 min ago");
    let open = bounds(&mut ui, "Open Safe");
    assert!(open.y > desc.y + desc.height, "{open:?} under {desc:?}");
    assert!(open.x < title.x, "at the row's start: {open:?}");
    // the account's free space under the name (rich text, read by has_text)
    let host = bounds(&mut ui, "cloud.example.net · signed in");
    let free = bounds(&mut ui, FREE);
    assert!(free.y > host.y + host.height, "{free:?} under {host:?}");
    assert!(ui.has_text("4.1\u{a0}GB free"), "the bold span on its own");
    // the switch stays beside its text: the row keeps one line
    let settings = bounds(&mut ui, "Settings & apps");
    let passwords = bounds(&mut ui, "Passwords");
    assert!(passwords.y - settings.y < 3.0 * ewe::theme::tokens().size.control_lg);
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
        let open = bounds(&mut ui, "Open Safe");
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

#[test]
fn signed_out_the_promise_reads_by_its_bold_parts() {
    let pin = test::light();
    let (app, core) = (
        SyncApp::demo("state=out", Pane::Overview),
        test::core_sized::<SyncApp>(NARROW),
    );
    let mut ui = pin.app(&app, &core);
    for words in ["Settings & apps", "Passwords", "Folders"] {
        assert!(ui.has_text(words), "missing: {words}");
    }
    assert!(!ui.has_text("ewe Browser"), "retired: no promise for it");
    assert!(ui.has_text("Passwords · Safe keeps them encrypted in your account"));
}
