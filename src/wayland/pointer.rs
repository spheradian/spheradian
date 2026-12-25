//! Pointer input for client windows.

use super::{popups::crop, WaylandServer};
use smithay::backend::input::{Axis, AxisSource, ButtonState};
use smithay::input::pointer::{AxisFrame, ButtonEvent, MotionEvent};
use smithay::utils::{Point, SERIAL_COUNTER};
use winit::event::{MouseButton, MouseScrollDelta, TouchPhase};

/// Distance a client scrolls for one wheel step, as other compositors use.
const PIXELS_PER_STEP: f64 = 15.0;

/// Scrolling in the direction clients expect: positive is down and right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scroll {
    /// Steps of a mouse wheel. High-resolution wheels send fractions.
    Steps { right: f64, down: f64 },
    /// Movement of fingers on a touchpad.
    Pixels { right: f64, down: f64 },
    /// The fingers left the touchpad.
    Stop,
}

impl Scroll {
    /// Converts a host event, where positive means that the content moves down and right.
    pub fn from_host(delta: MouseScrollDelta, phase: TouchPhase, scale_factor: f64) -> Self {
        match (delta, phase) {
            (MouseScrollDelta::LineDelta(x, y), _) => Self::Steps {
                right: -f64::from(x),
                down: -f64::from(y),
            },
            (_, TouchPhase::Ended | TouchPhase::Cancelled) => Self::Stop,
            (MouseScrollDelta::PixelDelta(moved), _) => Self::Pixels {
                right: -moved.x / scale_factor,
                down: -moved.y / scale_factor,
            },
        }
    }

    fn into_frame(self, time: u32) -> AxisFrame {
        let frame = AxisFrame::new(time);
        match self {
            // The protocol counts wheel steps in units of 1/120.
            Self::Steps { right, down } => frame
                .source(AxisSource::Wheel)
                .v120(Axis::Horizontal, (right * 120.0).round() as i32)
                .v120(Axis::Vertical, (down * 120.0).round() as i32)
                .value(Axis::Horizontal, right * PIXELS_PER_STEP)
                .value(Axis::Vertical, down * PIXELS_PER_STEP),
            Self::Pixels { right, down } => frame
                .source(AxisSource::Finger)
                .value(Axis::Horizontal, right)
                .value(Axis::Vertical, down),
            Self::Stop => frame
                .source(AxisSource::Finger)
                .stop(Axis::Horizontal)
                .stop(Axis::Vertical),
        }
    }
}

/// The evdev code (`<linux/input-event-codes.h>`) of a button that clients receive.
pub fn evdev_button(button: MouseButton) -> Option<u32> {
    match button {
        MouseButton::Left => Some(0x110),
        MouseButton::Right => Some(0x111),
        MouseButton::Middle => Some(0x112),
        _ => None,
    }
}

impl WaylandServer {
    /// Moves the pointer to a point of the window as it is shown, without its shadow.
    pub fn send_pointer_motion(&mut self, id: u64, x_px: f64, y_px: f64) {
        let Some(surface) = self.state.surface_by_id(id) else {
            return;
        };
        let time = self.now_ms();
        let serial = SERIAL_COUNTER.next_serial();
        let shown_from = crop(&surface).unwrap_or_default().loc.to_f64();
        let location = shown_from + Point::from((x_px, y_px));
        let under = self.state.surface_under(&surface, location);
        let ptr = self.state.pointer.clone();
        ptr.motion(
            &mut self.state,
            under,
            &MotionEvent {
                location,
                serial,
                time,
            },
        );
        ptr.frame(&mut self.state);
    }

    /// Sends a press, or the release of a button that was pressed over a client window.
    pub fn send_pointer_button(&mut self, button: u32, pressed: bool) {
        let was_held = self.held_buttons.contains(&button);
        if was_held == pressed {
            return;
        }
        if pressed {
            self.held_buttons.push(button);
        } else {
            self.held_buttons.retain(|held| *held != button);
        }
        let time = self.now_ms();
        let serial = SERIAL_COUNTER.next_serial();
        let state = if pressed {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        };
        let ptr = self.state.pointer.clone();
        // A press on one of the client's own surfaces is left to the client to act on.
        if pressed && ptr.current_focus().is_none() {
            self.dismiss_menus();
        }
        ptr.button(
            &mut self.state,
            &ButtonEvent {
                button,
                state,
                serial,
                time,
            },
        );
        ptr.frame(&mut self.state);
    }

    /// Whether a button that was pressed over a client window is still down.
    pub fn holds_button(&self) -> bool {
        !self.held_buttons.is_empty()
    }

    /// Closes the menus that hold the keyboard, after a press somewhere else.
    pub fn dismiss_menus(&mut self) {
        self.state.popups.dismiss_grabs(None);
        self.state.update_keyboard_focus();
    }

    /// Scrolls the surface below the pointer.
    pub fn send_scroll(&mut self, scroll: Scroll) {
        let frame = scroll.into_frame(self.now_ms());
        let ptr = self.state.pointer.clone();
        ptr.axis(&mut self.state, frame);
        ptr.frame(&mut self.state);
    }
}
