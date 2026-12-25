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

/// Edges of a window that follow the pointer. Without any, the whole window does.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

impl Edges {
    /// Whether dragging moves the window instead of resizing it.
    pub fn is_none(self) -> bool {
        self == Self::default()
    }
}

impl Rect {
    /// This rectangle after its `edges` were dragged by `dx` and `dy`, but never smaller than
    /// `min`. The opposite edges stay in place.
    pub fn dragged(&self, edges: Edges, (dx, dy): (f32, f32), min: Size) -> Self {
        if edges.is_none() {
            return Self {
                x: self.x + dx,
                y: self.y + dy,
                ..*self
            };
        }
        let (x, width) = drag_axis(
            (self.x, self.width),
            (edges.left, edges.right),
            dx,
            min.width,
        );
        let (y, height) = drag_axis(
            (self.y, self.height),
            (edges.top, edges.bottom),
            dy,
            min.height,
        );
        Self {
            x,
            y,
            width,
            height,
        }
    }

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

/// Start and length of one side after its first or last edge moved by `by`.
fn drag_axis(
    (start, length): (f32, f32),
    (first, last): (bool, bool),
    by: f32,
    min: f32,
) -> (f32, f32) {
    // A window that is already smaller than `min` may stay so, but not shrink further.
    let min = min.min(length);
    if first {
        let shorter = by.min(length - min);
        (start + shorter, length - shorter)
    } else if last {
        (start, (length + by).max(min))
    } else {
        (start, length)
    }
}

/// Remembers where each window is. The caller decides which windows are shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desktop {
    area: Rect,
    windows: Vec<(WindowId, Rect)>,
}

impl Desktop {
    /// Changes the part of the screen that belongs to windows. They keep their place, unless
    /// they could not be reached.
    pub fn set_area(&mut self, area: Rect) {
        self.area = area;
        for (_, rect) in &mut self.windows {
            *rect = reachable(*rect, area);
        }
    }

