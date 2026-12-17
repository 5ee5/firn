//! The music: one original loop, made in code like the effects. Ten bars of five beats in
//! A minor pentatonic, 30 seconds long, as four stems that play in step and are faded in and
//! out as the lake is swept:
//!
//! - **Kantele**: a plucked pattern, three beats and two. Always there.
//! - **Drone**: bowed low strings, a root and its fifth. From a quarter of the lake swept.
//! - **Drum**: a frame drum on one and four, and sleigh bells between. From half.
//! - **Flute**: a birch flute's slow tune over the top. For the last quarter.
//!
//! Each stem's tails are folded back into its start, so the loop has no seam.

use crate::synth::{mix_tones, note, pluck, Tone, Wave, RATE};

/// A beat, at 100 to the minute.
pub const BEAT: f32 = 0.6;
/// Half a beat: the kantele's step.
pub const EIGHTH: f32 = BEAT / 2.0;
pub const BEATS: usize = 5;
pub const BAR: f32 = BEAT * BEATS as f32;
pub const BARS: usize = 10;
pub const LOOP_SECONDS: f32 = BAR * BARS as f32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stem {
    Kantele,
    Drone,
    Drum,
    Flute,
}

impl Stem {
    pub const ALL: [Stem; 4] = [Stem::Kantele, Stem::Drone, Stem::Drum, Stem::Flute];
}

/// How much of the lake must be swept before each stem comes in.
pub const DRONE_FROM: f32 = 0.25;
pub const DRUM_FROM: f32 = 0.5;
pub const FLUTE_FROM: f32 = 0.75;

/// The mix on the title screen and the menus: the kantele over a quiet drone.
pub const TITLE_MIX: [f32; 4] = [1.0, 0.6, 0.0, 0.0];

/// The volume each stem should fade toward (in `Stem::ALL` order). `swept` is how much of
/// the lake is clear, 0 to 1; `over` is how the game ended, if it has.
pub fn target_mix(swept: f32, paused: bool, over: Option<bool>) -> [f32; 4] {
    let mix = match over {
        // The ice gave way: silence, for the crack to ring in.
        Some(false) => [0.0; 4],
        // Cleared: everything but the drum, which has done its work.
        Some(true) => [1.0, 1.0, 0.0, 1.0],
        None => {
            let from = |at: f32| if swept >= at { 1.0 } else { 0.0 };
            [1.0, from(DRONE_FROM), from(DRUM_FROM), from(FLUTE_FROM)]
        }
    };
    if paused {
        mix.map(|v| v * 0.3)
    } else {
        mix
    }
}

// ---------- the tune ----------

// Pitches, in semitones from A4.
const G2: i32 = -26;
const A2: i32 = -24;
const C3: i32 = -21;
const D3: i32 = -19;
const G3: i32 = -14;
const A3: i32 = -12;
const C4: i32 = -9;
const D4: i32 = -7;
const E4: i32 = -5;
const G4: i32 = -2;
const A4: i32 = 0;
const C5: i32 = 3;
const D5: i32 = 5;
const E5: i32 = 7;
const G5: i32 = 10;
const A5: i32 = 12;
const C6: i32 = 15;
const D6: i32 = 17;

/// What each bar stands on: the drone's root, and the four strings the kantele plays.
struct Bar {
    root: i32,
    strings: [i32; 4],
}

#[rustfmt::skip]
const HARMONY: [Bar; BARS] = [
    Bar { root: A2, strings: [A3, E4, A4, C5] },
    Bar { root: A2, strings: [A3, E4, G4, C5] },
    Bar { root: C3, strings: [C4, E4, G4, C5] },
    Bar { root: C3, strings: [C4, G4, C5, D5] },
    Bar { root: D3, strings: [D4, A4, D5, E5] },
    Bar { root: D3, strings: [D4, G4, A4, D5] },
    Bar { root: A2, strings: [A3, E4, A4, C5] },
    Bar { root: C3, strings: [G3, C4, E4, G4] },
    Bar { root: G2, strings: [D4, G4, A4, D5] },
    Bar { root: A2, strings: [A3, E4, G4, A4] },
];

