//! What the Mail and Google panes draw alike, where libewe's components do
//! not reach the old page (each piece names the rule it keeps):
//!
//! - [`group`]: `Group.svelte` with its header action ("Add account", "Check
//!   again") at the bottom right of the section header (`.ewe-section`,
//!   `align-items: flex-end`)
//! - [`line`]: a list row (`Row.svelte`, `.ewe-row`) whose trail drops under
//!   the text in a narrow window (`@media (max-width: 480px) { .page .ewe-row
//!   { flex-wrap: wrap } .page .ewe-row__text { flex: 1 1 calc(6 *
//!   control-md) } }`), which takes any description (the client file's path
//!   is mono): libewe's `ListRow` keeps its trail on the line and its
//!   description is text — `docs/SYNC-LIBEWE.md`, "libewe wants"
//! - [`kv`]: `KV.svelte` inside a list well (`.kv-row`: the key in
//!   `text-muted`, the value on the right, one line)
//! - [`step_dot`]: a Step indicator's dot in place of a row's tile
//!   (`.ewe-row > .ewe-step`)
//! - [`info_note`]: an info alert with no title (`<Alert tone="info">{note}`):
//!   libewe's inline alert always has one

use ewe::iced::advanced::layout::{self, Layout};
use ewe::iced::advanced::widget::{Operation, Tree};
use ewe::iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use ewe::iced::widget::{button as iced_button, column, container, row, text};
use ewe::iced::{Event, Pixels, Point, Rectangle, Vector};
use ewe::prelude::*;
use ewe::theme::{Button as BtnClass, Container, Text as TextClass};
use ewe::widget::Density;
use ewe::{Renderer, Theme};

use crate::app::Message;
use crate::style;

/// The page's `@media (max-width: 480px)`: window pixels, whatever the
/// text size (as the rail folds below libewe's `RAIL_COMPACT_BELOW`).
pub const NARROW_BELOW: f32 = 480.0; // ewe-lint: allow (a breakpoint in window pixels, as the CSS had it)

/// The window is narrow: rows let their trail drop under the text.
pub fn narrow(width: f32) -> bool {
    width < NARROW_BELOW
}

/// A group with an optional action in its header (`Group.svelte`'s
/// `action` snippet): the button sits at the right, its foot on the
/// overline's baseline.
pub fn group<'a>(
    title: impl Into<String>,
    action: Option<Element<'a, Message>>,
    body: impl Into<Element<'a, Message>>,
    first: bool,
) -> Element<'a, Message> {
    let Some(action) = action else {
        return style::group(title, body, first);
    };
    let s = ewe::theme::tokens().size;
    let top = if first { 0.0 } else { s.space_md - s.space_s };
    let header = row![style::group_header(title), action]
        .spacing(s.space_s)
        .align_y(Alignment::End);
    column![header, body.into()]
        .spacing(s.space_s)
        .padding(Padding {
            top,
            ..Padding::ZERO
        })
        .into()
}

/// What leads a [`line`].
pub enum Lead<'a> {
    None,
    /// the 32px tile with a 16px icon
    Tile(&'static str),
    /// anything else, `width` wide (a step dot, an avatar)
    Element(Element<'a, Message>, f32),
}

/// A list row, built like libewe's `ListRow` (the same metrics and classes)
/// with two things it lacks: any element as the description, and the trail
/// dropping under the text below 480px.
pub struct Line<'a> {
    title: String,
    description: Option<Element<'a, Message>>,
    lead: Lead<'a>,
    trailing: Vec<Element<'a, Message>>,
    density: Density,
    on_press: Option<Message>,
    narrow: bool,
}

pub fn line<'a>(title: impl Into<String>) -> Line<'a> {
    Line {
        title: title.into(),
        description: None,
        lead: Lead::None,
        trailing: Vec::new(),
        density: Density::Default,
        on_press: None,
        narrow: false,
    }
}

impl<'a> Line<'a> {
    /// The muted caption under the title (it wraps, as the page's did).
    pub fn description(mut self, d: impl Into<String>) -> Self {
        self.description = Some(
            styled(Type::Caption, d.into())
                .class(TextClass::Muted)
                .width(Length::Fill)
                .into(),
        );
        self
    }
    /// Any element under the title.
    pub fn description_element(mut self, e: impl Into<Element<'a, Message>>) -> Self {
        self.description = Some(e.into());
        self
    }
    pub fn tile(mut self, name: &'static str) -> Self {
        self.lead = Lead::Tile(name);
        self
    }
    pub fn leading(mut self, e: impl Into<Element<'a, Message>>, width: f32) -> Self {
        self.lead = Lead::Element(e.into(), width);
        self
    }
    pub fn trailing(mut self, e: impl Into<Element<'a, Message>>) -> Self {
        self.trailing.push(e.into());
        self
    }
    pub fn density(mut self, d: Density) -> Self {
        self.density = d;
        self
    }
    pub fn on_press(mut self, m: Message) -> Self {
        self.on_press = Some(m);
        self
    }
    /// The window is narrow: the trail may drop under the text.
    pub fn narrow(mut self, narrow: bool) -> Self {
        self.narrow = narrow;
        self
    }
}

