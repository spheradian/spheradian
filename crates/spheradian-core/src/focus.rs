//! Deterministic MRU focus history and bounded spatial undo stack.

use crate::domain::WindowId;

/// Tracks most-recently-focused windows so keyboard switching (`Alt+Tab`)
/// remains predictable regardless of 3D spatial distance.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FocusHistory {
    /// Most recently focused window at index `0`.
    order: Vec<WindowId>,
}

impl FocusHistory {
    /// Creates an empty focus history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks `id` as the most recently focused window.
    pub fn record_focus(&mut self, id: WindowId) {
        self.order.retain(|&existing| existing != id);
        self.order.insert(0, id);
    }

    /// Removes `id` when its window is closed or destroyed.
    pub fn remove(&mut self, id: WindowId) {
        self.order.retain(|&existing| existing != id);
    }

    /// Returns the most recently focused window ID, if any.
    pub fn current(&self) -> Option<WindowId> {
        self.order.first().copied()
    }

    /// Returns `visible` window IDs ordered by MRU history first, followed by
    /// any newly visible windows in deterministic ascending `WindowId` order.
    pub fn ordered_visible(&self, visible: &[WindowId]) -> Vec<WindowId> {
        let mut out = Vec::with_capacity(visible.len());
        for &id in &self.order {
            if visible.contains(&id) && !out.contains(&id) {
                out.push(id);
            }
        }
        let mut remaining: Vec<WindowId> = visible
            .iter()
            .copied()
            .filter(|id| !out.contains(id))
            .collect();
        remaining.sort_unstable();
        remaining.dedup();
        out.extend(remaining);
        out
    }

    /// Selects the next window in MRU order (`Alt+Tab`).
    pub fn cycle_next(&self, current: Option<WindowId>, visible: &[WindowId]) -> Option<WindowId> {
        self.cycle(current, visible, 1)
    }

    /// Selects the previous window in MRU order (`Alt+Shift+Tab`).
    pub fn cycle_prev(&self, current: Option<WindowId>, visible: &[WindowId]) -> Option<WindowId> {
        self.cycle(current, visible, -1)
    }

    fn cycle(
        &self,
        current: Option<WindowId>,
        visible: &[WindowId],
        step: isize,
    ) -> Option<WindowId> {
        let ordered = self.ordered_visible(visible);
        if ordered.is_empty() {
            return None;
        }
        let len = ordered.len() as isize;
        let idx = current
            .and_then(|cur| ordered.iter().position(|&id| id == cur))
            .map_or(0_isize, |pos| (pos as isize + step).rem_euclid(len));
        ordered.get(idx as usize).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_tab_cycles_deterministically_and_wraps() {
        let mut history = FocusHistory::new();
        let w1 = WindowId(1);
        let w2 = WindowId(2);
        let w3 = WindowId(3);
        history.record_focus(w1);
        history.record_focus(w2);
        history.record_focus(w3);

        // MRU order is [w3, w2, w1].
        let visible = [w1, w2, w3];
        assert_eq!(history.current(), Some(w3));
        assert_eq!(history.cycle_next(Some(w3), &visible), Some(w2));
        assert_eq!(history.cycle_next(Some(w2), &visible), Some(w1));
        assert_eq!(history.cycle_next(Some(w1), &visible), Some(w3));

        // Reverse cycle wraps backward.
        assert_eq!(history.cycle_prev(Some(w3), &visible), Some(w1));
        assert_eq!(history.cycle_prev(Some(w1), &visible), Some(w2));
    }

    #[test]
    fn ordered_visible_appends_unseen_windows_sorted_and_handles_removal() {
        let mut history = FocusHistory::new();
        history.record_focus(WindowId(5));
        history.record_focus(WindowId(2));

        let visible = [WindowId(9), WindowId(2), WindowId(3), WindowId(5)];
        assert_eq!(
            history.ordered_visible(&visible),
            vec![WindowId(2), WindowId(5), WindowId(3), WindowId(9)]
        );

        history.remove(WindowId(2));
        assert_eq!(history.current(), Some(WindowId(5)));
        assert_eq!(history.cycle_next(None, &[]), None);
    }
}
