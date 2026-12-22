//! Board codes: a board as a few letters to send to someone, like `FIRN-E-7K3Q-X2M9`.
//!
//! After `FIRN-` comes the kind of board (see [`KINDS`]), then its seed and first cell as eight
//! symbols:
//!
//! - 26 bits of seed and 9 of first cell, five bits a symbol, the biggest first;
//! - a last symbol worked out from the rest and the kind, which catches a typo.
//!
//! A custom board's size and mines come along too, making thirteen. A daily lake's code holds
//! the day in the seed's place.
//!
//! The symbols are the digits and the letters without I, L, O and U, so no two look alike. In
//! reading, I and L count as 1 and O as 0, and small letters, spaces and hyphens don't matter.
//!
//! The codes promise that [`super::generate`] never changes what it makes of a seed. Its pinned
//! boards and the pinned codes below hold it to that.

use super::difficulty::{MAX_SIDE, MIN_SIDE};
use super::game::MoveKind;
use super::{daily, Difficulty, Game, Spec};

/// How many bits of seed a code has room for. Every new board's seed fits.
pub const SEED_BITS: u32 = 26;
const SEEDS: u64 = 1 << SEED_BITS;

/// `seed` brought down to one a code can hold.
pub fn short_seed(seed: u64) -> u64 {
    seed % SEEDS
}

const SYMBOLS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The letters each kind of board goes by.
const KINDS: [(&str, Difficulty); Difficulty::COUNT] = [
    ("B", Difficulty::Beginner),
    ("I", Difficulty::Intermediate),
    ("E", Difficulty::Expert),
    ("C", Difficulty::Custom),
    ("D", Difficulty::Daily),
    ("HI", Difficulty::HardIntermediate),
    ("HE", Difficulty::HardExpert),
];

/// The most letters and digits a code can have, `FIRN` included.
const LONGEST: usize = 4 + 1 + 13;

/// One board: everything it takes to lay it again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Code {
    pub difficulty: Difficulty,
    /// The board as it lies on its side, for Expert; see [`Code::board`].
    spec: Spec,
    seed: u64,
    first: usize,
    /// The day it was the daily lake, if it was.
    pub day: Option<u64>,
}

/// What's wrong with a code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Nothing there yet.
    Empty,
    /// It stops after an H, which HI and HE both begin with.
    Hard,
    /// This many symbols are missing.
    Short(usize),
    /// This many are too many.
    Long(usize),
    /// It begins with something that's no kind of board.
    Kind(char),
    /// A character no code has.
    Letter(char),
    /// It reads as a code, but the check says it isn't one.
    Typo,
    /// A daily lake that hasn't come yet.
    Early,
}

impl Fault {
    /// Whether the code may only be unfinished.
    pub fn unfinished(self) -> bool {
        matches!(self, Fault::Empty | Fault::Hard | Fault::Short(_))
    }

    pub fn message(self) -> String {
        match self {
            Fault::Empty => "It looks like FIRN-E-7K3Q-X2M9".to_owned(),
            Fault::Hard => "After H comes I or E".to_owned(),
            Fault::Short(1) => "One more letter or digit to go".to_owned(),
            Fault::Short(n) => format!("{n} more letters or digits to go"),
            Fault::Long(1) => "That's one letter or digit too many".to_owned(),
            Fault::Long(n) => format!("That's {n} letters or digits too many"),
            Fault::Kind(c) => format!("No code starts with {c}: it's B, I, E, C, D, HI or HE"),
            Fault::Letter(c) => format!("There's never a {c} in a code"),
            Fault::Typo => "No lake has this code. Look for a typo".to_owned(),
            Fault::Early => "That daily lake hasn't come yet".to_owned(),
        }
    }
}

impl Code {
    /// The code of the board `game` is on. `None` before the first sweep, unless the first
    /// cell is given, and for a board from before there were codes, whose seed is too long.
    pub fn of(game: &Game) -> Option<Self> {
        let sweep = |m: &&super::game::Move| m.kind == MoveKind::Sweep;
        let first = match game.moves.iter().find(sweep) {
            Some(m) => m.cell,
            None => game.start()?,
        };
        let mut code = Self {
            difficulty: game.difficulty,
            spec: game.spec,
            seed: game.seed,
            first,
            day: None,
        };
        if code.may_turn() && game.spec.height > game.spec.width {
            code.spec = game.spec.turned();
            code.first = turned(first, game.spec.width);
        }
        if game.seed >= SEEDS {
            // A daily lake, today's or another day's played as an Intermediate one.
            let day = daily::day_from_seed(game.seed).filter(|&d| d < SEEDS)?;
            let lake = Self::daily(day);
            return (lake.spec == code.spec && lake.first == first).then_some(lake);
        }
        Some(code)
    }