impl<'a> From<Line<'a>> for Element<'a, Message> {
    fn from(r: Line<'a>) -> Self {
        let t = ewe::theme::tokens();
        let s = &t.size;
        let (min_h, pad_y, gap) = match r.density {
            Density::Dense => (s.control_md, s.space_xxs, s.space_s),
            Density::Default => (s.control_lg, s.space_xs, s.space_s + s.space_xs),
            Density::Tall => (s.control_2xl, s.space_xs, s.space_s + s.space_xs),
        };
        let (lead, lead_w): (Option<Element<'a, Message>>, f32) = match r.lead {
            Lead::None => (None, 0.0),
            Lead::Tile(n) => (
                Some(
                    container(icon(n).class(TextClass::Primary))
                        .center(s.control_lg)
                        .class(Container::Tile { accent: false })
                        .into(),
                ),
                s.control_lg,
            ),
            Lead::Element(e, w) => (Some(e), w),
        };
        let mut texts = column![
            styled(Type::Body, r.title)
                .class(TextClass::Primary)
                .width(Length::Fill)
        ]
        .width(Length::Fill);
        if let Some(d) = r.description {
            texts = texts.push(d);
        }
        let mut main = row![].spacing(gap).align_y(Alignment::Center);
        if let Some(l) = lead {
            main = main.push(l);
        }
        main = main.push(texts);
        let trail = (!r.trailing.is_empty()).then(|| {
            Element::from(
                ewe::iced::widget::Row::with_children(r.trailing)
                    .spacing(s.space_s)
                    .align_y(Alignment::Center),
            )
        });
        // `.page .ewe-row__text { flex: 1 1 calc(6 × control-md) }`
        let basis = if lead_w > 0.0 { lead_w + gap } else { 0.0 } + 6.0 * s.control_md;
        let mut kids = vec![main.into()];
        kids.extend(trail);
        let flow = Flow {
            kids,
            gap,
            basis,
            wrap: r.narrow,
            min_height: min_h - 2.0 * pad_y,
        };
        let on_press = r.on_press;
        let btn = iced_button(Element::new(flow))
            .padding(Padding::from([pad_y, s.space_s]))
            .width(Length::Fill)
            .class(if on_press.is_some() {
                BtnClass::Row { selected: false }
            } else {
                BtnClass::Plain
            })
            .on_press_maybe(on_press.clone());
        ewe::focus::focusable(btn)
            .on_activate_maybe(on_press)
            .ring(ewe::focus::Ring::Inside)
            .radius(t.shape.secondary)
            .into()
    }
}

/// A key and its value as a row in a list well (`KV.svelte`).
pub fn kv<'a>(
    key: impl Into<String>,
    value: impl Into<String>,
    mono: bool,
) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let value = text(value.into())
        .size(s.font_s)
        .line_height(Pixels(s.line_s))
        .font(if mono {
            ewe::font::MONO
        } else {
            ewe::font::SANS
        })
        .wrapping(ewe::iced::widget::text::Wrapping::None)
        .class(TextClass::Primary);
    let line = row![
        styled(Type::Body, key.into())
            .class(TextClass::Muted)
            .wrapping(ewe::iced::widget::text::Wrapping::None),
        ewe::iced::widget::space().width(Length::Fill),
        value,
    ]
    .spacing(s.space_s + s.space_xs)
    .align_y(Alignment::Center);
    // `.kv-row { min-height: control-md }` inside the row's padding
    container(line)
        .padding(Padding::from([s.space_xs, s.space_s]))
        .height(s.control_md.max(s.line_md + 2.0 * s.space_xs))
        .center_y(s.control_md.max(s.line_md + 2.0 * s.space_xs))
        .width(Length::Fill)
        .into()
}

/// Where a step is (`.ewe-step.is-done` / `.is-current` / neither).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Upcoming,
    Current,
    Done,
}

/// A step's dot (24px) centred in a tile's width, to lead a row: its number,
/// or a check when it is done.
pub fn step_dot<'a>(n: usize, state: Step) -> Element<'a, Message> {
    let s = ewe::theme::tokens().size;
    let content: Element<'a, Message> = match state {
        Step::Done => icon("check").px(s.icon_sm).into(),
        _ => text(n.to_string())
            .size(s.font_xs)
            .line_height(Pixels(s.line_xs))
            .font(ewe::font::mono(ewe::iced::font::Weight::Medium))
            .into(),
    };
    let dot = container(content)
        .center(s.control_sm)
        .class(Container::custom(move |th: &Theme| {
            let tk = th.tokens();
            let c = &tk.color;
            let (fill, line, fg) = match state {
                Step::Upcoming => (None, Some(c.border_strong), c.text_secondary),
                Step::Current => (Some(c.accent), Some(c.accent), c.on_accent),
                Step::Done => (Some(c.accent_subtle), None, c.accent_text),
            };
            ewe::iced::widget::container::Style {
                background: fill.map(ewe::theme::bg),
                text_color: Some(ewe::theme::color(fg)),
                border: match line {
                    Some(l) => ewe::theme::outline(l, tk.shape.border_1, tk.shape.full),
                    None => ewe::theme::rounded(tk.shape.full),
                },
                ..ewe::iced::widget::container::Style::default()
            }
        }));
    container(dot).center_x(s.control_lg).into()
}

