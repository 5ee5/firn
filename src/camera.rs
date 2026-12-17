//! Where the board sits in its part of the screen, and zooming and panning it. Pure: sizes and
//! positions go in and come out, so it's tested without a window.
//!
//! At zoom 1 the whole board fits. Zoomed in, it's larger than its viewport and can be panned,
//! but never so far that a gap opens along an edge.

use macroquad::math::{vec2, Rect, Vec2};

/// How far the board is zoomed, and what's in the middle: kept from frame to frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    /// 1 fits the whole board; more is closer.
    pub level: f32,
    /// The board point at the middle of the viewport, in cells.
    pub centre: Vec2,
}

/// The board as placed on screen for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The part of the screen the board may use.
    pub view: Rect,
    pub cols: usize,
    pub rows: usize,
    /// The size of a cell, in pixels.
    pub cell: f32,
    /// The top-left of the board, in pixels. Off-screen when zoomed in.
    pub origin: Vec2,
    /// The cell size that fits the whole board.
    fit: f32,
    /// The largest a cell may be zoomed to.
    most: f32,
}

impl Zoom {
    /// The whole board in view.
    pub fn fit(cols: usize, rows: usize) -> Self {
        Self {
            level: 1.0,
            centre: vec2(cols as f32, rows as f32) / 2.0,
        }
    }
}

impl Camera {
    /// Places a `cols` × `rows` board in `view`. Cells are at most `largest` pixels at zoom 1
    /// (so a small board isn't blown up to fill a big window) and at most `closest` when
    /// zoomed. `zoom` is brought within what's allowed.
    pub fn new(
        view: Rect,
        cols: usize,
        rows: usize,
        zoom: &mut Zoom,
        largest: f32,
        closest: f32,
    ) -> Self {
        let (c, r) = (cols as f32, rows as f32);
        let fit = (view.w / c).min(view.h / r).min(largest).max(1.0);
        let most = closest.max(fit);
        zoom.level = zoom.level.clamp(1.0, most / fit);
        let cell = fit * zoom.level;
        // Along each axis: centred if it fits, else panned but covering the viewport.
        let place = |cells: f32, room: f32, centre: &mut f32| {
            let half = room / cell / 2.0;
            *centre = if cells * cell <= room {
                cells / 2.0
            } else {
                centre.clamp(half, cells - half)
            };
            room / 2.0 - *centre * cell
        };
        let ox = view.x + place(c, view.w, &mut zoom.centre.x);
        let oy = view.y + place(r, view.h, &mut zoom.centre.y);
        Self {
            view,
            cols,
            rows,
            cell,
            origin: vec2(ox, oy),
            fit,
            most,
        }
    }

    /// The zoom at which cells are `size` pixels, or as near as allowed: a comfortable size
    /// to start at on a phone, where cells that fit would be too small to tap.
    pub fn level_for(&self, size: f32) -> f32 {
        (size / self.fit).clamp(1.0, self.most / self.fit)
    }

    /// The zoom to begin a board at on a touch screen, where `comfortable` is the size of
    /// cell a finger taps surely. The whole board if its cells are nearly that big anyway:
    /// seeing all of it is worth more than a few pixels, and a board that only just
    /// overflows would have to be nudged about for the sake of one column.
    pub fn starting_level(&self, comfortable: f32) -> f32 {
        let level = self.level_for(comfortable);
        if level < 1.25 {
            1.0
        } else {
            level
        }
    }

    /// Whether the board is larger than its viewport, so it can be panned.
    pub fn pannable(&self) -> bool {
        let e = 0.5;
        self.cols as f32 * self.cell > self.view.w + e
            || self.rows as f32 * self.cell > self.view.h + e
    }

    /// The board's whole rectangle on screen.
    pub fn board(&self) -> Rect {
        Rect::new(
            self.origin.x,
            self.origin.y,
            self.cols as f32 * self.cell,
            self.rows as f32 * self.cell,
        )
    }

    /// The part of the board that shows: its rectangle cut to the viewport.
    pub fn shown(&self) -> Rect {
        self.board().intersect(self.view).unwrap_or(self.view)
    }

    /// The top-left of cell `(x, y)`, which may be a fraction, in pixels.
    pub fn pos(&self, x: f32, y: f32) -> Vec2 {
        self.origin + vec2(x, y) * self.cell
    }

    /// The top-left of cell `i`.
    pub fn cell_pos(&self, i: usize) -> Vec2 {
        self.pos((i % self.cols) as f32, (i / self.cols) as f32)
    }

