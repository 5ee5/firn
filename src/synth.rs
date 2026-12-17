//! Every sound effect, made in code: no audio files. The lake's sounds are a broom on snow
//! (filtered noise), ice singing as it takes a weight (a tone that falls fast, the way a
//! crack rings across a frozen lake), a spruce sprig pushed into crusted snow (a crunch and a
//! knock), and a kantele for the good news.

/// Samples a second.
pub const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sfx {
    /// One cell swept.
    Sweep,
    /// A stretch of ice swept clear at once.
    SweepWide,
    /// A number's neighbours swept together.
    Chord,
    /// A sprig planted.
    Mark,
    /// A mark taken off.
    Unmark,
    /// A question drawn in the snow.
    Question,
    /// A number that can't be swept round yet.
    Tick,
    /// A move that isn't allowed.
    Refuse,
    /// The ice gives way.
    Crack,
    /// The lake is clear.
    Win,
    /// A best time.
    Best,
    /// A theme unlocked.
    Unlock,
    /// A button.
    Button,
}

impl Sfx {
    pub const ALL: [Sfx; 13] = [
        Sfx::Sweep,
        Sfx::SweepWide,
        Sfx::Chord,
        Sfx::Mark,
        Sfx::Unmark,
        Sfx::Question,
        Sfx::Tick,
        Sfx::Refuse,
        Sfx::Crack,
        Sfx::Win,
        Sfx::Best,
        Sfx::Unlock,
        Sfx::Button,
    ];

