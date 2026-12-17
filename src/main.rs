//! Firn: a no-guess Minesweeper on a frozen lake.

// Saves, themes and replays come in phase 5; what waits for them is unused until then.
#![allow(dead_code)]

mod camera;
mod core;
mod dev;
mod input;
mod layout;
mod platform;
mod render;
mod theme;

use macroquad::miniquad::conf::{LinuxBackend, Platform};
use macroquad::prelude::*;

use crate::camera::{Camera, Zoom};
use crate::core::rng::Rng;
use crate::core::{daily, Action, Cell, Difficulty, Game, Spec};
use crate::input::{Controls, Kind};
use crate::layout::{Button, CustomItem, Layout, ResultItem, TitleItem};
use crate::render::{Screen, View};

/// Barlow, under the SIL Open Font License (see assets/fonts/README.md).
const BOLD_FONT: &[u8] = include_bytes!("../assets/fonts/Barlow-SemiBold.ttf");
const REGULAR_FONT: &[u8] = include_bytes!("../assets/fonts/Barlow-Medium.ttf");

fn window_conf() -> Conf {
    let (window_width, window_height) = dev::Shot::window().unwrap_or((1100, 760));
    Conf {
        window_title: "Firn".to_owned(),
        window_width,
        window_height,
        high_dpi: true,
        sample_count: 4,
        window_resizable: true,
        platform: Platform {
            linux_backend: LinuxBackend::X11WithWaylandFallback,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Seconds since 1970.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn time_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x5eed)
}

/// What the player has switched on and off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Settings {
    muted: bool,
    music: bool,
    reduced_motion: bool,
    vibrate: bool,
    /// Question marks as a third mark after a flag.
    questions: bool,
}

/// Everything that lasts from frame to frame.
struct App {
    game: Game,
    screen: Screen,
    settings: Settings,
    touch: bool,
    zoom: Zoom,
    /// A board just begun: its zoom is still to be set for the screen it's on.
    fresh: bool,
    /// The keyboard's cursor, and whether the keyboard was the last thing used.
    cursor: Option<usize>,
    keyboard: bool,
    /// The results card is put aside.
    looking: bool,
    /// The Sweep / Mark switch is on Mark.
    marking: bool,
    title_time: f32,
    /// The difficulty Enter starts.
    last: Difficulty,
    custom: Spec,
    /// The seed for the next board, if one is waiting: the first board's, from `MINES_SEED`.
    seed: Option<u64>,
    /// The day the daily board on screen is for.
    day: u64,
    /// A custom-screen button being held, and for how long, so it repeats.
    held: Option<(CustomItem, f32)>,
}

impl App {
    fn new(touch: bool) -> Self {
        let custom = Spec::custom(12, 12, 24);
        Self {
            game: Game::new(
                Difficulty::Beginner,
                Difficulty::Beginner.spec(custom, false),
                0,
            ),
            screen: Screen::Title,
            settings: Settings {
                muted: false,
                music: true,
                reduced_motion: platform::reduced_motion_default(),
                vibrate: true,
                questions: false,
            },
            touch,
            zoom: Zoom::fit(9, 9),
            fresh: true,
            cursor: None,
            keyboard: false,
            looking: false,
            marking: false,
            title_time: 0.0,
            last: Difficulty::Beginner,
            custom,
            seed: dev::Shot::seed(),
            day: daily::day_of(now()),
            held: None,
        }
    }

    /// Begins a board of `difficulty`, shaped for the screen as it is now.
    fn start(&mut self, difficulty: Difficulty, tall: bool) {
        let spec = difficulty.spec(self.custom, tall);
        self.day = daily::day_of(now());
        let seed = match difficulty {
            Difficulty::Daily => daily::seed(self.day),
            _ => self.seed.take().unwrap_or_else(time_seed),
        };
        self.game = Game::new(difficulty, spec, seed);
        self.zoom = Zoom::fit(spec.width, spec.height);
        self.fresh = true;
        self.cursor = None;
        self.looking = false;
        self.marking = false;
        self.last = difficulty;
        self.screen = Screen::Play;
    }

    /// Another board of the same kind, its seed following from this one's, so a session
    /// replays from its first seed.
    fn again(&mut self, tall: bool) {
        self.seed = Some(Rng::new(self.game.seed).next_u64());
        self.start(self.game.difficulty, tall);
    }

    fn leave_for_title(&mut self) {
        self.screen = Screen::Title;
        self.title_time = 0.0;
        self.held = None;
    }

