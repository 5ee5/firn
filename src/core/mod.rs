//! Platform-independent game logic. Nothing in here touches macroquad, so it is unit-testable
//! headless.

pub mod code;
pub mod daily;
pub mod difficulty;
pub mod field;
pub mod game;
pub mod generate;
pub mod groups;
pub mod hint;
pub mod rng;
pub mod score;
pub mod solver;

pub use difficulty::{Difficulty, Spec};
pub use game::{Action, Cell, Event, Game, Phase};
