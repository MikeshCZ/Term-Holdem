//! Přehrávání na Windows přes systémové rozhraní waveOut. Každý zvuk má vlastní
//! výstup a Windows je smíchají, takže se zvuky můžou překrývat.

use super::{MAX_PLAYING, RATE, Sound, pcm, render};
use std::ptr::null_mut;
use windows_sys::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE,
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
    waveOutWrite,
};
use windows_sys::Win32::Media::MMSYSERR_NOERROR;
use windows_sys::core::PSTR;

const HEADER_SIZE: u32 = size_of::<WAVEHDR>() as u32;

pub struct Player {
    playing: Vec<Playback>,
}

impl Player {
    pub fn new() -> Self {
        Player { playing: Vec::new() }
    }

    /// Hra se kvůli zvuku nesmí zastavit ani spadnout, chyby proto znamenají ticho.
    pub fn play(&mut self, sound: Sound) {
        self.playing.retain(|playback| !playback.finished());
        if self.playing.len() < MAX_PLAYING {
            self.playing.extend(Playback::start(pcm(&render(sound))));
        }
    }
}

/// Jeden hrající zvuk. Hlavičku i vzorky čte systém, dokud nedohraje,
/// proto musí zůstat na svém místě v paměti až do `drop`.
struct Playback {
    device: HWAVEOUT,
    header: *mut WAVEHDR,
    _samples: Vec<i16>,
}

impl Playback {
    fn start(mut samples: Vec<i16>) -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 2,
            nBlockAlign: 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut device = null_mut();
        // SAFETY: oba ukazatele platí po celou dobu volání.
        let opened = unsafe { waveOutOpen(&mut device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
        if opened != MMSYSERR_NOERROR {
            return None;
        }
        let header = Box::into_raw(Box::new(WAVEHDR {
            lpData: samples.as_mut_ptr() as PSTR,
            dwBufferLength: size_of_val(&samples[..]) as u32,
            ..Default::default()
        }));
        // Od této chvíle po sobě při chybě uklidí `drop`.
        let playback = Playback { device, header, _samples: samples };
        // SAFETY: výstup je otevřený, hlavička i vzorky žijí stejně dlouho jako `playback`.
        let started = unsafe {
            waveOutPrepareHeader(device, header, HEADER_SIZE) == MMSYSERR_NOERROR
                && waveOutWrite(device, header, HEADER_SIZE) == MMSYSERR_NOERROR
        };
        started.then_some(playback)
    }

    fn finished(&self) -> bool {
        // SAFETY: hlavička platí do `drop`. Struktura je zhuštěná, proto čtení bez zarovnání.
        let flags = unsafe { (&raw const (*self.header).dwFlags).read_unaligned() };
        flags & WHDR_DONE != 0
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        // SAFETY: po `waveOutReset` už systém hlavičku ani vzorky nepoužívá.
        unsafe {
            waveOutReset(self.device);
            waveOutUnprepareHeader(self.device, self.header, HEADER_SIZE);
            waveOutClose(self.device);
            drop(Box::from_raw(self.header));
        }
    }
}
