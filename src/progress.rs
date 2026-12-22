//! What the warden keeps across games, beside `save` in the data folder:
//!
//! - `progress`: for each kind of board the games, wins, streaks, best time and 3BV a
//!   second; the days the daily lake was cleared and its best time today; and the theme the
//!   game is shown in. Themes are unlocked by what these say, so there's no separate list to keep (or to edit);
//! - `gallery`: the best finished lakes, each kept as where its mines were;
//! - `replay-<kind>`: the fastest game of each kind, as its mines and its moves, to watch.
//!
//! A game counts once its first cell is swept: won, lost, or given up. One won with hints counts
//! as a win but sets no best time, and isn't hung in the gallery or kept as a replay. Each file is text,
//! written atomically, and a line that can't be read is skipped, like `save`.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use crate::core::field::Field;
use crate::core::game::{Move, MoveKind};
use crate::core::{daily, score, Difficulty, Game, Phase};
use crate::platform;
use crate::records;
use crate::save::write_atomic;
use crate::theme::THEMES;

/// How many lakes the gallery keeps: the best by 3BV times 3BV a second.
pub const GALLERY_SIZE: usize = 6;

/// What each theme asks for, in the order of [`THEMES`].
pub const GOALS: [&str; 8] = [
    "Yours from the start",
    "Clear a lake",
    "Clear 5 lakes",
    "Clear an Intermediate lake",
    "Clear 3 daily lakes",
    "Clear 3 lakes in a row",
    "Clear an Expert lake",
    "Clear 40 lakes",
];

/// The record for one kind of board.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub games: u32,
    pub wins: u32,
    /// Wins in a row, now and at most.
    pub streak: u32,
    pub best_streak: u32,
    /// The fastest win, in seconds.
    pub best_time: Option<f32>,
    /// Seconds and 3BV over every win, for the averages.
    pub win_time: f64,
    pub win_bv: u64,
    /// The most 3BV a second in a win.
    pub best_rate: f32,
}

impl Tally {
    /// Wins as a share of games, 0 to 1.
    pub fn win_share(&self) -> Option<f32> {
        (self.games > 0).then(|| self.wins as f32 / self.games as f32)
    }

    /// Adds the games in `old`, which were played before these.
    fn bring_in(&mut self, old: &Tally) {
        // A run of wins with nothing lost yet carries on from the old one.
        if self.streak == self.games {
            self.streak = self.streak.saturating_add(old.streak);
        }
        self.best_streak = self.best_streak.max(old.best_streak).max(self.streak);
        self.games = self.games.saturating_add(old.games);
        self.wins = self.wins.saturating_add(old.wins);
        self.best_time = quicker(self.best_time, old.best_time);
        self.win_time += old.win_time;
        self.win_bv = self.win_bv.saturating_add(old.win_bv);
        self.best_rate = self.best_rate.max(old.best_rate);
    }

    pub fn average_time(&self) -> Option<f32> {
        (self.wins > 0).then(|| (self.win_time / f64::from(self.wins)) as f32)
    }

    /// 3BV a second over every win: all the work done by all the time taken.
    pub fn average_rate(&self) -> Option<f32> {
        (self.win_time > 0.0).then(|| (self.win_bv as f64 / self.win_time) as f32)
    }
}

/// The better of two times, either of which there may not be.
fn quicker(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        _ => a.or(b),
    }
}

/// How a game ended, as much of it as the records need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub difficulty: Difficulty,
    pub won: bool,
    /// Seconds played.
    pub time: f32,
    pub bv: u32,
    /// The day it ended on, in days since 1970 (UTC), as the daily lake counts them. For the
    /// daily lake, the day it's the lake of, even if midnight went by meanwhile.
    pub day: u64,
    /// A hint was used.
    pub assisted: bool,
}

impl Outcome {
    /// The outcome of `game` as it stands: `None` if nothing was swept. A game still going
    /// is one given up.
    pub fn of(game: &Game, day: u64) -> Option<Self> {
        let lake_of = (game.difficulty == Difficulty::Daily)
            .then_some(game.seed)
            .and_then(daily::day_from_seed);
        (game.phase != Phase::Ready).then(|| Self {
            difficulty: game.difficulty,
            won: game.is_won(),
            time: game.time,
            bv: game.three_bv(),
            day: lake_of.unwrap_or(day),
            assisted: game.assisted,
        })
    }
}

/// What a game changed that's worth telling the player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    /// A new best time for this kind of board (for the daily lake: for today).
    pub best: bool,
    /// The best time before this game, if there was one.
    pub previous: Option<f32>,
    /// Themes this game unlocked.
    pub unlocked: Vec<usize>,
}

/// Records across every game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// By [`Difficulty::index`].
    pub tallies: [Tally; Difficulty::COUNT],
    /// Wins in a row over every kind but Custom, now and at most.
    pub streak: u32,
    pub best_streak: u32,
    /// How many days' daily lakes have been cleared.
    pub daily_days: u32,
    /// Which days those were. 0.1.0 only remembered the last, so there may be fewer here.
    pub cleared: BTreeSet<u64>,
    /// The last day the daily lake was cleared, and the best time that day.
    pub daily_day: Option<u64>,
    pub daily_time: Option<f32>,
    /// The theme the game is shown in.
    pub theme: usize,
    /// The records of 0.1.0's app were brought in, which is done once.
    pub brought_in: bool,
}

/// A day on the calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayMark {
    Cleared,
    /// It went by uncleared, after the first one that was cleared.
    Missed,
    /// Before the player began, today, or still to come.
    Plain,
}

/// The unbroken runs of `days`, each as its first and last, in order.
fn runs(days: &BTreeSet<u64>) -> impl Iterator<Item = (u64, u64)> + '_ {
    let starts = days.iter().filter(|&&d| d == 0 || !days.contains(&(d - 1)));
    starts.map(|&a| {
        let b = (a..).take_while(|d| days.contains(d)).last();
        (a, b.unwrap_or(a))
    })
}

/// The days `text` stands for, `20800` or `20800-20809`: none if it's nonsense.
fn run_of(text: &str) -> std::ops::Range<u64> {
    let (a, b) = text.split_once('-').unwrap_or((text, text));
    match (a.parse::<u64>(), b.parse::<u64>()) {
        // No run is longer than a hundred years.
        (Ok(a), Ok(b)) if a <= b && b < 100_000 && b - a < 36_600 => a..b + 1,
        _ => 0..0,
    }
}

impl Progress {
    pub fn tally(&self, d: Difficulty) -> &Tally {
        &self.tallies[d.index()]
    }

    /// Wins that count towards themes: every kind but Custom, which can be made trivial.
    pub fn wins(&self) -> u32 {
        Difficulty::ALL
            .iter()
            .filter(|&&d| d != Difficulty::Custom)
            .map(|&d| self.tally(d).wins)
            .sum()
    }

    /// How far along theme `i`'s goal is: what's done and what's asked.
    pub fn toward(&self, i: usize) -> (u32, u32) {
        use Difficulty::*;
        let (have, need) = match i {
            0 => (0, 0),
            1 => (self.wins(), 1),
            2 => (self.wins(), 5),
            // The daily lake is an Intermediate one, and a harder lake will do as well.
            3 => (
                [Intermediate, Expert, Daily, HardIntermediate, HardExpert]
                    .iter()
                    .map(|&d| self.tally(d).wins)
                    .sum(),
                1,
            ),
            4 => (self.daily_days, 3),
            5 => (self.best_streak, 3),
            6 => (self.tally(Expert).wins + self.tally(HardExpert).wins, 1),
            _ => (self.wins(), 40),
        };
        (have.min(need), need)
    }

    /// Whether theme `i` may be chosen.
    pub fn unlocked(&self, i: usize) -> bool {
        let (have, need) = self.toward(i);
        i < THEMES.len() && have >= need
    }

    /// Days in a row, up to `day`, with the daily lake cleared. While today's isn't yet, the
    /// run up to yesterday still stands.
    pub fn daily_streak(&self, day: u64) -> u32 {
        let last = if self.cleared.contains(&day) {
            day
        } else {
            day.saturating_sub(1)
        };
        (0..=last)
            .rev()
            .take_while(|d| self.cleared.contains(d))
            .count() as u32
    }

