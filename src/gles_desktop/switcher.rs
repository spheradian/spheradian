//! `Alt+Tab`: goes through the windows of the workspace, the last used one first.

use super::GlesDesktop;
use spheradian_core::domain::WindowId;

/// Evdev codes of the keys that take part.
const TAB: u32 = 15;
const ALT: [u32; 2] = [56, 100];
const SHIFT: [u32; 2] = [42, 54];

#[derive(Default)]
pub struct Switcher {
    /// The keys of [`ALT`] and [`SHIFT`] that are down.
    held: Vec<u32>,
    /// The windows as they were when the switch began, and the chosen one. The order stays the
    /// same until `Alt` is released, so every press goes one further.
    order: Vec<WindowId>,
    chosen: usize,
    /// Whether the desktop kept the last press of `Tab`, so it keeps the release too.
    keeps_tab: bool,
}

impl Switcher {
    /// Takes note of a key. Returns whether it asks for the next window or the one before.
    fn key(&mut self, key: u32, pressed: bool) -> Option<Direction> {
        if ALT.contains(&key) || SHIFT.contains(&key) {
            self.held.retain(|held| *held != key);
            if pressed {
                self.held.push(key);
            }
            if !self.holds(ALT) {
                self.order.clear();
            }
        }
        let switches = key == TAB && pressed && self.holds(ALT);
        if pressed && key == TAB {
            self.keeps_tab = switches;
        }
        switches.then(|| {
            if self.holds(SHIFT) {
                Direction::Back
            } else {
                Direction::Forward
            }
        })
    }

    fn holds(&self, keys: [u32; 2]) -> bool {
        keys.iter().any(|key| self.held.contains(key))
    }

    pub fn is_alt_held(&self) -> bool {
        self.holds(ALT)
    }

    /// Goes one further, and returns the windows from the front to the back.
    fn step(&mut self, direction: Direction, front_first: Vec<WindowId>) -> Vec<WindowId> {
        let is_same = self.order.len() == front_first.len()
            && front_first.iter().all(|id| self.order.contains(id));
        if !is_same {
            // A new switch, or a window was opened or closed during it.
            self.order = front_first;
            self.chosen = 0;
        }
        let count = self.order.len();
        if count == 0 {
            return Vec::new();
        }
        let by = match direction {
            Direction::Forward => 1,
            Direction::Back => count - 1,
        };
        self.chosen = (self.chosen + by) % count;
        let mut order = self.order.clone();
        let chosen = order.remove(self.chosen);
        order.insert(0, chosen);
        order
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum Direction {
    Forward,
    Back,
}

impl GlesDesktop {
    /// Handles the keys that switch windows. Returns whether the desktop keeps this key.
    pub fn switch_by_key(&mut self, key: u32, pressed: bool) -> bool {
        let Some(direction) = self.switcher.key(key, pressed) else {
            return key == TAB && !pressed && self.switcher.keeps_tab;
        };
        let front_first = self.front_first();
        for id in self.switcher.step(direction, front_first).into_iter().rev() {
            self.focus_history.record_focus(id);
        }
        self.focus_front_window();
        self.changed = true;
        true
    }

    /// Forgets the held keys, because the host does not tell when they are released.
    pub fn end_switch(&mut self) {
        self.switcher = Switcher::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT_ALT: u32 = 56;
    const LEFT_SHIFT: u32 = 42;

    fn front(switcher: &mut Switcher, windows: &mut Vec<u64>, key: u32) -> u64 {
        if let Some(direction) = switcher.key(key, true) {
            let ids = windows.iter().map(|id| WindowId(*id)).collect();
            let order = switcher.step(direction, ids);
            *windows = order.iter().map(|id| id.0).collect();
        }
        windows[0]
    }

    #[test]
    fn every_press_goes_one_window_further_while_alt_is_held() {
        let (mut switcher, mut windows) = (Switcher::default(), vec![1, 2, 3]);
        front(&mut switcher, &mut windows, LEFT_ALT);
        let mut tab = || front(&mut switcher, &mut windows, TAB);
        assert_eq!([tab(), tab(), tab(), tab()], [2, 3, 1, 2]);
        assert_eq!(windows, [2, 1, 3], "the others keep their order");
    }

    #[test]
    fn next_switch_goes_back_to_the_window_before() {
        let (mut switcher, mut windows) = (Switcher::default(), vec![1, 2, 3]);
        for expected in [2, 1, 2] {
            front(&mut switcher, &mut windows, LEFT_ALT);
            assert_eq!(front(&mut switcher, &mut windows, TAB), expected);
            switcher.key(LEFT_ALT, false);
        }
    }

    #[test]
    fn shift_goes_the_other_way() {
        let (mut switcher, mut windows) = (Switcher::default(), vec![1, 2, 3]);
        front(&mut switcher, &mut windows, LEFT_ALT);
        front(&mut switcher, &mut windows, LEFT_SHIFT);
        assert_eq!(front(&mut switcher, &mut windows, TAB), 3);
    }

    #[test]
    fn tab_alone_and_no_windows_do_nothing() {
        let mut switcher = Switcher::default();
        assert_eq!(switcher.key(TAB, true), None);
        assert_eq!(switcher.step(Direction::Back, Vec::new()), []);
    }
}
