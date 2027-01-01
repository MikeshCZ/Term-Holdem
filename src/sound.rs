//! Zvukové efekty. Počítají se za běhu a přehrává je systém, takže hra
//! nepotřebuje zvukové soubory. Když systém přehrávat neumí, je ticho.

use std::f32::consts::{PI, TAU};

const RATE: u32 = 44_100;
/// Nejvyšší výchylka běžného zvuku, 1 je maximum.
const LEVEL: f32 = 0.4;
/// Víc zvuků najednou už by byl jen hluk.
const MAX_PLAYING: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    /// Karty dopadající na stůl po daném počtu milisekund.
    Cards { count: u32, gap_ms: u32 },
    Check,
    Call,
    Raise,
    AllIn,
    Fold,
    Win,
    Lose,
}

#[cfg(not(windows))]
mod command;
#[cfg(windows)]
mod wave_out;

#[cfg(not(windows))]
pub use command::Player;
#[cfg(windows)]
pub use wave_out::Player;

// ---------------------------------------------------------------- výpočet

/// Zvuk skládaný z tónů a šumu, časy jsou v sekundách.
#[derive(Default)]
struct Mix(Vec<f32>);

impl Mix {
    fn add(&mut self, at: f32, seconds: f32, mut wave: impl FnMut(f32) -> f32) {
        let start = (at * RATE as f32) as usize;
        let len = (seconds * RATE as f32) as usize;
        if self.0.len() < start + len {
            self.0.resize(start + len, 0.0);
        }
        for (k, out) in self.0[start..start + len].iter_mut().enumerate() {
            // Krátký náběh a doběh, jinak by zvuk lupal.
            let edge = (k.min(len - 1 - k) as f32 / 60.0).min(1.0);
            *out += wave(k as f32 / RATE as f32) * edge;
        }
    }

    /// Doznívající tón; `decay` je doba, za kterou zeslábne zhruba na třetinu.
    fn tone(&mut self, at: f32, freq: f32, decay: f32, volume: f32) {
        self.add(at, decay * 6.0, |t| (TAU * freq * t).sin() * (-t / decay).exp() * volume);
    }

    /// Šum omezený na pásmo; `smooth` 0..1 určuje, jak je temný.
    fn noise(&mut self, at: f32, seconds: f32, smooth: f32, shape: impl Fn(f32) -> f32) {
        let mut seed = 0x9E37_79B9u32 ^ (at * 1000.0) as u32;
        let (mut low, mut lower) = (0.0, 0.0);
        self.add(at, seconds, |t| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let white = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            low += (white - low) * (1.0 - smooth);
            lower += (low - lower) * 0.05;
            (low - lower) * shape(t / seconds)
        });
    }

    fn card(&mut self, at: f32) {
        // Kratší a jemnější obdoba odsunutí karet při složení.
        self.noise(at, 0.11, 0.7, |x| (x.sqrt() * PI).sin());
    }

    fn knock(&mut self, at: f32) {
        self.tone(at, 165.0, 0.03, 0.8);
        self.tone(at, 390.0, 0.012, 0.35);
        self.noise(at, 0.03, 0.7, |x| (-x * 5.0).exp() * 0.6);
    }

    fn chip(&mut self, at: f32, pitch: f32) {
        for (freq, volume) in [(2900.0, 0.28), (4350.0, 0.2), (6700.0, 0.12)] {
            self.tone(at, freq * pitch, 0.014, volume);
        }
        self.noise(at, 0.012, 0.2, |x| (1.0 - x) * 0.25);
    }

    /// Celá hromada žetonů odsunutá doprostřed stolu.
    fn all_chips(&mut self) {
        self.noise(0.0, 0.5, 0.75, |x| (x * PI).sin() * 0.5);
        let mut at = 0.0;
        for k in 0..14 {
            self.chip(at, 0.85 + ((k * 5) % 14) as f32 * 0.025);
            // Nejdřív se sypou rychle, ke konci se usazují.
            at += 0.022 + k as f32 * 0.003;
        }
    }

        fn note(&mut self, at: f32, freq: f32, decay: f32) {
        self.tone(at, freq, decay, 0.3);
        self.tone(at, freq * 2.0, decay * 0.6, 0.1);
        self.tone(at, freq * 3.0, decay * 0.35, 0.05);
    }
}

/// Jak hlasitý má zvuk být.
fn level(sound: Sound) -> f32 {
    match sound {
        Sound::Cards { .. } => LEVEL * 0.35,
        _ => LEVEL,
    }
}

fn render(sound: Sound) -> Vec<f32> {
    let mut m = Mix::default();
    match sound {
        Sound::Cards { count, gap_ms } => {
            for k in 0..count {
                m.card((k * gap_ms) as f32 / 1000.0);
            }
        }
        Sound::Check => {
            m.knock(0.0);
            m.knock(0.13);
        }
        Sound::Call => {
            for (k, pitch) in [1.0, 1.06, 0.97].into_iter().enumerate() {
                m.chip(k as f32 * 0.055, pitch);
            }
        }
        Sound::Raise => {
            for k in 0..7 {
                m.chip(k as f32 * 0.045, 0.9 + k as f32 * 0.05);
            }
        }
        Sound::AllIn => m.all_chips(),
        Sound::Fold => {
            m.noise(0.0, 0.22, 0.75, |x| (x * PI).sin());
        }
        Sound::Win => {
            for (k, freq) in [523.25, 659.25, 783.99, 1046.5].into_iter().enumerate() {
                m.note(k as f32 * 0.1, freq, if k == 3 { 0.28 } else { 0.12 });
            }
        }
        Sound::Lose => {
            for (k, freq) in [392.0, 349.23, 293.66].into_iter().enumerate() {
                m.note(k as f32 * 0.17, freq, if k == 2 { 0.25 } else { 0.13 });
            }
        }
    }
    let peak = m.0.iter().fold(0.0f32, |peak, s| peak.max(s.abs())).max(0.001);
    m.0.iter().map(|s| s / peak * level(sound)).collect()
}

/// Vzorky v 16 bitech, jak je chtějí přehrávače.
fn pcm(samples: &[f32]) -> Vec<i16> {
    samples.iter().map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_short_audible_and_clean() {
        let deal = Sound::Cards { count: 12, gap_ms: 80 };
        let others = [
            Sound::Check,
            Sound::Call,
            Sound::Raise,
            Sound::AllIn,
            Sound::Fold,
            Sound::Win,
            Sound::Lose,
        ];
        for sound in others.into_iter().chain([deal]) {
            let samples = render(sound);
            let seconds = samples.len() as f32 / RATE as f32;
            assert!((0.1..2.5).contains(&seconds), "{sound:?} trvá {seconds}");
            let peak = samples.iter().fold(0.0f32, |p, s| p.max(s.abs()));
            assert!((peak - level(sound)).abs() < 0.01, "{sound:?} {peak}");
            assert!(samples[0].abs() < 0.01 && samples[samples.len() - 1].abs() < 0.01);
            assert_eq!(pcm(&samples).len(), samples.len());
        }
    }
}
