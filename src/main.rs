//! Firn: a no-guess Minesweeper on a frozen lake.

mod audio;
mod camera;
mod core;
mod dev;
mod fx;
mod haptics;
mod input;
mod layout;
mod music;
mod platform;
mod progress;
mod race;
mod records;
mod render;
mod save;
mod synth;
mod theme;

use macroquad::miniquad::conf::{LinuxBackend, Platform};
use macroquad::prelude::*;

use crate::camera::{Camera, Zoom};
use crate::core::code::{Code, Fault};
use crate::core::game::Move;
use crate::core::{code, daily, Action, Cell, Difficulty, Game, Phase};
use crate::input::{Controls, Kind};
use crate::layout::{Button, CodeItem, CustomItem, Layout, ResultItem, StatsTab, TitleItem};
use crate::progress::{Keeper, News, Replay};
use crate::race::Race;
use crate::records::Offer;
use crate::render::{Screen, View};
use crate::save::Save;
use crate::synth::Sfx;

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
        sample_count: platform::sample_count(),
        window_resizable: true,
        platform: Platform {
            linux_backend: LinuxBackend::X11WithWaylandFallback,
            // What linux/firn.desktop names, so the desktop gives the window its icon.
            linux_wm_class: "firn",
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
        .map(|d| core::rng::Rng::new(d.as_nanos() as u64).next_u64())
        .unwrap_or(0x5eed)
}

/// Where the newest version is to be had.
const RELEASES: &str = "https://github.com/5ee5/firn/releases/latest";

/// How long "Copied" shows, in seconds.
const COPIED_FOR: f32 = 2.0;

/// A kept game being played back.
struct Playback {
    moves: Vec<Move>,
    next: usize,
    /// Seconds until the next move, or after the last, until it's over.
    wait: f32,
    /// Seconds between moves.
    pace: f32,
    /// How long the game really took, for the clock.
    time: f32,
}

impl Playback {
    /// A long game is hurried, so watching never takes more than a quarter of a minute or so.
    fn new(r: &Replay) -> Self {
        Self {
            moves: r.moves.clone(),
            next: 0,
            wait: 0.6,
            pace: (14.0 / r.moves.len().max(1) as f32).clamp(0.04, 0.4),
            time: r.time,
        }
    }
}

/// Everything that lasts from frame to frame.
struct App {
    game: Game,
    screen: Screen,
    save: Save,
    keeper: Keeper,
    fx: fx::Fx,
    audio: audio::Audio,
    haptics: haptics::Haptics,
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
    stats_tab: StatsTab,
    /// How many months back the calendar on its Daily tab is turned.
    months_back: u32,
    /// The seed for the next board, if one is waiting: the first board's, from `FIRN_SEED`.
    seed: Option<u64>,
    /// The code typed on the code screen, and whether Play was pressed on a wrong one.
    code: String,
    refused: bool,
    /// The last press of Updates found no browser.
    no_browser: bool,
    /// Seconds left of saying that the board's code was copied.
    copied: f32,
    /// The old app's records, for the stats page to bring over, and how long until it's time
    /// to look for them again.
    offer: Offer,
    offer_in: f32,
    /// How many games the old app gave this time, until the stats page has been opened.
    brought: u32,
    /// The day the daily board on screen is for.
    day: u64,
    /// A custom-screen button being held, and for how long, so it repeats.
    held: Option<(CustomItem, f32)>,
    /// Whether the game on screen has been counted, and what it changed.
    counted: bool,
    news: Option<News>,
    watching: Option<Playback>,
    /// The best game of this kind as it was when this one began, to race.
    rival: Option<Race>,
    /// Sounds to play in a moment: the good news comes with the results card.
    later: Vec<(f32, Sfx)>,
}