    /// The part of the screen that belongs to windows, without the bars of the desktop.
    pub fn area(&self) -> Rect {
        self.area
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

    /// Moves or resizes a window, as far as it stays reachable.
    pub fn place(&mut self, id: WindowId, rect: Rect) {
        let area = self.area;
        if let Some((_, place)) = self.windows.iter_mut().find(|(known, _)| *known == id) {
            *place = reachable(rect, area);
        }
    }

    /// Makes a window at least as large as `min`, and then moves it into the area as far as it
    /// fits there. Returns whether the window was too small.
    pub fn grow(&mut self, id: WindowId, min: Size) -> bool {
        let area = self.area;
        let window = self.windows.iter_mut().find(|(known, _)| *known == id);
        let Some((_, place)) = window else {
            return false;
        };
        if place.width >= min.width && place.height >= min.height {
            return false;
        }
        let width = place.width.max(min.width);
        let height = place.height.max(min.height);
        *place = Rect {
            x: place.x.min(area.x + area.width - width).max(area.x),
            y: place.y.min(area.y + area.height - height).max(area.y),
            width,
            height,
        };
        true
    }

    /// Forgets a window. Its id may be used again.
    pub fn close(&mut self, id: WindowId) {
        self.windows.retain(|(known, _)| *known != id);
    }

    pub fn clear(&mut self) {
        self.windows.clear();
    }

    fn best_place(&self, size: Size, others: &[Rect]) -> Rect {
        let area = self.area;
        let width = size.width.min(area.width);
        let height = size.height.min(area.height);
        let centre = Rect {
            x: area.x + (area.width - width) * 0.5,
            y: area.y + (area.height - height) * 0.5,
            width,
            height,
        };
        let covered = |place: &Rect| others.iter().map(|other| place.overlap(other)).sum::<f32>();
        let rows = places(area.y, area.height - height);
        let grid = rows.flat_map(|y| places(area.x, area.width - width).map(move |x| (x, y)));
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

/// Positions from `start` to the end of the `room` after it, both included.
fn places(start: f32, room: f32) -> impl Iterator<Item = f32> + Clone {
    let steps = (room / PLACE_STEP).ceil().max(0.0) as usize;
    (0..=steps).map(move |step| start + (step as f32 * PLACE_STEP).min(room))
}

fn reachable(rect: Rect, area: Rect) -> Rect {
    let rightmost = area.x + (area.width - REACHABLE).max(0.0);
    let lowest = area.y + (area.height - REACHABLE).max(0.0);
    Rect {
        x: rect.x.min(rightmost).max(area.x + REACHABLE - rect.width),
        // The top edge has the title, so it never leaves the area or goes below a bar.
        y: rect.y.min(lowest).max(area.y),
        ..rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 1280.0,
        height: 800.0,
    };
    const SMALL: Size = Size {
        width: 600.0,
        height: 380.0,
    };

    fn desktop() -> Desktop {
        let mut desktop = Desktop::default();
        desktop.set_area(SCREEN);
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
    fn windows_grow_to_what_they_need_and_stay_on_the_screen() {
        let mut desktop = desktop();
        let id = WindowId(1);
        let before = open(&mut desktop, 1, SMALL)[0];
        assert!(!desktop.grow(id, SMALL));
        assert_eq!(desktop.window(id), Some(before));

        let min = Size {
            width: 1200.0,
            height: 100.0,
        };
        assert!(desktop.grow(id, min));
        let grown = desktop.window(id).expect("the window");
        assert_eq!((grown.x, grown.width), (80.0, 1200.0));
        assert_eq!((grown.y, grown.height), (before.y, before.height));

        let huge = Size {
            width: 3000.0,
            height: 2000.0,
        };
        assert!(desktop.grow(id, huge));
        let grown = desktop.window(id).expect("the window");
        assert_eq!((grown.x, grown.y), (0.0, 0.0), "the title stays in view");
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
        assert_eq!(rect, desktop.area());
    }

    #[test]
    fn window_stays_reachable_when_the_screen_shrinks() {
        let mut desktop = desktop();
        open(&mut desktop, 4, SMALL);
        desktop.set_area(Rect {
            x: 0.0,
            y: 0.0,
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
        desktop.open(WindowId(1), Size::default(), &[]);
        desktop.close(WindowId(1));
        assert_eq!(desktop.window(WindowId(1)), None);
        let rect = desktop.open(WindowId(1), SMALL, &[]);
        assert_eq!(rect.width, SMALL.width);
    }

    const RECT: Rect = Rect {
        x: 100.0,
        y: 100.0,
        width: 400.0,
        height: 300.0,
    };
    const MIN: Size = Size {
        width: 160.0,
        height: 100.0,
    };

    fn corners(rect: Rect) -> [f32; 4] {
        [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height]
    }

    #[test]
    fn dragging_without_edges_moves_the_window() {
        let moved = RECT.dragged(Edges::default(), (30.0, -20.0), MIN);
        assert_eq!(corners(moved), [130.0, 80.0, 530.0, 380.0]);
    }

    #[test]
    fn dragged_edges_follow_the_pointer_and_the_others_stay() {
        let top_left = Edges {
            left: true,
            top: true,
            ..Edges::default()
        };
        let resized = RECT.dragged(top_left, (30.0, -20.0), MIN);
        assert_eq!(corners(resized), [130.0, 80.0, 500.0, 400.0]);
        let right = Edges {
            right: true,
            ..Edges::default()
        };
        let resized = RECT.dragged(right, (30.0, -20.0), MIN);
        assert_eq!(corners(resized), [100.0, 100.0, 530.0, 400.0]);
    }

    #[test]
    fn window_does_not_get_smaller_than_its_minimum() {
        let bottom_right = Edges {
            right: true,
            bottom: true,
            ..Edges::default()
        };
        let resized = RECT.dragged(bottom_right, (-1000.0, -1000.0), MIN);
        assert_eq!(corners(resized), [100.0, 100.0, 260.0, 200.0]);
        let left = Edges {
            left: true,
            ..Edges::default()
        };
        let resized = RECT.dragged(left, (1000.0, 0.0), MIN);
        assert_eq!(corners(resized), [340.0, 100.0, 500.0, 400.0]);
    }

    #[test]
    fn window_moved_off_the_screen_stays_reachable() {
        let mut desktop = desktop();
        open(&mut desktop, 1, SMALL);
        let away = Rect {
            x: -5000.0,
            y: -5000.0,
            ..RECT
        };
        desktop.place(WindowId(1), away);
        let rect = desktop.window(WindowId(1)).expect("an open window");
        assert_eq!((rect.x, rect.y), (REACHABLE - RECT.width, 0.0));
    }

    #[test]
    fn windows_never_go_below_a_bar_at_the_top() {
        let bar = 28.0;
        let area = Rect {
            y: bar,
            height: SCREEN.height - bar,
            ..SCREEN
        };
        let mut desktop = desktop();
        desktop.set_area(area);
        let large = Size {
            width: 5000.0,
            height: 5000.0,
        };
        assert_eq!(desktop.open(WindowId(9), large, &[]), area);
        for rect in open(&mut desktop, 6, SMALL) {
            assert!(rect.y >= bar, "{rect:?}");
            assert!(rect.y + rect.height <= SCREEN.height, "{rect:?}");
        }
        let above = Rect { y: -50.0, ..area };
        desktop.place(WindowId(1), above);
        assert_eq!(desktop.window(WindowId(1)).map(|rect| rect.y), Some(bar));
    }
}