    /// The sound of `cells` cells coming open.
    pub fn sweep(cells: usize, chord: bool) -> Sfx {
        match (cells, chord) {
            (6.., _) => Sfx::SweepWide,
            (_, true) => Sfx::Chord,
            _ => Sfx::Sweep,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Wave {
    Sine,
    Triangle,
    Noise,
    /// A plucked string: harmonics that die away faster the higher they are. The kantele.
    Pluck,
    /// A small bell: a few partials that aren't quite in tune with each other.
    Bell,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tone {
    pub start: f32,
    pub dur: f32,
    pub f0: f32,
    pub f1: f32,
    wave: Wave,
    vol: f32,
    attack: f32,
    /// One-pole low-pass cutoff in Hz, at the start and at the end.
    lowpass: Option<(f32, f32)>,
    /// Held at full level until a fade at the end, instead of dying away from the start.
    held: bool,
    /// Vibrato: depth as a share of the frequency, and rate in Hz.
    vibrato: Option<(f32, f32)>,
}

impl Tone {
    pub fn new(start: f32, dur: f32, f0: f32, f1: f32, wave: Wave, vol: f32) -> Self {
        Self {
            start,
            dur,
            f0,
            f1,
            wave,
            vol,
            attack: 0.002,
            lowpass: None,
            held: false,
            vibrato: None,
        }
    }

    pub fn lp(mut self, hz: f32) -> Self {
        self.lowpass = Some((hz, hz));
        self
    }

    /// A low-pass that moves from `from` to `to` over the tone: a broom stroke.
    pub fn lp_sweep(mut self, from: f32, to: f32) -> Self {
        self.lowpass = Some((from, to));
        self
    }

    pub fn attack(mut self, s: f32) -> Self {
        self.attack = s;
        self
    }

    pub fn held(mut self) -> Self {
        self.held = true;
        self
    }

    pub fn vibrato(mut self, depth: f32, hz: f32) -> Self {
        self.vibrato = Some((depth, hz));
        self
    }
}

/// Frequency of a note, in semitones relative to A4 (440 Hz).
pub fn note(semitones: i32) -> f32 {
    440.0 * 2f32.powf(semitones as f32 / 12.0)
}

/// A minor pentatonic, the lake's scale: A C D E G, as semitones from A.
pub const PENTATONIC: [i32; 5] = [0, 3, 5, 7, 10];

/// The `step`th note up the scale from A4, in semitones from A4.
pub fn pentatonic(step: usize) -> i32 {
    PENTATONIC[step % 5] + 12 * (step / 5) as i32
}

/// The tones summed, without the final soft clip, so music can layer more on top.
pub(crate) fn mix_tones(tones: &[Tone]) -> Vec<f32> {
    let total = tones.iter().map(|t| t.start + t.dur).fold(0.0f32, f32::max);
    let len = (total * RATE as f32).ceil() as usize + 1;
    let mut out = vec![0.0f32; len];
    let mut noise_state: u32 = 0x1234_5678;
    let dt = 1.0 / RATE as f32;

    for t in tones {
        let start = (t.start * RATE as f32) as usize;
        let n = (t.dur * RATE as f32) as usize;
        let decay_k = 6.9 / t.dur; // ~-60 dB by the end
        let fade = if t.held {
            ((0.25 * t.dur).min(0.4) * RATE as f32) as usize
        } else {
            (0.004 * RATE as f32) as usize
        }
        .max(1);
        let mut phase = 0.0f32;
        let mut lp_state = 0.0f32;

        for i in 0..n {
            let time = i as f32 * dt;
            let progress = i as f32 / n as f32;
            let mut freq = t.f0 * (t.f1 / t.f0).powf(progress);
            if let Some((depth, hz)) = t.vibrato {
                // It comes in after the note has spoken, as a player's does.
                let on = (time / 0.4).min(1.0);
                freq *= 1.0 + depth * on * (time * hz * std::f32::consts::TAU).sin();
            }
            phase = (phase + freq * dt).fract();
            let p = phase * std::f32::consts::TAU;

            let mut s = match t.wave {
                Wave::Sine => p.sin(),
                Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                Wave::Noise => {
                    noise_state ^= noise_state << 13;
                    noise_state ^= noise_state >> 17;
                    noise_state ^= noise_state << 5;
                    (noise_state as f32 / u32::MAX as f32) * 2.0 - 1.0
                }
                Wave::Pluck => {
                    let k = time * decay_k;
                    p.sin() * 0.62
                        + (p * 2.0).sin() * 0.3 * (-k * 0.7).exp()
                        + (p * 3.0).sin() * 0.2 * (-k * 1.5).exp()
                        + (p * 4.0).sin() * 0.12 * (-k * 2.4).exp()
                        + (p * 5.0).sin() * 0.08 * (-k * 3.5).exp()
                        + (p * 7.0).sin() * 0.05 * (-k * 5.0).exp()
                }
                Wave::Bell => {
                    let fast = (-time * decay_k * 2.5).exp();
                    p.sin() * 0.7
                        + (p * 2.76).sin() * 0.25 * fast
                        + (p * 5.40).sin() * 0.12 * fast
                        + (p * 2.0).sin() * 0.15
                }
            };

            if let Some((from, to)) = t.lowpass {
                let hz = from * (to / from).powf(progress);
                let rc = 1.0 / (std::f32::consts::TAU * hz);
                lp_state += dt / (rc + dt) * (s - lp_state);
                s = lp_state;
            }

            let attack = if t.attack > 0.0 {
                (time / t.attack).min(1.0)
            } else {
                1.0
            };
            let release = if i + fade > n {
                (n - i) as f32 / fade as f32
            } else {
                1.0
            };
            let body = if t.held { 1.0 } else { (-time * decay_k).exp() };

            if let Some(o) = out.get_mut(start + i) {
                *o += s * attack * body * release * t.vol;
            }
        }
    }
    out
}

pub(crate) fn render_tones(tones: &[Tone]) -> Vec<f32> {
    let mut out = mix_tones(tones);
    // Gentle soft clip so layered sounds never hard-clip.
    for s in &mut out {
        *s = s.tanh();
    }
    out
}

/// One stroke of the broom: a hiss that opens and closes.
fn stroke(start: f32, dur: f32, vol: f32) -> Tone {
    Tone::new(start, dur, 1.0, 1.0, Wave::Noise, vol)
        .lp_sweep(900.0, 5200.0)
        .attack(dur * 0.35)
        .held()
}

/// The ice answering: a tone that drops fast, high to low, as sound does along a frozen
/// lake (the high part of a crack arrives first).
fn sing(start: f32, dur: f32, from: f32, to: f32, vol: f32) -> [Tone; 2] {
    [
        Tone::new(start, dur, from, to, Wave::Sine, vol),
        Tone::new(
            start + 0.012,
            dur * 0.8,
            from * 1.5,
            to * 1.48,
            Wave::Sine,
            vol * 0.3,
        ),
    ]
}

/// A kantele string.
pub(crate) fn pluck(start: f32, semis: i32, dur: f32, vol: f32) -> [Tone; 2] {
    let f = note(semis);
    [
        Tone::new(start, dur, f, f, Wave::Pluck, vol),
        // The finger on the string.
        Tone::new(start, 0.012, 1.0, 1.0, Wave::Noise, vol * 0.18).lp(6000.0),
    ]
}

/// Snow giving under something pushed into it.
fn crunch(start: f32, vol: f32) -> [Tone; 2] {
    [
        Tone::new(start, 0.07, 1.0, 1.0, Wave::Noise, vol).lp_sweep(2600.0, 700.0),
        Tone::new(start + 0.02, 0.05, 1.0, 1.0, Wave::Noise, vol * 0.6).lp(1400.0),
    ]
}

/// A knock on wood.
fn knock(start: f32, hz: f32, vol: f32) -> [Tone; 2] {
    [
        Tone::new(start, 0.09, hz, hz * 0.82, Wave::Sine, vol),
        Tone::new(start, 0.03, hz * 2.7, hz * 2.4, Wave::Triangle, vol * 0.3),
    ]
}

pub fn render(sfx: Sfx) -> Vec<f32> {
    use Wave::*;
    let mut tones: Vec<Tone> = Vec::new();
    match sfx {
        Sfx::Sweep => {
            tones.push(stroke(0.0, 0.11, 0.8));
            tones.extend(sing(0.03, 0.09, 2100.0, 1500.0, 0.12));
        }
        Sfx::SweepWide => {
            tones.push(stroke(0.0, 0.2, 0.8));
            tones.push(stroke(0.16, 0.26, 0.65));
            tones.extend(sing(0.08, 0.42, 2600.0, 620.0, 0.16));
            tones.extend(sing(0.3, 0.3, 1500.0, 520.0, 0.08));
        }
        Sfx::Chord => {
            tones.push(stroke(0.0, 0.1, 0.8));
            tones.push(stroke(0.07, 0.13, 0.7));
            tones.extend(sing(0.05, 0.16, 2300.0, 1200.0, 0.13));
        }
        Sfx::Mark => {
            tones.extend(crunch(0.0, 0.3));
            tones.extend(knock(0.035, 340.0, 0.34));
        }
        Sfx::Unmark => {
            tones.extend(knock(0.0, 250.0, 0.24));
            tones.extend(crunch(0.03, 0.16));
        }
        Sfx::Question => {
            tones.extend(crunch(0.0, 0.14));
            tones.extend(pluck(0.02, 7, 0.3, 0.16));
            tones.extend(pluck(0.1, 10, 0.35, 0.14));
        }
        Sfx::Tick => tones.extend(knock(0.0, 520.0, 0.2)),
        Sfx::Refuse => {
            tones.push(Tone::new(0.0, 0.14, 150.0, 110.0, Sine, 0.4));
            tones.push(Tone::new(0.0, 0.03, 1.0, 1.0, Noise, 0.1).lp(900.0));
        }
        Sfx::Crack => {
            // The snap, the crack running away across the lake, the boom under it, and
            // the water.
            tones.push(Tone::new(0.0, 0.05, 1.0, 1.0, Noise, 0.7).lp_sweep(9000.0, 2500.0));
            tones.push(Tone::new(0.0, 0.03, 3200.0, 900.0, Triangle, 0.4));
            tones.extend(sing(0.02, 0.7, 3400.0, 240.0, 0.3));
            tones.extend(sing(0.16, 0.6, 2100.0, 180.0, 0.16));
            tones.push(Tone::new(0.03, 1.3, 78.0, 42.0, Sine, 0.75).attack(0.01));
            tones.push(Tone::new(0.03, 0.7, 156.0, 80.0, Sine, 0.25).attack(0.01));
            tones.push(
                Tone::new(0.3, 0.5, 1.0, 1.0, Noise, 0.16)
                    .lp_sweep(500.0, 2400.0)
                    .attack(0.15),
            );
            tones.push(Tone::new(0.42, 0.25, 420.0, 980.0, Sine, 0.1).attack(0.02));
        }
        Sfx::Win => {
            // Up the scale and a chord left ringing.
            for (i, step) in [0usize, 1, 2, 3, 4, 5, 7].into_iter().enumerate() {
                let vol = 0.2 + 0.015 * i as f32;
                tones.extend(pluck(i as f32 * 0.085, pentatonic(step) - 12, 1.3, vol));
            }
            for (i, semis) in [-12, 0, 7, 12].into_iter().enumerate() {
                tones.extend(pluck(0.68 + i as f32 * 0.03, semis, 2.2, 0.17));
            }
        }
        Sfx::Best => {
            for (i, semis) in [7, 12, 15, 19].into_iter().enumerate() {
                tones.extend(pluck(i as f32 * 0.07, semis, 1.1, 0.16));
                let f = note(semis + 12);
                tones.push(Tone::new(i as f32 * 0.07, 0.6, f, f, Bell, 0.04));
            }
        }
        Sfx::Unlock => {
            for (i, semis) in [0, 7, 12, 15, 19, 24].into_iter().enumerate() {
                let f = note(semis);
                tones.push(Tone::new(i as f32 * 0.11, 1.4, f, f, Bell, 0.13));
            }
            tones.extend(pluck(0.0, -12, 2.0, 0.2));
        }
        Sfx::Button => tones.extend(knock(0.0, 400.0, 0.2)),
    }
    render_tones(&tones)
}

/// Encode mono f32 samples (-1..1) as a 16-bit PCM WAV file.
pub fn to_wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, samples: &[f32]) {
        assert!(samples.len() > 100, "{name} too short");
        assert!(samples.iter().all(|s| s.is_finite()), "{name} has NaN/inf");
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.05, "{name} is silent (peak {peak})");
        assert!(peak <= 1.0, "{name} clips (peak {peak})");
        // Ends quietly, so there's no click.
        assert!(samples.last().unwrap().abs() < 0.01, "{name} ends abruptly");
    }

    fn seconds(sfx: Sfx) -> f32 {
        render(sfx).len() as f32 / RATE as f32
    }

    #[test]
    fn every_sound_renders_cleanly() {
        for sfx in Sfx::ALL {
            check(&format!("{sfx:?}"), &render(sfx));
        }
    }

    #[test]
    fn sounds_made_often_are_short_and_the_endings_are_long() {
        // A move's sound mustn't still be going when the next move is made.
        for sfx in [
            Sfx::Sweep,
            Sfx::Mark,
            Sfx::Unmark,
            Sfx::Tick,
            Sfx::Refuse,
            Sfx::Button,
        ] {
            assert!(seconds(sfx) < 0.2, "{sfx:?}");
        }
        assert!(seconds(Sfx::Sweep) < seconds(Sfx::Chord));
        assert!(seconds(Sfx::Chord) < seconds(Sfx::SweepWide));
        assert!(seconds(Sfx::SweepWide) < 0.7);
        assert!(seconds(Sfx::Crack) > 1.0 && seconds(Sfx::Win) > 2.0);
    }

    #[test]
    fn a_wider_sweep_gets_the_bigger_sound() {
        assert_eq!(Sfx::sweep(1, false), Sfx::Sweep);
        assert_eq!(Sfx::sweep(3, true), Sfx::Chord);
        assert_eq!(Sfx::sweep(6, false), Sfx::SweepWide);
        assert_eq!(Sfx::sweep(40, true), Sfx::SweepWide);
    }

    #[test]
    fn wav_round_trips_through_a_real_decoder() {
        let samples = render(Sfx::Win);
        let wav = to_wav(&samples);
        let reader = hound::WavReader::new(std::io::Cursor::new(wav)).expect("valid wav");
        let spec = reader.spec();
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.sample_rate, RATE);
        assert_eq!(spec.bits_per_sample, 16);
        assert_eq!(reader.len() as usize, samples.len());
    }

    #[test]
    fn the_scale_is_a_minor_pentatonic_and_rises() {
        for s in 1..12 {
            assert!(pentatonic(s) > pentatonic(s - 1));
        }
        assert_eq!(pentatonic(5), 12);
        assert!((note(0) - 440.0).abs() < 1e-3 && (note(12) - 880.0).abs() < 1e-2);
    }

    /// `SFX_DUMP_DIR=/some/dir cargo test dump_wavs -- --ignored` writes every effect as a
    /// .wav to audition.
    #[test]
    #[ignore]
    fn dump_wavs() {
        let dir = std::env::var("SFX_DUMP_DIR").expect("set SFX_DUMP_DIR");
        std::fs::create_dir_all(&dir).unwrap();
        for sfx in Sfx::ALL {
            let samples = render(sfx);
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let rms = (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt();
            println!(
                "{sfx:?}: {:.2}s peak {peak:.2} rms {rms:.3}",
                samples.len() as f32 / RATE as f32
            );
            std::fs::write(format!("{dir}/{sfx:?}.wav"), to_wav(&samples)).unwrap();
        }
    }
}