impl App {
    fn new(touch: bool, save: Save, keeper: Keeper, audio: audio::Audio) -> Self {
        let spec = Difficulty::Beginner.spec(save.custom, false);
        let theme = dev::Shot::theme().unwrap_or(keeper.progress.theme);
        Self {
            game: Game::new(Difficulty::Beginner, spec, 0),
            screen: Screen::Title,
            fx: fx::Fx::new(save.reduced_motion, theme),
            haptics: haptics::Haptics::new(save.vibrate),
            save,
            keeper,
            audio,
            touch,
            zoom: Zoom::fit(9, 9),
            fresh: true,
            cursor: None,
            keyboard: false,
            looking: false,
            marking: false,
            title_time: 0.0,
            stats_tab: StatsTab::Lakes,
            months_back: 0,
            seed: dev::Shot::seed(),
            code: String::new(),
            refused: false,
            no_browser: false,
            copied: 0.0,
            offer: Offer::Nothing,
            offer_in: 0.0,
            brought: 0,
            day: daily::day_of(now()),
            held: None,
            counted: false,
            news: None,
            watching: None,
            rival: None,
            later: Vec::new(),
        }
    }

    fn store(&self) {
        // Failing to save isn't fatal to the game.
        let _ = self.save.store();
    }

    /// Moves a zoomed-in lake so that `cell` is in the middle, if it can't be seen whole.
    fn bring_into_sight(&mut self, cell: usize, cam: &Camera) {
        let r = cam.cell_rect(cell);
        let seen = |p: Vec2| cam.view.contains(p);
        if cam.pannable() && !(seen(r.point()) && seen(r.point() + r.size())) {
            let cols = self.game.spec.width;
            self.zoom.centre = vec2((cell % cols) as f32 + 0.5, (cell / cols) as f32 + 0.5);
        }
    }

    /// Counts the game on screen, once: when it ends, or when it's left unfinished.
    fn count(&mut self) {
        if self.counted || self.watching.is_some() {
            return;
        }
        self.counted = true;
        // Over or given up, it's no longer a game to come back to.
        self.keeper.forget();
        self.news = self.keeper.finish(&self.game, self.fx.theme(), now());
        if let Some(news) = &self.news {
            if news.best {
                self.later.push((render::RESULTS_DELAY, Sfx::Best));
            }
            if !news.unlocked.is_empty() {
                self.later.push((render::RESULTS_DELAY + 0.9, Sfx::Unlock));
            }
        }
    }

    /// Puts `game` on screen.
    fn show(&mut self, game: Game) {
        // Whatever was being played is over, finished or not.
        self.count();
        self.zoom = Zoom::fit(game.spec.width, game.spec.height);
        self.fx.reset(game.mines_left());
        let rival = self.keeper.replay(game.difficulty, self.day);
        self.rival = rival.map(Race::against);
        self.game = game;
        self.fresh = true;
        self.cursor = None;
        self.looking = false;
        self.copied = 0.0;
        self.marking = false;
        self.counted = false;
        self.news = None;
        self.watching = None;
        self.later.clear();
        self.screen = Screen::Play;
    }

    /// Picks up the game left part way when the app was last closed, paused where it stood.
    fn pick_up(&mut self) {
        let Some(kept) = self.keeper.kept() else {
            return;
        };
        let Some(game) = kept.game() else {
            self.keeper.forget();
            return;
        };
        if game.difficulty == Difficulty::Daily && kept.day != daily::day_of(now()) {
            // Another day's daily lake can't be finished today: it was given up.
            self.keeper.forget();
            self.keeper.finish(&game, self.fx.theme(), now());
            return;
        }
        self.day = kept.day;
        self.show(game);
        // Showing a board lets go of the one before; this is still the one to come back to.
        self.keeper.keep(&self.game, self.day);
    }

    /// Begins a board of `difficulty`, shaped for the screen as it is now.
    fn start(&mut self, difficulty: Difficulty, tall: bool) {
        let spec = difficulty.spec(self.save.custom, tall);
        self.day = daily::day_of(now());
        let seed = match difficulty {
            Difficulty::Daily => daily::seed(self.day),
            _ => code::short_seed(self.seed.take().unwrap_or_else(time_seed)),
        };
        self.show(Game::new(difficulty, spec, seed));
        self.play_next(difficulty);
    }

