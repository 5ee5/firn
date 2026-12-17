//! Fingers to taps, pans and pinches. This is pure: touch phases, positions and the passing
//! of time go in, and a frame's [`Pointer`] comes out, so it's tested without a window.
//! `mod.rs` feeds it macroquad's touch events once a frame.
//!
//! - A finger that lands and lifts without straying is a **tap**, where it landed.
//! - A finger that stays put for [`LONG_PRESS`] seconds is a **long press**: it marks, at
//!   once, without waiting for the finger to lift, and that finger does nothing more.
//! - A finger that strays more than the slop **pans**. From then on it can't tap, however it
//!   ends: a pan is never mistaken for a tap, nor a tap for a pan.
//! - A second finger makes it a **pinch**: the two zoom about the point between them and pan
//!   with it. Whatever the first finger was doing, it won't tap now. When one lifts, the
//!   other goes on panning.
//!
//! There's no fling: the lake stops when the finger does, so nothing moves under a tap.

use macroquad::math::Vec2;

use super::{Kind, Pointer, Tap};

/// How long a finger must rest before it marks, in seconds. Shorter than Android's own
/// long press (0.4 s), since here it's the main way to mark and nothing is lost by a tap
/// that turns into one a little early except a sprig, which a tap takes back.
pub const LONG_PRESS: f32 = 0.32;

/// How far a finger may stray and still be tapping, in dp (about 1/160 inch). Android's own
/// slop is 8 dp; a fingertip rolling on a small cell wants a little more.
pub const SLOP_DP: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Started,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Idle,
    /// One finger down that hasn't strayed: it may yet tap or mark.
    Pressing {
        id: u64,
        down: Vec2,
        held: f32,
    },
    /// One finger moving the lake.
    Panning {
        id: u64,
        at: Vec2,
    },
    /// Two fingers.
    Pinching {
        a: (u64, Vec2),
        b: (u64, Vec2),
    },
    /// A finger that has done its work (a long press) and is still down.
    Spent {
        id: u64,
    },
}

/// Follows up to two fingers.
pub struct Touch {
    state: State,
    slop: f32,
    /// Whether resting a finger marks. Off away from the lake, where a held button repeats.
    pub long_press: bool,
}

impl Touch {
    /// For a screen with `px_per_dp` pixels to the dp.
    pub fn new(px_per_dp: f32) -> Self {
        Self {
            state: State::Idle,
            slop: SLOP_DP * px_per_dp,
            long_press: true,
        }
    }

    /// One touch event. A start that went missing is tolerated: a move with no finger down
    /// starts one, and an end with no finger down is a quick tap.
    pub fn feed(&mut self, id: u64, phase: Phase, at: Vec2, out: &mut Pointer) {
        self.state = match (self.state, phase) {
            (State::Idle, Phase::Started | Phase::Moved) => State::Pressing {
                id,
                down: at,
                held: 0.0,
            },
            (State::Idle, Phase::Ended) => {
                out.taps.push(tap(at, Kind::Primary));
                State::Idle
            }

            (State::Pressing { id: f, down, held }, Phase::Moved) if f == id => {
                if at.distance(down) > self.slop {
                    // The lake starts moving from here: it doesn't jump the slop.
                    State::Panning { id, at }
                } else {
                    State::Pressing { id, down, held }
                }
            }
            (State::Pressing { id: f, down, .. }, Phase::Ended) if f == id => {
                // Where it landed, not where it lifted: a fingertip rolls as it leaves.
                out.taps.push(tap(down, Kind::Primary));
                State::Idle
            }
            (State::Pressing { id: f, down, .. }, Phase::Started | Phase::Moved) if f != id => {
                State::Pinching {
                    a: (f, down),
                    b: (id, at),
                }
            }

            (State::Panning { id: f, at: last }, Phase::Moved) if f == id => {
                out.drag += at - last;
                State::Panning { id, at }
            }
            (State::Panning { id: f, at: last }, Phase::Started | Phase::Moved) if f != id => {
                State::Pinching {
                    a: (f, last),
                    b: (id, at),
                }
            }

            (State::Pinching { a, b }, Phase::Moved) if id == a.0 || id == b.0 => {
                let (a2, b2) = if id == a.0 {
                    ((id, at), b)
                } else {
                    (a, (id, at))
                };
                let (before, after) = ((a.1 + b.1) / 2.0, (a2.1 + b2.1) / 2.0);
                let (was, is) = (a.1.distance(b.1), a2.1.distance(b2.1));
                out.drag += after - before;
                // Fingers on top of each other tell nothing about scale.
                if was > 1.0 && is > 1.0 {
                    let so_far = out.zoom.map_or(1.0, |z| z.1);
                    out.zoom = Some((after, so_far * is / was));
                }
                State::Pinching { a: a2, b: b2 }
            }
            (State::Pinching { a, b }, Phase::Ended | Phase::Cancelled)
                if id == a.0 || id == b.0 =>
            {
                let (id, at) = if id == a.0 { b } else { a };
                State::Panning { id, at }
            }

            (
                State::Pressing { id: f, .. }
                | State::Panning { id: f, .. }
                | State::Spent { id: f },
                Phase::Ended | Phase::Cancelled,
            ) if f == id => State::Idle,

            // A third finger, or news of one we aren't following: ignored.
            (state, _) => state,
        };
    }