/// The kantele's pattern through a bar: the eighth it falls on, which string, how loud.
/// Three beats and two: the low string leads each group.
const PATTERN: [(usize, usize, f32); 8] = [
    (0, 0, 1.0),
    (2, 2, 0.6),
    (3, 1, 0.5),
    (4, 3, 0.65),
    (6, 0, 0.85),
    (7, 2, 0.55),
    (8, 3, 0.6),
    (9, 1, 0.4),
];

/// The flute's tune: bar, the beat it starts on, how many beats it lasts, pitch. The last
/// bar is left empty, for breath.
const TUNE: &[(usize, usize, usize, i32)] = &[
    (0, 0, 3, E5),
    (0, 3, 2, G5),
    (1, 0, 5, A5),
    (2, 0, 2, G5),
    (2, 2, 1, E5),
    (2, 3, 2, G5),
    (3, 0, 3, C6),
    (3, 3, 2, A5),
    (4, 0, 3, D6),
    (4, 3, 2, C6),
    (5, 0, 5, A5),
    (6, 0, 2, E5),
    (6, 2, 1, G5),
    (6, 3, 2, A5),
    (7, 0, 3, G5),
    (7, 3, 2, D5),
    (8, 0, 5, E5),
];

fn loop_len() -> usize {
    (LOOP_SECONDS * RATE as f32).round() as usize
}

/// When eighth `eighth` of bar `bar` falls, in seconds.
fn at(bar: usize, eighth: usize) -> f32 {
    bar as f32 * BAR + eighth as f32 * EIGHTH
}

/// Sums the tones into one loop, folding whatever rings past the end back into the start.
fn looped(tones: &[Tone]) -> Vec<f32> {
    let raw = mix_tones(tones);
    let n = loop_len();
    let mut out = vec![0.0f32; n];
    for (i, s) in raw.iter().enumerate() {
        out[i % n] += s;
    }
    out
}

/// A few echoes, each quieter, that wrap round the loop like everything else: the far shore.
fn echo(buf: &mut [f32], delay: f32, feedback: f32, mix: f32) {
    let n = buf.len();
    let d = (delay * RATE as f32) as usize;
    let dry = buf.to_vec();
    let mut gain = mix;
    for tap in 1..=3 {
        for (i, s) in dry.iter().enumerate() {
            buf[(i + tap * d) % n] += s * gain;
        }
        gain *= feedback;
    }
}

fn finish(buf: &mut [f32]) {
    for s in buf {
        *s = s.tanh();
    }
}

fn render_kantele() -> Vec<f32> {
    let mut tones = Vec::new();
    for (b, bar) in HARMONY.iter().enumerate() {
        for &(eighth, string, vol) in &PATTERN {
            tones.extend(pluck(at(b, eighth), bar.strings[string], 1.6, 0.3 * vol));
        }
    }
    let mut buf = looped(&tones);
    echo(&mut buf, EIGHTH * 3.0, 0.4, 0.22);
    finish(&mut buf);
    buf
}

fn render_drone() -> Vec<f32> {
    let mut tones = Vec::new();
    for (b, bar) in HARMONY.iter().enumerate() {
        // Each bar's notes overlap the next's, so the bow never seems to stop.
        let (start, dur) = (at(b, 0), BAR * 1.25);
        for (semis, vol) in [
            (bar.root, 0.075),
            (bar.root + 7, 0.045),
            (bar.root + 12, 0.026),
        ] {
            let f = note(semis);
            tones.push(
                Tone::new(start, dur, f, f, Wave::Triangle, vol)
                    .lp(700.0)
                    .attack(0.7)
                    .held()
                    .vibrato(0.004, 4.6),
            );
            // A second bow a hair sharp, for the slow beating of two strings.
            let g = f * 1.003;
            tones.push(
                Tone::new(start, dur, g, g, Wave::Sine, vol * 0.6)
                    .attack(0.9)
                    .held(),
            );
        }
    }
    let mut buf = looped(&tones);
    finish(&mut buf);
    buf
}

