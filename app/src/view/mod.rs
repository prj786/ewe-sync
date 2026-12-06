//! The window: the rail (Side navigation) and the pane (App shell), the
//! toasts over both — App.svelte's `.ewe-appwin`.

pub mod folder_form;
pub mod folders;
pub mod layout;
pub mod machines;
pub mod overview;
pub mod pending;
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
        Pane::Machines => machines::view(app),
        Pane::Folders => folders::view(app, w),
        p => pending::view(p, app.signed_in()),
    };
    // a pane's sheet (beside the page, the window not dimmed) and its
    // question (a dialog over the whole window)
    let (sheet, question) = match app.pane {
        Pane::Folders => (folders::sheet(app), folders::question(app)),
        _ => (None, None),
    };
    let shell = modal(
        toaster(
            with_sheet(app_shell(rail::view(app, compact), content), sheet),
            &app.toasts,
            Message::Toast,
        ),
        question,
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
