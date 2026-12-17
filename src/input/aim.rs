//! What a tap on the lake means. Pure: a tap, where the board is and what's under it go in,
//! and the move comes out, so it's tested without a window.

use crate::camera::Camera;
use crate::core::Action;

use super::{Kind, Tap};

/// The move a tap makes, if any.
///
/// - A tap must begin and end on the same cell: pressing one and letting go on another
///   takes it back.
/// - Where the lake can be dragged about, a press that wandered is a drag, not a tap.
/// - A primary tap sweeps (and on a number, sweeps round it). With the switch on Mark
///   (`marking`) it marks instead, though a number still sweeps round itself, there being
///   nothing on it to mark.
/// - A secondary tap (right click, long press) marks, whatever the switch says.
/// - A middle click sweeps round a number and does nothing to snow.
pub fn action(
    tap: &Tap,
    cam: &Camera,
    marking: bool,
    questions: bool,
    is_open: impl Fn(usize) -> bool,
) -> Option<Action> {
    let cell = cam.cell_at(tap.down)?;
    if cam.cell_at(tap.up) != Some(cell) || (tap.dragged && cam.pannable()) {
        return None;
    }
    let open = is_open(cell);
    let mark = Action::Mark { cell, questions };
    match tap.kind {
        Kind::Primary if marking && !open => Some(mark),
        Kind::Primary => Some(Action::Sweep(cell)),
        // A long press on a number is a slow tap, not a mark on bare ice.
        Kind::Secondary if open => None,
        Kind::Secondary => Some(mark),
        Kind::Middle if open => Some(Action::Sweep(cell)),
        Kind::Middle => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Zoom;
    use macroquad::math::{vec2, Rect, Vec2};

    /// A 9 × 9 board of 40 px cells with its corner at (100, 200), and the same zoomed in.
    fn cameras() -> (Camera, Camera) {
        let view = Rect::new(100.0, 200.0, 360.0, 360.0);
        let mut zoom = Zoom::fit(9, 9);
        let whole = Camera::new(view, 9, 9, &mut zoom, 40.0, 80.0);
        assert_eq!(whole.cell, 40.0);
        let mut close = Zoom::fit(9, 9);
        close.level = 2.0;
        let near = Camera::new(view, 9, 9, &mut close, 40.0, 80.0);
        assert!(near.pannable() && !whole.pannable());
        (whole, near)
    }

    fn tap(down: Vec2, up: Vec2, kind: Kind) -> Tap {
        Tap {
            down,
            up,
            kind,
            dragged: down.distance(up) > 6.0,
        }
    }

    /// The middle of cell (x, y) on the whole board.
    fn at(x: usize, y: usize) -> Vec2 {
        vec2(120.0 + 40.0 * x as f32, 220.0 + 40.0 * y as f32)
    }

    const SNOW: fn(usize) -> bool = |_| false;
    const ICE: fn(usize) -> bool = |_| true;

    #[test]
    fn a_tap_sweeps_the_cell_under_it() {
        let (cam, _) = cameras();
        let t = tap(at(3, 2), at(3, 2), Kind::Primary);
        assert_eq!(
            action(&t, &cam, false, false, SNOW),
            Some(Action::Sweep(21))
        );
        // On a number too: the game sweeps round it.
        assert_eq!(action(&t, &cam, false, false, ICE), Some(Action::Sweep(21)));
    }

    #[test]
    fn a_right_click_or_long_press_marks_snow_and_leaves_ice_alone() {
        let (cam, _) = cameras();
        let t = tap(at(0, 8), at(0, 8), Kind::Secondary);
        for marking in [false, true] {
            assert_eq!(
                action(&t, &cam, marking, true, SNOW),
                Some(Action::Mark {
                    cell: 72,
                    questions: true
                })
            );
            assert_eq!(action(&t, &cam, marking, false, ICE), None);
        }
    }

    #[test]
    fn with_the_switch_on_mark_a_tap_marks_snow_but_still_sweeps_round_a_number() {
        let (cam, _) = cameras();
        let t = tap(at(8, 0), at(8, 0), Kind::Primary);
        assert_eq!(
            action(&t, &cam, true, false, SNOW),
            Some(Action::Mark {
                cell: 8,
                questions: false
            })
        );
        assert_eq!(action(&t, &cam, true, false, ICE), Some(Action::Sweep(8)));
    }

    #[test]
    fn a_middle_click_only_sweeps_round_numbers() {
        let (cam, _) = cameras();
        let t = tap(at(4, 4), at(4, 4), Kind::Middle);
        assert_eq!(action(&t, &cam, false, false, ICE), Some(Action::Sweep(40)));
        assert_eq!(action(&t, &cam, false, false, SNOW), None);
    }

    #[test]
    fn letting_go_on_another_cell_takes_the_tap_back() {
        let (cam, _) = cameras();
        let t = tap(at(3, 2), at(4, 2), Kind::Primary);
        assert_eq!(action(&t, &cam, false, false, SNOW), None);
        // A small slip within the cell is fine.
        let t = tap(at(3, 2), at(3, 2) + vec2(9.0, 9.0), Kind::Primary);
        assert_eq!(
            action(&t, &cam, false, false, SNOW),
            Some(Action::Sweep(21))
        );
    }

    #[test]
    fn a_tap_off_the_board_does_nothing() {
        let (cam, _) = cameras();
        for p in [
            vec2(50.0, 300.0),
            vec2(300.0, 150.0),
            vec2(470.0, 300.0),
            vec2(300.0, 570.0),
        ] {
            assert_eq!(
                action(&tap(p, p, Kind::Primary), &cam, false, false, SNOW),
                None
            );
            assert_eq!(
                action(&tap(p, p, Kind::Secondary), &cam, false, false, SNOW),
                None
            );
        }
        // Nor one that began off it and ended on it, or the other way.
        let t = tap(vec2(90.0, 220.0), at(0, 0), Kind::Primary);
        assert_eq!(action(&t, &cam, false, false, SNOW), None);
        let t = tap(at(0, 0), vec2(90.0, 220.0), Kind::Primary);
        assert_eq!(action(&t, &cam, false, false, SNOW), None);
    }

    #[test]
    fn on_a_zoomed_lake_a_drag_within_one_cell_is_still_not_a_tap() {
        let (_, near) = cameras();
        assert_eq!(near.cell, 80.0);
        let a = near.cell_pos(40) + vec2(10.0, 10.0);
        let b = a + vec2(40.0, 40.0);
        assert_eq!(near.cell_at(a), near.cell_at(b));
        assert_eq!(
            action(&tap(a, b, Kind::Primary), &near, false, false, SNOW),
            None
        );
        // Without the drag it is one.
        assert_eq!(
            action(&tap(a, a, Kind::Primary), &near, false, false, SNOW),
            Some(Action::Sweep(40))
        );
    }

    #[test]
    fn every_cell_can_be_reached() {
        let (cam, near) = cameras();
        for i in 0..81 {
            let p = at(i % 9, i / 9);
            assert_eq!(
                action(&tap(p, p, Kind::Primary), &cam, false, false, SNOW),
                Some(Action::Sweep(i))
            );
        }
        // Zoomed in, the ones in view are where the camera says they are.
        let (x0, y0, x1, y1) = near.visible();
        assert!(x1 - x0 < 9 && y1 - y0 < 9);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y * 9 + x;
                let p = near.cell_rect(i).center();
                if near.view.contains(p) {
                    assert_eq!(
                        action(&tap(p, p, Kind::Primary), &near, false, false, SNOW),
                        Some(Action::Sweep(i))
                    );
                }
            }
        }
    }
}
