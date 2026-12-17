//! Plays the synthesized sound effects in response to game events, and mixes the music's
//! stems for the state of the game.

use std::collections::HashMap;

use macroquad::audio::{
    load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound,
};

use crate::core::{Cell, Event, Game};
use crate::music::{self, Stem};
use crate::synth::{self, Sfx};

/// Music sits under the effects.
const MUSIC_VOLUME: f32 = 0.5;
/// How fast stems fade toward their target volume, per second.
const FADE_RATE: f32 = 0.8;

pub struct Audio {
    sounds: HashMap<Sfx, Sound>,
    stems: Vec<Sound>,
    stem_volume: [f32; 4],
    music_started: bool,
    pub muted: bool,
    pub music_on: bool,
}

impl Audio {
    /// Synthesizes and uploads every effect. A sound that fails is skipped, never fatal.
    pub async fn load(muted: bool, music_on: bool) -> Self {
        let mut sounds = HashMap::new();
        for sfx in Sfx::ALL {
            if let Ok(s) = load_sound_from_bytes(&synth::to_wav(&synth::render(sfx))).await {
                sounds.insert(sfx, s);
            }
        }
        let mut stems = Vec::new();
        for stem in Stem::ALL {
            match load_sound_from_bytes(&synth::to_wav(&music::render(stem))).await {
                Ok(s) => stems.push(s),
                Err(_) => {
                    // The stems must stay in step, so a missing one drops the music.
                    stems.clear();
                    break;
                }
            }
        }
        Self {
            sounds,
            stems,
            stem_volume: [0.0; 4],
            music_started: false,
            muted,
            music_on,
        }
    }

    /// Starts every stem on the same frame, silent, from the top.
    fn start_music(&mut self) {
        for s in &self.stems {
            stop_sound(s);
        }
        for (s, v) in self.stems.iter().zip(&mut self.stem_volume) {
            *v = 0.0;
            play_sound(
                s,
                PlaySoundParams {
                    looped: true,
                    volume: 0.0,
                },
            );
        }
        self.music_started = true;
    }

    /// Fades each stem toward `target` (in `Stem::ALL` order). Call every frame.
    pub fn update_music(&mut self, dt: f32, mut target: [f32; 4]) {
        if self.stems.is_empty() {
            return;
        }
        if !self.music_started {
            self.start_music();
        }
        if self.muted || !self.music_on {
            target = [0.0; 4];
        }
        let step = FADE_RATE * dt;
        for (i, s) in self.stems.iter().enumerate() {
            let cur = self.stem_volume[i];
            let next = if cur < target[i] {
                (cur + step).min(target[i])
            } else {
                (cur - step).max(target[i])
            };
            if next != cur {
                self.stem_volume[i] = next;
                set_sound_volume(s, next * MUSIC_VOLUME);
            }
        }
    }

    /// The mix for a game under way.
    pub fn game_mix(game: &Game) -> [f32; 4] {
        let over = game.is_over().then(|| game.is_won());
        music::target_mix(game.swept(), game.is_paused(), over)
    }

    pub fn play(&self, sfx: Sfx, volume: f32) {
        if self.muted {
            return;
        }
        if let Some(s) = self.sounds.get(&sfx) {
            play_sound(
                s,
                PlaySoundParams {
                    looped: false,
                    volume,
                },
            );
        }
    }

    pub fn handle(&mut self, event: &Event) {
        match event {
            Event::Opened { cells, chord } => {
                self.play(Sfx::sweep(cells.len(), *chord), 0.55);
            }
            Event::Marked { to, .. } => match to {
                Cell::Flagged => self.play(Sfx::Mark, 0.8),
                Cell::Questioned => self.play(Sfx::Question, 0.7),
                _ => self.play(Sfx::Unmark, 0.7),
            },
            Event::Unsatisfied { .. } => self.play(Sfx::Tick, 0.7),
            Event::Refused { .. } => self.play(Sfx::Refuse, 0.7),
            Event::Lost { .. } => self.play(Sfx::Crack, 0.95),
            Event::Won { .. } => self.play(Sfx::Win, 0.85),
            Event::Paused(_) => self.play(Sfx::Button, 0.6),
        }
    }
}