fn render_drum() -> Vec<f32> {
    let mut tones = Vec::new();
    for b in 0..BARS {
        // The frame drum: one, and four (the "two" of three-and-two), with a lighter
        // touch before the bar turns.
        for (eighth, vol) in [(0, 1.0), (6, 0.8), (9, 0.35)] {
            let t = at(b, eighth);
            tones.push(Tone::new(t, 0.5, 96.0, 58.0, Wave::Sine, 0.5 * vol).attack(0.004));
            tones.push(Tone::new(t, 0.18, 190.0, 120.0, Wave::Sine, 0.14 * vol));
            tones.push(Tone::new(t, 0.05, 1.0, 1.0, Wave::Noise, 0.12 * vol).lp(1800.0));
        }
        // Sleigh bells on the off-beats, a little louder where the second group starts.
        for eighth in [1, 3, 5, 7, 9] {
            let t = at(b, eighth);
            let vol = if eighth == 5 { 0.05 } else { 0.03 };
            for (hz, late) in [(5200.0, 0.0), (6300.0, 0.012), (7450.0, 0.02)] {
                tones.push(Tone::new(t + late, 0.16, hz, hz * 0.995, Wave::Bell, vol));
            }
        }
    }
    let mut buf = looped(&tones);
    finish(&mut buf);
    buf
}

fn render_flute() -> Vec<f32> {
    let mut tones = Vec::new();
    for &(bar, beat, beats, pitch) in TUNE {
        let (start, dur) = (at(bar, beat * 2), beats as f32 * BEAT * 0.96);
        let f = note(pitch);
        tones.push(
            Tone::new(start, dur, f, f, Wave::Sine, 0.1)
                .attack(0.07)
                .held()
                .vibrato(0.006, 5.2),
        );
        tones.push(
            Tone::new(start, dur, f * 2.0, f * 2.0, Wave::Triangle, 0.018)
                .lp(3000.0)
                .attack(0.1)
                .held(),
        );
        // Breath.
        tones.push(
            Tone::new(start, dur, 1.0, 1.0, Wave::Noise, 0.02)
                .lp(2400.0)
                .attack(0.03)
                .held(),
        );
    }
    let mut buf = looped(&tones);
    echo(&mut buf, BEAT, 0.35, 0.2);
    finish(&mut buf);
    buf
}