    /// Makes `difficulty` the one Enter starts from the title.
    fn play_next(&mut self, difficulty: Difficulty) {
        if self.save.difficulty != difficulty {
            self.save.difficulty = difficulty;
            self.store();
        }
    }

    /// Another board of the same kind, its seed following from this one's, so a session
    /// replays from its first seed.
    fn again(&mut self, tall: bool) {
        self.seed = Some(self.game.next_seed());
        let (difficulty, spec) = (self.game.difficulty, self.game.spec);
        if difficulty == Difficulty::Custom && spec != self.save.custom {
            // A custom board from a code: the next is the same size, and the player's own
            // stays as they set it.
            let seed = code::short_seed(self.game.next_seed());
            self.seed = None;
            self.show(Game::new(difficulty, spec, seed));
            return;
        }
        self.start(difficulty, tall);
    }

    /// Changes what's typed on the code screen.
    fn type_code(&mut self, text: &str) {
        self.code = code::tidy(text);
        self.refused = false;
        self.audio.play(Sfx::Tick, 0.5);
    }

    /// The code typed, if it's one that can be played today.
    fn read_code(&self, today: u64) -> Result<Code, Fault> {
        let code = Code::read(&self.code)?;
        if code.day.is_some_and(|d| d > today) {
            return Err(Fault::Early);
        }
        Ok(code)
    }

    /// Begins the board the code typed is for, or says what's wrong with it.
    fn play_code(&mut self, tall: bool) {
        let today = daily::day_of(now());
        match self.read_code(today) {
            // Today's daily lake is just that, from a code or not.
            Ok(code) if code.day == Some(today) => {
                self.audio.play(Sfx::Button, 0.6);
                self.start(Difficulty::Daily, tall);
            }
            Ok(code) => {
                self.audio.play(Sfx::Button, 0.6);
                self.day = today;
                self.show(code.board(tall));
            }
            Err(_) => {
                self.refused = true;
                self.audio.play(Sfx::Refuse, 0.6);
            }
        }
    }

    /// Copies the code of the board on screen.
    fn copy_code(&mut self) {
        let copied = Code::of(&self.game).is_some_and(|c| platform::copy(&c.to_string()));
        if copied {
            self.copied = COPIED_FOR;
            self.audio.play(Sfx::Button, 0.6);
        } else {
            self.audio.play(Sfx::Refuse, 0.6);
        }
    }

    /// Looks now and then whether the old app's records are on the clipboard, until they've
    /// been brought over: they may be copied while the stats page is up behind that app.
    fn look_for_records(&mut self, dt: f32) {
        self.offer_in -= dt;
        if self.offer_in > 0.0 || self.keeper.progress.brought_in {
            return;
        }
        self.offer_in = 1.0;
        self.offer = match (platform::records_waiting(), self.offer) {
            (false, _) => Offer::Nothing,
            (true, Offer::Nothing) => Offer::Waiting,
            // What came of the last press stays to be read.
            (true, was) => was,
        };
    }

    /// Adds the records on the clipboard to these.
    fn bring_records(&mut self) {
        let text = platform::paste().unwrap_or_default();
        self.offer = match self.keeper.bring_in(&text) {
            Ok(games) => {
                self.fx.set_theme(self.keeper.progress.theme);
                self.audio.play(Sfx::Button, 0.6);
                Offer::Done(games)
            }
            Err(_) => {
                self.audio.play(Sfx::Refuse, 0.6);
                Offer::Failed
            }
        };
    }

    /// Plays back the best game of kind `d`, if one is kept.
    fn watch(&mut self, d: Difficulty) {
        let Some(replay) = self.keeper.replay(d, daily::day_of(now())).cloned() else {
            return;
        };
        self.show(replay.game());
        self.watching = Some(Playback::new(&replay));
        // It was counted when it was played.
        self.counted = true;
    }

