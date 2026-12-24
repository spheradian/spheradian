//! Pointer input for client windows.

use super::WaylandServer;
use smithay::backend::input::ButtonState;
use smithay::input::pointer::{ButtonEvent, MotionEvent};
use smithay::utils::{Point, SERIAL_COUNTER};

impl WaylandServer {
    pub fn send_pointer_motion(&mut self, id: u64, x_px: f64, y_px: f64) {
        let Some(surface) = self.state.surface_by_id(id) else {
            return;
        };
        let time = self.now_ms();
        let serial = SERIAL_COUNTER.next_serial();
        let location = Point::from((x_px, y_px));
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

    pub fn send_pointer_button(&mut self, button: u32, pressed: bool) {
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
            self.state.popups.dismiss_grabs(None);
            self.state.update_keyboard_focus();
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
}