    /// The most days in a row there have been.
    pub fn longest_daily_streak(&self) -> u32 {
        runs(&self.cleared)
            .map(|(a, b)| (b - a) as u32 + 1)
            .max()
            .unwrap_or(0)
    }

    /// What the calendar says of `day`, seen from `today`.
    pub fn daily_mark(&self, day: u64, today: u64) -> DayMark {
        if self.cleared.contains(&day) {
            DayMark::Cleared
        } else if day < today && self.cleared.first().is_some_and(|&first| first < day) {
            DayMark::Missed
        } else {
            DayMark::Plain
        }
    }

    /// How many months back from `today` the calendar goes: to the first day cleared.
    pub fn months_back(&self, today: u64) -> u32 {
        let first = self.cleared.first().map_or(today, |&d| d.min(today));
        (0..)
            .find(|&n| daily::month_start(today, n) <= first)
            .unwrap_or(0)
    }

    /// The best time on the daily lake of `day`.
    pub fn best_today(&self, day: u64) -> Option<f32> {
        self.daily_time.filter(|_| self.daily_day == Some(day))
    }

    /// The time to beat on a board of kind `d` played on `day`.
    pub fn best(&self, d: Difficulty, day: u64) -> Option<f32> {
        match d {
            Difficulty::Daily => self.best_today(day),
            // Custom boards differ too much for one best time to mean anything.
            Difficulty::Custom => None,
            _ => self.tally(d).best_time,
        }
    }

    /// Counts a game that was begun.
    pub fn record(&mut self, o: &Outcome) -> News {
        let before: Vec<bool> = (0..THEMES.len()).map(|i| self.unlocked(i)).collect();
        let previous = self.best(o.difficulty, o.day);
        let counts = o.difficulty != Difficulty::Custom;
        let t = &mut self.tallies[o.difficulty.index()];
        t.games += 1;
        if o.won {
            t.wins += 1;
            t.streak += 1;
            t.best_streak = t.best_streak.max(t.streak);
            if !o.assisted {
                t.best_time = Some(t.best_time.map_or(o.time, |b| b.min(o.time)));
                t.best_rate = t.best_rate.max(score::per_second(o.bv, o.time));
            }
            t.win_time += f64::from(o.time);
            t.win_bv += u64::from(o.bv);
        } else {
            t.streak = 0;
        }
        if counts {
            self.streak = if o.won { self.streak + 1 } else { 0 };
            self.best_streak = self.best_streak.max(self.streak);
        }
        if o.won && o.difficulty == Difficulty::Daily {
            if self.cleared.insert(o.day) {
                self.daily_days += 1;
            }
            if self.daily_day.is_none_or(|d| d < o.day) {
                self.daily_day = Some(o.day);
                self.daily_time = None;
            }
            if !o.assisted && self.daily_day == Some(o.day) {
                self.daily_time = Some(self.daily_time.map_or(o.time, |b| b.min(o.time)));
            }
        }
        News {
            best: o.won && counts && !o.assisted && previous.is_none_or(|b| o.time < b),
            previous,
            unlocked: (0..THEMES.len())
                .filter(|&i| self.unlocked(i) && !before[i])
                .collect(),
        }
    }

    /// Adds everything in `old`, which was played before this.
    pub fn bring_in(&mut self, old: &Progress) {
        let lost = Difficulty::ALL
            .iter()
            .filter(|&&d| d != Difficulty::Custom)
            .any(|&d| self.tally(d).games > self.tally(d).wins);
        if !lost {
            self.streak = self.streak.saturating_add(old.streak);
        }
        self.best_streak = self.best_streak.max(old.best_streak).max(self.streak);
        for (t, o) in self.tallies.iter_mut().zip(&old.tallies) {
            t.bring_in(o);
        }
        // A day cleared in both is still one day.
        let both = self.cleared.intersection(&old.cleared).count() as u32;
        self.daily_days = self.daily_days.saturating_add(old.daily_days - both);
        self.cleared.extend(&old.cleared);
        if old.daily_day == self.daily_day {
            self.daily_time = quicker(self.daily_time, old.daily_time);
        } else if old.daily_day > self.daily_day {
            (self.daily_day, self.daily_time) = (old.daily_day, old.daily_time);
        }
        // One chosen here stays.
        if self.theme == 0 && self.unlocked(old.theme) {
            self.theme = old.theme;
        }
        self.brought_in = true;
    }

    pub fn parse(text: &str) -> Self {
        let mut p = Progress::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let (key, v) = (key.trim(), value.trim());
            let n = || v.parse::<u64>().ok();
            let f = || v.parse::<f32>().ok().filter(|x| x.is_finite() && *x >= 0.0);
            if let Some((kind, what)) = key.split_once('.') {
                let Some(d) = Difficulty::from_key(kind) else {
                    continue;
                };
                let t = &mut p.tallies[d.index()];
                match what {
                    "games" => t.games = n().map_or(t.games, |n| n as u32),
                    "wins" => t.wins = n().map_or(t.wins, |n| n as u32),
                    "streak" => t.streak = n().map_or(t.streak, |n| n as u32),
                    "best_streak" => t.best_streak = n().map_or(t.best_streak, |n| n as u32),
                    "best_time" => t.best_time = f().or(t.best_time),
                    "win_time" => {
                        let secs = v.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0);
                        t.win_time = secs.unwrap_or(t.win_time);
                    }
                    "win_bv" => t.win_bv = n().unwrap_or(t.win_bv),
                    "best_rate" => t.best_rate = f().unwrap_or(t.best_rate),
                    _ => {}
                }
                continue;
            }
            match key {
                "streak" => p.streak = n().map_or(p.streak, |n| n as u32),
                "best_streak" => p.best_streak = n().map_or(p.best_streak, |n| n as u32),
                "daily_days" => p.daily_days = n().map_or(p.daily_days, |n| n as u32),
                "daily_day" => p.daily_day = n().or(p.daily_day),
                "daily_cleared" => p.cleared.extend(v.split_whitespace().flat_map(run_of)),
                "daily_time" => p.daily_time = f().or(p.daily_time),
                "theme" => p.theme = n().map_or(p.theme, |n| n as usize),
                "brought_in" => p.brought_in = v == "1",
                _ => {}
            }
        }
        // A file from before the days were kept still says which was the last.
        p.cleared.extend(p.daily_day);
        p.daily_days = p.daily_days.max(p.cleared.len() as u32);
        // A file can't claim more wins than games, or a theme that isn't earned.
        for t in &mut p.tallies {
            t.wins = t.wins.min(t.games);
        }
        if !p.unlocked(p.theme) {
            p.theme = 0;
        }
        p
    }

    pub fn format(&self) -> String {
        let mut out = String::new();
        for d in Difficulty::ALL {
            let (k, t) = (d.key(), self.tally(d));
            out += &format!(
                "{k}.games={}\n{k}.wins={}\n{k}.streak={}\n{k}.best_streak={}\n",
                t.games, t.wins, t.streak, t.best_streak
            );
            if let Some(b) = t.best_time {
                out += &format!("{k}.best_time={b}\n");
            }
            out += &format!(
                "{k}.win_time={}\n{k}.win_bv={}\n{k}.best_rate={}\n",
                t.win_time, t.win_bv, t.best_rate
            );
        }
        out += &format!(
            "streak={}\nbest_streak={}\ndaily_days={}\n",
            self.streak, self.best_streak, self.daily_days
        );
        if !self.cleared.is_empty() {
            let runs: Vec<String> = runs(&self.cleared)
                .map(|(a, b)| {
                    if a == b {
                        a.to_string()
                    } else {
                        format!("{a}-{b}")
                    }
                })
                .collect();
            out += &format!("daily_cleared={}\n", runs.join(" "));
        }
        if let Some(day) = self.daily_day {
            out += &format!("daily_day={day}\n");
            // There's none if today's lake has only been cleared with hints.
            if let Some(time) = self.daily_time {
                out += &format!("daily_time={time}\n");
            }
        }
        out += &format!("theme={}\n", self.theme);
        if self.brought_in {
            out += "brought_in=1\n";
        }
        out
    }
}

// ---------- mines as text ----------

/// Where the mines are, four cells to a hex digit, row by row.
fn mines_to_hex(mines: &[bool]) -> String {
    mines
        .chunks(4)
        .map(|c| {
            let v = c
                .iter()
                .enumerate()
                .fold(0u32, |v, (i, &m)| v | (u32::from(m) << (3 - i)));
            char::from_digit(v, 16).unwrap_or('0')
        })
        .collect()
}

