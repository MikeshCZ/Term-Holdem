//! Přehrávání na macOS a Linuxu: zvuk se uloží jako WAV a pustí ho program ze systému.

use super::{MAX_PLAYING, RATE, Sound, pcm, render};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// Přehrávače v pořadí, v jakém se zkouší.
const PLAYERS: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
    &[("afplay", &[])]
} else {
    &[("paplay", &[]), ("pw-play", &[]), ("aplay", &["-q"])]
};

pub struct Player {
    dir: PathBuf,
    players: &'static [(&'static str, &'static [&'static str])],
    playing: Vec<Child>,
}

impl Player {
    pub fn new() -> Self {
        Player {
            dir: std::env::temp_dir().join(format!("term-holdem-{:016x}", rand::random::<u64>())),
            players: PLAYERS,
            playing: Vec::new(),
        }
    }

    /// Hra se kvůli zvuku nesmí zastavit ani spadnout, chyby proto znamenají ticho.
    pub fn play(&mut self, sound: Sound) {
        self.playing.retain_mut(|child| matches!(child.try_wait(), Ok(None)));
        if self.players.is_empty() || self.playing.len() >= MAX_PLAYING {
            return;
        }
        let path = self.dir.join(format!("{sound:?}.wav").replace([' ', '{', '}', ':', ','], ""));
        if !path.exists() {
            let ready = self.dir.is_dir() || std::fs::create_dir(&self.dir).is_ok();
            if !ready || std::fs::write(&path, wav(&pcm(&render(sound)))).is_err() {
                self.players = &[];
                return;
            }
        }
        while let Some((program, args)) = self.players.first() {
            let child = Command::new(program)
                .args(*args)
                .arg(&path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            match child {
                Ok(child) => return self.playing.push(child),
                Err(_) => self.players = &self.players[1..],
            }
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// WAV, mono, 16 bitů.
fn wav(samples: &[i16]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + size as usize);
    out.extend(b"RIFF");
    out.extend((36 + size).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes()); // PCM
    out.extend(1u16.to_le_bytes()); // počet kanálů
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for s in samples {
        out.extend(s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_has_header_and_all_samples() {
        let out = wav(&[0, 1, -1]);
        assert_eq!(out.len(), 44 + 3 * 2);
        assert_eq!(out[44..], [0, 0, 1, 0, 255, 255]);
    }
}
