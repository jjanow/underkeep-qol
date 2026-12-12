//! Input events as mods see them, independent of SDL (PLAN section 4). The overlay
//! converts SDL events into these.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyMods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEvent {
    /// SDL scancode (`SDL_Scancode` value), modifiers held, auto-repeat flag.
    KeyDown {
        scancode: u32,
        mods: KeyMods,
        repeat: bool,
    },
    KeyUp {
        scancode: u32,
        mods: KeyMods,
    },
    /// SDL gamepad button (`SDL_GamepadButton` value).
    PadDown {
        button: u32,
    },
    PadUp {
        button: u32,
    },
    /// The mouse wheel turned. `steps`: whole wheel steps (SDL's
    /// `integer_y`), positive away from the user (scroll up), negative
    /// towards; 0 for part of a step from a smooth wheel or touchpad, so a
    /// mod that takes the wheel over some area swallows those too. `x`, `y`:
    /// the pointer in overlay points, rounded: the space of
    /// [`crate::hud::rect`] (see [`InputEvent::pointer`]).
    Wheel {
        steps: i32,
        x: i32,
        y: i32,
    },
}

impl InputEvent {
    /// The pointer position of a pointer event ([`InputEvent::Wheel`]), in
    /// overlay points, to test against [`crate::hud::rect`]s.
    pub fn pointer(&self) -> Option<egui::Pos2> {
        match *self {
            InputEvent::Wheel { x, y, .. } => Some(egui::Pos2::new(x as f32, y as f32)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pointer_of_wheel_only() {
        let w = InputEvent::Wheel {
            steps: 1,
            x: 10,
            y: -2,
        };
        assert_eq!(w.pointer(), Some(egui::Pos2::new(10.0, -2.0)));
        assert_eq!(InputEvent::PadUp { button: 0 }.pointer(), None);
    }
}
