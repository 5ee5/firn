//! Vibration on touch screens: a tick when a sprig goes in or comes out, a firm click for a
//! cleared lake, and a double click for thin ice.
//!
//! Sweeping is silent in the hand: it's most of the game, and a phone that buzzes at every
//! tap soon gets switched off. One move can send several events, so the events of a frame are
//! gathered and only the strongest is felt.

use crate::core::Event;
use crate::platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Buzz {
    Tick,
    Click,
    Double,
}

/// What an event feels like, if anything.
pub fn buzz_for(event: &Event) -> Option<Buzz> {
    match event {
        // The long press says it has marked while the finger is still down.
        Event::Marked { .. } => Some(Buzz::Tick),
        Event::Won { .. } => Some(Buzz::Click),
        Event::Lost { .. } => Some(Buzz::Double),
        Event::Opened { .. }
        | Event::Unsatisfied { .. }
        | Event::Refused { .. }
        | Event::Hinted { .. }
        | Event::Paused(_) => None,
    }
}

pub struct Haptics {
    pub on: bool,
    pending: Option<Buzz>,
}

impl Haptics {
    pub fn new(on: bool) -> Self {
        Self { on, pending: None }
    }

    pub fn handle(&mut self, event: &Event) {
        self.pending = self.pending.max(buzz_for(event));
    }

    /// Buzzes this frame, as for an event.
    pub fn queue(&mut self, b: Buzz) {
        self.pending = self.pending.max(Some(b));
    }

    /// Plays the strongest buzz of the frame's events. Call once a frame, after them.
    pub fn flush(&mut self) {
        if let Some(b) = self.pending.take() {
            if self.on {
                platform::vibrate(b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Cell;

    fn marked() -> Event {
        Event::Marked {
            cell: 3,
            to: Cell::Flagged,
        }
    }

    #[test]
    fn marks_tick_and_the_end_is_felt_harder() {
        assert_eq!(buzz_for(&marked()), Some(Buzz::Tick));
        let unmarked = Event::Marked {
            cell: 3,
            to: Cell::Hidden,
        };
        assert_eq!(buzz_for(&unmarked), Some(Buzz::Tick));
        assert_eq!(buzz_for(&Event::Won { planted: vec![] }), Some(Buzz::Click));
        assert_eq!(buzz_for(&Event::Lost { hit: vec![4] }), Some(Buzz::Double));
        assert!(Buzz::Double > Buzz::Click && Buzz::Click > Buzz::Tick);
    }

    #[test]
    fn sweeping_is_silent_in_the_hand() {
        let opened = Event::Opened {
            cells: vec![(0, 0), (1, 1)],
            chord: false,
        };
        assert_eq!(buzz_for(&opened), None);
        assert_eq!(buzz_for(&Event::Refused { cell: 0 }), None);
        assert_eq!(buzz_for(&Event::Unsatisfied { cell: 0 }), None);
        assert_eq!(buzz_for(&Event::Paused(true)), None);
    }

    #[test]
    fn a_frame_keeps_only_its_strongest_buzz() {
        let mut h = Haptics::new(false);
        // The last sweep of a won game plants the sprigs still missing.
        h.handle(&Event::Won { planted: vec![1] });
        h.handle(&marked());
        assert_eq!(h.pending, Some(Buzz::Click));
        h.queue(Buzz::Double);
        assert_eq!(h.pending, Some(Buzz::Double));
        h.flush();
        assert_eq!(h.pending, None);
    }
}
