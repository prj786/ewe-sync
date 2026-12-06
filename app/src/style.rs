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

// ── the narrow tier (phase 2d) ─────────────────────────────────────────────
// app.css `@media (max-width: 480px)`: the page gives back its side padding
// (16px), a title wraps, a row's trailing part drops under its text when the
// text would be narrower than 6 × control-md (`.page .ewe-row { flex-wrap:
// wrap }`), an alert's actions wrap (libewe does that by itself). Every pane
// builds its page with [`page`] and its settings rows with [`row`], passing
// the width `view::width` gives (the window's, or a shot's root).

/// Below 480px of window (or shot root) width.
pub fn narrow(width: f32) -> bool {
    width < ewe::widget::NARROW_BELOW
}

/// A pane's page (`.page`): libewe's, in its narrow tier below 480px.
pub fn page<'a>(width: f32) -> ewe::widget::Page<'a, Message> {
    ewe::widget::page().narrow(narrow(width))
}

/// A settings row (`.page .ewe-row`): title and description wrap instead of
/// ending in an ellipsis, and below 480px the trailing part (a value, a
/// badge, the free-space meter) drops to a line of its own under the text
/// when it doesn't fit beside it. Add the lead, description, trailing parts
/// and `on_press` as on any `list_row`.
pub fn row<'a>(title: impl Into<String>, width: f32) -> ewe::widget::ListRow<'a, Message> {
    ewe::widget::list_row(title)
        .wrap(true)
        .wrap_trailing(narrow(width))
}

/// `.welcome { border-color: accent-subtle }` (the welcome-back and the
/// first-computer cards): the card's 1px outline in the accent wash, drawn
/// over its own `border-subtle` one at the same place.
pub fn accent_outline<'a>(card: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let (bw, radius) = (t.shape.border_1, t.shape.rounded);
    let line = container(ewe::widget::space())
        .width(Length::Fill)
        .height(Length::Fill)
        .class(ewe::theme::Container::custom(move |th: &ewe::Theme| {
            ewe::iced::widget::container::Style {
                border: ewe::theme::outline(th.colors().accent_subtle, bw, radius),
                ..Default::default()
            }
        }));
    ewe::widget::stack![card.into(), line].into()
}