    /// The daily lake of `day`.
    fn daily(day: u64) -> Self {
        let spec = Difficulty::Daily.spec(Spec::new(0, 0, 0), false);
        let seed = daily::seed(day);
        Self {
            difficulty: Difficulty::Daily,
            spec,
            seed,
            first: Game::daily_start(spec, seed),
            day: Some(day),
        }
    }

    /// Expert boards are turned to suit the screen; their codes are the same either way.
    fn may_turn(&self) -> bool {
        matches!(self.difficulty, Difficulty::Expert | Difficulty::HardExpert)
    }

    /// The board to play on a `tall` screen or a wide one, waiting at its first cell. An old
    /// daily lake is an Intermediate one now.
    pub fn board(&self, tall: bool) -> Game {
        let (spec, first) = if tall && self.may_turn() {
            (self.spec.turned(), turned(self.first, self.spec.width))
        } else {
            (self.spec, self.first)
        };
        let difficulty = match self.difficulty {
            Difficulty::Daily => Difficulty::Intermediate,
            d => d,
        };
        Game::new(difficulty, spec, self.seed).begin_at(first)
    }

    /// What the code is for, for the player to see before playing it.
    pub fn describe(&self) -> String {
        match self.day {
            Some(day) => format!("The daily lake of {}", daily::format_date(day)),
            None => format!(
                "{}, {} × {}, {} mines",
                self.difficulty.name(),
                self.spec.width,
                self.spec.height,
                self.spec.mines
            ),
        }
    }

    /// The symbols after the kind, as numbers 0 to 31, the check last.
    fn symbols(&self) -> Vec<u8> {
        let seed = self.day.unwrap_or(self.seed);
        let (bits, n) = if self.difficulty == Difficulty::Custom {
            let s = self.spec;
            let sides = ((s.width - MIN_SIDE) << 6) | (s.height - MIN_SIDE);
            let size = (sides << 9 | s.mines) as u64;
            ((seed << 11 | self.first as u64) << 21 | size, 12)
        } else {
            (seed << 9 | self.first as u64, 7)
        };
        let mut out: Vec<u8> = (0..n).rev().map(|i| (bits >> (5 * i)) as u8 & 31).collect();
        out.push(check(self.difficulty, &out));
        out
    }

    fn letters(&self) -> &'static str {
        KINDS[self.difficulty.index()].0
    }

    /// Reads a code as someone typed or pasted it.
    pub fn read(text: &str) -> Result<Self, Fault> {
        let typed = tidy(text);
        let mut rest = typed.as_str();
        // All of it, or as much as there is so far.
        rest = rest.strip_prefix("FIRN").unwrap_or(rest);
        if "FIR".starts_with(rest) {
            return Err(Fault::Empty);
        }
        if rest == "H" {
            return Err(Fault::Hard);
        }
        let (letters, difficulty) = KINDS
            .into_iter()
            .find(|(k, _)| rest.starts_with(k))
            .ok_or_else(|| {
                // After an H it's the second letter that's wrong.
                let c = rest.strip_prefix('H').unwrap_or(rest).chars().next();
                Fault::Kind(c.unwrap_or('H'))
            })?;
        let mut symbols = Vec::new();
        for c in rest[letters.len()..].chars() {
            let plain = match c {
                'I' | 'L' => '1',
                'O' => '0',
                c => c,
            };
            let at = SYMBOLS.iter().position(|&s| char::from(s) == plain);
            symbols.push(at.ok_or(Fault::Letter(c))? as u8);
        }
        let wanted = if difficulty == Difficulty::Custom {
            13
        } else {
            8
        };
        match symbols.len() {
            n if n < wanted => return Err(Fault::Short(wanted - n)),
            n if n > wanted => return Err(Fault::Long(n - wanted)),
            _ => {}
        }
        let code = Self::from_symbols(difficulty, &symbols).ok_or(Fault::Typo)?;
        // Whatever was read has to be what's written for that board, check and all.
        if code.symbols() != symbols {
            return Err(Fault::Typo);
        }
        Ok(code)
    }

    fn from_symbols(difficulty: Difficulty, symbols: &[u8]) -> Option<Self> {
        let (_, body) = symbols.split_last()?;
        let bits = body.iter().fold(0u64, |a, &s| a << 5 | u64::from(s));
        if difficulty == Difficulty::Daily {
            return Some(Self::daily(bits >> 9));
        }
        let (spec, seed, first) = if difficulty == Difficulty::Custom {
            let width = (bits >> 15 & 63) as usize + MIN_SIDE;
            let height = (bits >> 9 & 63) as usize + MIN_SIDE;
            let mines = (bits & 511) as usize;
            if width > MAX_SIDE || height > MAX_SIDE {
                return None;
            }
            let spec = Spec::custom(width, height, mines);
            if spec.mines != mines {
                return None;
            }
            (spec, bits >> 32, (bits >> 21 & 2047) as usize)
        } else {
            let spec = difficulty.spec(Spec::new(0, 0, 0), false);
            (spec, bits >> 9, (bits & 511) as usize)
        };
        (seed < SEEDS && first < spec.cells()).then_some(Self {
            difficulty,
            spec,
            seed,
            first,
            day: None,
        })
    }
}

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let symbols: String = self
            .symbols()
            .iter()
            .map(|&s| char::from(SYMBOLS[usize::from(s)]))
            .collect();
        f.write_str(&spaced(&format!("{}{symbols}", self.letters())))
    }
}

