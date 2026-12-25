//! Keyboard and pointer: what the desktop keeps for itself, and what the clients get.

use super::buttons::Button;
use super::drag::Drag;
use super::hit::{Part, Target};
use super::GlesDesktop;
use crate::wayland::pointer::Scroll;
use crate::{menu_bar, taskbar};
use smithay::backend::input::{
    AbsolutePositionEvent, Axis, ButtonState, InputBackend, InputEvent, KeyState, KeyboardKeyEvent,
    PointerAxisEvent, PointerButtonEvent,
};
use spheradian_core::desktop::Edges;
use spheradian_core::domain::WindowId;

/// Evdev code of the left mouse button.
const LEFT: u32 = 0x110;
/// Evdev codes of the two `Super` keys. They belong to the desktop (ADR-019 §5.1).
const SUPER_KEYS: [u32; 2] = [125, 126];

/// What the desktop remembers of the pointer between two events.
#[derive(Default)]
pub struct Pointer {
    /// In logical pixels. `None` before the pointer moved for the first time.
    pub at: Option<(f32, f32)>,
    pub drag: Option<Drag>,
    /// The window whose client got a press. It keeps the pointer until all buttons are up.
    pub held_by: Option<u64>,
    /// The window whose client was told of the pointer last.
    pub over: Option<u64>,
    /// The button of a title strip on which the left mouse button went down.
    pressed: Option<(u64, Button)>,
}

impl GlesDesktop {
    pub fn input<B: InputBackend>(&mut self, event: &InputEvent<B>) {
        match event {
            InputEvent::Keyboard { event } => {
                let pressed = event.state() == KeyState::Pressed;
                // XKB counts from eight on.
                let key = event.key_code().raw().saturating_sub(8);
                let is_super = SUPER_KEYS.contains(&key);
                if is_super {
                    self.reveal.by_key = pressed;
                }
                let kept = is_super
                    || self.search_by_key(key, pressed)
                    || self.window_by_key(key, pressed)
                    || self.switch_by_key(key, pressed);
                if key != 0 && !kept {
                    self.wayland.send_evdev_key(key, pressed);
                }
            }
            InputEvent::PointerMotionAbsolute { event } => {
                let scale = self.backend.scale_factor();
                self.pointer.at = Some(((event.x() / scale) as f32, (event.y() / scale) as f32));
                // The next frame brings a dragged window or a drawn cursor to the pointer.
                self.changed |= self.pointer.drag.is_some() || self.draws_cursor();
                if self.pointer.drag.is_none() {
                    self.point_at_client();
                }
            }
            InputEvent::PointerButton { event } => match event.state() {
                ButtonState::Pressed => self.press(event.button_code()),
                ButtonState::Released => self.release(event.button_code()),
            },
            InputEvent::PointerAxis { event } => self.scroll::<B>(event),
            _ => {}
        }
        self.update_cursor();
        self.wayland.flush();
    }

    /// Where the taskbar begins, in logical pixels.
    fn taskbar_top(&self) -> f32 {
        self.logical_screen().height - taskbar::HEIGHT
    }

    /// The front window below the pointer, and its part there.
    pub fn below_pointer(&self) -> Option<(u64, Part)> {
        let taskbar = self.taskbar_top();
        let between_bars = |(_, y): &(f32, f32)| (menu_bar::HEIGHT..taskbar).contains(y);
        let point = self.pointer.at.filter(between_bars)?;
        if self.is_searching() {
            return None;
        }
        self.front_first().into_iter().find_map(|WindowId(id)| {
            let target = Target {
                layout: self.layout(id)?,
                has_buttons: self.wayland.needs_title_bar(id),
                resizable: !self.wayland.is_maximized(id),
            };
            Some((id, target.part(point)?))
        })
    }

    /// Tells the client below the pointer where it is, and the one before that it left.
    pub fn point_at_client(&mut self) {
        if let Some((id, (x, y))) = self.held_by_client() {
            self.wayland.send_pointer_motion(id, x, y);
            return;
        }
        match self.below_pointer() {
            Some((id, Part::Content((x, y)))) => {
                self.pointer.over = Some(id);
                let (x, y) = (f64::from(x), f64::from(y));
                self.wayland.send_pointer_motion(id, x, y);
            }
            _ => {
                if self.pointer.over.take().is_some() {
                    self.wayland.take_pointer();
                }
            }
        }
    }

