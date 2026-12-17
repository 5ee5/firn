//! The mouse: the left button sweeps, the right marks, the middle chords or drags the board,
//! and the wheel zooms.

use macroquad::prelude::{
    is_mouse_button_down, is_mouse_button_pressed, is_mouse_button_released, mouse_position,
    mouse_wheel, vec2, MouseButton, Vec2,
};

use super::touch::Phase;
use super::{Kind, Pointer, Tap};

/// How far the pointer may move with a button down before it's a drag, not a click, in pixels.
const SLOP: f32 = 6.0;

#[derive(Clone, Copy)]
struct Press {
    down: Vec2,
    last: Vec2,
    dragged: bool,
}

impl Press {
    fn new(at: Vec2) -> Self {
        Self {
            down: at,
            last: at,
            dragged: false,
        }
    }

    /// Follows the pointer; returns how far it moved since last time once it's a drag.
    fn follow(&mut self, at: Vec2) -> Vec2 {
        self.dragged |= at.distance(self.down) > SLOP;
        let by = at - self.last;
        self.last = at;
        if self.dragged {
            by
        } else {
            Vec2::ZERO
        }
    }
}

#[derive(Default)]
pub struct Mouse {
    left: Option<Press>,
    middle: Option<Press>,
}

impl Mouse {
    /// This frame's mouse input, added to `out`.
    pub fn poll(&mut self, out: &mut Pointer) {
        let (x, y) = mouse_position();
        let at = vec2(x, y);
        out.hover = Some(at);
        if is_mouse_button_pressed(MouseButton::Left) {
            self.left = Some(Press::new(at));
        }
        if is_mouse_button_pressed(MouseButton::Middle) {
            self.middle = Some(Press::new(at));
        }
        // The right button marks as it goes down: there's nothing to wait for.
        if is_mouse_button_pressed(MouseButton::Right) {
            out.taps.push(Tap {
                down: at,
                up: at,
                kind: Kind::Secondary,
                dragged: false,
            });
        }
        for (press, button, kind) in [
            (&mut self.left, MouseButton::Left, Kind::Primary),
            (&mut self.middle, MouseButton::Middle, Kind::Middle),
        ] {
            let Some(p) = press else { continue };
            out.drag += p.follow(at);
            if is_mouse_button_released(button) || !is_mouse_button_down(button) {
                out.taps.push(Tap {
                    down: p.down,
                    up: at,
                    kind,
                    dragged: p.dragged,
                });
                *press = None;
            }
        }
        out.pressing = self
            .left
            .map(|p| p.down)
            .filter(|_| !self.left.is_some_and(|p| p.dragged));
        let (_, wheel) = mouse_wheel();
        if wheel != 0.0 {
            // A notch is about a fifth closer or further.
            out.zoom = Some((at, 1.2f32.powf(wheel.signum())));
        }
    }
}

/// The mouse standing in for a finger (`MINES_TOUCH` on a desktop): the left button down is
/// the finger on the glass, and the wheel is a pinch.
#[derive(Default)]
pub struct Finger {
    last: Option<Vec2>,
}

impl Finger {
    /// This frame's mouse input, as touch events.
    pub fn poll(&mut self, events: &mut Vec<(u64, Phase, Vec2)>, out: &mut Pointer) {
        let (x, y) = mouse_position();
        let at = vec2(x, y);
        if is_mouse_button_pressed(MouseButton::Left) {
            events.push((0, Phase::Started, at));
            self.last = Some(at);
        }
        if let Some(last) = self.last {
            if at != last {
                events.push((0, Phase::Moved, at));
                self.last = Some(at);
            }
            if is_mouse_button_released(MouseButton::Left)
                || !is_mouse_button_down(MouseButton::Left)
            {
                events.push((0, Phase::Ended, at));
                self.last = None;
            }
        }
        let (_, wheel) = mouse_wheel();
        if wheel != 0.0 {
            out.zoom = Some((at, 1.2f32.powf(wheel.signum())));
        }
    }
}
