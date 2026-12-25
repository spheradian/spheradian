//! Title strips that appear only when they are needed.
//!
//! A client that draws a title bar of its own already fills the top of its window, so the strip
//! above it hides. It appears when the window gets to the front, when the pointer stays at the
//! top edge and there is room above the window, and while `Super` is held. The line around the window always stays.

use super::frame::{Layout, StripPlace};
use super::hit::Part;
use super::GlesDesktop;
use crate::security::TrustDomain;
use crate::window_frame::TOP;
use std::time::{Duration, Instant};

/// How long the strip of a window that got to the front stays.
const GREETING: Duration = Duration::from_secs(2);
/// How long the pointer has to stay at the top edge. Crossing it does not count.
const DWELL: Duration = Duration::from_millis(150);
/// How long the strip stays after the pointer left it.
const LINGER: Duration = Duration::from_millis(600);
/// How far the top edge reaches into the content, in logical pixels.
const REACH: f32 = 3.0;

/// Which hidden strip is on the screen. There is never more than one.
#[derive(Default)]
pub struct Reveal {
    /// Whether `Super` is held.
    pub by_key: bool,
    front: Option<u64>,
    /// The window, and when its strip hides again. `None` as long as something keeps it.
    shown: Option<(u64, Option<Instant>)>,
    /// The window at whose top edge the pointer is, and when its strip appears.
    awaited: Option<(u64, Instant)>,
}

impl Reveal {
    pub fn window(&self) -> Option<u64> {
        self.shown.map(|(id, _)| id)
    }

    /// Follows the front window and the one at whose top edge or strip the pointer is.
    fn update(&mut self, front: Option<u64>, pointed: Option<u64>, now: Instant) {
        if self.front != front {
            self.front = front;
            self.shown = front.map(|id| (id, Some(now + GREETING)));
        }
        let kept = if self.by_key {
            front
        } else {
            let awaited = self.awaited.filter(|(_, due)| *due <= now);
            let ready = self.window().into_iter().chain(awaited.map(|(id, _)| id));
            pointed.filter(|id| ready.into_iter().any(|ready| ready == *id))
        };
        if let Some(id) = kept {
            self.shown = Some((id, None));
            self.awaited = None;
            return;
        }
        let known = self.awaited.filter(|(id, _)| pointed == Some(*id));
        self.awaited = known.or(pointed.map(|id| (id, now + DWELL)));
        let shown = self
            .shown
            .map(|(id, end)| (id, end.unwrap_or(now + LINGER)));
        self.shown = shown
            .filter(|(_, end)| *end > now)
            .map(|(id, end)| (id, Some(end)));
    }

    /// Time until a strip appears or hides if nothing else happens.
    pub fn next_change(&self, now: Instant) -> Option<Duration> {
        let hides = self.shown.and_then(|(_, end)| end);
        let appears = self.awaited.map(|(_, due)| due);
        let next = hides.into_iter().chain(appears).min();
        next.map(|next| next.saturating_duration_since(now))
    }
}

/// The desktop decides which strips may hide. A title bar of the client's own is not enough: the
/// badge must also promise no protection. All others are visible (ADR-019 §5.1).
fn may_hide(domain: TrustDomain, own_bar: bool) -> bool {
    own_bar && domain == TrustDomain::NoIsolation
}

/// Where the strip of a window at this height goes. The area for windows starts at `area_top`.
fn strip_place(hides: bool, revealed: bool, window_top: f32, area_top: f32) -> StripPlace {
    match (hides, revealed) {
        (false, _) => StripPlace::Inside,
        (true, false) => StripPlace::Hidden,
        (true, true) if window_top - TOP >= area_top => StripPlace::Above,
        (true, true) => StripPlace::Over,
    }
}

impl GlesDesktop {
    /// Whether the strip of a window appears only when it is needed.
    pub fn hides_strip(&self, id: u64) -> bool {
        let window = self.windows.iter().find(|window| window.id == id);
        let own_bar = !self.wayland.needs_title_bar(id);
        !self.always_shows_strips() && window.is_some_and(|window| may_hide(window.domain, own_bar))
    }

    /// The badge that the menu bar shows, so it stays on the screen while its strip is hidden.
    pub fn badge_of_hidden_strip(&self) -> Option<TrustDomain> {
        let front = self.front_first().first()?.0;
        let window = self.windows.iter().find(|window| window.id == front)?;
        self.hides_strip(front).then_some(window.domain)
    }

    /// The parts of a window as they are on the screen now.
    pub fn layout(&self, id: u64) -> Option<Layout> {
        let place = self.place(id)?;
        let revealed = self.reveal.window() == Some(id);
        let area = self.places.area();
        let strip = strip_place(self.hides_strip(id), revealed, place.y, area.y);
        Some(Layout::new(place, strip))
    }