    fn go(&mut self, screen: Screen) {
        self.count();
        self.watching = None;
        self.screen = screen;
        self.months_back = 0;
        self.offer = Offer::Nothing;
        self.offer_in = 0.0;
        if screen == Screen::Stats {
            // The old app may have been updated while this one was open.
            let now = self.keeper.fetch_old();
            if now > 0 {
                self.fx.set_theme(self.keeper.progress.theme);
            }
            let games = now + std::mem::take(&mut self.brought);
            if games > 0 {
                self.offer = Offer::Done(games);
            }
        }
        self.title_time = 0.0;
        self.held = None;
        self.audio.play(Sfx::Button, 0.6);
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
        // A game being watched is shown whole.
        if std::mem::take(&mut self.fresh) && self.touch && self.watching.is_none() {
            // On a phone, start close enough to tap surely, over where the board begins.
            self.zoom.level = cam.starting_level(l.comfortable_cell());
            if let Some(i) = self.game.start() {
                self.zoom.centre = vec2((i % cols) as f32 + 0.5, (i / cols) as f32 + 0.5);
            }
            cam = place(&mut self.zoom);
        }
        cam
    }

    /// Changes the custom board by one step of `item`.
    fn adjust_custom(&mut self, item: CustomItem) {
        let c = self.save.custom;
        let (mut w, mut h, mut m) = (c.width, c.height, c.mines);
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
        let next = core::Spec::custom(w, h, m);
        if next != c {
            self.save.custom = next;
            self.audio.play(Sfx::Tick, 0.5);
        }
    }

    /// Chooses theme `i`, if it's unlocked.
    fn choose_theme(&mut self, i: usize) {
        if self.keeper.progress.unlocked(i) {
            self.keeper.set_theme(i);
            self.fx.set_theme(i);
            self.audio.play(Sfx::Mark, 0.7);
        } else {
            self.audio.play(Sfx::Refuse, 0.6);
        }
    }

