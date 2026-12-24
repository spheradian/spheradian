//! Places and sizes of the windows on the flat desktop (ADR-019).
//!
//! All measures are logical pixels, counted from the top-left corner of the screen.

use crate::domain::WindowId;

/// Distance between the places that are tried for a new window.
const PLACE_STEP: f32 = 32.0;
/// How much of a window always stays on the screen, so it can be reached.
const REACHABLE: f32 = 64.0;

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    fn overlap(&self, other: &Self) -> f32 {
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        width.max(0.0) * height.max(0.0)
    }

    /// Squared distance between the centres of two rectangles.
    fn distance(&self, other: &Self) -> f32 {
        let dx = (self.x - other.x) + (self.width - other.width) * 0.5;
        let dy = (self.y - other.y) + (self.height - other.height) * 0.5;
        dx * dx + dy * dy
    }
}

/// Remembers where each window is. The caller decides which windows are shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desktop {
    screen: Size,
    windows: Vec<(WindowId, Rect)>,
}

impl Desktop {
    /// Changes the screen size. Windows keep their place, unless they could not be reached.
    pub fn set_screen(&mut self, screen: Size) {
        self.screen = screen;
        for (_, rect) in &mut self.windows {
            *rect = reachable(*rect, screen);
        }
    }

    pub fn screen(&self) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width: self.screen.width,
            height: self.screen.height,
        }
    }

    pub fn window(&self, id: WindowId) -> Option<Rect> {
        let window = self.windows.iter().find(|(known, _)| *known == id);
        window.map(|(_, rect)| *rect)
    }

    /// Places a new window where it covers the least of the windows in `visible`. Between
    /// equally good places it takes the one nearest to the centre of the screen.
    pub fn open(&mut self, id: WindowId, size: Size, visible: &[WindowId]) -> Rect {
        if let Some(rect) = self.window(id) {
            return rect;
        }
        let others: Vec<Rect> = visible.iter().filter_map(|id| self.window(*id)).collect();
        let rect = self.best_place(size, &others);
        self.windows.push((id, rect));
        rect
    }

    /// Forgets a window. Its id may be used again.
    pub fn close(&mut self, id: WindowId) {
        self.windows.retain(|(known, _)| *known != id);
    }

    pub fn clear(&mut self) {
        self.windows.clear();
    }

    fn best_place(&self, size: Size, others: &[Rect]) -> Rect {
        let screen = self.screen();
        let width = size.width.min(screen.width);
        let height = size.height.min(screen.height);
        let centre = Rect {
            x: (screen.width - width) * 0.5,
            y: (screen.height - height) * 0.5,
            width,
            height,
        };
        let covered = |place: &Rect| others.iter().map(|other| place.overlap(other)).sum::<f32>();
        let rows = places(screen.height - height);
        let grid = rows.flat_map(|y| places(screen.width - width).map(move |x| (x, y)));
        let candidates = grid.map(|(x, y)| Rect { x, y, ..centre });
        std::iter::once(centre)
            .chain(candidates)
            .min_by(|a, b| {
                let by_cover = covered(a).total_cmp(&covered(b));
                by_cover.then(a.distance(&centre).total_cmp(&b.distance(&centre)))
            })
            .unwrap_or(centre)
    }
}

/// Positions from `0.0` to `room`, both included.
fn places(room: f32) -> impl Iterator<Item = f32> + Clone {
    let steps = (room / PLACE_STEP).ceil().max(0.0) as usize;
    (0..=steps).map(move |step| (step as f32 * PLACE_STEP).min(room))
}

fn reachable(rect: Rect, screen: Size) -> Rect {
    let rightmost = (screen.width - REACHABLE).max(0.0);
    let lowest = (screen.height - REACHABLE).max(0.0);
    Rect {
        x: rect.x.min(rightmost).max(REACHABLE - rect.width),
        // The top edge has the title, so it never leaves the screen.
        y: rect.y.min(lowest).max(0.0),
        ..rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Size = Size {
        width: 1280.0,
        height: 800.0,
    };
    const SMALL: Size = Size {
        width: 600.0,
        height: 380.0,
    };

    fn desktop() -> Desktop {
        let mut desktop = Desktop::default();
        desktop.set_screen(SCREEN);
        desktop
    }

    fn ids(count: u64) -> Vec<WindowId> {
        (1..=count).map(WindowId).collect()
    }

    fn open(desktop: &mut Desktop, count: u64, size: Size) -> Vec<Rect> {
        let ids = ids(count);
        let opened = ids.iter().map(|id| desktop.open(*id, size, &ids));
        opened.collect()
    }

    #[test]
    fn first_window_opens_in_the_centre() {
        let rect = open(&mut desktop(), 1, SMALL)[0];
        assert_eq!((rect.x, rect.y), (340.0, 210.0));
    }

    #[test]
    fn new_windows_stay_on_the_screen_and_keep_the_others_in_place() {
        let mut desktop = desktop();
        let rects = open(&mut desktop, 12, SMALL);
        for (id, rect) in ids(12).into_iter().zip(&rects) {
            assert_eq!(desktop.window(id), Some(*rect));
            assert!(rect.x >= 0.0 && rect.x + rect.width <= SCREEN.width);
            assert!(rect.y >= 0.0 && rect.y + rect.height <= SCREEN.height);
        }
    }

    #[test]
    fn second_window_leaves_the_first_one_free_if_there_is_room() {
        let mut desktop = desktop();
        let narrow = Size {
            width: 400.0,
            height: 700.0,
        };
        let rects = open(&mut desktop, 2, narrow);
        assert_eq!(rects[0].overlap(&rects[1]), 0.0);
    }

    #[test]
    fn windows_that_are_not_visible_take_no_room() {
        let mut desktop = desktop();
        let first = desktop.open(WindowId(1), SMALL, &[]);
        let second = desktop.open(WindowId(2), SMALL, &[]);
        assert_eq!(first, second);
    }

    #[test]
    fn window_larger_than_the_screen_opens_as_large_as_the_screen() {
        let size = Size {
            width: 5000.0,
            height: 5000.0,
        };
        let mut desktop = desktop();
        let rect = open(&mut desktop, 1, size)[0];
        assert_eq!(rect, desktop.screen());
    }

    #[test]
    fn window_stays_reachable_when_the_screen_shrinks() {
        let mut desktop = desktop();
        open(&mut desktop, 4, SMALL);
        desktop.set_screen(Size {
            width: 300.0,
            height: 200.0,
        });
        for id in ids(4) {
            let rect = desktop.window(id).expect("the window is still there");
            assert!(rect.x <= 300.0 - REACHABLE && rect.x + rect.width >= REACHABLE);
            assert!(rect.y >= 0.0 && rect.y <= 200.0 - REACHABLE);
        }
    }

    #[test]
    fn closed_window_leaves_no_trace_for_the_next_one_with_its_id() {
        let mut desktop = desktop();
        open(&mut desktop, 1, SCREEN);
        desktop.close(WindowId(1));
        assert_eq!(desktop.window(WindowId(1)), None);
        let rect = desktop.open(WindowId(1), SMALL, &[]);
        assert_eq!(rect.width, SMALL.width);
    }
}
