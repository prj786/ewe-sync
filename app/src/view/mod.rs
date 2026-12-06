//! The window: the rail (Side navigation) and the pane (App shell), the
//! toasts over both — App.svelte's `.ewe-appwin`.

pub mod account;
pub mod accounts;
pub mod folder_form;
pub mod folders;
pub mod google;
pub mod layout;
pub mod machine;
pub mod machines;
pub mod mail;
pub mod overview;
pub mod rail;

use ewe::app::Core;
use ewe::prelude::*;
use ewe::widget::{RAIL_COMPACT_BELOW, app_shell, container, modal, toaster, with_sheet};

use crate::app::{Message, Pane, SyncApp};

/// The width the window is laid out at: the real one, or a shot's root.
pub fn width(app: &SyncApp, core: &Core) -> f32 {
    app.launch
        .shot_size
        .map(|s| s.width)
        .filter(|w| w.is_finite())
        .unwrap_or(core.window_size.width)
}

pub fn window<'a>(app: &'a SyncApp, core: &'a Core) -> Element<'a, Message> {
    let w = width(app, core);
    // below 720px the rail folds to icons (Side navigation; the page's
    // `@media (max-width: 720px)`)
    let compact = w < RAIL_COMPACT_BELOW;
    let content: Element<'a, Message> = match app.pane {
        Pane::Overview => overview::view(app, w),
        Pane::Machines => machines::view(app, w),
        Pane::Folders => folders::view(app, w),
        Pane::Machine => machine::view(app, w),
        Pane::Account => account::view(app, w),
        Pane::Mail => mail::view(app, w),
        Pane::Google => google::view(app, w),
    };
    // a pane's sheet beside the page (the window not dimmed); a dialog dims
    // the whole window, the rail and the sheet too; toasts stay above it (the
    // page's z-order: scrim 40, dialog 50, toasts 60)
    let (sheet, question) = match app.pane {
        Pane::Folders => (folders::sheet(app), folders::question(app)),
        _ => (mail::sheet_of(app), None),
    };
    let dialog = question
        .or_else(|| machine::dialog(app))
        .or_else(|| account::dialog(app))
        .or_else(|| mail::dialog_of(app));
    let shell = app_shell(rail::view(app, compact), content);
    let shell = toaster(
        modal(with_sheet(shell, sheet), dialog),
        &app.toasts,
        Message::Toast,
    );
    match app.launch.shot_size {
        // `--shot-width/height`: the root laid out at that size, top left, in
        // cage's 1280 × 720 output (a narrow window without a compositor that
        // can make one)
        Some(size) => {
            let mut c = container(shell);
            if size.width.is_finite() {
                c = c.width(size.width);
            }
            if size.height.is_finite() {
                c = c.height(size.height);
            }
            c.into()
        }
        None => shell,
    }
}
