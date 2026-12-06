//! The few looks of ewe Sync's page that its own stylesheet (app.css, the
//! vendored components.css) set and libewe's components draw otherwise —
//! each from tokens only, each naming the rule it keeps:
//!
//! - [`group`] / [`group_header`]: `.group` (24px above, 8px to its well) and
//!   `.group > .ewe-section { min-height: control-sm }` with the overline in
//!   its own letters (`components.css`: "no text-transform: uppercase
//!   anywhere: overlines keep their letters"; libewe's overline upper-cases)
//! - [`well`]: `.ewe-list > * + .ewe-row { margin-top: space-xxs }`
//! - [`trail`] / [`chevron`]: `.page .ewe-row__trail { color: text-secondary }`
//! - [`note`]: `.note`, help under a group

use ewe::iced::Pixels;
use ewe::prelude::*;
use ewe::theme::Text as TextClass;
use ewe::widget::{column, container, list, text};

use crate::app::Message;

/// A group's heading: the overline at the content's edge (`.ewe-section` has
/// no padding; 0.18 draws it at the page title's x), at the bottom of a
/// control-sm box.
pub fn group_header<'a>(title: impl Into<String>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    container(styled(Type::Overline, title.into()).class(TextClass::Muted))
        .height(s.control_sm)
        .align_bottom(s.control_sm)
        .width(Length::Fill)
        .into()
}

/// A group on a page: its heading, 8px, its content; 24px above it (the
/// page's 8px gap and `.group`'s `space-md - space-s`). `first` = right under
/// the page header, where the margin is 0.
pub fn group<'a>(
    title: impl Into<String>,
    body: impl Into<Element<'a, Message>>,
    first: bool,
) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let top = if first { 0.0 } else { s.space_md - s.space_s };
    column![group_header(title), body.into()]
        .spacing(s.space_s)
        .padding(Padding {
            top,
            ..Padding::ZERO
        })
        .into()
}

/// A list well whose rows keep `space-xxs` more between them than the card's
/// divider gives (the page's own rule).
pub fn well<'a>(rows: impl IntoIterator<Item = Element<'a, Message>>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    list(rows.into_iter().enumerate().map(|(i, r)| {
        if i == 0 {
            r
        } else {
            container(r)
                .padding(Padding {
                    top: s.space_xxs,
                    ..Padding::ZERO
                })
                .into()
        }
    }))
}

/// A row's trailing words in `text-secondary` (13px), as the page set them.
pub fn trail<'a>(words: impl Into<String>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    text(words.into())
        .size(s.font_s)
        .line_height(Pixels(s.line_s))
        .wrapping(ewe::iced::widget::text::Wrapping::None)
        .class(TextClass::Secondary)
        .into()
}

/// The "this opens a page" chevron, in the trail's colour.
pub fn chevron<'a>() -> Element<'a, Message> {
    icon("chevron-right").class(TextClass::Secondary).into()
}

/// Help under a group: xs, muted, 8px in.
pub fn note<'a>(words: impl Into<String>) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    container(styled(Type::Caption, words.into()).class(TextClass::Muted))
        .padding(Padding::from([0.0, s.space_s]))
        .into()
}