    pub fn cell_rect(&self, i: usize) -> Rect {
        let p = self.cell_pos(i);
        Rect::new(p.x, p.y, self.cell, self.cell)
    }

    /// The cell under screen point `p`, if it's on the part of the board that shows.
    pub fn cell_at(&self, p: Vec2) -> Option<usize> {
        if !self.view.contains(p) {
            return None;
        }
        let c = (p - self.origin) / self.cell;
        if c.x < 0.0 || c.y < 0.0 {
            return None;
        }
        let (x, y) = (c.x as usize, c.y as usize);
        (x < self.cols && y < self.rows).then_some(y * self.cols + x)
    }

    /// The columns and rows that show, as `(x0, y0, x1, y1)` with the ends exclusive.
    pub fn visible(&self) -> (usize, usize, usize, usize) {
        let lo = (vec2(self.view.x, self.view.y) - self.origin) / self.cell;
        let hi = (vec2(self.view.right(), self.view.bottom()) - self.origin) / self.cell;
        let cut = |v: f32, most: usize| (v.max(0.0) as usize).min(most);
        (
            cut(lo.x.floor(), self.cols),
            cut(lo.y.floor(), self.rows),
            cut(hi.x.ceil(), self.cols),
            cut(hi.y.ceil(), self.rows),
        )
    }

    /// Moves the board by `by` pixels, as a dragging finger does.
    pub fn pan(&self, zoom: &mut Zoom, by: Vec2) {
        zoom.centre -= by / self.cell;
    }