/// The cell `i` of a board `width` wide, once the board is turned on its side.
fn turned(i: usize, width: usize) -> usize {
    // On a board `width` wide, (x, y) goes to (y, x) on one as wide as this is high. The
    // height is what's left of the classic Expert sizes.
    let height = 46 - width;
    let (x, y) = (i % width, i / width);
    x * height + y
}

/// The last symbol: the rest weighed by the powers of 2 in the field of 32 elements, the kind
/// among them. Changing any one symbol, or swapping two that are side by side, changes it.
fn check(difficulty: Difficulty, symbols: &[u8]) -> u8 {
    let double = |v: u8| {
        let v = v << 1;
        // Modulo x⁵ + x² + 1, which the powers of 2 run through every element of.
        if v & 32 == 0 {
            v
        } else {
            v ^ 0b10_0101
        }
    };
    let kind = difficulty.index() as u8 + 1;
    [kind]
        .iter()
        .chain(symbols)
        .fold(0, |sum, &s| double(sum ^ s))
}

/// What can count in a code out of `text`: if there's `FIRN` in it, from there to the next
/// space, so a whole message can be pasted; otherwise all of it. In capitals, without the
/// hyphens, and no longer than it takes to see that it's too long.
pub fn tidy(text: &str) -> String {
    let upper = text.to_uppercase();
    let code = match upper.find("FIRN-") {
        Some(at) => upper[at..].split_whitespace().next().unwrap_or(""),
        None => &upper,
    };
    let wanted = |c: &char| c.is_alphanumeric();
    code.chars().filter(wanted).take(LONGEST + 6).collect()
}

