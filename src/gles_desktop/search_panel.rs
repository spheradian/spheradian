//! How the panel of the search and the menu looks: a line for the text, and the results below it.

use crate::menu_bar;
use crate::security::TrustDomain;
use crate::taskbar::{item_mark, ACTIVE_LINE};
use crate::text::{text_width, Painting, UiFont};
use spheradian_core::desktop::{Rect, Size};

/// Measures in logical pixels.
const WIDTH: f32 = 560.0;
const MENU_WIDTH: f32 = 360.0;
const TEXT_HEIGHT: f32 = 48.0;
const ROW_HEIGHT: f32 = 36.0;
const TEXT_SIZE: f32 = 18.0;
const ROW_SIZE: f32 = 15.0;
const PADDING: f32 = 16.0;
/// Width of the cursor in the text and of the line at the chosen result.
const LINE: f32 = 2.0;
/// Room that the note of a result may take at the right.
const NOTE: f32 = 160.0;
/// Where the panel begins, as a part of the height of the screen.
const TOP: f32 = 0.18;

const NOTHING: &str = "Nothing found";

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub note: String,
    /// The trust domain of a window.
    pub domain: Option<TrustDomain>,
}

/// Where on the screen the panel opens.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Middle,
    /// Below the first item of the menu bar.
    BelowMenu,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    pub position: Position,
    /// Stands in place of the text while there is none.
    pub hint: &'static str,
    pub query: String,
    pub rows: Vec<Row>,
    pub chosen: usize,
    pub scale: f32,
}

impl Content {
    /// Where the panel is on a screen of this size, in logical pixels.
    pub fn place(&self, screen: Size) -> Rect {
        let width = self.width().min(screen.width);
        let middle = ((screen.width - width) / 2.0).round();
        let top = (screen.height * TOP).round().max(menu_bar::HEIGHT);
        let (x, y) = match self.position {
            Position::Middle => (middle, top),
            Position::BelowMenu => (0.0, menu_bar::HEIGHT),
        };
        Rect {
            x,
            y,
            width,
            height: TEXT_HEIGHT + ROW_HEIGHT * self.rows.len().max(1) as f32,
        }
    }

    fn width(&self) -> f32 {
        match self.position {
            Position::Middle => WIDTH,
            Position::BelowMenu => MENU_WIDTH,
        }
    }

    /// The result at this distance from the top of the panel.
    pub fn row_at(&self, y: f32) -> Option<usize> {
        let row = ((y - TEXT_HEIGHT) / ROW_HEIGHT).floor();
        let row = (row >= 0.0).then_some(row as usize)?;
        (row < self.rows.len()).then_some(row)
    }

    pub fn paint(&self, font: &UiFont) -> Painting {
        let mut lines = vec![self.paint_text(font)];
        if self.rows.is_empty() {
            let mut line = self.line(ROW_HEIGHT);
            let room = PADDING * self.scale..line.width as f32;
            line.text(font, NOTHING, room, ROW_SIZE * self.scale);
            lines.push(line);
        }
        let rows = self.rows.iter().enumerate();
        lines.extend(rows.map(|(at, row)| self.paint_row(font, row, at == self.chosen)));
        let mut panel = Painting {
            width: lines[0].width,
            height: lines.iter().map(|line| line.height).sum(),
            pixels: lines.into_iter().flat_map(|line| line.pixels).collect(),
        };
        outline(&mut panel);
        panel
    }

    fn line(&self, height: f32) -> Painting {
        Painting::new(self.width() * self.scale, height * self.scale)
    }

    fn paint_text(&self, font: &UiFont) -> Painting {
        let mut line = self.line(TEXT_HEIGHT);
        let (size, padding) = (TEXT_SIZE * self.scale, PADDING * self.scale);
        let end = line.width as f32 - padding;
        let pen = LINE * self.scale;
        if self.query.is_empty() {
            line.text(font, self.hint, padding + 2.0 * pen..end, size);
        }
        let after = line.text(font, &self.query, padding..end, size).min(end);
        let margin = line.height / 4;
        let cursor = after as usize..(after + pen).ceil() as usize;
        line.mark(cursor, margin..line.height - margin, ACTIVE_LINE);
        line
    }

    fn paint_row(&self, font: &UiFont, row: &Row, chosen: bool) -> Painting {
        let mut line = self.line(ROW_HEIGHT);
        let (size, padding) = (ROW_SIZE * self.scale, PADDING * self.scale);
        let (width, height) = (line.width, line.height);
        line.mark(0..width, 0..height, item_mark(chosen, None));
        let end = width as f32 - padding;
        let mut start = padding;
        if let Some(domain) = row.domain {
            let motif = domain.motif().to_string();
            let after = line.text(font, &motif, start..end, size) + padding / 2.0;
            let columns = start as usize..after as usize;
            line.mark(columns, 0..height, item_mark(chosen, Some(domain)));
            start = after;
        }
        let note = text_width(font, &row.note, size).min(NOTE * self.scale);
        line.text(font, &row.note, end - note..end, size);
        line.text(font, &row.label, start..end - note - padding, size);
        if chosen {
            let pen = (LINE * self.scale).ceil() as usize;
            line.mark(0..pen, 0..height, ACTIVE_LINE);
        }
        line
    }
}

/// Sets the panel apart from what is behind it.
fn outline(panel: &mut Painting) {
    let (width, height, mark) = (panel.width, panel.height, item_mark(true, None));
    panel.mark(0..width, 0..1, mark);
    panel.mark(0..width, height - 1..height, mark);
    panel.mark(0..1, 0..height, mark);
    panel.mark(width - 1..width, 0..height, mark);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::load_font;

    fn content(rows: usize) -> Content {
        let row = Row {
            label: "a long title of an application ".repeat(4),
            note: "a long name of a workspace ".repeat(4),
            domain: Some(TrustDomain::UntrustedNet),
        };
        Content {
            position: Position::Middle,
            hint: "",
            query: "text".to_string(),
            rows: vec![row; rows],
            chosen: 0,
            scale: 1.0,
        }
    }

    #[test]
    fn picture_is_as_large_as_the_place_of_the_panel() {
        let font = load_font().expect("the font");
        let screen = Size {
            width: 1366.0,
            height: 840.0,
        };
        for (rows, position) in [
            (0, Position::Middle),
            (6, Position::Middle),
            (4, Position::BelowMenu),
        ] {
            let content = Content {
                position,
                ..content(rows)
            };
            let (place, painting) = (content.place(screen), content.paint(&font));
            assert_eq!(painting.width as f32, place.width);
            assert_eq!(painting.height as f32, place.height);
            assert_eq!(painting.pixels.len(), painting.width * painting.height * 2);
        }
    }

    #[test]
    fn rows_begin_below_the_text() {
        let content = content(2);
        let rows = [10.0, 47.0, 48.0, 84.0, 119.0, 120.0].map(|y| content.row_at(y));
        assert_eq!(rows, [None, None, Some(0), Some(1), Some(1), None]);
    }

    #[test]
    fn long_title_leaves_a_gap_before_the_note() {
        let line = content(1);
        let line = line.paint_row(&load_font().expect("the font"), &line.rows[0], false);
        let gap = (WIDTH - PADDING - NOTE - PADDING) as usize;
        let (_, right) = line.split(gap);
        let (pixels, _) = right.as_chunks::<2>();
        let width = line.width - gap;
        let gap = pixels
            .chunks(width)
            .flat_map(|row| &row[..PADDING as usize]);
        assert!(gap.into_iter().all(|[ink, _]| *ink == 0));
    }
}