    /// One frame of a kept game playing back. Returns false when it's done with.
    fn play_back(&mut self, dt: f32, leave: bool) -> bool {
        let Some(p) = self.watching.as_mut() else {
            return false;
        };
        p.wait -= dt;
        if leave || (p.next >= p.moves.len() && p.wait <= 0.0) {
            return false;
        }
        while p.wait <= 0.0 && p.next < p.moves.len() {
            self.game.play(p.moves[p.next]);
            p.next += 1;
            // The lake is left to be looked at for a while after the last move.
            p.wait += if p.next == p.moves.len() { 3.0 } else { p.pace };
        }
        // The clock shows how far through the real game this is.
        self.game.time = p.time * p.next as f32 / p.moves.len().max(1) as f32;
        true
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut renderer = render::Renderer::new(render::Fonts {
        bold: load_ttf_font_from_bytes(BOLD_FONT).ok(),
        regular: load_ttf_font_from_bytes(REGULAR_FONT).ok(),
    });
    let touch = platform::is_touch_device();
    platform::move_in();
    let mut save = Save::load(Save::new(platform::reduced_motion_default()));
    // FIRN_REDUCED_MOTION=1 or 0 overrides the setting for this run.
    if let Some(v) = std::env::var_os("FIRN_REDUCED_MOTION") {
        save.reduced_motion = v != "0";
    }
    let mut keeper = Keeper::load();
    let brought = keeper.fetch_old();
    // Making the effects takes a moment, longer on a phone: show the sky meanwhile, not black.
    let sky = theme::THEMES[keeper.progress.theme.min(theme::THEMES.len() - 1)]
        .palette
        .sky;
    for _ in 0..2 {
        clear_background(sky);
        next_frame().await;
    }
    let audio = audio::Audio::load(save.muted, save.music).await;
    let mut app = App::new(touch, save, keeper, audio);
    app.brought = brought;
    let mut shot = dev::Shot::from_env();
    // The dev hooks start from a clean slate; otherwise a game left part way comes back.
    let hooked = shot.is_some() || dev::Shot::difficulty().is_some() || dev::Shot::menu().is_some();
    if !hooked {
        app.pick_up();
    }
    let mut controls = Controls::new();
    let mut first_frame = true;

    // Let us save when the window is closed.
    prevent_quit();

    loop {
        // A screenshot's frames are each a sixtieth of a second, however fast they really go by,
        // so a shot taken so many frames in always shows the same moment.
        //
        // Motion never takes a bigger step than a twentieth of a second, so a slow frame
        // doesn't make things jump. The game's clock keeps real time all the same (up to a
        // second a frame): a slow phone mustn't mean a flattering time.
        let (dt, tick) = if shot.is_some() {
            (1.0 / 60.0, 1.0 / 60.0)
        } else {
            (get_frame_time().min(0.05), get_frame_time().min(1.0))
        };
        let l = Layout::new(
            screen_width(),
            screen_height(),
            touch,
            platform::touch_px_per_dp(),
        )
        .left_handed(app.save.left_handed);
        if std::mem::take(&mut first_frame) {
            // The window's size is known now, so a board asked for at the start can be shaped.
            let wanted = dev::Shot::difficulty();
            if wanted.is_some() || shot.as_ref().is_some_and(|s| s.plays()) {
                app.start(wanted.unwrap_or(Difficulty::Beginner), l.tall);
            }
            match dev::Shot::menu().as_deref() {
                Some("custom") => app.screen = Screen::Custom,
                Some("code") => {
                    app.screen = Screen::Code;
                    app.code = code::tidy(&dev::Shot::code().unwrap_or_default());
                }
                Some("themes") => app.screen = Screen::Themes,
                Some(m) if m.starts_with("stats") => {
                    app.screen = Screen::Stats;
                    app.stats_tab = match m {
                        "stats-hard" => StatsTab::Hard,
                        "stats-daily" => StatsTab::Daily,
                        _ => StatsTab::Lakes,
                    };
                }
                Some("gallery") => app.screen = Screen::Gallery,
                _ => {}
            }
        }
        // A finger resting on the lake marks; anywhere else it's just a button held down.
        let on_lake = app.screen == Screen::Play
            && app.watching.is_none()
            && !app.game.is_paused()
            && !app.game.is_over();
        controls.poll(dt, on_lake);
        if controls.went_away() {
            if on_lake && app.game.phase != Phase::Ready {
                // Switched away from mid-game: the clock stops.
                app.game.apply(Action::TogglePause);
            }
            app.store();
        }
        let typed = controls.typed(dt);
        let mut keys = if app.screen == Screen::Code {
            // Letters are letters here, not shortcuts.
            input::Keys::default()
        } else {
            controls.keys()
        };
        // Android's Back leaves from the title screen; elsewhere it does what Esc does.
        let back_out = app.screen == Screen::Title && keys.back && platform::leave();
        keys.pause |= keys.back;
        if keys.quit || is_quit_requested() || back_out {
            break;
        }
        let cam = app.camera(&l);
        let pointer = controls.pointer().clone();
        let today = daily::day_of(now());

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
                    (TitleItem::HardIntermediate, Difficulty::HardIntermediate),
                    (TitleItem::HardExpert, Difficulty::HardExpert),
                    (TitleItem::Daily, Difficulty::Daily),
                ]
                .into_iter()
                .enumerate()
                .find(|&(n, (item, _))| tapped(item) || (n < 6 && keys.digit == Some(n)))
                .map(|(_, (_, d))| d)
                .or(keys.daily.then_some(Difficulty::Daily))
                .or(keys.confirm.then_some(app.save.difficulty));
                match chosen {
                    Some(Difficulty::Custom) => app.go(Screen::Custom),
                    Some(d) => {
                        app.audio.play(Sfx::Button, 0.6);
                        app.start(d, l.tall);
                    }
                    None if tapped(TitleItem::Code) || keys.code => {
                        app.code.clear();
                        app.refused = false;
                        app.go(Screen::Code);
                    }
                    None if tapped(TitleItem::Gallery) || keys.gallery => app.go(Screen::Gallery),
                    None if tapped(TitleItem::Themes) || keys.themes => app.go(Screen::Themes),
                    None if tapped(TitleItem::Stats) || keys.stats => app.go(Screen::Stats),
                    None if controls.tapped_in(l.updates()) || keys.updates => {
                        app.no_browser = !platform::open_page(RELEASES);
                        let sfx = [Sfx::Button, Sfx::Refuse][usize::from(app.no_browser)];
                        app.audio.play(sfx, 0.6);
                    }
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
                    app.store();
                    app.go(Screen::Title);
                } else if keys.confirm || tapped(CustomItem::Play) {
                    app.audio.play(Sfx::Button, 0.6);
                    app.start(Difficulty::Custom, l.tall);
                    app.store();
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
            Screen::Code => {
                let tapped = l
                    .code_buttons()
                    .into_iter()
                    .find(|&(_, r)| controls.tapped_in(r))
                    .map(|b| b.0);
                let erase = typed.erase.max(i32::from(tapped == Some(CodeItem::Erase)));
                let mut text = app.code.clone() + &typed.text;
                if let Some(CodeItem::Key(c)) = tapped {
                    text.push(c);
                }
                for _ in 0..erase {
                    text.pop();
                }
                if typed.paste || tapped == Some(CodeItem::Paste) {
                    text = platform::paste().unwrap_or(text);
                }
                if text != app.code {
                    app.type_code(&text);
                }
                if typed.leave || tapped == Some(CodeItem::Back) {
                    app.go(Screen::Title);
                } else if typed.enter || tapped == Some(CodeItem::Play) {
                    app.play_code(l.tall);
                }
            }
            Screen::Themes | Screen::Stats | Screen::Gallery => {
                if app.screen == Screen::Stats {
                    app.look_for_records(dt);
                }
                let (left, bring) = l.stats_foot();
                // Back moves over to make room for the old app's records.
                let back = match app.offer {
                    Offer::Nothing => l.page_back(),
                    _ => left,
                };
                if (app.offer != Offer::Nothing && !app.keeper.progress.brought_in)
                    && controls.tapped_in(bring)
                {
                    app.bring_records();
                } else if keys.pause || controls.tapped_in(back) {
                    app.go(Screen::Title);
                } else if app.screen == Screen::Themes {
                    let tapped = l.theme_tiles().iter().position(|&r| controls.tapped_in(r));
                    if let Some(i) = tapped.or(keys.digit) {
                        app.choose_theme(i);
                    }
                } else if app.screen == Screen::Stats {
                    let tapped = l.stats_tabs().iter().position(|&r| controls.tapped_in(r));
                    let tab = tapped
                        .map(|i| StatsTab::ALL[i])
                        .unwrap_or(app.stats_tab.step(keys.step.0));
                    let wanted = app
                        .stats_tab
                        .kinds()
                        .iter()
                        .zip(l.stats_rows())
                        .find(|(_, (_, watch))| controls.tapped_in(*watch))
                        .map(|(&d, _)| d);
                    if app.stats_tab == StatsTab::Daily {
                        let c = l.calendar();
                        let most = app.keeper.progress.months_back(today);
                        let to = if controls.tapped_in(c.earlier) {
                            (app.months_back + 1).min(most)
                        } else if controls.tapped_in(c.later) {
                            app.months_back.saturating_sub(1)
                        } else {
                            // Up and down turn it too.
                            let to = i64::from(app.months_back) - i64::from(keys.step.1);
                            to.clamp(0, i64::from(most)) as u32
                        };
                        if to != app.months_back {
                            app.months_back = to;
                            app.audio.play(Sfx::Tick, 0.5);
                        }
                    }
                    if tab != app.stats_tab {
                        app.stats_tab = tab;
                        app.audio.play(Sfx::Tick, 0.5);
                    }
                    if let Some(d) = wanted {
                        app.audio.play(Sfx::Button, 0.6);
                        app.watch(d);
                    }
                }
            }
            Screen::Play if app.watching.is_some() => {
                let leave = keys.pause
                    || keys.confirm
                    || pointer.taps.iter().any(|t| t.kind == Kind::Primary);
                if !app.play_back(dt, leave) {
                    app.go(Screen::Stats);
                }
            }
            Screen::Play => play(&mut app, &controls, &keys, &l, &cam, tick),
        }

        // Settings, from keys anywhere or the pause screen's buttons.
        let paused = app.screen == Screen::Play && app.game.is_paused();
        let switched = |b: Button| {
            paused
                && l.pause_buttons(touch)
                    .iter()
                    .any(|&(x, r)| x == b && controls.tapped_in(r))
        };
        let before = app.save;
        if keys.mute || switched(Button::Sound) {
            app.save.muted = !app.save.muted;
        }
        if keys.music || switched(Button::Music) {
            app.save.music = !app.save.music;
        }
        if keys.motion || switched(Button::Motion) {
            app.save.reduced_motion = !app.save.reduced_motion;
        }
        if switched(Button::Vibrate) {
            app.save.vibrate = !app.save.vibrate;
            app.haptics.on = app.save.vibrate;
            // Switching it on is felt at once.
            app.haptics.queue(haptics::Buzz::Click);
        }
        if switched(Button::Questions) {
            app.save.questions = !app.save.questions;
        }
        if switched(Button::Race) {
            app.save.race = !app.save.race;
        }
        if switched(Button::SafeColours) {
            app.save.safe_colours = !app.save.safe_colours;
        }
        if switched(Button::LargeNumbers) {
            app.save.large_numbers = !app.save.large_numbers;
        }
        if switched(Button::LeftHanded) {
            app.save.left_handed = !app.save.left_handed;
        }
        if app.save != before {
            app.audio.muted = app.save.muted;
            app.audio.music_on = app.save.music;
            app.fx.set_reduced(app.save.reduced_motion);
            app.audio.play(Sfx::Button, 0.6);
            app.store();
        }

        if let Some(s) = shot.as_mut() {
            s.tick();
            if app.screen == Screen::Play && app.watching.is_none() {
                s.play(&mut app.game);
            }
        }
        for e in app.game.take_events() {
            app.fx.handle(&e, &app.game);
            app.audio.handle(&e);
            if let core::Event::Hinted { cell } = e {
                app.bring_into_sight(cell, &cam);
            }
            // A game being watched is seen and heard, not felt.
            if app.watching.is_none() {
                app.haptics.handle(&e);
                // Pausing is when the game is put by: the app may not be back.
                if e == core::Event::Paused(true) {
                    app.keeper.keep(&app.game, app.day);
                }
            }
        }
        app.haptics.flush();
        if app.game.is_over() {
            app.count();
        }
        app.fx.update(dt, app.game.mines_left());
        app.copied = (app.copied - dt).max(0.0);
        for (wait, _) in &mut app.later {
            *wait -= dt;
        }
        let due: Vec<Sfx> = app
            .later
            .iter()
            .filter(|l| l.0 <= 0.0)
            .map(|l| l.1)
            .collect();
        app.later.retain(|l| l.0 > 0.0);
        for sfx in due {
            app.audio.play(sfx, 0.8);
        }
        let mix = if app.screen == Screen::Play {
            audio::Audio::game_mix(&app.game)
        } else {
            music::TITLE_MIX
        };
        app.audio.take_music().await;
        app.audio.update_music(dt, mix);

        // The board may have changed this frame (a new one, a zoom): place it again to draw.
        let cam = app.camera(&l);
        let live = app.screen == Screen::Play && !app.game.is_paused() && app.watching.is_none();
        let shown_day = if app.screen == Screen::Play {
            app.day
        } else {
            today
        };
        let progress = &app.keeper.progress;
        let view = View {
            screen: app.screen,
            title_time: app.title_time,
            stats_tab: app.stats_tab,
            months_back: app.months_back,
            daily_streak: progress.daily_streak(shown_day),
            longest_daily: progress.longest_daily_streak(),
            daily_done: progress.cleared.contains(&shown_day),
            muted: app.save.muted,
            music: app.save.music,
            reduced: app.save.reduced_motion,
            vibrate: app.save.vibrate,
            questions: app.save.questions,
            racing: app.save.race,
            safe_colours: app.save.safe_colours,
            large_numbers: app.save.large_numbers,
            left_handed: app.save.left_handed,
            rival: app
                .rival
                .as_ref()
                .filter(|_| app.save.race && app.watching.is_none())
                .map(|r| match app.game.phase {
                    Phase::Ready => 0.0,
                    _ => r.at(app.game.time),
                }),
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
            last: app.save.difficulty,
            custom: app.save.custom,
            code: app.code.clone(),
            read: app.read_code(today),
            refused: app.refused,
            no_browser: app.no_browser,
            copied: app.copied > 0.0,
            offer: app.offer,
            brought: app.brought,
            today: shown_day,
            pressing: pointer.pressing,
            hold: pointer.hold.filter(|_| live),
            best: app.keeper.progress.best(app.game.difficulty, app.day),
            news: app.news.clone(),
            watching: app.watching.is_some(),
        };
        theme::use_safe_numbers(app.save.safe_colours);
        theme::set(app.fx.palette());
        renderer.large_numbers = app.save.large_numbers;
        renderer.draw(&app.game, &l, &cam, &view, &app.fx, &app.keeper);
        if shot.as_mut().is_some_and(|s| s.after_frame()) {
            break;
        }
        next_frame().await;
    }
    // Closing the game part way keeps it for next time. (A screenshot's game is just counted.)
    let under_way = app.screen == Screen::Play && app.watching.is_none() && !app.game.is_over();
    if under_way && shot.is_none() {
        app.keeper.keep(&app.game, app.day);
    } else {
        app.count();
    }
    app.store();
}