/// `typed` (see [`tidy`]) as a code is written, however much of it there is: `FIRN-E-7K3Q-X2`.
pub fn spaced(typed: &str) -> String {
    let rest = typed.strip_prefix("FIRN").unwrap_or(typed);
    let letters = if rest.starts_with('H') { 2 } else { 1 };
    let mut out = "FIRN-".to_owned();
    let count = rest.chars().count();
    for (i, c) in rest.chars().enumerate() {
        // In fours after the kind; a thirteenth symbol stays with the last four.
        let along = i.wrapping_sub(letters);
        let last = along == 12 && count == letters + 13;
        if i >= letters && along % 4 == 0 && !last {
            out.push('-');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::rng::Rng;
    use std::collections::HashSet;
    use Difficulty::*;

    /// A board of kind `d` just begun, on a wide screen or a tall one.
    fn begun(d: Difficulty, tall: bool, rng: &mut Rng) -> Game {
        let custom = Spec::custom(6 + rng.below(35), 6 + rng.below(35), 1 + rng.below(400));
        let spec = d.spec(custom, tall);
        let seed = match d {
            Daily => daily::seed(20_000 + rng.below(9000) as u64),
            _ => short_seed(rng.next_u64()),
        };
        let mut g = Game::new(d, spec, seed);
        let first = g.start().unwrap_or(rng.below(spec.cells()));
        g.sweep(first);
        g
    }

    fn mines(g: &Game) -> Vec<bool> {
        let f = g.laid().unwrap();
        (0..f.len()).map(|i| f.is_mine(i)).collect()
    }

    #[test]
    fn a_code_brings_back_the_very_same_board() {
        let mut rng = Rng::new(4);
        for d in Difficulty::ALL {
            for i in 0..16 {
                let tall = i % 2 == 1;
                let g = begun(d, tall, &mut rng);
                let code = Code::of(&g).unwrap();
                let text = code.to_string();
                let read = Code::read(&text).unwrap();
                assert_eq!(read, code, "{text}");
                let mut again = read.board(tall);
                let first = again.start().unwrap();
                assert_eq!(first, g.moves[0].cell);
                assert_eq!(again.spec, g.spec);
                // It can be begun nowhere else.
                again.sweep((first + 1) % g.spec.cells());
                assert!(again.moves.is_empty());
                assert_eq!(Code::of(&again), Some(code), "before the first sweep too");
                again.sweep(first);
                assert_eq!(mines(&again), mines(&g), "{text}");
                assert_eq!(Code::of(&again), Some(code), "{text}");
            }
        }
    }

    #[test]
    fn an_expert_code_is_the_same_board_either_way_up() {
        let mut rng = Rng::new(8);
        for d in [Expert, HardExpert] {
            let g = begun(d, true, &mut rng);
            let code = Code::of(&g).unwrap();
            let mut wide = code.board(false);
            assert_eq!((wide.spec.width, wide.spec.height), (30, 16));
            wide.sweep(wide.start().unwrap());
            assert_eq!(Code::of(&wide), Some(code));
            let (a, b) = (g.laid().unwrap(), wide.laid().unwrap());
            for i in 0..a.len() {
                assert_eq!(a.is_mine(i), b.is_mine(turned(i, 16)));
                assert_eq!(turned(turned(i, 16), 30), i);
            }
        }
    }

    #[test]
    fn codes_stay_what_they_are() {
        // If one of these changes, every code anyone has kept is broken.
        let code = |d: Difficulty, seed, first| {
            let mut g = Game::new(d, d.spec(Spec::custom(20, 12, 45), false), seed);
            g.sweep(g.start().unwrap_or(first));
            Code::of(&g).unwrap().to_string()
        };
        assert_eq!(code(Beginner, 1, 40), "FIRN-B-0000-0H8K");
        assert_eq!(code(Expert, 47_654_321, 255), "FIRN-E-PQ4P-RQZ0");
        assert_eq!(code(Custom, 12_345_678, 100), "FIRN-C-1F31-9R68-E31D0");
        assert_eq!(code(HardExpert, 67_108_863, 479), "FIRN-HE-ZZZZ-ZYZE");
        assert_eq!(code(Daily, daily::seed(20_809), 0), "FIRN-D-00A5-4M4P");
    }

    #[test]
    fn any_one_typo_and_any_two_symbols_swapped_are_caught() {
        let mut rng = Rng::new(2);
        for d in Difficulty::ALL {
            let code = Code::of(&begun(d, false, &mut rng)).unwrap();
            let text = tidy(&code.to_string());
            let body = 4 + code.letters().len();
            for i in body..text.len() {
                for &s in SYMBOLS {
                    let mut t = text.clone().into_bytes();
                    if t[i] == s {
                        continue;
                    }
                    t[i] = s;
                    let t = String::from_utf8(t).unwrap();
                    assert_eq!(Code::read(&t), Err(Fault::Typo), "{t} for {text}");
                }
                if i + 1 < text.len() && text.as_bytes()[i] != text.as_bytes()[i + 1] {
                    let mut t = text.clone().into_bytes();
                    t.swap(i, i + 1);
                    let t = String::from_utf8(t).unwrap();
                    assert_eq!(Code::read(&t), Err(Fault::Typo), "{t} for {text}");
                }
            }
        }
        // The wrong kind of board, too.
        let text = Code::of(&begun(Intermediate, false, &mut rng)).unwrap();
        let text = text.to_string();
        for other in ["B", "E", "D", "HI", "HE"] {
            let t = text.replace("-I-", &format!("-{other}-"));
            assert_eq!(Code::read(&t), Err(Fault::Typo), "{t}");
        }
    }

    #[test]
    fn letters_typed_at_random_are_hardly_ever_a_code() {
        let mut rng = Rng::new(77);
        let mut taken = 0;
        for i in 0..6400 {
            let n = if i % 4 == 3 { 13 } else { 8 };
            let mut t = ["B", "E", "HI", "C"][i % 4].to_owned();
            t.extend((0..n).map(|_| char::from(SYMBOLS[rng.below(32)])));
            // Whatever is taken is a real board, and written the same.
            if let Ok(code) = Code::read(&t) {
                taken += 1;
                assert_eq!(tidy(&code.to_string()), format!("FIRN{t}"));
                code.board(true).sweep(0);
            }
        }
        assert!(taken < 6400 / 32, "{taken}");
    }

    #[test]
    fn a_code_reads_however_its_written() {
        let mut rng = Rng::new(5);
        let code = Code::of(&begun(HardIntermediate, false, &mut rng)).unwrap();
        let text = code.to_string();
        for t in [
            text.to_lowercase(),
            text.replace('-', ""),
            text.replace('-', " "),
            text.trim_start_matches("FIRN-").to_owned(),
            format!("  {text}\n"),
            format!("Try this one: {text} (it took me 3:20!)"),
            text.replace('1', "l").replace('0', "o"),
        ] {
            assert_eq!(Code::read(&t), Ok(code), "{t}");
        }
    }

    #[test]
    fn what_is_wrong_is_said_plainly() {
        let mut rng = Rng::new(5);
        let good = Code::of(&begun(Expert, false, &mut rng)).unwrap();
        let good = good.to_string();
        let cut = &good[..good.len() - 2];
        for (text, fault) in [
            ("", Fault::Empty),
            ("FIR", Fault::Empty),
            ("firn-", Fault::Empty),
            ("H", Fault::Hard),
            ("firn-h", Fault::Hard),
            ("E", Fault::Short(8)),
            ("C123", Fault::Short(10)),
            (cut, Fault::Short(2)),
            (&(good.clone() + "77"), Fault::Long(2)),
            ("X123", Fault::Kind('X')),
            ("HX", Fault::Kind('X')),
            ("E12U", Fault::Letter('U')),
            ("E12É", Fault::Letter('É')),
            ("E00000000", Fault::Typo),
        ] {
            assert_eq!(Code::read(text), Err(fault), "{text}");
            assert!(!fault.message().is_empty());
        }
        assert!(Fault::Short(2).unfinished() && !Fault::Typo.unfinished());
        assert_eq!(Fault::Short(1).message(), "One more letter or digit to go");
        // A whole page pasted by mistake isn't kept whole.
        assert!(tidy(&"FIRN-E-7 ".repeat(1000)).len() < 10);
        assert!(tidy(&"9".repeat(1000)).len() < 30);
    }

    #[test]
    fn half_a_code_is_spaced_as_it_will_be() {
        for (typed, shown) in [
            ("", "FIRN-"),
            ("E", "FIRN-E"),
            ("E7", "FIRN-E-7"),
            ("FIRNE7K3Q", "FIRN-E-7K3Q"),
            ("E7K3QX2M9", "FIRN-E-7K3Q-X2M9"),
            ("H", "FIRN-H"),
            ("HE7", "FIRN-HE-7"),
            ("C1234567890AB", "FIRN-C-1234-5678-90AB"),
            ("C1234567890ABC", "FIRN-C-1234-5678-90ABC"),
        ] {
            assert_eq!(spaced(typed), shown);
        }
    }

    #[test]
    fn an_old_daily_lake_is_played_as_an_intermediate_one() {
        let g = Game::new(
            Daily,
            Daily.spec(Spec::new(0, 0, 0), true),
            daily::seed(20_809),
        );
        let code = Code::of(&g).unwrap();
        assert_eq!(code.day, Some(20_809));
        assert_eq!(code.describe(), "The daily lake of 22 Dec 2026");
        let old = code.board(false);
        assert_eq!((old.difficulty, old.start()), (Intermediate, g.start()));
        assert_eq!(Code::of(&old), Some(code));
    }

    #[test]
    fn a_board_with_a_long_seed_from_before_has_no_code() {
        let mut g = Game::new(Beginner, Spec::new(9, 9, 10), 0x1234_5678_9ABC_DEF0);
        g.sweep(40);
        assert_eq!(Code::of(&g), None);
        // But the next one from it does.
        let mut g = Game::new(Beginner, Spec::new(9, 9, 10), g.next_seed());
        g.sweep(40);
        assert!(Code::of(&g).is_some());
    }

    #[test]
    fn different_boards_have_different_codes() {
        let mut rng = Rng::new(31);
        let codes: HashSet<String> = (0..300)
            .map(|_| {
                Code::of(&begun(Beginner, false, &mut rng))
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert!(codes.len() >= 299);
    }
}