/// An info alert with words and no title (autoconfig's note).
pub fn info_note<'a>(words: impl Into<String>) -> Element<'a, Message> {
    let t = ewe::theme::tokens();
    let s = &t.size;
    let glyph = container(icon("info").class(TextClass::Tone(Tone::Info))).padding(Padding {
        top: t.shape.border_1,
        ..Padding::ZERO
    });
    let body = styled(Type::Body, words.into())
        .class(TextClass::Primary)
        .width(Length::Fill);
    let side = s.space_s + s.space_xs;
    container(
        row![glyph, body]
            .spacing(s.space_s)
            .align_y(Alignment::Start),
    )
    .padding(Padding {
        top: s.space_s,
        right: side,
        bottom: s.space_s,
        left: side,
    })
    .width(Length::Fill)
    .class(Container::Alert(Tone::Info))
    .into()
}

/// A row's two parts — the lead and text, and the trail — on one line, or
/// the trail on a line of its own under them when `wrap` is on and the text
/// would get less than `basis` (CSS `flex-wrap` with the text's
/// `flex-basis`). Both lines centre their parts; the row is at least
/// `min_height` tall. `kids` = [main] or [main, trail].
struct Flow<'a> {
    kids: Vec<Element<'a, Message>>,
    gap: f32,
    basis: f32,
    wrap: bool,
    min_height: f32,
}

/// Where the trail goes, from the room and the trail's own width.
pub fn trail_drops(room: f32, basis: f32, gap: f32, trail: f32) -> bool {
    basis + gap + trail > room
}

impl Widget<Message, Theme, Renderer> for Flow<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn children(&self) -> Vec<Tree> {
        self.kids.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.kids);
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let max = limits.max();
        let w = max.width;
        let has_trail = self.kids.len() > 1;
        let trail = if has_trail {
            Some(self.kids[1].as_widget_mut().layout(
                &mut tree.children[1],
                renderer,
                &layout::Limits::new(Size::ZERO, Size::new(w, max.height)),
            ))
        } else {
            None
        };
        let tw = trail.as_ref().map_or(0.0, |n| n.size().width);
        let th = trail.as_ref().map_or(0.0, |n| n.size().height);
        let drops = has_trail && self.wrap && trail_drops(w, self.basis, self.gap, tw);
        let main_w = if has_trail && !drops {
            (w - self.gap - tw).max(0.0)
        } else {
            w
        };
        let main = self.kids[0].as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &layout::Limits::new(Size::new(main_w, 0.0), Size::new(main_w, max.height)),
        );
        let mh = main.size().height;
        let (size, main_at, trail_at) = if drops {
            let first = mh.max(self.min_height);
            (
                Size::new(w, first + self.gap + th),
                Point::new(0.0, (first - mh) / 2.0),
                Point::new(0.0, first + self.gap),
            )
        } else {
            let h = mh.max(th).max(self.min_height);
            (
                Size::new(w, h),
                Point::new(0.0, (h - mh) / 2.0),
                Point::new(w - tw, (h - th) / 2.0),
            )
        };
        let mut nodes = vec![main.move_to(main_at)];
        if let Some(t) = trail {
            nodes.push(t.move_to(trail_at));
        }
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((e, t), l) in self
            .kids
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            e.as_widget_mut().operate(t, l, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        for ((e, t), l) in self
            .kids
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
        {
            e.as_widget_mut()
                .update(t, event, l, cursor, renderer, clipboard, shell, viewport);
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        for ((e, t), l) in self.kids.iter().zip(&tree.children).zip(layout.children()) {
            e.as_widget()
                .draw(t, renderer, theme, style, l, cursor, viewport);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.kids
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((e, t), l)| {
                e.as_widget()
                    .mouse_interaction(t, l, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(
            &mut self.kids,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_trail_drops_only_when_the_text_would_get_too_little() {
        // a tile (32 + 12) + 168 + 12 + the trail, in a 292px row
        assert!(!trail_drops(292.0, 212.0, 12.0, 24.0), "a ⋯ fits");
        assert!(
            trail_drops(292.0, 212.0, 12.0, 125.0),
            "“Open the console” drops"
        );
        assert!(
            !trail_drops(700.0, 212.0, 12.0, 125.0),
            "a wide window keeps it"
        );
    }
}
