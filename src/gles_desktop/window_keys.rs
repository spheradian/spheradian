//! `Alt+F4` closes the focused window, and `Alt+F10` maximizes it or gives it its size back.

use super::buttons::Button;
use super::GlesDesktop;

/// Evdev codes of the keys.
const F4: u32 = 62;
const F10: u32 = 68;

/// The keys whose press the desktop kept, so no client gets their release either.
#[derive(Default)]
pub struct WindowKeys(Vec<u32>);

impl WindowKeys {
    /// Returns whether the desktop keeps this key, and what it does.
    fn key(&mut self, key: u32, pressed: bool, alt: bool) -> (bool, Option<Button>) {
        let was_kept = self.0.contains(&key);
        self.0.retain(|kept| *kept != key);
        if !pressed {
            return (was_kept, None);
        }
        let action = match key {
            F4 if alt => Button::Close,
            F10 if alt => Button::Maximize,
            _ => return (false, None),
        };
        self.0.push(key);
        (true, Some(action))
    }
}

impl GlesDesktop {
    /// Handles the keys that act on the focused window. Returns whether the desktop keeps this
    /// key. It does so without a window too, so no client gets the key by surprise.
    pub fn window_by_key(&mut self, key: u32, pressed: bool) -> bool {
        let alt = self.switcher.is_alt_held();
        let (keeps, action) = self.window_keys.key(key, pressed, alt);
        if let Some(action) = action {
            self.act_on_front_window(action);
        }
        keeps
    }

    pub fn act_on_front_window(&mut self, action: Button) {
        if let Some(id) = self.front_first().first().copied() {
            self.act_on_window(id.0, action);
        }
    }

    pub fn act_on_window(&mut self, id: u64, action: Button) {
        match action {
            Button::Maximize => self.wayland.toggle_maximized(id),
            Button::Close => self.wayland.close_window(id),
        }
        self.serve_clients();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_act_only_with_alt() {
        let mut keys = WindowKeys::default();
        assert_eq!(keys.key(F4, true, false), (false, None));
        assert_eq!(keys.key(F4, false, false), (false, None));
        assert_eq!(keys.key(F4, true, true), (true, Some(Button::Close)));
        assert_eq!(keys.key(F10, true, true), (true, Some(Button::Maximize)));
        assert_eq!(keys.key(30, true, true), (false, None));
    }

    #[test]
    fn release_goes_where_the_press_went() {
        let mut keys = WindowKeys::default();
        keys.key(F4, true, true);
        assert_eq!(
            keys.key(F4, false, false),
            (true, None),
            "Alt came up first"
        );
        assert_eq!(keys.key(F4, false, true), (false, None));
    }
}