    /// Where the board sits this frame.
    fn camera(&mut self, l: &Layout) -> Camera {
        let b = l.unit * 0.6;
        let view = Rect::new(
            l.lake.x + b,
            l.lake.y + b,
            l.lake.w - 2.0 * b,
            l.lake.h - 2.0 * b,
        );
        let (cols, rows) = (self.game.spec.width, self.game.spec.height);
        let place = |zoom: &mut Zoom| {
            Camera::new(view, cols, rows, zoom, l.largest_cell(), l.closest_cell())
        };
        let mut cam = place(&mut self.zoom);
        if std::mem::take(&mut self.fresh) && self.touch {
            // On a phone, start close enough to tap surely, over where the board begins.
            self.zoom.level = cam.level_for(l.comfortable_cell());
            if let Some(i) = self.game.start() {
                self.zoom.centre = vec2((i % cols) as f32 + 0.5, (i / cols) as f32 + 0.5);
            }
            cam = place(&mut self.zoom);
        }
        cam
    }

    /// Changes the custom board by one step of `item`.
    fn adjust_custom(&mut self, item: CustomItem) {
        let (mut w, mut h, mut m) = (self.custom.width, self.custom.height, self.custom.mines);
        let step = |v: &mut usize, more: bool| {
            *v = if more { *v + 1 } else { v.saturating_sub(1) };
        };
        match item {
            CustomItem::Less(0) | CustomItem::More(0) => step(&mut w, item == CustomItem::More(0)),
            CustomItem::Less(1) | CustomItem::More(1) => step(&mut h, item == CustomItem::More(1)),
            CustomItem::Less(_) => step(&mut m, false),
            CustomItem::More(_) => step(&mut m, true),
            _ => {}
        }
        self.custom = Spec::custom(w, h, m);
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let renderer = render::Renderer::new(render::Fonts {
        bold: load_ttf_font_from_bytes(BOLD_FONT).ok(),
        regular: load_ttf_font_from_bytes(REGULAR_FONT).ok(),
    });
    let touch = platform::is_touch_device();
    let mut app = App::new(touch);
    let mut shot = dev::Shot::from_env();
    let mut controls = Controls::new();
    // MINES_REDUCED_MOTION=1 or 0 overrides the setting for this run.
    if let Some(v) = std::env::var_os("MINES_REDUCED_MOTION") {
        app.settings.reduced_motion = v != "0";
    }
    let mut first_frame = true;

    // Let us save when the window is closed.
    prevent_quit();

    loop {
        let dt = get_frame_time().min(0.05);
        let l = Layout::new(
            screen_width(),
            screen_height(),
            touch,
            platform::touch_px_per_dp(),
        );
        if std::mem::take(&mut first_frame) {
            // The window's size is known now, so a board asked for at the start can be shaped.
            let wanted = dev::Shot::difficulty();
            if wanted.is_some() || shot.as_ref().is_some_and(|s| s.plays()) {
                app.start(wanted.unwrap_or(Difficulty::Beginner), l.tall);
            }
            if dev::Shot::menu().as_deref() == Some("custom") {
                app.screen = Screen::Custom;
            }
        }
        controls.poll(dt);
        let mut keys = controls.keys();
        // Android's Back leaves from the title screen; elsewhere it does what Esc does.
        let back_out = app.screen == Screen::Title && keys.back && platform::leave();
        keys.pause |= keys.back;
        if keys.quit || is_quit_requested() || back_out {
            break;
        }
        let cam = app.camera(&l);
        let pointer = controls.pointer().clone();

        match app.screen {
            Screen::Title => {
                app.title_time += dt;
                let tapped = |item: TitleItem| {
                    l.title_buttons()
                        .iter()
                        .any(|&(i, r)| i == item && controls.tapped_in(r))
                };
                let chosen = [
                    (TitleItem::Beginner, Difficulty::Beginner),
                    (TitleItem::Intermediate, Difficulty::Intermediate),
                    (TitleItem::Expert, Difficulty::Expert),
                    (TitleItem::Custom, Difficulty::Custom),
                    (TitleItem::Daily, Difficulty::Daily),
                ]
                .into_iter()
                .enumerate()
                .find(|&(n, (item, _))| tapped(item) || keys.digit == Some(n))
                .map(|(_, (_, d))| d)
                .or(keys.daily.then_some(Difficulty::Daily))
                .or(keys.confirm.then_some(app.last));
                match chosen {
                    Some(Difficulty::Custom) => {
                        app.screen = Screen::Custom;
                        app.last = Difficulty::Custom;
                    }
                    Some(d) => app.start(d, l.tall),
                    None => {}
                }
            }
            Screen::Custom => {
                let buttons = l.custom_buttons();
                let tapped = |item: CustomItem| {
                    buttons
                        .iter()
                        .any(|&(i, r)| i == item && controls.tapped_in(r))
                };
                if keys.pause || tapped(CustomItem::Back) {
                    app.leave_for_title();
                } else if keys.confirm || tapped(CustomItem::Play) {
                    app.start(Difficulty::Custom, l.tall);
                } else {
                    // A stepper held down repeats, like a held key.
                    let holding = buttons
                        .iter()
                        .find(|(i, r)| {
                            matches!(i, CustomItem::Less(_) | CustomItem::More(_))
                                && controls.pressing_in(*r)
                        })
                        .map(|b| b.0);
                    let before = app.held.filter(|h| Some(h.0) == holding).map(|h| h.1);
                    app.held = holding.map(|item| (item, before.unwrap_or(0.0) + dt));
                    if let Some(item) = holding {
                        let n = input::repeats(before.unwrap_or(0.0), dt, before.is_none());
                        for _ in 0..n {
                            app.adjust_custom(item);
                        }
                    }
                }
            }
            Screen::Play => play(&mut app, &controls, &keys, &l, &cam, dt),
        }

        // Settings, from keys anywhere or the pause screen's buttons.
        let paused = app.screen == Screen::Play && app.game.is_paused();
        let switched = |b: Button| {
            paused
                && l.pause_buttons(touch)
                    .iter()
                    .any(|&(x, r)| x == b && controls.tapped_in(r))
        };
        if keys.mute || switched(Button::Sound) {
            app.settings.muted = !app.settings.muted;
        }
        if keys.music || switched(Button::Music) {
            app.settings.music = !app.settings.music;
        }
        if keys.motion || switched(Button::Motion) {
            app.settings.reduced_motion = !app.settings.reduced_motion;
        }
        if switched(Button::Vibrate) {
            app.settings.vibrate = !app.settings.vibrate;
        }
        if switched(Button::Questions) {
            app.settings.questions = !app.settings.questions;
        }

        app.game.take_events();
        if let Some(s) = shot.as_mut() {
            s.play(&mut app.game);
        }

        // The board may have changed this frame (a new one, a zoom): place it again to draw.
        let cam = app.camera(&l);
        let live = app.screen == Screen::Play && !app.game.is_paused();
        let view = View {
            screen: app.screen,
            title_time: app.title_time,
            muted: app.settings.muted,
            music: app.settings.music,
            reduced: app.settings.reduced_motion,
            vibrate: app.settings.vibrate,
            questions: app.settings.questions,
            touch,
            marking: app.marking,
            cursor: app.cursor.filter(|_| app.keyboard && live),
            hover: pointer
                .hover
                .filter(|_| !app.keyboard && !touch && live)
                .and_then(|p| cam.cell_at(p)),
            pressed: pointer
                .pressing
                .filter(|_| live)
                .and_then(|p| cam.cell_at(p)),
            looking: app.looking,
            last: app.last,
            custom: app.custom,
            today: if app.screen == Screen::Play {
                app.day
            } else {
                daily::day_of(now())
            },
            pressing: pointer.pressing,
        };
        theme::set(theme::THEMES[0].palette);
        renderer.draw(&app.game, &l, &cam, &view);
        if shot.as_mut().is_some_and(|s| s.after_frame()) {
            break;
        }
        next_frame().await;
    }
}

/// One frame of a game under way: the pointer and the keys on the lake, the pause screen and
/// the results.
fn play(app: &mut App, controls: &Controls, keys: &input::Keys, l: &Layout, cam: &Camera, dt: f32) {
    let pointer = controls.pointer();
    let (cols, rows) = (cam.cols, cam.rows);
    let questions = app.settings.questions;

    if app.game.is_paused() {
        let tapped = |b: Button| {
            l.pause_buttons(app.touch)
                .iter()
                .any(|&(x, r)| x == b && controls.tapped_in(r))
        };
        if keys.pause || tapped(Button::Resume) || controls.tapped_in(l.pause) {
            app.game.apply(Action::TogglePause);
        } else if keys.restart || tapped(Button::Restart) {
            app.again(l.tall);
        } else if tapped(Button::Title) {
            app.leave_for_title();
        }
        return;
    }

    // Looking over the lake: drag it, zoom it, with or without a game going.
    if let Some((at, factor)) = pointer.zoom {
        cam.zoom_at(&mut app.zoom, at, factor);
    }
    if keys.zoom != 0 {
        cam.zoom_at(&mut app.zoom, cam.view.center(), 1.25f32.powi(keys.zoom));
    }
    if keys.zoom_fit {
        app.zoom = Zoom::fit(cols, rows);
    }
    if cam.pannable() && pointer.drag != Vec2::ZERO {
        cam.pan(&mut app.zoom, pointer.drag);
    }
    if pointer.hover.is_some() && pointer.drag == Vec2::ZERO && mouse_delta_position() != Vec2::ZERO
    {
        app.keyboard = false;
    }

    if let Some(t) = app.game.over_for() {
        if app.looking {
            // Any click that wasn't a drag, or a key, brings the card back.
            let back = pointer
                .taps
                .iter()
                .any(|t| t.kind == Kind::Primary && !t.dragged);
            if back || keys.confirm || keys.pause {
                app.looking = false;
            }
        } else {
            let shown = t >= render::RESULTS_DELAY || app.settings.reduced_motion;
            let tapped = |item: ResultItem| {
                shown
                    && l.results_buttons()
                        .iter()
                        .any(|&(i, r)| i == item && controls.tapped_in(r))
            };
            if keys.restart || keys.confirm || tapped(ResultItem::Again) {
                app.again(l.tall);
            } else if keys.pause || tapped(ResultItem::Title) {
                app.leave_for_title();
            } else if tapped(ResultItem::Look) {
                app.looking = true;
            }
        }
        app.game.update(dt);
        return;
    }

    if keys.pause || controls.tapped_in(l.pause) {
        app.game.apply(Action::TogglePause);
        return;
    }
    if keys.restart {
        app.again(l.tall);
        return;
    }
    if let Some([sweep, mark]) = l.mode_halves() {
        if controls.tapped_in(sweep) {
            app.marking = false;
        } else if controls.tapped_in(mark) {
            app.marking = true;
        }
    }

    // The pointer on the lake.
    for tap in &pointer.taps {
        let (Some(a), Some(b)) = (cam.cell_at(tap.down), cam.cell_at(tap.up)) else {
            continue;
        };
        // Let go on another cell, or after dragging the lake about: never mind.
        if a != b || (tap.dragged && cam.pannable()) {
            continue;
        }
        let open = app.game.cell(a) == Cell::Open;
        let mark = Action::Mark { cell: a, questions };
        match tap.kind {
            // With the switch on Mark a tap marks, but a number still sweeps round itself.
            Kind::Primary if app.marking && !open => app.game.apply(mark),
            Kind::Primary => app.game.apply(Action::Sweep(a)),
            Kind::Secondary => app.game.apply(mark),
            Kind::Middle if open => app.game.apply(Action::Sweep(a)),
            Kind::Middle => {}
        }
    }

    // The keyboard on the lake.
    if keys.step != (0, 0) {
        let from = app
            .cursor
            .or(app.game.start())
            .unwrap_or((rows / 2) * cols + cols / 2);
        let x = (from % cols) as i32 + if app.cursor.is_some() { keys.step.0 } else { 0 };
        let y = (from / cols) as i32 + if app.cursor.is_some() { keys.step.1 } else { 0 };
        let (x, y) = (
            x.clamp(0, cols as i32 - 1) as usize,
            y.clamp(0, rows as i32 - 1) as usize,
        );
        app.cursor = Some(y * cols + x);
        app.keyboard = true;
        // Keep the cursor in sight when the lake is zoomed in.
        let r = cam.cell_rect(y * cols + x);
        if cam.pannable()
            && !(cam.view.contains(r.point()) && cam.view.contains(r.point() + r.size()))
        {
            app.zoom.centre = vec2(x as f32 + 0.5, y as f32 + 0.5);
        }
    }
    let target = if app.keyboard {
        app.cursor
    } else {
        pointer.hover.and_then(|p| cam.cell_at(p))
    };
    if let Some(i) = target {
        if keys.confirm && app.keyboard {
            app.game.apply(Action::Sweep(i));
        }
        if keys.mark {
            app.game.apply(Action::Mark { cell: i, questions });
        }
    }
    app.game.update(dt);
}