pub fn render(stem: Stem) -> Vec<f32> {
    match stem {
        Stem::Kantele => render_kantele(),
        Stem::Drone => render_drone(),
        Stem::Drum => render_drum(),
        Stem::Flute => render_flute(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::PENTATONIC;

    #[test]
    fn the_loop_is_thirty_seconds_of_five_four() {
        assert!((LOOP_SECONDS - 30.0).abs() < 0.01, "{LOOP_SECONDS}");
        assert_eq!(BEATS, 5);
    }

    #[test]
    fn stems_are_exactly_one_loop_long_and_clean() {
        for stem in Stem::ALL {
            let s = render(stem);
            assert_eq!(s.len(), loop_len(), "{stem:?}");
            assert!(s.iter().all(|x| x.is_finite()), "{stem:?}");
            let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(peak > 0.05 && peak <= 1.0, "{stem:?} peak {peak}");
        }
    }

    #[test]
    fn loop_seam_is_continuous() {
        // Tails wrap into the start, so the jump across the seam is no bigger than
        // ordinary sample-to-sample movement inside the loop.
        for stem in Stem::ALL {
            let s = render(stem);
            let seam = (s[s.len() - 1] - s[0]).abs();
            let typical = s
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0f32, f32::max);
            assert!(
                seam <= typical,
                "{stem:?} seam {seam} vs max step {typical}"
            );
        }
    }

    fn in_scale(pitch: i32) -> bool {
        PENTATONIC.contains(&pitch.rem_euclid(12))
    }

    #[test]
    fn every_note_is_in_a_minor_pentatonic() {
        for (b, bar) in HARMONY.iter().enumerate() {
            assert!(in_scale(bar.root), "bar {b} root");
            // The drone's fifth above the root, too.
            assert!(in_scale(bar.root + 7), "bar {b} fifth");
            assert!(bar.strings.iter().all(|&s| in_scale(s)), "bar {b} strings");
        }
        for &(bar, _, _, p) in TUNE {
            assert!(in_scale(p), "bar {bar}: {p}");
        }
    }

    #[test]
    fn the_tune_fits_its_bars_and_never_overlaps() {
        let mut last_end = 0.0f32;
        for &(bar, beat, beats, _) in TUNE {
            assert!(bar < BARS);
            assert!(beat + beats <= BEATS, "note overruns bar {bar}");
            let s = at(bar, beat * 2);
            assert!(s >= last_end - 1e-4, "overlapping notes in bar {bar}");
            last_end = s + beats as f32 * BEAT;
        }
        // The last bar is a rest.
        assert!(TUNE.iter().all(|n| n.0 < BARS - 1));
    }

    #[test]
    fn the_kantele_plays_three_and_two() {
        // The low string on the first beat and the fourth, and nothing off the grid.
        let low: Vec<usize> = PATTERN.iter().filter(|p| p.1 == 0).map(|p| p.0).collect();
        assert_eq!(low, [0, 6]);
        assert!(PATTERN.iter().all(|p| p.0 < BEATS * 2 && p.1 < 4));
        assert!(PATTERN.windows(2).all(|w| w[0].0 < w[1].0));
        // Its strings go from low to high in every bar, within the instrument's range.
        for bar in &HARMONY {
            assert!(bar.strings.windows(2).all(|w| w[0] < w[1]));
            assert!(bar.strings.iter().all(|&s| (G3..=E5).contains(&s)));
        }
    }

    #[test]
    fn the_mix_builds_as_the_lake_is_swept() {
        assert_eq!(target_mix(0.0, false, None), [1.0, 0.0, 0.0, 0.0]);
        assert_eq!(target_mix(0.25, false, None), [1.0, 1.0, 0.0, 0.0]);
        assert_eq!(target_mix(0.6, false, None), [1.0, 1.0, 1.0, 0.0]);
        assert_eq!(target_mix(0.75, false, None), [1.0; 4]);
        // Losing silences it; winning lets it ring without the drum.
        assert_eq!(target_mix(0.9, false, Some(false)), [0.0; 4]);
        assert_eq!(target_mix(1.0, false, Some(true)), [1.0, 1.0, 0.0, 1.0]);
        let paused = target_mix(0.9, true, None);
        assert!(paused.iter().all(|&v| (v - 0.3).abs() < 1e-6));
    }

    /// `SFX_DUMP_DIR=/some/dir cargo test --release dump_music -- --ignored` writes each stem
    /// and a full mix as .wav files to audition.
    #[test]
    #[ignore]
    fn dump_music() {
        let dir = std::env::var("SFX_DUMP_DIR").expect("set SFX_DUMP_DIR");
        std::fs::create_dir_all(&dir).unwrap();
        let t = std::time::Instant::now();
        let stems: Vec<Vec<f32>> = Stem::ALL.iter().map(|&s| render(s)).collect();
        println!("rendered {} stems in {:?}", stems.len(), t.elapsed());
        for (stem, samples) in Stem::ALL.iter().zip(&stems) {
            let peak = samples.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
            println!("{stem:?}: peak {peak:.2} rms {rms:.3}");
            let path = format!("{dir}/music_{stem:?}.wav");
            std::fs::write(path, crate::synth::to_wav(samples)).unwrap();
        }
        let mut mix = vec![0.0f32; loop_len()];
        for samples in &stems {
            for (m, x) in mix.iter_mut().zip(samples) {
                *m += x * 0.55;
            }
        }
        let peak = mix.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        println!("full mix peak {peak:.2}");
        let mix: Vec<f32> = mix.iter().map(|x| x.tanh()).collect();
        std::fs::write(
            format!("{dir}/music_full_mix.wav"),
            crate::synth::to_wav(&mix),
        )
        .unwrap();
    }
}
