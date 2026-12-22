//! The keyboard: shortcuts for the screens and settings, and a cursor to play without the
//! mouse. Held arrow keys repeat.

use macroquad::prelude::{is_key_down, is_key_pressed, KeyCode};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    pub pause: bool,
    pub restart: bool,
    pub mute: bool,
    pub music: bool,
    pub motion: bool,
    /// Enter or Space: start from a screen, or sweep the cell under the cursor.
    pub confirm: bool,
    /// F: mark the cell under the cursor or the mouse.
    pub mark: bool,
    /// H: show a cell that can be worked out.
    pub hint: bool,
    pub quit: bool,
    /// Android's Back button.
    pub back: bool,
    /// Steps of the cursor this frame, right and down.
    pub step: (i32, i32),
    /// Zoom in (+1), out (-1), and back to the whole board.
    pub zoom: i32,
    pub zoom_fit: bool,
    /// A digit 1 to 8 pressed, as 0 to 7: for choosing a board or a theme.
    pub digit: Option<usize>,
    /// D: the daily board, from the title screen.
    pub daily: bool,
    /// G, T and S: the gallery, the themes and the stats, from the title screen.
    pub gallery: bool,
    pub themes: bool,
    pub stats: bool,
}

/// Seconds a direction key is held before it repeats, and between repeats.
const REPEAT_DELAY: f32 = 0.28;
const REPEAT_EVERY: f32 = 0.06;

/// The four directions, each with its keys and how long it's been held.
#[derive(Default)]
pub struct Keyboard {
    held: [f32; 4],
}

const DIRECTIONS: [([KeyCode; 2], (i32, i32)); 4] = [
    ([KeyCode::Left, KeyCode::A], (-1, 0)),
    ([KeyCode::Right, KeyCode::D], (1, 0)),
    ([KeyCode::Up, KeyCode::W], (0, -1)),
    ([KeyCode::Down, KeyCode::S], (0, 1)),
];

/// How many steps a key held for `before` seconds takes in the next `dt`: one when it goes
/// down, then after a pause one every [`REPEAT_EVERY`].
pub fn repeats(before: f32, dt: f32, just_pressed: bool) -> i32 {
    if just_pressed {
        return 1;
    }
    let count = |t: f32| ((t - REPEAT_DELAY) / REPEAT_EVERY).floor().max(-1.0) as i32;
    count(before + dt) - count(before)
}

impl Keyboard {
    pub fn poll(&mut self, dt: f32) -> Keys {
        let any = |keys: &[KeyCode]| keys.iter().any(|&k| is_key_pressed(k));
        let mut step = (0, 0);
        for (i, (keys, (dx, dy))) in DIRECTIONS.iter().enumerate() {
            // On the title screen D is the daily board; the arrows still move.
            let down = keys.iter().any(|&k| is_key_down(k));
            if !down {
                self.held[i] = 0.0;
                continue;
            }
            let n = repeats(self.held[i], dt, any(keys));
            self.held[i] += dt;
            step = (step.0 + dx * n, step.1 + dy * n);
        }
        let digit = [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
            KeyCode::Key7,
            KeyCode::Key8,
        ]
        .iter()
        .position(|&k| is_key_pressed(k));
        Keys {
            pause: any(&[KeyCode::Escape, KeyCode::P]),
            restart: any(&[KeyCode::R]),
            mute: any(&[KeyCode::M]),
            music: any(&[KeyCode::N]),
            motion: any(&[KeyCode::V]),
            confirm: any(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space]),
            mark: any(&[KeyCode::F]),
            hint: any(&[KeyCode::H]),
            quit: any(&[KeyCode::Q]),
            back: any(&[KeyCode::Back]),
            step,
            zoom: i32::from(any(&[KeyCode::Equal, KeyCode::KpAdd]))
                - i32::from(any(&[KeyCode::Minus, KeyCode::KpSubtract])),
            zoom_fit: any(&[KeyCode::Key0, KeyCode::Kp0]),
            digit,
            daily: any(&[KeyCode::D]),
            gallery: any(&[KeyCode::G]),
            themes: any(&[KeyCode::T]),
            stats: any(&[KeyCode::S]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_steps_once_then_repeats_after_a_pause() {
        assert_eq!(repeats(0.0, 0.016, true), 1);
        // Nothing during the pause.
        let mut t = 0.016;
        let mut steps = 0;
        while t < REPEAT_DELAY - 0.02 {
            steps += repeats(t, 0.016, false);
            t += 0.016;
        }
        assert_eq!(steps, 0);
        // Then one every REPEAT_EVERY: about 16 in the next second.
        let mut steps = 0;
        for _ in 0..62 {
            steps += repeats(t, 0.016, false);
            t += 0.016;
        }
        assert!((14..=18).contains(&steps), "{steps}");
    }

    #[test]
    fn a_long_frame_doesnt_lose_repeats() {
        assert_eq!(repeats(REPEAT_DELAY + 0.01, REPEAT_EVERY * 3.0, false), 3);
    }
}