/// The reverse, for a board of `cells` cells. `None` if the text is for another size.
fn mines_from_hex(text: &str, cells: usize) -> Option<Vec<bool>> {
    if text.len() != cells.div_ceil(4) {
        return None;
    }
    let mut out = Vec::with_capacity(cells + 3);
    for c in text.chars() {
        let v = c.to_digit(16)?;
        out.extend((0..4).map(|i| v & (1 << (3 - i)) != 0));
    }
    // Bits past the last cell must be clear.
    if out[cells..].iter().any(|&m| m) {
        return None;
    }
    out.truncate(cells);
    Some(out)
}

fn field_of(width: usize, height: usize, mines: &[bool]) -> Field {
    let at: Vec<usize> = (0..mines.len()).filter(|&i| mines[i]).collect();
    Field::new(width, height, &at)
}

/// A board's size, if it's one a game can have.
fn size(width: usize, height: usize) -> Option<(usize, usize)> {
    ((1..=64).contains(&width) && (1..=64).contains(&height)).then_some((width, height))
}

// ---------- the gallery ----------

/// A cleared lake, as the gallery keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub difficulty: Difficulty,
    pub width: usize,
    pub height: usize,
    /// Seconds it took.
    pub time: f32,
    pub bv: u32,
    /// When it was cleared, in seconds since 1970.
    pub when: u64,
    /// The theme it was cleared in, which it's shown in.
    pub theme: usize,
    pub mines: Vec<bool>,
}

impl Picture {
    /// `None` unless the game was won.
    pub fn of(game: &Game, theme: usize, when: u64) -> Option<Self> {
        let field = game.revealed().filter(|_| game.is_won())?;
        Some(Self {
            difficulty: game.difficulty,
            width: field.width(),
            height: field.height(),
            time: game.time,
            bv: game.three_bv(),
            when,
            theme,
            mines: (0..field.len()).map(|i| field.is_mine(i)).collect(),
        })
    }

    /// What it hangs by: harder boards and faster clears go higher.
    pub fn rating(&self) -> f32 {
        score::rating(self.bv, self.time)
    }

    pub fn field(&self) -> Field {
        field_of(self.width, self.height, &self.mines)
    }

    fn format(&self) -> String {
        format!(
            "{} {} {} {} {} {} {} {}",
            self.difficulty.key(),
            self.width,
            self.height,
            self.time,
            self.bv,
            self.when,
            self.theme,
            mines_to_hex(&self.mines)
        )
    }

    fn parse(line: &str) -> Option<Self> {
        let mut parts = line.split_whitespace();
        let difficulty = Difficulty::from_key(parts.next()?)?;
        let (width, height) = size(parts.next()?.parse().ok()?, parts.next()?.parse().ok()?)?;
        let time: f32 = parts.next()?.parse().ok()?;
        let bv = parts.next()?.parse().ok()?;
        let when = parts.next()?.parse().ok()?;
        let theme: usize = parts.next()?.parse().ok()?;
        let mines = mines_from_hex(parts.next()?, width * height)?;
        (time.is_finite() && time >= 0.0 && theme < THEMES.len() && parts.next().is_none())
            .then_some(Self {
                difficulty,
                width,
                height,
                time,
                bv,
                when,
                theme,
                mines,
            })
    }
}

/// The best lakes, best first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gallery(pub Vec<Picture>);

impl Gallery {
    /// Hangs `p` if it's among the best. Returns whether it was kept.
    pub fn offer(&mut self, p: Picture) -> bool {
        let at = self.0.partition_point(|q| q.rating() >= p.rating());
        if at >= GALLERY_SIZE {
            return false;
        }
        self.0.insert(at, p);
        self.0.truncate(GALLERY_SIZE);
        true
    }

    pub fn parse(text: &str) -> Self {
        let mut g = Gallery::default();
        for p in text.lines().filter_map(Picture::parse) {
            g.offer(p);
        }
        g
    }

    pub fn format(&self) -> String {
        self.0.iter().map(|p| p.format() + "\n").collect()
    }
}

// ---------- replays ----------

/// A won game, to watch again: where its mines were and every move.
#[derive(Clone, Debug, PartialEq)]
pub struct Replay {
    pub difficulty: Difficulty,
    pub seed: u64,
    pub width: usize,
    pub height: usize,
    /// Seconds it took.
    pub time: f32,
    pub mines: Vec<bool>,
    pub moves: Vec<Move>,
    /// Seconds into the game each move was made.
    pub times: Vec<f32>,
}

/// Times for `n` moves over a game of `time` seconds when nobody wrote them down, as 0.1.0
/// didn't: evenly spread, from the first at once to the last at the end.
fn spread(n: usize, time: f32) -> Vec<f32> {
    let gap = time / n.saturating_sub(1).max(1) as f32;
    (0..n).map(|i| i as f32 * gap).collect()
}

/// What a file of `key=value` lines gives for `key`.
fn value_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim())
}

fn kind_letter(k: MoveKind) -> char {
    match k {
        MoveKind::Sweep => 's',
        MoveKind::Chord => 'c',
        MoveKind::Flag => 'f',
        MoveKind::Question => 'q',
        MoveKind::Unmark => 'u',
    }
}

fn kind_of(c: char) -> Option<MoveKind> {
    [
        MoveKind::Sweep,
        MoveKind::Chord,
        MoveKind::Flag,
        MoveKind::Question,
        MoveKind::Unmark,
    ]
    .into_iter()
    .find(|&k| kind_letter(k) == c)
}

impl Replay {
    /// `None` unless the game was won.
    pub fn of(game: &Game) -> Option<Self> {
        let field = game.revealed().filter(|_| game.is_won())?;
        Some(Self {
            difficulty: game.difficulty,
            seed: game.seed,
            width: field.width(),
            height: field.height(),
            time: game.time,
            mines: (0..field.len()).map(|i| field.is_mine(i)).collect(),
            moves: game.moves.clone(),
            times: game.times.clone(),
        })
    }

    /// The board as it was before the first move.
    pub fn game(&self) -> Game {
        let field = field_of(self.width, self.height, &self.mines);
        Game::on_field(self.difficulty, self.seed, field)
    }

    /// The replay, if playing it through really does clear the board: a file that was
    /// edited, or cut short, isn't shown.
    pub fn checked(self) -> Option<Self> {
        let mut g = self.game();
        let sound = self.moves.iter().all(|&m| g.play(m)) && g.is_won();
        sound.then_some(self)
    }

    pub fn format(&self) -> String {
        let moves: Vec<String> = self
            .moves
            .iter()
            .map(|m| format!("{}{}", kind_letter(m.kind), m.cell))
            .collect();
        let times: Vec<String> = self.times.iter().map(|t| format!("{t:.2}")).collect();
        format!(
            "difficulty={}\nseed={}\nsize={}x{}\ntime={}\nmines={}\nmoves={}\ntimes={}\n",
            self.difficulty.key(),
            self.seed,
            self.width,
            self.height,
            self.time,
            mines_to_hex(&self.mines),
            moves.join(" "),
            times.join(" ")
        )
    }

    pub fn parse(text: &str) -> Option<Self> {
        let value = |key: &str| value_of(text, key);
        let (w, h) = value("size")?.split_once('x')?;
        let (width, height) = size(w.parse().ok()?, h.parse().ok()?)?;
        let time: f32 = value("time")?.parse().ok()?;
        let moves = value("moves")?
            .split_whitespace()
            .map(|m| {
                let mut chars = m.chars();
                let kind = kind_of(chars.next()?)?;
                let cell = chars.as_str().parse().ok()?;
                Some(Move { kind, cell })
            })
            .collect::<Option<Vec<Move>>>()?;
        // Times that aren't there, or don't make sense, are made up; the moves still play.
        let times = value("times")
            .and_then(|v| {
                let times = v.split_whitespace().map(|t| t.parse::<f32>().ok());
                times.collect::<Option<Vec<f32>>>()
            })
            .filter(|t| t.len() == moves.len())
            .filter(|t| t.iter().all(|t| (0.0..1e7).contains(t)) && t.is_sorted())
            .unwrap_or_else(|| spread(moves.len(), time));
        (time.is_finite() && time >= 0.0).then_some(Self {
            difficulty: Difficulty::from_key(value("difficulty")?)?,
            seed: value("seed")?.parse().ok()?,
            width,
            height,
            time,
            mines: mines_from_hex(value("mines")?, width * height)?,
            moves,
            times,
        })
    }
}

