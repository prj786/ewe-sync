//! A layout of the page's stylesheet that iced has no widget for, as a small
//! layout-only widget (it draws nothing of its own):
//!
//! - [`auto_grid`]: `.suggest` — `grid-template-columns: repeat(auto-fill,
//!   minmax(<min>, 1fr))` with the grid's default `align-items: stretch`:
//!   as many columns as fit at least `min` wide, the cells sharing the width,
//!   and every cell of a row as tall as the row's tallest (iced's `grid`
//!   rounds the column count up and leaves short cells short).
//!
//! (A row whose trail drops under its text below 480px is libewe's
//! `ListRow::wrap_trailing`, through `style::row`.)

use ewe::iced::advanced::layout::{self, Layout};
use ewe::iced::advanced::widget::{Operation, Tree};
use ewe::iced::advanced::{Clipboard, Shell, Widget, mouse, renderer};
use ewe::iced::{Event, Length, Point, Rectangle, Size, Vector};
use ewe::{Element, Renderer, Theme};

/// Cells laid out as the page's `.suggest` grid.
pub struct Flow<'a, Message> {
    cells: Vec<Element<'a, Message>>,
    min: f32,
    gap: f32,
}

/// Cells in as many columns as fit `min` wide, `gap` apart both ways; a row's
/// cells share its height.
pub fn auto_grid<'a, Message>(
    cells: impl IntoIterator<Item = Element<'a, Message>>,
    min: f32,
    gap: f32,
) -> Flow<'a, Message> {
    Flow {
        cells: cells.into_iter().collect(),
        min,
        gap,
    }
}

impl<'a, Message: 'a> From<Flow<'a, Message>> for Element<'a, Message> {
    fn from(f: Flow<'a, Message>) -> Self {
        Element::new(f)
    }
}

fn at_width(w: f32) -> layout::Limits {
    layout::Limits::new(Size::new(w, 0.0), Size::new(w, f32::INFINITY))
}

impl<Message> Widget<Message, Theme, Renderer> for Flow<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.cells.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.cells);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let width = limits.max().width;
        let gap = self.gap;
        let mut nodes: Vec<layout::Node> = Vec::with_capacity(self.cells.len());
        let min = self.min;
        let n = (((width + gap) / (min + gap)).floor() as usize).max(1);
        let cell = ((width - gap * (n - 1) as f32) / n as f32).max(0.0);
        let mut y = 0.0;
        let count = self.cells.len();
        for start in (0..count).step_by(n) {
            let end = (start + n).min(count);
            // the row's natural heights, then every cell at the tallest
            let mut tall = 0.0_f32;
            for i in start..end {
                let node = self.cells[i].as_widget_mut().layout(
                    &mut tree.children[i],
                    renderer,
                    &at_width(cell),
                );
                tall = tall.max(node.size().height);
            }
            for i in start..end {
                let fixed = layout::Limits::new(Size::new(cell, tall), Size::new(cell, tall));
                let node = self.cells[i]
                    .as_widget_mut()
                    .layout(&mut tree.children[i], renderer, &fixed)
                    .move_to(Point::new((i - start) as f32 * (cell + gap), y));
                nodes.push(node);
            }
            y += tall;
            if end < count {
                y += gap;
            }
        }
        let height = y;

        layout::Node::with_children(Size::new(width, height), nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.traverse(&mut |op| {
            for ((cell, state), l) in self
                .cells
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                cell.as_widget_mut().operate(state, l, renderer, op);
            }
        });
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
        for ((cell, state), l) in self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            cell.as_widget_mut().update(
                state, event, l, cursor, renderer, clipboard, shell, viewport,
            );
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
        self.cells
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((c, s), l)| {
                c.as_widget()
                    .mouse_interaction(s, l, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        for ((cell, state), l) in self.cells.iter().zip(&tree.children).zip(layout.children()) {
            cell.as_widget()
                .draw(state, renderer, theme, style, l, cursor, viewport);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<ewe::iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        ewe::iced::advanced::overlay::from_children(
            &mut self.cells,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
