//! The boards on offer: their sizes, how many mines they hold, how hard they are to work out,
//! and the limits on a custom one.

use super::solver::Level;

/// The size of a board and how many mines are under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Spec {
    pub width: usize,
    pub height: usize,
    pub mines: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Difficulty {
    Beginner,
    Intermediate,
    Expert,
    Custom,
    /// The day's board, an Intermediate one, the same for everyone.
    Daily,
    /// The same sizes for experienced players: boards the basic rules can't clear.
    HardIntermediate,
    HardExpert,
}

/// A custom board's sides, in cells.
pub const MIN_SIDE: usize = 6;
pub const MAX_SIDE: usize = 40;
/// A custom board has at most this share of its cells mined, in percent. Expert has 20.6.
/// See docs/GENERATION.md for why there's a limit.
pub const MAX_DENSITY: usize = 25;

impl Spec {
    pub const fn new(width: usize, height: usize, mines: usize) -> Self {
        Self {
            width,
            height,
            mines,
        }
    }

    pub fn cells(&self) -> usize {
        self.width * self.height
    }

    /// A custom board, brought within the limits.
    pub fn custom(width: usize, height: usize, mines: usize) -> Self {
        let (w, h) = (
            width.clamp(MIN_SIDE, MAX_SIDE),
            height.clamp(MIN_SIDE, MAX_SIDE),
        );
        Self::new(w, h, mines.clamp(1, Self::max_mines(w, h)))
    }

    /// The most mines a custom `w` × `h` board may have.
    pub fn max_mines(w: usize, h: usize) -> usize {
        w * h * MAX_DENSITY / 100
    }

    /// Turned on its side.
    pub fn turned(self) -> Self {
        Self::new(self.height, self.width, self.mines)
    }
}

impl Difficulty {
    /// In the order the saves count them in, so new kinds go at the end.
    pub const ALL: [Difficulty; Difficulty::COUNT] = [
        Difficulty::Beginner,
        Difficulty::Intermediate,
        Difficulty::Expert,
        Difficulty::Custom,
        Difficulty::Daily,
        Difficulty::HardIntermediate,
        Difficulty::HardExpert,
    ];
    pub const COUNT: usize = 7;

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Beginner => "Beginner",
            Difficulty::Intermediate => "Intermediate",
            Difficulty::Expert => "Expert",
            Difficulty::Custom => "Custom",
            Difficulty::Daily => "Daily",
            Difficulty::HardIntermediate => "Hard Intermediate",
            Difficulty::HardExpert => "Hard Expert",
        }
    }

    /// The name used in save files.
    pub fn key(self) -> &'static str {
        match self {
            Difficulty::Beginner => "beginner",
            Difficulty::Intermediate => "intermediate",
            Difficulty::Expert => "expert",
            Difficulty::Custom => "custom",
            Difficulty::Daily => "daily",
            Difficulty::HardIntermediate => "hard-intermediate",
            Difficulty::HardExpert => "hard-expert",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.key() == key)
    }

    /// Its place in [`Difficulty::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// How deep the reasoning it asks for goes.
    pub fn level(self) -> Level {
        match self {
            Difficulty::HardIntermediate | Difficulty::HardExpert => Level::Hard,
            _ => Level::Basic,
        }
    }

    /// The board it plays on. `custom` is the player's own, and `tall` turns Expert on its
    /// side so it suits an upright screen.
    pub fn spec(self, custom: Spec, tall: bool) -> Spec {
        match self {
            Difficulty::Beginner => Spec::new(9, 9, 10),
            Difficulty::Intermediate | Difficulty::Daily | Difficulty::HardIntermediate => {
                Spec::new(16, 16, 40)
            }
            Difficulty::Expert | Difficulty::HardExpert if tall => Spec::new(16, 30, 99),
            Difficulty::Expert | Difficulty::HardExpert => Spec::new(30, 16, 99),
            Difficulty::Custom => Spec::custom(custom.width, custom.height, custom.mines),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANY: Spec = Spec::new(10, 10, 10);

    #[test]
    fn the_classic_boards() {
        use Difficulty::*;
        assert_eq!(Beginner.spec(ANY, false), Spec::new(9, 9, 10));
        assert_eq!(Intermediate.spec(ANY, true), Spec::new(16, 16, 40));
        assert_eq!(Expert.spec(ANY, false), Spec::new(30, 16, 99));
        assert_eq!(Expert.spec(ANY, true), Expert.spec(ANY, false).turned());
        assert_eq!(Custom.spec(ANY, true), ANY);
        for tall in [false, true] {
            assert_eq!(
                HardIntermediate.spec(ANY, tall),
                Intermediate.spec(ANY, tall)
            );
            assert_eq!(HardExpert.spec(ANY, tall), Expert.spec(ANY, tall));
        }
        let hard = Difficulty::ALL.map(|d| d.level() == Level::Hard);
        assert_eq!(hard, [false, false, false, false, false, true, true]);
    }

    #[test]
    fn custom_boards_are_kept_within_limits() {
        assert_eq!(Spec::custom(0, 999, 0), Spec::new(MIN_SIDE, MAX_SIDE, 1));
        let full = Spec::custom(10, 10, 100);
        assert_eq!(full.mines, 25);
        // Expert's density is allowed at Expert's size.
        assert!(Spec::max_mines(30, 16) >= 99);
    }

    #[test]
    fn keys_round_trip_and_indices_match() {
        for (i, d) in Difficulty::ALL.into_iter().enumerate() {
            assert_eq!(Difficulty::from_key(d.key()), Some(d));
            assert_eq!(d.index(), i);
        }
        assert_eq!(Difficulty::from_key("hard"), None);
    }
}