    /// Zooms by `factor` keeping the board point under screen point `at` where it is.
    pub fn zoom_at(&self, zoom: &mut Zoom, at: Vec2, factor: f32) {
        let level = (zoom.level * factor).clamp(1.0, self.most / self.fit);
        let cell = self.fit * level;
        // The board point under `at` now, and where the middle must be to keep it there.
        let under = (at - self.origin) / self.cell;
        let middle = vec2(
            self.view.x + self.view.w / 2.0,
            self.view.y + self.view.h / 2.0,
        );
        zoom.centre = under - (at - middle) / cell;
        zoom.level = level;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Rect = Rect {
        x: 100.0,
        y: 50.0,
        w: 600.0,
        h: 400.0,
    };

    fn cam(cols: usize, rows: usize, zoom: &mut Zoom) -> Camera {
        Camera::new(VIEW, cols, rows, zoom, 64.0, 96.0)
    }

    fn close(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-2
    }

    #[test]
    fn a_fitted_board_is_whole_and_centred() {
        let mut z = Zoom::fit(30, 16);
        let c = cam(30, 16, &mut z);
        assert_eq!(c.cell, 20.0);
        let b = c.board();
        assert!(b.x >= VIEW.x && b.right() <= VIEW.right());
        assert!(close(b.center(), VIEW.center()));
        assert!(!c.pannable());
        assert_eq!(c.visible(), (0, 0, 30, 16));
    }

    #[test]
    fn a_small_board_isnt_blown_up() {
        let mut z = Zoom::fit(4, 4);
        let c = cam(4, 4, &mut z);
        assert_eq!(c.cell, 64.0);
        assert!(close(c.board().center(), VIEW.center()));
    }

    #[test]
    fn points_map_to_cells_and_back() {
        let mut z = Zoom::fit(30, 16);
        let c = cam(30, 16, &mut z);
        for i in [0, 29, 30, 245, 479] {
            let r = c.cell_rect(i);
            assert_eq!(c.cell_at(r.center()), Some(i));
            assert_eq!(c.cell_at(r.point() + vec2(0.5, 0.5)), Some(i));
        }
        // Off the board, and off the viewport.
        assert_eq!(c.cell_at(c.board().point() - vec2(1.0, 1.0)), None);
        assert_eq!(c.cell_at(vec2(0.0, 0.0)), None);
        assert_eq!(
            c.cell_at(c.board().point() + c.board().size() + vec2(1.0, 0.0)),
            None
        );
    }

    #[test]
    fn zoom_stays_within_fit_and_the_closest_allowed() {
        let mut z = Zoom {
            level: 0.2,
            centre: vec2(15.0, 8.0),
        };
        assert_eq!(cam(30, 16, &mut z).cell, 20.0);
        assert_eq!(z.level, 1.0);
        z.level = 100.0;
        assert_eq!(cam(30, 16, &mut z).cell, 96.0);
        // A board that's already large when it fits can't be zoomed at all.
        let mut z = Zoom::fit(3, 3);
        z.level = 3.0;
        let c = Camera::new(VIEW, 3, 3, &mut z, 200.0, 96.0);
        assert_eq!((c.cell, z.level), (400.0 / 3.0, 1.0));
    }

    #[test]
    fn a_zoomed_board_covers_the_viewport_however_its_panned() {
        for centre in [
            vec2(-50.0, -50.0),
            vec2(500.0, 3.0),
            vec2(15.0, 8.0),
            vec2(0.0, 99.0),
        ] {
            let mut z = Zoom { level: 3.0, centre };
            let c = cam(30, 16, &mut z);
            let b = c.board();
            assert!(c.pannable());
            assert!(
                b.x <= VIEW.x + 1e-3 && b.right() >= VIEW.right() - 1e-3,
                "{centre}"
            );
            assert!(
                b.y <= VIEW.y + 1e-3 && b.bottom() >= VIEW.bottom() - 1e-3,
                "{centre}"
            );
            assert_eq!(c.shown(), VIEW);
        }
    }

    #[test]
    fn only_the_cells_in_view_are_listed() {
        let mut z = Zoom {
            level: 3.0,
            centre: vec2(0.0, 0.0),
        };
        let c = cam(30, 16, &mut z);
        // 60 px cells in a 600 × 400 view from the top-left corner.
        assert_eq!(c.visible(), (0, 0, 10, 7));
        assert_eq!(c.cell_at(vec2(VIEW.x + 1.0, VIEW.y + 1.0)), Some(0));
    }

    #[test]
    fn panning_moves_the_board_with_the_finger() {
        let mut z = Zoom {
            level: 3.0,
            centre: vec2(15.0, 8.0),
        };
        let before = cam(30, 16, &mut z);
        before.pan(&mut z, vec2(-120.0, 60.0));
        let after = cam(30, 16, &mut z);
        assert!(close(after.origin - before.origin, vec2(-120.0, 60.0)));
        // Against an edge it stops there.
        after.pan(&mut z, vec2(99_999.0, 0.0));
        assert_eq!(cam(30, 16, &mut z).origin.x, VIEW.x);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_fingers_still() {
        let mut z = Zoom {
            level: 2.0,
            centre: vec2(12.0, 7.0),
        };
        let before = cam(30, 16, &mut z);
        let at = vec2(300.0, 200.0);
        let under = (at - before.origin) / before.cell;
        before.zoom_at(&mut z, at, 1.5);
        let after = cam(30, 16, &mut z);
        assert_eq!(after.cell, 60.0);
        assert!(close((at - after.origin) / after.cell, under));
        // Zooming all the way out fits the board again, wherever the fingers were.
        after.zoom_at(&mut z, at, 0.01);
        let out = cam(30, 16, &mut z);
        assert_eq!(out.cell, 20.0);
        assert!(close(out.board().center(), VIEW.center()));
    }

    #[test]
    fn a_comfortable_size_is_a_zoom_level() {
        let mut z = Zoom::fit(16, 30);
        let c = Camera::new(
            Rect::new(0.0, 0.0, 360.0, 600.0),
            16,
            30,
            &mut z,
            64.0,
            72.0,
        );
        assert_eq!(c.cell, 20.0);
        assert_eq!(c.level_for(34.0), 1.7);
        assert_eq!(c.level_for(10.0), 1.0);
        assert_eq!(c.level_for(999.0), 3.6);
    }

    #[test]
    fn a_board_begins_whole_unless_its_cells_are_much_too_small_to_tap() {
        let view = Rect::new(0.0, 0.0, 360.0, 640.0);
        // Beginner on a phone: 40 px cells, comfortable is 34: whole.
        let mut zoom = Zoom::fit(9, 9);
        let cam = Camera::new(view, 9, 9, &mut zoom, 60.0, 80.0);
        assert_eq!(cam.starting_level(34.0), 1.0);
        // Intermediate: 22.5 px cells, comfortable 34 is half as big again: zoomed in.
        let mut zoom = Zoom::fit(16, 16);
        let cam = Camera::new(view, 16, 16, &mut zoom, 60.0, 80.0);
        assert!((cam.starting_level(34.0) - 34.0 / 22.5).abs() < 1e-4);
        // Cells a tenth too small aren't worth losing sight of the board for.
        assert_eq!(cam.starting_level(22.5 * 1.1), 1.0);
        // Expert turned upright: 21.3 px cells (the height binds), zoomed in.
        let mut zoom = Zoom::fit(16, 30);
        let cam = Camera::new(view, 16, 30, &mut zoom, 60.0, 80.0);
        assert!(cam.starting_level(34.0) > 1.5);
    }
}