// ---------- a game left part way ----------

/// A game left part way, to pick up where it stopped: its mines, the moves so far and the
/// clock, written as a replay is, and the day it was begun on, which matters for the daily
/// lake.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub so_far: Replay,
    pub day: u64,
    /// A hint was used, which leaving and coming back doesn't undo.
    pub assisted: bool,
}

impl Kept {
    /// `None` unless the game is under way: begun, and not over.
    pub fn of(game: &Game, day: u64) -> Option<Self> {
        let field = game.laid().filter(|_| game.phase == Phase::Playing)?;
        Some(Self {
            so_far: Replay {
                difficulty: game.difficulty,
                seed: game.seed,
                width: field.width(),
                height: field.height(),
                time: game.time,
                mines: (0..field.len()).map(|i| field.is_mine(i)).collect(),
                moves: game.moves.clone(),
                times: game.times.clone(),
            },
            day,
            assisted: game.assisted,
        })
    }

    /// The game as it stood, paused. `None` if the moves don't play, or end it: a file that
    /// was edited or cut short is no game to go back to.
    pub fn game(&self) -> Option<Game> {
        let mut g = self.so_far.game();
        let plays = self.so_far.moves.iter().all(|&m| g.play(m));
        if !plays || g.phase != Phase::Playing {
            return None;
        }
        g.time = self.so_far.time;
        g.times = self.so_far.times.clone();
        g.assisted = self.assisted;
        g.toggle_pause();
        // Nothing of this happened just now: no sounds, no motion.
        g.take_events();
        Some(g)
    }

    pub fn format(&self) -> String {
        format!(
            "{}day={}\nassisted={}\n",
            self.so_far.format(),
            self.day,
            u8::from(self.assisted)
        )
    }

    pub fn parse(text: &str) -> Option<Self> {
        Some(Self {
            so_far: Replay::parse(text)?,
            day: value_of(text, "day")?.parse().ok()?,
            // A file from before there were hints says nothing about them.
            assisted: value_of(text, "assisted") == Some("1"),
        })
    }
}

// ---------- keeping it all ----------

/// Everything kept, and where.
#[derive(Default)]
pub struct Keeper {
    pub progress: Progress,
    pub gallery: Gallery,
    /// The fastest game of each kind, by [`Difficulty::index`].
    replays: [Option<Replay>; Difficulty::COUNT],
    /// The data folder. `None` keeps nothing (tests, or a platform with nowhere to write).
    dir: Option<PathBuf>,
}

fn replay_file(d: Difficulty) -> String {
    format!("replay-{}", d.key())
}

/// The file for the game left part way.
const KEPT_FILE: &str = "game";

impl Keeper {
    pub fn load() -> Self {
        let dir = platform::data_dir();
        let read = |name: &str| {
            dir.as_ref()
                .and_then(|d| fs::read_to_string(d.join(name)).ok())
        };
        let replays = Difficulty::ALL.map(|d| {
            read(&replay_file(d))
                .and_then(|t| Replay::parse(&t))
                .filter(|r| r.difficulty == d)
                .and_then(Replay::checked)
        });
        Self {
            progress: read("progress").map_or_else(Progress::default, |t| Progress::parse(&t)),
            gallery: read("gallery").map_or_else(Gallery::default, |t| Gallery::parse(&t)),
            replays,
            dir,
        }
    }

    fn write(&self, name: &str, text: &str) {
        if let Some(dir) = &self.dir {
            // Failing to save isn't fatal to the game.
            let _ = write_atomic(&dir.join(name), text.as_bytes());
        }
    }

    /// Takes in a game that's over, or given up: `None` if it was never begun. `theme` is
    /// the one it's shown in, `when` the time now in seconds since 1970.
    pub fn finish(&mut self, game: &Game, theme: usize, when: u64) -> Option<News> {
        let outcome = Outcome::of(game, crate::core::daily::day_of(when))?;
        let news = self.progress.record(&outcome);
        self.write("progress", &self.progress.format());
        let unaided = Some(game).filter(|g| !g.assisted);
        if let Some(p) = unaided.and_then(|g| Picture::of(g, theme, when)) {
            if self.gallery.offer(p) {
                self.write("gallery", &self.gallery.format());
            }
        }
        if news.best {
            if let Some(r) = Replay::of(game) {
                self.write(&replay_file(game.difficulty), &r.format());
                self.replays[game.difficulty.index()] = Some(r);
            }
        }
        Some(news)
    }

    /// Takes in the records in `text`, copied from 0.1.0's app: adds its stats to these, and
    /// keeps the best of both apps' lakes and games. Returns how many games there were.
    pub fn bring_in(&mut self, text: &str) -> Result<u32, records::Fault> {
        Ok(self.take_in(&records::unpack(text)?))
    }

    /// The same from the old app's files, each its name and what's in it.
    pub fn take_in(&mut self, files: &[(String, String)]) -> u32 {
        let file = |name: &str| {
            let found = files.iter().find(|f| f.0 == name);
            found.map_or("", |f| f.1.as_str())
        };
        let old = Progress::parse(file("progress"));
        let games = old.tallies.iter().map(|t| t.games);
        let games = games.fold(0, u32::saturating_add);
        // Nothing to bring mustn't use up the one time it's done.
        if games == 0 {
            return 0;
        }
        self.progress.bring_in(&old);
        self.write("progress", &self.progress.format());
        for p in Gallery::parse(file("gallery")).0 {
            self.gallery.offer(p);
        }
        self.write("gallery", &self.gallery.format());
        for d in Difficulty::ALL {
            let name = replay_file(d);
            let theirs = Replay::parse(file(&name))
                .filter(|r| r.difficulty == d)
                .and_then(Replay::checked)
                // The daily lake's is only worth keeping for the last day it was cleared.
                .filter(|r| {
                    d != Difficulty::Daily
                        || self.progress.daily_day.map(daily::seed) == Some(r.seed)
                });
            let Some(theirs) = theirs else {
                continue;
            };
            let ours = self.replays[d.index()].as_ref();
            let of_another_day = |o: &Replay| d == Difficulty::Daily && o.seed != theirs.seed;
            if ours.is_none_or(|o| theirs.time < o.time || of_another_day(o)) {
                self.write(&name, &theirs.format());
                self.replays[d.index()] = Some(theirs);
            }
        }
        games
    }

    /// Fetches the old app's records if it's there and they haven't been brought over yet.
    /// Returns how many games there were.
    pub fn fetch_old(&mut self) -> u32 {
        if self.progress.brought_in {
            return 0;
        }
        let names = ["progress".to_owned(), "gallery".to_owned()];
        let names = names.into_iter().chain(Difficulty::ALL.map(replay_file));
        self.take_in(&platform::old_records(names.collect()))
    }

    /// The fastest game of kind `d`, if one is kept. The daily lake's is today's only.
    pub fn replay(&self, d: Difficulty, day: u64) -> Option<&Replay> {
        self.replays[d.index()]
            .as_ref()
            .filter(|_| d != Difficulty::Daily || self.progress.best_today(day).is_some())
    }

    /// Keeps `game` to pick up later, if it's under way. `day` is the day it was begun on.
    pub fn keep(&self, game: &Game, day: u64) {
        if let Some(kept) = Kept::of(game, day) {
            self.write(KEPT_FILE, &kept.format());
        }
    }

    /// The game left part way, if there is one and it still makes sense.
    pub fn kept(&self) -> Option<Kept> {
        let text = fs::read_to_string(self.dir.as_ref()?.join(KEPT_FILE)).ok()?;
        Kept::parse(&text)
    }

    /// Lets go of the game left part way: it's over, or given up.
    pub fn forget(&self) {
        if let Some(dir) = &self.dir {
            let _ = fs::remove_file(dir.join(KEPT_FILE));
        }
    }