    /// Lets strips appear and hide.
    pub fn update_strips(&mut self, now: Instant) {
        let front = self.front_first().first().map(|id| id.0);
        let front = front.filter(|id| self.hides_strip(*id));
        let before = self.reveal.window();
        let pointed = self.pointed_strip();
        self.reveal.update(front, pointed, now);
        if self.reveal.window() == before {
            return;
        }
        self.changed = true;
        if self.pointer.drag.is_none() {
            // The strip may have come between the pointer and the client, or left.
            self.point_at_client();
        }
        self.update_cursor();
        self.wayland.flush();
    }

    /// The window whose hidden strip the pointer asks for.
    fn pointed_strip(&self) -> Option<u64> {
        if let Some(drag) = &self.pointer.drag {
            // Whoever drags a window by its strip keeps the strip.
            return self.reveal.window().filter(|id| *id == drag.window);
        }
        if self.pointer.held_by.is_some() {
            return None;
        }
        let (id, part) = self.below_pointer()?;
        let at_top = match part {
            Part::Content((_, y)) => y < REACH,
            Part::Edge(edges) => edges.top,
            Part::Frame | Part::Button(_) => true,
        };
        // Over the content, the strip would take the clicks that are meant for the client.
        let revealed = strip_place(true, true, self.place(id)?.y, self.places.area().y);
        let is_free = revealed == StripPlace::Above;
        (at_top && is_free && self.hides_strip(id)).then_some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOMENT: Duration = Duration::from_millis(1);

    #[test]
    fn strip_greets_with_a_window_that_gets_to_the_front_and_hides_again() {
        let (mut reveal, start) = (Reveal::default(), Instant::now());
        reveal.update(Some(1), None, start);
        assert_eq!(reveal.window(), Some(1));
        assert_eq!(reveal.next_change(start), Some(GREETING));
        reveal.update(Some(1), None, start + GREETING);
        assert_eq!(reveal.window(), None);
        assert_eq!(reveal.next_change(start + GREETING), None);
        reveal.update(Some(2), None, start + GREETING);
        assert_eq!(reveal.window(), Some(2));
    }

    #[test]
    fn strip_appears_only_if_the_pointer_stays_at_the_edge() {
        let (mut reveal, start) = (Reveal::default(), Instant::now());
        reveal.update(None, Some(1), start);
        assert_eq!(reveal.window(), None);
        reveal.update(None, None, start + MOMENT);
        reveal.update(None, Some(1), start + DWELL);
        assert_eq!(reveal.window(), None, "the pointer only crossed the edge");
        assert_eq!(reveal.next_change(start + DWELL), Some(DWELL));
        reveal.update(None, Some(1), start + 2 * DWELL);
        assert_eq!(reveal.window(), Some(1));
    }

    #[test]
    fn strip_stays_below_the_pointer_and_a_bit_longer() {
        let (mut reveal, start) = (Reveal::default(), Instant::now());
        reveal.update(Some(1), Some(1), start);
        let later = start + 10 * GREETING;
        reveal.update(Some(1), Some(1), later);
        assert_eq!(reveal.window(), Some(1));
        reveal.update(Some(1), None, later);
        assert_eq!(reveal.next_change(later), Some(LINGER));
        reveal.update(Some(1), None, later + LINGER);
        assert_eq!(reveal.window(), None);
    }

    #[test]
    fn key_shows_the_strip_of_the_front_window_while_it_is_held() {
        let (mut reveal, start) = (Reveal::default(), Instant::now());
        reveal.update(Some(1), None, start);
        reveal.update(Some(1), None, start + GREETING);
        reveal.by_key = true;
        reveal.update(Some(1), Some(2), start + GREETING);
        assert_eq!(reveal.window(), Some(1));
        assert_eq!(reveal.next_change(start + GREETING), None);
        reveal.by_key = false;
        reveal.update(Some(1), None, start + GREETING);
        assert_eq!(reveal.next_change(start + GREETING), Some(LINGER));
    }

    #[test]
    fn only_a_badge_without_a_promise_may_hide() {
        for domain in TrustDomain::ALL {
            let promises = domain != TrustDomain::NoIsolation;
            assert_eq!(may_hide(domain, true), !promises, "{domain:?}");
            assert!(!may_hide(domain, false), "it is the only title bar");
        }
    }

    #[test]
    fn strip_covers_the_content_only_without_room_above_the_window() {
        assert_eq!(strip_place(true, true, 52.0, 28.0), StripPlace::Above);
        assert_eq!(strip_place(true, true, 51.0, 28.0), StripPlace::Over);
        assert_eq!(strip_place(true, false, 52.0, 28.0), StripPlace::Hidden);
        for revealed in [false, true] {
            assert_eq!(strip_place(false, revealed, 52.0, 28.0), StripPlace::Inside);
        }
    }
}
