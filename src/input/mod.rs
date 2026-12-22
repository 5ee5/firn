//! Player input. The mouse (`mouse.rs`) on desktop and fingers (`touch.rs`) on a phone both
//! come out as a [`Pointer`]: taps, drags and zooms. `aim.rs` says what a tap on the lake
//! means, and `keyboard.rs` has the keys. `Controls` brings them together, so the screens
//! don't care which was used.

mod aim;
mod keyboard;
mod mouse;
mod touch;

use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::math::{Rect, Vec2};
use macroquad::miniquad::{EventHandler, TouchPhase};
use macroquad::prelude::vec2;

use crate::platform;

pub use aim::action;
pub use keyboard::{repeats, Keys, Typed};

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
    /// How far along a resting finger is to a long press, 0 to 1.
    pub hold: Option<f32>,
}

/// Every touch event since the last frame, in order. macroquad's `touches()` keeps only
/// each finger's latest state, so a finger that lands and lifts within one frame would be
/// missed. Also notes when the app went into the background.
#[derive(Default)]
struct TouchLog {
    events: Vec<(u64, touch::Phase, Vec2)>,
    minimized: bool,
}

impl EventHandler for TouchLog {
    fn update(&mut self) {}
    fn draw(&mut self) {}

    fn window_minimized_event(&mut self) {
        self.minimized = true;
    }

    fn touch_event(&mut self, phase: TouchPhase, id: u64, x: f32, y: f32) {
        let phase = match phase {
            TouchPhase::Started => touch::Phase::Started,
            TouchPhase::Moved => touch::Phase::Moved,
            TouchPhase::Ended => touch::Phase::Ended,
            TouchPhase::Cancelled => touch::Phase::Cancelled,
        };
        self.events.push((id, phase, vec2(x, y)));
    }
}

/// Touch input, on touch devices only.
struct Fingers {
    touch: touch::Touch,
    /// macroquad's id for replaying input events to us: events queue for every subscriber
    /// until it reads them.
    subscriber: usize,
    log: TouchLog,
    /// No touch screen, but `FIRN_TOUCH`: the left mouse button is the one finger.
    stand_in: Option<mouse::Finger>,
}

pub struct Controls {
    mouse: mouse::Mouse,
    fingers: Option<Fingers>,
    keyboard: keyboard::Keyboard,
    keys: Keys,
    pointer: Pointer,
    went_away: bool,
}

impl Controls {
    pub fn new() -> Self {
        Self {
            mouse: mouse::Mouse::default(),
            fingers: platform::is_touch_device().then(|| Fingers {
                touch: touch::Touch::new(platform::touch_px_per_dp()),
                subscriber: register_input_subscriber(),
                log: TouchLog::default(),
                stand_in: platform::touch_is_pretended().then(mouse::Finger::default),
            }),
            keyboard: keyboard::Keyboard::default(),
            keys: Keys::default(),
            pointer: Pointer::default(),
            went_away: false,
        }
    }

    /// Reads this frame's input. Call once a frame, before asking anything else.
    /// `long_press` says whether a resting finger marks (on the lake) or just stays pressed
    /// (on a button that repeats).
    pub fn poll(&mut self, dt: f32, long_press: bool) {
        self.keys = self.keyboard.poll(dt);
        self.pointer = Pointer::default();
        self.went_away = false;
        // On a touch screen, touches are the pointer; the mouse macroquad makes up from
        // them would only repeat them.
        let Some(f) = self.fingers.as_mut() else {
            self.mouse.poll(&mut self.pointer);
            return;
        };
        f.touch.long_press = long_press;
        repeat_all_miniquad_input(&mut f.log, f.subscriber);
        if std::mem::take(&mut f.log.minimized) {
            // Android stopped us: drop the touches in progress; the game should pause.
            self.went_away = true;
            f.log.events.clear();
            f.touch.reset();
            return;
        }
        if let Some(stand_in) = f.stand_in.as_mut() {
            stand_in.poll(&mut f.log.events, &mut self.pointer);
        }
        for (id, phase, at) in f.log.events.drain(..) {
            f.touch.feed(id, phase, at, &mut self.pointer);
        }
        f.touch.tick(dt, &mut self.pointer);
    }

    /// Whether the app was switched away from since the last frame (touch devices only).
    pub fn went_away(&self) -> bool {
        self.went_away
    }

    pub fn keys(&self) -> Keys {
        self.keys
    }

    /// What was typed, for the one screen with something to type into. Asked every frame.
    pub fn typed(&mut self, dt: f32) -> Typed {
        self.keyboard.typed(dt)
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

    /// Whether the primary press is being held in `r`.
    pub fn pressing_in(&self, r: Rect) -> bool {
        self.pointer.pressing.is_some_and(|p| r.contains(p))
    }
}