    /// Time passing with the fingers as they are. Fires the long press.
    pub fn tick(&mut self, dt: f32, out: &mut Pointer) {
        if let State::Pressing { id, down, held } = self.state {
            let held = held + dt;
            if self.long_press && held >= LONG_PRESS {
                out.taps.push(tap(down, Kind::Secondary));
                self.state = State::Spent { id };
            } else {
                self.state = State::Pressing { id, down, held };
            }
        }
        if let State::Pressing { down, held, .. } = self.state {
            out.pressing = Some(down);
            out.hold = self.long_press.then_some(held / LONG_PRESS);
        }
    }

    /// Lets go of every finger, as when the app is switched away from mid-touch.
    pub fn reset(&mut self) {
        self.state = State::Idle;
    }
}

fn tap(at: Vec2, kind: Kind) -> Tap {
    Tap {
        down: at,
        up: at,
        kind,
        dragged: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::math::vec2;

    const A: Vec2 = vec2(100.0, 900.0);
    const B: Vec2 = vec2(400.0, 300.0);
    /// A frame.
    const DT: f32 = 1.0 / 60.0;

    use Phase::*;

    /// What to do in a frame: touch events, then time passes.
    type Frame<'a> = &'a [(u64, Phase, Vec2)];

    /// Runs frames through a touch screen of 2 px to the dp (slop 20 px), returning each
    /// frame's pointer.
    fn run(frames: &[Frame]) -> Vec<Pointer> {
        let mut t = Touch::new(2.0);
        frames
            .iter()
            .map(|events| {
                let mut out = Pointer::default();
                for &(id, phase, at) in *events {
                    t.feed(id, phase, at, &mut out);
                }
                t.tick(DT, &mut out);
                out
            })
            .collect()
    }

    fn taps(frames: &[Pointer]) -> Vec<Tap> {
        frames.iter().flat_map(|p| p.taps.clone()).collect()
    }

    fn drag(frames: &[Pointer]) -> Vec2 {
        frames.iter().map(|p| p.drag).sum()
    }

    fn zoom(frames: &[Pointer]) -> f32 {
        frames.iter().filter_map(|p| p.zoom).map(|z| z.1).product()
    }

    #[test]
    fn a_touch_and_lift_is_a_tap_where_it_landed() {
        let out = run(&[&[(1, Started, A)], &[], &[(1, Ended, A)]]);
        assert_eq!(taps(&out), [tap(A, Kind::Primary)]);
        assert_eq!(drag(&out), Vec2::ZERO);
        // While it's down, the cell under it shows pressed.
        assert_eq!(out[0].pressing, Some(A));
        assert_eq!(out[2].pressing, None);
    }

    #[test]
    fn a_tap_within_one_frame_still_counts() {
        let out = run(&[&[(1, Started, A), (1, Ended, A)]]);
        assert_eq!(taps(&out), [tap(A, Kind::Primary)]);
        // Even if the start went missing.
        let out = run(&[&[(7, Ended, B)]]);
        assert_eq!(taps(&out), [tap(B, Kind::Primary)]);
    }

    #[test]
    fn a_fingertip_that_rolls_a_little_still_taps_where_it_landed() {
        let near = A + vec2(12.0, -15.0); // 19 px: inside the 20 px slop
        let out = run(&[&[(1, Started, A)], &[(1, Moved, near)], &[(1, Ended, near)]]);
        assert_eq!(taps(&out), [tap(A, Kind::Primary)]);
        assert_eq!(drag(&out), Vec2::ZERO);
    }

    #[test]
    fn a_finger_that_strays_pans_and_never_taps() {
        let (p1, p2) = (A + vec2(30.0, 0.0), A + vec2(80.0, 10.0));
        let out = run(&[
            &[(1, Started, A)],
            &[(1, Moved, p1)],
            &[(1, Moved, p2)],
            &[(1, Ended, p2)],
        ]);
        assert_eq!(taps(&out), []);
        // The lake follows the finger from where the pan began: no jump over the slop.
        assert_eq!(drag(&out), p2 - p1);
        assert_eq!(out[1].pressing, None);
    }

    #[test]
    fn a_pan_that_comes_back_to_where_it_began_is_still_not_a_tap() {
        let away = A + vec2(60.0, 0.0);
        let out = run(&[
            &[(1, Started, A)],
            &[(1, Moved, away)],
            &[(1, Moved, A)],
            &[(1, Ended, A)],
        ]);
        assert_eq!(taps(&out), []);
        // Nor does resting there afterwards mark.
        let moved_away: Frame = &[(1, Moved, away)];
        let mut frames: Vec<Frame> = vec![&[(1, Started, A)], moved_away, &[(1, Moved, A)]];
        frames.extend(std::iter::repeat_n(&[][..], 60));
        assert_eq!(taps(&run(&frames)), []);
    }

    #[test]
    fn every_move_past_the_slop_is_a_pan_and_every_one_within_it_a_tap() {
        // Sweep the distance and the direction: there's no stretch that is both, or neither.
        for d in 0..60 {
            for turn in 0..8 {
                let a = turn as f32 * std::f32::consts::TAU / 8.0;
                let to = A + vec2(a.cos(), a.sin()) * d as f32;
                let out = run(&[&[(1, Started, A)], &[(1, Moved, to)], &[(1, Ended, to)]]);
                let further = to + vec2(5.0, 0.0);
                let panned = run(&[
                    &[(1, Started, A)],
                    &[(1, Moved, to)],
                    &[(1, Moved, further)],
                    &[(1, Ended, further)],
                ]);
                if d <= 19 {
                    assert_eq!(taps(&out).len(), 1, "{d}");
                } else if d >= 21 {
                    assert_eq!(taps(&out), [], "{d}");
                    assert_eq!(taps(&panned), [], "{d}");
                    assert!((drag(&panned) - vec2(5.0, 0.0)).length() < 1e-3, "{d}");
                }
                // Whatever it was, it wasn't both.
                assert!(taps(&panned).is_empty() || drag(&panned) == Vec2::ZERO);
            }
        }
    }

    #[test]
    fn a_resting_finger_marks_at_once_and_only_once() {
        let mut frames: Vec<Frame> = vec![&[(1, Started, A)]];
        frames.extend(std::iter::repeat_n(&[][..], 60));
        frames.push(&[(1, Ended, A)]);
        let out = run(&frames);
        assert_eq!(taps(&out), [tap(A, Kind::Secondary)]);
        // It fired when the time was up, with the finger still down.
        let fired = out.iter().position(|p| !p.taps.is_empty()).unwrap();
        assert_eq!(fired, (LONG_PRESS / DT).ceil() as usize - 1);
        // Until then the hold fills up; after, the press no longer shows.
        assert!(out[fired - 1].hold.is_some_and(|h| h > 0.9 && h < 1.0));
        assert_eq!(out[fired].pressing, None);
        assert_eq!(out[fired].hold, None);
    }

    #[test]
    fn a_marking_finger_doesnt_pan_afterwards() {
        let mut frames: Vec<Frame> = vec![&[(1, Started, A)]];
        frames.extend(std::iter::repeat_n(&[][..], 30));
        frames.push(&[(1, Moved, B)]);
        frames.push(&[(1, Ended, B)]);
        let out = run(&frames);
        assert_eq!(taps(&out), [tap(A, Kind::Secondary)]);
        assert_eq!(drag(&out), Vec2::ZERO);
    }

    #[test]
    fn a_lift_just_before_the_long_press_is_a_tap() {
        let n = (LONG_PRESS / DT) as usize - 1;
        let mut frames: Vec<Frame> = vec![&[(1, Started, A)]];
        frames.extend(std::iter::repeat_n(&[][..], n - 1));
        frames.push(&[(1, Ended, A)]);
        assert_eq!(taps(&run(&frames)), [tap(A, Kind::Primary)]);
    }

    #[test]
    fn with_long_press_off_a_held_finger_stays_pressed_and_taps_on_lifting() {
        let mut t = Touch::new(2.0);
        t.long_press = false;
        let mut out = Pointer::default();
        t.feed(1, Started, A, &mut out);
        for _ in 0..120 {
            out = Pointer::default();
            t.tick(DT, &mut out);
            assert_eq!(out.pressing, Some(A));
            assert_eq!(out.hold, None);
            assert!(out.taps.is_empty());
        }
        t.feed(1, Ended, A, &mut out);
        assert_eq!(out.taps, [tap(A, Kind::Primary)]);
    }

    #[test]
    fn two_fingers_spreading_zoom_about_the_point_between_them() {
        let (a, b) = (vec2(200.0, 500.0), vec2(300.0, 500.0));
        let out = run(&[
            &[(1, Started, a)],
            &[(2, Started, b)],
            &[
                (1, Moved, vec2(150.0, 500.0)),
                (2, Moved, vec2(350.0, 500.0)),
            ],
            &[(1, Ended, vec2(150.0, 500.0))],
            &[(2, Ended, vec2(350.0, 500.0))],
        ]);
        assert!((zoom(&out) - 2.0).abs() < 1e-5);
        assert_eq!(out[2].zoom.unwrap().0, vec2(250.0, 500.0));
        // The point between them didn't move, so nor did the lake; and nobody tapped.
        assert!(drag(&out).length() < 1e-4);
        assert_eq!(taps(&out), []);
    }

    #[test]
    fn two_fingers_moving_together_pan_without_zooming() {
        let by = vec2(40.0, -70.0);
        let (a, b) = (vec2(200.0, 500.0), vec2(300.0, 560.0));
        let out = run(&[
            &[(1, Started, a), (2, Started, b)],
            &[(1, Moved, a + by), (2, Moved, b + by)],
            &[(1, Ended, a + by), (2, Ended, b + by)],
        ]);
        assert!((zoom(&out) - 1.0).abs() < 1e-5);
        assert!((drag(&out) - by).length() < 1e-4);
        assert_eq!(taps(&out), []);
    }

    #[test]
    fn a_second_finger_cancels_the_tap_and_the_long_press() {
        // Two fingers down and up without moving: nothing at all.
        let mut frames: Vec<Frame> = vec![&[(1, Started, A)], &[(2, Started, B)]];
        frames.extend(std::iter::repeat_n(&[][..], 60));
        frames.push(&[(2, Ended, B)]);
        frames.push(&[(1, Ended, A)]);
        let out = run(&frames);
        assert_eq!(taps(&out), []);
        assert!(out[1..].iter().all(|p| p.pressing.is_none()));
    }

    #[test]
    fn after_a_pinch_the_finger_left_goes_on_panning() {
        let (a, b) = (vec2(200.0, 500.0), vec2(300.0, 500.0));
        let on = a + vec2(0.0, 90.0);
        let out = run(&[
            &[(1, Started, a), (2, Started, b)],
            &[(2, Ended, b)],
            &[(1, Moved, on)],
            &[(1, Ended, on)],
        ]);
        assert_eq!(drag(&out), vec2(0.0, 90.0));
        assert_eq!(taps(&out), []);
        // And the next touch starts afresh.
        let mut t = Touch::new(2.0);
        let mut p = Pointer::default();
        for (id, phase, at) in [
            (1, Started, a),
            (2, Started, b),
            (1, Ended, a),
            (2, Ended, b),
        ] {
            t.feed(id, phase, at, &mut p);
        }
        assert!(p.taps.is_empty());
        t.feed(3, Started, A, &mut p);
        t.feed(3, Ended, A, &mut p);
        assert_eq!(p.taps, [tap(A, Kind::Primary)]);
    }

    #[test]
    fn a_third_finger_is_ignored() {
        let (a, b) = (vec2(200.0, 500.0), vec2(300.0, 500.0));
        let out = run(&[
            &[(1, Started, a), (2, Started, b)],
            &[(3, Started, A), (3, Moved, B), (3, Ended, B)],
            &[(1, Ended, a), (2, Ended, b)],
        ]);
        assert_eq!(taps(&out), []);
        assert_eq!(drag(&out), Vec2::ZERO);
        assert!(out.iter().all(|p| p.zoom.is_none()));
    }

    #[test]
    fn a_cancelled_touch_does_nothing() {
        let out = run(&[&[(1, Started, A)], &[(1, Cancelled, A)], &[]]);
        assert_eq!(taps(&out), []);
        assert_eq!(out[2].pressing, None);
    }

    #[test]
    fn switching_away_lets_go_of_the_fingers() {
        let mut t = Touch::new(2.0);
        let mut out = Pointer::default();
        t.feed(1, Started, A, &mut out);
        t.reset();
        // The finger is forgotten: however long the app is away, nothing is marked.
        for _ in 0..60 {
            t.tick(DT, &mut out);
        }
        assert!(out.taps.is_empty());
        assert_eq!(out.pressing, None);
    }

    #[test]
    fn fingers_on_one_spot_dont_zoom() {
        let out = run(&[
            &[(1, Started, A), (2, Started, A)],
            &[(2, Moved, A + vec2(0.5, 0.0))],
            &[(1, Ended, A), (2, Ended, A)],
        ]);
        assert!(out.iter().all(|p| p.zoom.is_none()));
    }
}