    /// Chooses the theme, if it's unlocked.
    pub fn set_theme(&mut self, theme: usize) {
        if self.progress.unlocked(theme) && theme != self.progress.theme {
            self.progress.theme = theme;
            self.write("progress", &self.progress.format());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::solver::{Know, View};
    use crate::core::{Cell, Spec};
    use Difficulty::*;

    fn outcome(difficulty: Difficulty, won: bool, time: f32) -> Outcome {
        Outcome {
            difficulty,
            won,
            time,
            bv: 30,
            day: 100,
            assisted: false,
        }
    }

    /// Plays a board to the end by logic alone.
    fn won(difficulty: Difficulty, seed: u64) -> Game {
        let spec = difficulty.spec(Spec::custom(8, 8, 8), false);
        let mut g = Game::new(difficulty, spec, seed);
        let first = g.start().unwrap_or(spec.cells() / 2);
        g.sweep(first);
        g.update(12.5);
        while !g.is_over() {
            let view = View::of(&g).deduce_at(difficulty.level(), spec.mines);
            let safe: Vec<usize> = view.cells(Know::Safe).collect();
            assert!(!safe.is_empty());
            // Mark one mine on the way, so replays hold more than sweeps.
            if let Some(m) = view.cells(Know::Mine).find(|&i| g.cell(i) == Cell::Hidden) {
                g.mark(m, false);
            }
            for i in safe {
                g.sweep(i);
            }
        }
        assert!(g.is_won());
        g
    }

    #[test]
    fn wins_and_losses_are_tallied_by_kind() {
        let mut p = Progress::default();
        p.record(&outcome(Beginner, true, 20.0));
        p.record(&outcome(Beginner, true, 10.0));
        p.record(&outcome(Beginner, false, 3.0));
        p.record(&outcome(Expert, false, 50.0));
        let b = p.tally(Beginner);
        assert_eq!((b.games, b.wins, b.streak, b.best_streak), (3, 2, 0, 2));
        assert_eq!(b.best_time, Some(10.0));
        assert_eq!(b.average_time(), Some(15.0));
        assert_eq!(b.win_share(), Some(2.0 / 3.0));
        // 60 3BV in 30 seconds; the best single game was 30 in 10.
        assert_eq!(b.average_rate(), Some(2.0));
        assert_eq!(b.best_rate, 3.0);
        let e = p.tally(Expert);
        assert_eq!((e.games, e.wins, e.best_time), (1, 0, None));
        assert_eq!(
            (e.win_share(), e.average_time(), e.average_rate()),
            (Some(0.0), None, None)
        );
        assert_eq!(p.tally(Intermediate).win_share(), None);
        assert_eq!((p.wins(), p.streak, p.best_streak), (2, 0, 2));
    }

    #[test]
    fn a_new_best_is_news_and_says_what_it_beat() {
        let mut p = Progress::default();
        let first = p.record(&outcome(Beginner, true, 20.0));
        assert!(first.best && first.previous.is_none());
        let slower = p.record(&outcome(Beginner, true, 25.0));
        assert!(!slower.best && slower.previous == Some(20.0));
        let faster = p.record(&outcome(Beginner, true, 15.0));
        assert!(faster.best && faster.previous == Some(20.0));
        // A loss, however quick, is no best; nor is another kind's time.
        assert!(!p.record(&outcome(Beginner, false, 1.0)).best);
        assert!(p.record(&outcome(Intermediate, true, 90.0)).best);
        assert_eq!(p.best(Beginner, 100), Some(15.0));
        assert_eq!(p.best(Expert, 100), None);
    }

    #[test]
    fn themes_unlock_at_their_goals() {
        let mut p = Progress::default();
        let open = |p: &Progress| (0..8).filter(|&i| p.unlocked(i)).collect::<Vec<_>>();
        assert_eq!(open(&p), [0]);
        assert!(!p.unlocked(8));
        // One win: Blue Hour.
        assert_eq!(p.record(&outcome(Beginner, true, 9.0)).unlocked, [1]);
        // A loss breaks the run, so three in a row comes with the fourth win.
        p.record(&outcome(Beginner, false, 9.0));
        assert!(p.record(&outcome(Beginner, true, 9.0)).unlocked.is_empty());
        assert!(p.record(&outcome(Beginner, true, 9.0)).unlocked.is_empty());
        assert_eq!(p.record(&outcome(Beginner, true, 9.0)).unlocked, [5]);
        // The fifth win: Rowan.
        assert_eq!(p.record(&outcome(Beginner, true, 9.0)).unlocked, [2]);
        assert_eq!(p.toward(7), (5, 40));
        // Intermediate, then Expert.
        assert_eq!(p.record(&outcome(Intermediate, true, 99.0)).unlocked, [3]);
        assert_eq!(p.record(&outcome(Expert, true, 99.0)).unlocked, [6]);
        for _ in 0..32 {
            assert!(p.record(&outcome(Beginner, true, 9.0)).unlocked.is_empty());
        }
        assert_eq!(p.record(&outcome(Beginner, true, 9.0)).unlocked, [7]);
        assert_eq!(open(&p), [0, 1, 2, 3, 5, 6, 7]);
        assert_eq!(p.toward(7), (40, 40));
    }

    #[test]
    fn hard_boards_keep_records_of_their_own() {
        let mut p = Progress::default();
        assert!(p.record(&outcome(Intermediate, true, 60.0)).best);
        // The same size, and a slower time, but the first of its kind.
        let news = p.record(&outcome(HardIntermediate, true, 90.0));
        assert!(news.best && news.previous.is_none());
        assert_eq!(p.best(Intermediate, 100), Some(60.0));
        assert_eq!(p.best(HardIntermediate, 100), Some(90.0));
        // They count towards the themes as the boards they're a harder kind of.
        assert_eq!(p.wins(), 2);
        assert_eq!(p.record(&outcome(HardExpert, true, 300.0)).unlocked, [5, 6]);
        let mut fresh = Progress::default();
        let news = fresh.record(&outcome(HardIntermediate, true, 90.0));
        assert_eq!(news.unlocked, [1, 3]);

        let mut k = Keeper::default();
        for d in [Intermediate, HardIntermediate, HardExpert] {
            assert!(k.finish(&won(d, 2), 0, 0).unwrap().best);
        }
        for d in [Intermediate, HardIntermediate, HardExpert] {
            assert_eq!(k.replay(d, 0).map(|r| r.difficulty), Some(d));
            assert!(k.gallery.0.iter().any(|p| p.difficulty == d));
        }
        assert_eq!(Gallery::parse(&k.gallery.format()), k.gallery);
        assert_eq!(Progress::parse(&k.progress.format()), k.progress);
    }

    #[test]
    fn saves_from_0_1_0_still_load() {
        // As that version wrote them, before there were hard boards.
        let p = Progress::parse(
            "beginner.games=3\nbeginner.wins=2\nbeginner.streak=1\nbeginner.best_streak=2\n\
             beginner.best_time=31.25\nbeginner.win_time=80.5\nbeginner.win_bv=61\n\
             beginner.best_rate=0.9\nintermediate.games=0\nintermediate.wins=0\n\
             intermediate.streak=0\nintermediate.best_streak=0\nintermediate.win_time=0\n\
             intermediate.win_bv=0\nintermediate.best_rate=0\nstreak=1\nbest_streak=2\n\
             daily_days=1\ndaily_day=20804\ndaily_time=95.5\ntheme=1\n",
        );
        let b = p.tally(Beginner);
        assert_eq!((b.games, b.wins, b.best_time), (3, 2, Some(31.25)));
        assert_eq!((p.theme, p.best_today(20_804)), (1, Some(95.5)));
        // The last daily lake cleared is the one day known.
        assert_eq!((p.daily_streak(20_805), p.daily_days), (1, 1));
        assert_eq!(p.daily_mark(20_804, 20_809), DayMark::Cleared);
        assert_eq!(p.tally(HardExpert), &Tally::default());
        let g = Gallery::parse("beginner 9 9 31.25 30 1797580800 0 100002000004000000008\n");
        assert_eq!(g.0.len(), 1);
        let replay = "difficulty=beginner\nseed=5\nsize=6x6\ntime=7.5\nmines=800000000\n\
                      moves=f0 s35\n";
        let r = Replay::parse(replay).and_then(Replay::checked).unwrap();
        assert_eq!((r.moves.len(), r.time), (2, 7.5));
        // When its moves were made isn't known: evenly spread, then.
        assert_eq!(r.times, [0.0, 7.5]);
        assert!(Replay::parse(&r.format()) == Some(r));
        let kept = Kept::parse(&(replay.replace("f0 s35", "f0") + "day=20804\n")).unwrap();
        assert_eq!((kept.so_far.times.len(), kept.day), (1, 20_804));
    }

    #[test]
    fn old_records_are_added_to_what_was_played_since() {
        let mut old = Progress::default();
        for (d, won, time, day) in [
            (Beginner, false, 5.0, 100),
            (Beginner, true, 20.0, 100),
            (Expert, true, 200.0, 100),
            (Daily, true, 90.0, 101),
        ] {
            old.record(&Outcome {
                day,
                ..outcome(d, won, time)
            });
        }
        let old = Progress::parse(&old.format());
        let mut new = Progress::default();
        for (won, time) in [(true, 30.0), (true, 25.0)] {
            new.record(&outcome(Beginner, won, time));
        }
        new.record(&Outcome {
            day: 102,
            ..outcome(Daily, true, 80.0)
        });
        let mut p = new.clone();
        p.bring_in(&old);
        let b = p.tally(Beginner);
        assert_eq!((b.games, b.wins, b.best_time), (4, 3, Some(20.0)));
        assert_eq!((b.win_time, b.win_bv), (75.0, 90));
        // Nothing was lost since, so the old runs of wins carry on.
        assert_eq!((b.streak, b.best_streak), (3, 3));
        assert_eq!((p.streak, p.best_streak), (6, 6));
        assert_eq!((p.tally(Expert).wins, p.tally(HardExpert).games), (1, 0));
        // Both days are cleared, and the later one is the last.
        assert_eq!((p.daily_days, p.daily_streak(102)), (2, 2));
        assert_eq!((p.best_today(102), p.best_today(101)), (Some(80.0), None));
        assert!(p.brought_in && !new.brought_in);
        assert_eq!(Progress::parse(&p.format()), p);
        // A loss since ends the old run, but what it came to stands.
        new.record(&outcome(Beginner, false, 1.0));
        new.bring_in(&old);
        assert_eq!((new.streak, new.tally(Beginner).streak), (0, 0));
        assert_eq!(new.best_streak, 3);
    }

    #[test]
    fn the_same_day_in_both_apps_is_one_day() {
        let cleared = |time| {
            let mut p = Progress::default();
            p.record(&outcome(Daily, true, time));
            p
        };
        let mut p = cleared(80.0);
        p.bring_in(&cleared(60.0));
        assert_eq!((p.daily_days, p.best_today(100)), (1, Some(60.0)));
        // The biggest numbers a file can claim are no trouble either.
        let huge = Progress::parse("beginner.games=4294967295\nstreak=4294967295\n");
        p.bring_in(&huge);
        p.bring_in(&huge);
        assert_eq!(p.tally(Beginner).games, u32::MAX);
    }

    #[test]
    fn the_theme_comes_along_unless_one_was_chosen_here() {
        let mut old = Progress::default();
        for _ in 0..5 {
            old.record(&outcome(Beginner, true, 9.0));
        }
        old.theme = 2;
        let mut p = Progress::default();
        p.bring_in(&old);
        assert_eq!(p.theme, 2);
        let mut p = Progress {
            theme: 1,
            ..Progress::default()
        };
        p.bring_in(&old);
        assert_eq!(p.theme, 1);
    }

    #[test]
    fn a_keeper_takes_in_a_copy_and_keeps_the_best_of_both() {
        let progress = "beginner.games=3\nbeginner.wins=2\nbeginner.best_time=7.5\n\
                        streak=1\nbest_streak=2\n";
        let replay = |time: f32| {
            format!(
                "difficulty=beginner\nseed=5\nsize=6x6\ntime={time}\nmines=800000000\n\
                 moves=f0 s35\n"
            )
        };
        let gallery = "beginner 9 9 31.25 30 1797580800 0 100002000004000000008\n";
        let copy = |time| {
            records::tests::pack(&[
                ("progress", progress),
                ("gallery", gallery),
                ("replay-beginner", &replay(time)),
            ])
        };
        let mut k = Keeper::default();
        // A damaged copy changes nothing.
        let damaged = copy(7.5).replace("wins=2", "wins=3");
        assert_eq!(k.bring_in(&damaged), Err(records::Fault::Damaged));
        assert_eq!(k.progress, Progress::default());
        // Nor does an empty one, which leaves the next to be brought.
        let empty = records::tests::pack(&[("progress", "beginner.games=0\ntheme=0\n")]);
        assert_eq!(k.bring_in(&empty), Ok(0));
        assert_eq!(k.progress, Progress::default());
        assert_eq!(k.fetch_old(), 0);
        assert!(!k.progress.brought_in);
        assert_eq!(k.bring_in(&copy(7.5)), Ok(3));
        assert_eq!(k.progress.tally(Beginner).wins, 2);
        assert_eq!(k.gallery.0.len(), 1);
        assert_eq!(k.replay(Beginner, 0).map(|r| r.time), Some(7.5));
        // The faster game is the one kept, whichever app it's from.
        for (theirs, kept) in [(9.0, 7.5), (6.0, 6.0)] {
            let mut k = Keeper {
                replays: k.replays.clone(),
                ..Keeper::default()
            };
            k.bring_in(&copy(theirs)).unwrap();
            assert_eq!(k.replay(Beginner, 0).map(|r| r.time), Some(kept));
        }
    }

    #[test]
    fn custom_boards_dont_count_towards_themes_or_bests() {
        let mut p = Progress::default();
        for _ in 0..50 {
            let news = p.record(&outcome(Custom, true, 1.0));
            assert!(!news.best && news.unlocked.is_empty());
        }
        assert_eq!((p.wins(), p.best_streak), (0, 0));
        assert_eq!(p.tally(Custom).wins, 50);
        assert_eq!(p.best(Custom, 100), None);
        // Nor does losing one break a run on the others.
        p.record(&outcome(Beginner, true, 9.0));
        p.record(&outcome(Custom, false, 1.0));
        p.record(&outcome(Beginner, true, 9.0));
        assert_eq!(p.streak, 2);
    }

    #[test]
    fn days_in_a_row_are_counted_and_marked() {
        let mut p = Progress::default();
        let clear = |p: &mut Progress, day| {
            p.record(&Outcome {
                day,
                ..outcome(Daily, true, 60.0)
            });
        };
        assert_eq!((p.daily_streak(100), p.longest_daily_streak()), (0, 0));
        assert_eq!(
            (p.daily_mark(99, 100), p.months_back(100)),
            (DayMark::Plain, 0)
        );
        for day in [100, 101, 102, 104, 104, 105] {
            clear(&mut p, day);
        }
        assert_eq!((p.daily_days, p.longest_daily_streak()), (5, 3));
        // Up to today, or to yesterday while there's still time for today's.
        assert_eq!(p.daily_streak(105), 2);
        assert_eq!(p.daily_streak(106), 2);
        assert_eq!(p.daily_streak(107), 0);
        // A lost game doesn't break it.
        p.record(&outcome(Daily, false, 9.0));
        assert_eq!(p.daily_streak(105), 2);
        let marks: Vec<DayMark> = (99..=107).map(|d| p.daily_mark(d, 107)).collect();
        use DayMark::*;
        assert_eq!(
            marks,
            [Plain, Cleared, Cleared, Cleared, Missed, Cleared, Cleared, Missed, Plain]
        );
        assert!(p.format().contains("daily_cleared=100-102 104-105\n"));
        assert_eq!(Progress::parse(&p.format()), p);
        // Day 100 is in April 1970.
        assert_eq!((p.months_back(107), p.months_back(150)), (0, 1));
    }

    #[test]
    fn nonsense_days_are_skipped() {
        let p = Progress::parse("daily_cleared=5 x 9-7 12-13 1-99999999999 8-\n");
        assert_eq!(p.cleared.iter().copied().collect::<Vec<_>>(), [5, 12, 13]);
        assert_eq!(p.daily_days, 3);
    }

    #[test]
    fn a_daily_lake_finished_after_midnight_counts_for_its_own_day() {
        let g = won(Daily, daily::seed(20_809));
        let o = Outcome::of(&g, 20_810).unwrap();
        assert_eq!(o.day, 20_809);
        let mut k = Keeper::default();
        k.finish(&g, 0, 20_810 * 86_400 + 30);
        assert_eq!(k.progress.daily_streak(20_810), 1);
        assert!(k.replay(Daily, 20_810).is_none() && k.replay(Daily, 20_809).is_some());
    }

    #[test]
    fn the_daily_lake_counts_days_and_keeps_todays_best() {
        let mut p = Progress::default();
        let daily = |day, time| Outcome {
            day,
            ..outcome(Daily, true, time)
        };
        assert!(p.record(&daily(100, 80.0)).best);
        // Again the same day: a better time is the day's best, and it's still one day.
        assert!(!p.record(&daily(100, 90.0)).best);
        assert!(p.record(&daily(100, 70.0)).best);
        assert_eq!((p.daily_days, p.best_today(100)), (1, Some(70.0)));
        // A new day starts over, though the all-time best stays.
        assert_eq!(p.best_today(101), None);
        let next = p.record(&daily(101, 95.0));
        assert!(next.best && next.previous.is_none());
        assert_eq!((p.daily_days, p.best_today(101)), (2, Some(95.0)));
        assert_eq!(p.tally(Daily).best_time, Some(70.0));
        // The third day's lake unlocks Lantern Fair; losing one doesn't count as a day.
        let lost = Outcome {
            day: 102,
            ..outcome(Daily, false, 5.0)
        };
        assert!(p.record(&lost).unlocked.is_empty());
        // (It's also the fifth win of any kind, which is Rowan's goal.)
        assert_eq!(p.record(&daily(102, 99.0)).unlocked, [2, 4]);
    }

    #[test]
    fn progress_round_trips() {
        let mut p = Progress::default();
        for (i, d) in Difficulty::ALL.into_iter().enumerate() {
            p.record(&outcome(d, true, 30.25 + i as f32));
            p.record(&outcome(d, i % 2 == 0, 12.5));
        }
        p.theme = 1;
        assert_eq!(Progress::parse(&p.format()), p);
        assert_eq!(
            Progress::parse(&Progress::default().format()),
            Progress::default()
        );
    }

    #[test]
    fn a_progress_file_cant_claim_what_wasnt_earned() {
        let p = Progress::parse("theme=7\nbeginner.games=2\nbeginner.wins=9\nnonsense\nx.y=1\n");
        assert_eq!(p.theme, 0);
        assert_eq!(p.tally(Beginner).wins, 2);
        // Bad numbers are skipped.
        let p = Progress::parse("beginner.best_time=NaN\nbeginner.games=-4\ndaily_time=inf\n");
        assert_eq!(p, Progress::default());
    }

    #[test]
    fn mines_round_trip_as_hex() {
        for cells in [1usize, 3, 4, 5, 81, 256, 480] {
            let mines: Vec<bool> = (0..cells).map(|i| i % 3 == 0 || i % 7 == 2).collect();
            let hex = mines_to_hex(&mines);
            assert_eq!(hex.len(), cells.div_ceil(4));
            assert_eq!(mines_from_hex(&hex, cells), Some(mines));
        }
        assert_eq!(mines_to_hex(&[true, false, false, true, true]), "98");
        // The wrong length, a bad digit, or mines past the edge: not a board.
        assert_eq!(mines_from_hex("98", 9), None);
        assert_eq!(mines_from_hex("9g", 5), None);
        assert_eq!(mines_from_hex("94", 5), None);
    }

    #[test]
    fn a_won_game_makes_a_picture_and_a_replay_and_a_lost_one_neither() {
        let g = won(Beginner, 3);
        let p = Picture::of(&g, 2, 1_800_000_000).unwrap();
        assert_eq!((p.width, p.height, p.theme, p.time), (9, 9, 2, 12.5));
        assert_eq!(p.mines.iter().filter(|&&m| m).count(), 10);
        assert_eq!(p.bv, score::three_bv(&p.field()));
        let r = Replay::of(&g).unwrap();
        assert_eq!(r.moves, g.moves);
        // Lost, or still going: nothing to keep.
        let mut lost = Game::new(Beginner, Spec::new(9, 9, 10), 3);
        lost.sweep(40);
        assert!(Picture::of(&lost, 0, 0).is_none() && Replay::of(&lost).is_none());
        let mine = View::of(&lost).deduce().cells(Know::Mine).next().unwrap();
        lost.sweep(mine);
        assert!(lost.is_over() && !lost.is_won());
        assert!(Picture::of(&lost, 0, 0).is_none() && Replay::of(&lost).is_none());
    }

    #[test]
    fn replays_round_trip_and_play_back_to_the_same_board() {
        for (d, seed) in [
            (Beginner, 1),
            (Intermediate, 2),
            (Expert, 3),
            (Daily, 4),
            (Custom, 5),
            (HardIntermediate, 6),
            (HardExpert, 7),
        ] {
            let g = won(d, seed);
            let r = Replay::of(&g).unwrap();
            let back = Replay::parse(&r.format()).unwrap();
            assert_eq!(back, r);
            let r = back.checked().expect("a real game checks out");
            let mut again = r.game();
            for &m in &r.moves {
                assert!(again.play(m));
            }
            assert!(again.is_won());
            for i in 0..g.spec.cells() {
                assert_eq!(again.cell(i), g.cell(i));
                assert_eq!(again.number(i), g.number(i));
            }
        }
    }

    /// A Beginner game a few moves in, with a sprig planted and 31.5 seconds on the clock.
    fn part_way(seed: u64) -> Game {
        let spec = Beginner.spec(Spec::custom(8, 8, 8), false);
        let mut g = Game::new(Beginner, spec, seed);
        g.sweep(spec.cells() / 2);
        let view = View::of(&g).deduce();
        if let Some(m) = view.cells(Know::Mine).next() {
            g.mark(m, false);
        }
        if let Some(safe) = view.cells(Know::Safe).next() {
            g.sweep(safe);
        }
        g.update(31.5);
        assert_eq!(g.phase, Phase::Playing);
        g
    }

    #[test]
    fn a_game_left_part_way_comes_back_as_it_stood_and_paused() {
        for seed in 1..=20 {
            let g = part_way(seed);
            let kept = Kept::of(&g, 20_804).unwrap();
            let back = Kept::parse(&kept.format()).unwrap();
            assert_eq!(back, kept);
            let mut again = back.game().expect("a real game comes back");
            assert_eq!((again.difficulty, again.seed), (g.difficulty, g.seed));
            assert_eq!((again.spec, again.time), (g.spec, g.time));
            assert_eq!(again.moves, g.moves);
            assert_eq!(again.mines_left(), g.mines_left());
            for i in 0..g.spec.cells() {
                assert_eq!(again.cell(i), g.cell(i));
                assert_eq!(again.number(i), g.number(i));
            }
            // Paused, with nothing to announce, and the clock stopped until it's carried on.
            assert!(again.is_paused() && again.take_events().is_empty());
            again.update(5.0);
            assert_eq!(again.time, g.time);
            again.toggle_pause();
            again.update(5.0);
            assert_eq!(again.time, g.time + 5.0);
        }
    }

    #[test]
    fn only_a_game_under_way_is_kept() {
        let spec = Beginner.spec(Spec::custom(8, 8, 8), false);
        // Not begun.
        assert!(Kept::of(&Game::new(Beginner, spec, 3), 1).is_none());
        // Over.
        assert!(Kept::of(&won(Beginner, 3), 1).is_none());
        assert!(Kept::of(&part_way(3), 1).is_some());
    }

    #[test]
    fn a_kept_game_that_was_tampered_with_doesnt_come_back() {
        let g = part_way(7);
        let kept = Kept::of(&g, 1).unwrap();
        // A move that can't be made.
        let mut odd = kept.clone();
        odd.so_far.moves.push(odd.so_far.moves[0]);
        assert!(odd.game().is_none());
        // Moves that end the game: there's nothing left to go back to.
        let mine = (0..g.spec.cells())
            .find(|&i| kept.so_far.mines[i] && g.cell(i) == Cell::Hidden)
            .unwrap();
        let mut lost = kept.clone();
        lost.so_far.moves.push(Move {
            kind: MoveKind::Sweep,
            cell: mine,
        });
        assert!(lost.game().is_none());
        // Cut short, or without its day.
        let text = kept.format();
        assert!(Kept::parse(&text[..text.len() / 2]).is_none());
        assert!(Kept::parse(&kept.so_far.format()).is_none());
        assert!(Kept::parse("").is_none());
    }

    #[test]
    fn a_replay_that_was_tampered_with_isnt_kept() {
        let r = Replay::of(&won(Beginner, 9)).unwrap();
        // Cut short: it doesn't clear the board.
        let mut short = r.clone();
        short.moves.truncate(r.moves.len() - 1);
        assert!(short.checked().is_none());
        // A move that can't be made.
        let mut odd = r.clone();
        odd.moves.insert(1, r.moves[0]);
        assert!(odd.checked().is_none());
        // The mines moved: the same sweeps now hit one, or leave cells covered.
        let mut moved = r.clone();
        moved.mines.rotate_left(1);
        assert!(moved.checked().is_none());
        // And text that isn't a replay at all.
        assert!(Replay::parse("").is_none());
        assert!(Replay::parse(&r.format().replace("moves=s", "moves=z")).is_none());
        assert!(Replay::parse(&r.format().replace("size=9x9", "size=9x10")).is_none());
        assert!(Replay::parse(&r.format().replace("size=9x9", "size=0x0")).is_none());
    }

    #[test]
    fn the_gallery_keeps_the_best_in_order() {
        let base = Picture::of(&won(Beginner, 3), 0, 0).unwrap();
        let mut g = Gallery::default();
        for i in 0..10u32 {
            // Shorter times rate higher.
            let p = Picture {
                time: 100.0 - i as f32 * 7.0,
                when: u64::from(i),
                ..base.clone()
            };
            assert!(g.offer(p));
        }
        assert_eq!(g.0.len(), GALLERY_SIZE);
        let whens: Vec<u64> = g.0.iter().map(|p| p.when).collect();
        assert_eq!(whens, [9, 8, 7, 6, 5, 4]);
        // One that doesn't make the cut isn't hung.
        assert!(!g.offer(Picture {
            time: 500.0,
            ..base.clone()
        }));
        // And the file reads back the same, skipping lines that aren't pictures.
        let text = g.format() + "rubbish\nbeginner 9 9 1.0 5 0 0 zz\nbeginner 9 9 1.0 5 0 99 00\n";
        assert_eq!(Gallery::parse(&text), g);
    }

    #[test]
    fn finishing_a_game_updates_everything_at_once() {
        let mut k = Keeper::default();
        // Never begun: nothing to count.
        let fresh = Game::new(Beginner, Spec::new(9, 9, 10), 1);
        assert!(k.finish(&fresh, 0, 0).is_none());
        assert_eq!(k.progress, Progress::default());

        let when = 1_800_000_000;
        let day = crate::core::daily::day_of(when);
        let g = won(Beginner, 3);
        let news = k.finish(&g, 0, when).unwrap();
        assert!(news.best);
        assert_eq!(news.unlocked, [1]);
        assert_eq!(k.gallery.0.len(), 1);
        assert_eq!(k.replay(Beginner, day).map(|r| r.seed), Some(3));
        assert!(k.replay(Expert, day).is_none());

        // A slower win is hung too but doesn't replace the replay.
        let mut slow = won(Beginner, 4);
        slow.time = 99.0;
        let slow = slow;
        assert!(!k.finish(&slow, 0, when).unwrap().best);
        assert_eq!(k.gallery.0.len(), 2);
        assert_eq!(k.replay(Beginner, day).map(|r| r.seed), Some(3));

        // Given up part-way: a game, not a win, and the run is over.
        let mut quit = Game::new(Beginner, Spec::new(9, 9, 10), 5);
        quit.sweep(40);
        assert!(!quit.is_over());
        k.finish(&quit, 0, when);
        let t = k.progress.tally(Beginner);
        assert_eq!((t.games, t.wins, t.streak), (3, 2, 0));

        // The daily lake's replay is only for its own day.
        k.finish(&won(Daily, 7), 0, when);
        assert!(k.replay(Daily, day).is_some());
        assert!(k.replay(Daily, day + 1).is_none());
    }

    #[test]
    fn a_game_won_with_hints_counts_but_sets_no_records() {
        let mut p = Progress::default();
        let helped = |d, time| Outcome {
            assisted: true,
            ..outcome(d, true, time)
        };
        let news = p.record(&helped(Beginner, 5.0));
        assert!(!news.best && news.unlocked == [1]);
        let t = *p.tally(Beginner);
        assert_eq!((t.games, t.wins, t.streak), (1, 1, 1));
        assert_eq!(
            (t.best_time, t.best_rate, t.average_time()),
            (None, 0.0, Some(5.0))
        );
        // The first without is the first best time, slower or not.
        let news = p.record(&outcome(Beginner, true, 60.0));
        assert!(news.best && news.previous.is_none());

        // The daily lake: cleared, with no time for today.
        p.record(&helped(Daily, 50.0));
        assert_eq!(
            (p.daily_days, p.daily_day, p.best_today(100)),
            (1, Some(100), None)
        );
        assert_eq!(Progress::parse(&p.format()), p);
        assert!(p.record(&outcome(Daily, true, 80.0)).best);
        assert_eq!((p.daily_days, p.best_today(100)), (1, Some(80.0)));

        let mut k = Keeper::default();
        let when = 1_800_000_000;
        let day = crate::core::daily::day_of(when);
        // Yesterday's daily lake left a replay, which today's with hints mustn't pass off as
        // today's.
        k.finish(&won(Daily, 3), 0, when - 86_400);
        let mut g = won(Daily, 4);
        g.assisted = true;
        k.finish(&g, 0, when);
        assert!(k.replay(Daily, day).is_none());
        let mut g = won(Expert, 4);
        g.assisted = true;
        assert!(!k.finish(&g, 0, when).unwrap().best);
        assert!(k.replay(Expert, day).is_none());
        assert_eq!((k.gallery.0.len(), k.progress.tally(Expert).wins), (1, 1));
    }

    #[test]
    fn a_kept_game_remembers_when_its_moves_were_made() {
        let mut g = part_way(5);
        g.update(4.0);
        let i = (0..81).find(|&i| g.cell(i) == Cell::Hidden).unwrap();
        g.mark(i, false);
        let times = g.times.clone();
        assert_eq!(times.len(), g.moves.len());
        assert!(times[times.len() - 1] >= 4.0);
        let back = Kept::parse(&Kept::of(&g, 1).unwrap().format()).unwrap();
        let mut back = back.game().unwrap();
        assert_eq!(back.times, times);
        // And goes on from there.
        back.toggle_pause();
        back.update(1.0);
        back.mark(i, false);
        assert_eq!(back.times.last(), Some(&back.time));
    }

    #[test]
    fn times_that_make_no_sense_are_made_up() {
        let good = Replay::of(&won(Beginner, 3)).unwrap();
        let text = good.format();
        let line = text.lines().find(|l| l.starts_with("times=")).unwrap();
        let even = spread(good.moves.len(), good.time);
        for bad in [
            "times=",
            "times=1 2",
            "times=x",
            &line.replacen("0.00", "NaN", 1),
        ] {
            let r = Replay::parse(&text.replace(line, bad)).unwrap();
            assert_eq!(r.times, even, "{bad}");
            assert!(r.checked().is_some());
        }
        assert_eq!(spread(1, 9.0), [0.0]);
        assert!(spread(0, 9.0).is_empty());
    }

    #[test]
    fn a_kept_game_remembers_its_hints() {
        let mut g = part_way(5);
        let plain = Kept::of(&g, 1).unwrap();
        assert!(!plain.game().unwrap().assisted);
        g.apply(crate::core::Action::Hint);
        let kept = Kept::parse(&Kept::of(&g, 1).unwrap().format()).unwrap();
        assert!(kept.game().unwrap().assisted);
        // One kept by 0.1.0 has no such line, and no hints.
        let old = plain.format().replace("assisted=0\n", "");
        assert!(!old.contains("assisted"));
        assert_eq!(Kept::parse(&old), Some(plain));
    }

    #[test]
    fn a_locked_theme_cant_be_chosen() {
        let mut k = Keeper::default();
        k.set_theme(3);
        assert_eq!(k.progress.theme, 0);
        k.finish(&won(Beginner, 3), 0, 0);
        k.set_theme(1);
        assert_eq!(k.progress.theme, 1);
    }
}