    /// The window whose client holds the pointer, and where the pointer is on it. That may be
    /// outside of the window.
    fn held_by_client(&self) -> Option<(u64, (f64, f64))> {
        let id = self.pointer.held_by?;
        let (x, y) = self.pointer.at?;
        let content = self.layout(id)?.content;
        let from_corner = (f64::from(x - content.x), f64::from(y - content.y));
        Some((id, from_corner))
    }

    /// Lets a window follow the pointer because its client asked for it.
    pub fn drag_by_client(&mut self, id: u64, edges: Edges) {
        if self
            .pointer
            .held_by
            .take_if(|held_by| *held_by == id)
            .is_some()
        {
            self.pointer.over = None;
            self.begin_drag(id, edges);
        }
    }

    fn press(&mut self, button: u32) {
        if self.pointer.drag.is_some() {
            return;
        }
        if self.pointer.held_by.is_some() {
            self.wayland.send_pointer_button(button, true);
            return;
        }
        if let (true, Some(point)) = (self.is_searching(), self.pointer.at) {
            self.press_search(point);
            return;
        }
        let Some((id, part)) = self.below_pointer() else {
            self.wayland.dismiss_menus();
            let top = self.taskbar_top();
            let on_taskbar = self.pointer.at.filter(|(_, y)| *y >= top);
            if let Some((x, _)) = on_taskbar.filter(|_| button == LEFT) {
                self.press_taskbar(x);
            }
            let on_menu_bar = self.pointer.at.filter(|(_, y)| *y < menu_bar::HEIGHT);
            if let Some((x, _)) = on_menu_bar.filter(|_| button == LEFT) {
                self.press_menu_bar(x);
            }
            return;
        };
        self.focus_history.record_focus(WindowId(id));
        self.focus_front_window();
        self.changed = true;
        match part {
            Part::Content(_) => {
                self.pointer.held_by = Some(id);
                self.point_at_client();
                self.wayland.send_pointer_button(button, true);
            }
            Part::Button(pressed) if button == LEFT => {
                self.wayland.dismiss_menus();
                self.pointer.pressed = Some((id, pressed));
            }
            Part::Button(_) | Part::Frame | Part::Edge(_) => {
                self.wayland.dismiss_menus();
                if button == LEFT {
                    let edges = match part {
                        Part::Edge(edges) => edges,
                        _ => Edges::default(),
                    };
                    self.begin_drag(id, edges);
                }
            }
        }
    }

    fn release(&mut self, button: u32) {
        if self.end_drag() {
            self.point_at_client();
            return;
        }
        self.wayland.send_pointer_button(button, false);
        if !self.wayland.holds_button() && self.pointer.held_by.take().is_some() {
            self.point_at_client();
        }
        if button != LEFT {
            return;
        }
        // As usual, leaving the button before the release changes one's mind.
        let pressed = self.pointer.pressed.take();
        let Some((id, on)) = pressed else {
            return;
        };
        if self.below_pointer() == Some((id, Part::Button(on))) {
            self.act_on_window(id, on);
        }
    }

    fn scroll<B: InputBackend>(&mut self, event: &B::PointerAxisEvent) {
        let Some((_, Part::Content(_))) = self.below_pointer() else {
            return;
        };
        let steps = |axis| event.amount_v120(axis).map(|amount| amount / 120.0);
        let scale = self.backend.scale_factor();
        let pixels = |axis| event.amount(axis).unwrap_or_default() / scale;
        let (right, down) = (Axis::Horizontal, Axis::Vertical);
        let scroll = match (steps(right), steps(down)) {
            (None, None) => match (pixels(right), pixels(down)) {
                // A touchpad reports that the fingers left as no movement.
                (0.0, 0.0) => Scroll::Stop,
                (right, down) => Scroll::Pixels { right, down },
            },
            (right, down) => Scroll::Steps {
                right: right.unwrap_or_default(),
                down: down.unwrap_or_default(),
            },
        };
        self.wayland.send_scroll(scroll);
    }

    /// Forgets a window that was closed.
    pub fn forget_pointer_on(&mut self, id: u64) {
        let pointer = &mut self.pointer;
        pointer.drag = pointer.drag.take().filter(|drag| drag.window != id);
        pointer.held_by = pointer.held_by.filter(|held_by| *held_by != id);
        pointer.over = pointer.over.filter(|over| *over != id);
        pointer.pressed = pointer.pressed.filter(|(window, _)| *window != id);
    }
}