/// One frame of a game under way: the pointer and the keys on the lake, the pause screen and
/// the results. `dt` is the real time since the last frame, for the clock.
fn play(app: &mut App, controls: &Controls, keys: &input::Keys, l: &Layout, cam: &Camera, dt: f32) {
    let pointer = controls.pointer();
    let (cols, rows) = (cam.cols, cam.rows);
    let questions = app.save.questions;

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
            app.go(Screen::Title);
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
            let shown = t >= render::RESULTS_DELAY || app.save.reduced_motion;
            let tapped = |item: ResultItem| {
                shown
                    && l.results_buttons()
                        .iter()
                        .any(|&(i, r)| i == item && controls.tapped_in(r))
            };
            if keys.restart || keys.confirm || tapped(ResultItem::Again) {
                app.audio.play(Sfx::Button, 0.6);
                app.again(l.tall);
            } else if keys.pause || tapped(ResultItem::Title) {
                app.go(Screen::Title);
            } else if shown && keys.code || tapped(ResultItem::Copy) {
                app.copy_code();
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
    if keys.hint || controls.tapped_in(l.hint) {
        app.game.apply(Action::Hint);
    }
    if let Some([sweep, mark]) = l.mode_halves() {
        let to = if controls.tapped_in(sweep) {
            Some(false)
        } else if controls.tapped_in(mark) {
            Some(true)
        } else {
            None
        };
        if let Some(marking) = to.filter(|&m| m != app.marking) {
            app.marking = marking;
            app.audio.play(Sfx::Tick, 0.5);
        }
    }

    // The pointer on the lake.
    for tap in &pointer.taps {
        let open = |i| app.game.cell(i) == Cell::Open;
        if let Some(action) = input::action(tap, cam, app.marking, questions, open) {
            app.game.apply(action);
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
