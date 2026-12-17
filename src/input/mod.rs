//! Player input. The mouse (`mouse.rs`) and the keyboard (`keyboard.rs`) on desktop are
//! brought together here as taps, drags and zooms, so the screens don't care which was used.

mod keyboard;
mod mouse;

use macroquad::math::{Rect, Vec2};

pub use keyboard::{repeats, Keys};

/// What a tap was made with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The left button, or a tap: sweeps, and presses buttons.
    Primary,
    /// The right button, or a long press: marks.
    Secondary,
    /// The middle button: chords.
    Middle,
}

/// A press and its release.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tap {
    pub down: Vec2,
    pub up: Vec2,
    pub kind: Kind,
    /// Whether the pointer wandered off in between: then it was a drag, and counts for
    /// nothing where the board can be dragged.
    pub dragged: bool,
}

/// One frame of pointer input.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pointer {
    pub taps: Vec<Tap>,
    /// Where the mouse is. `None` on a touch screen.
    pub hover: Option<Vec2>,
    /// Where the primary press began, while it's down and hasn't become a drag.
    pub pressing: Option<Vec2>,
    /// How far a drag moved this frame, in pixels.
    pub drag: Vec2,
    /// A zoom about a point, by a factor.
    pub zoom: Option<(Vec2, f32)>,
}

pub struct Controls {
    mouse: mouse::Mouse,
    keyboard: keyboard::Keyboard,
    keys: Keys,
    pointer: Pointer,
}

impl Controls {
    pub fn new() -> Self {
        Self {
            mouse: mouse::Mouse::default(),
            keyboard: keyboard::Keyboard::default(),
            keys: Keys::default(),
            pointer: Pointer::default(),
        }
    }

    /// Reads this frame's input. Call once a frame, before asking anything else.
    pub fn poll(&mut self, dt: f32) {
        self.keys = self.keyboard.poll(dt);
        self.pointer = Pointer::default();
        self.mouse.poll(&mut self.pointer);
    }

    pub fn keys(&self) -> Keys {
        self.keys
    }

    pub fn pointer(&self) -> &Pointer {
        &self.pointer
    }

    /// A primary tap that began and ended in `r`.
    pub fn tapped_in(&self, r: Rect) -> bool {
        self.pointer
            .taps
            .iter()
            .any(|t| t.kind == Kind::Primary && r.contains(t.down) && r.contains(t.up))
    }

    /// A primary tap anywhere.
    pub fn tapped(&self) -> bool {
        self.pointer.taps.iter().any(|t| t.kind == Kind::Primary)
    }

    /// Whether the primary press is being held in `r`.
    pub fn pressing_in(&self, r: Rect) -> bool {
        self.pointer.pressing.is_some_and(|p| r.contains(p))
    }
}
