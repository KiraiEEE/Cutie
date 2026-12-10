//! Tiny UI sounds, synthesised at runtime (no audio files) and played with
//! `PlaySound` from memory — asynchronous, so the UI never waits on them.
//!
//! Each sound is a few soft bell-like notes: a sine with a little second
//! harmonic, a 4 ms attack and an exponential decay.

use std::sync::OnceLock;

const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// The popup opens — a soft "pip".
    Start,
    /// Saved — a rising three-note chime.
    Done,
    /// Failed — two gentle falling notes.
    Error,
    /// A button — barely there.
    Tap,
}

/// (frequency Hz, start s, length s, loudness 0..1)
type Note = (f32, f32, f32, f32);

fn notes(s: Sound) -> &'static [Note] {
    match s {
        Sound::Start => &[(1046.5, 0.0, 0.16, 0.55), (1568.0, 0.045, 0.14, 0.35)],
        Sound::Done => &[
            (1046.5, 0.0, 0.42, 0.55),
            (1318.5, 0.085, 0.42, 0.5),
            (1568.0, 0.17, 0.62, 0.55),
            (2093.0, 0.255, 0.7, 0.28),
        ],
        Sound::Error => &[(659.3, 0.0, 0.3, 0.55), (523.3, 0.13, 0.42, 0.5)],
        Sound::Tap => &[(1760.0, 0.0, 0.05, 0.3)],
    }
}

/// 16-bit mono PCM WAV of `notes` at `volume` (0..=100).
fn render(notes: &[Note], volume: u8) -> Vec<u8> {
    let len_s = notes
        .iter()
        .map(|(_, start, dur, _)| start + dur)
        .fold(0.0f32, f32::max);
    let n = (len_s * RATE as f32) as usize + 1;
    let mut mix = vec![0.0f32; n];
    for &(freq, start, dur, loud) in notes {
        let s0 = (start * RATE as f32) as usize;
        let len = (dur * RATE as f32) as usize;
        for i in 0..len.min(n.saturating_sub(s0)) {
            let t = i as f32 / RATE as f32;
            let attack = (t / 0.004).min(1.0);
            let decay = (-t * 7.5 / dur.max(0.05)).exp();
            // fade the very end so nothing clicks
            let tail = ((dur - t) / 0.01).clamp(0.0, 1.0);
            let w = std::f32::consts::TAU * freq * t;
            let tone = w.sin() + 0.18 * (2.0 * w).sin() + 0.05 * (3.0 * w).sin();
            mix[s0 + i] += tone * attack * decay * tail * loud;
        }
    }
    let gain = 0.32 * (f32::from(volume.min(100)) / 100.0).powf(1.6);
    let mut wav = Vec::with_capacity(44 + n * 2);
    let data_len = (n * 2) as u32;
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for v in mix {
        let s = (v * gain).tanh() * i16::MAX as f32;
        wav.extend_from_slice(&(s as i16).to_le_bytes());
    }
    wav
}

/// Rendered once per sound and process: `PlaySound(SND_ASYNC | SND_MEMORY)`
/// keeps reading the buffer after it returns, so it must live forever.
fn buffer(s: Sound, volume: u8) -> &'static [u8] {
    static CELLS: [OnceLock<(u8, Vec<u8>)>; 4] =
        [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let idx = s as usize;
    let (vol, data) = CELLS[idx].get_or_init(|| (volume, render(notes(s), volume)));
    if *vol == volume {
        data
    } else {
        // the volume changed (settings preview) — rare, a small leak is fine
        Box::leak(render(notes(s), volume).into_boxed_slice())
    }
}

/// Play `s` without waiting. Silent when sounds are off.
pub fn play(s: Sound, enabled: bool, volume: u8) {
    if !enabled || volume == 0 {
        return;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        let data = buffer(s, volume);
        unsafe {
            PlaySoundW(
                data.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = buffer(s, volume);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_is_valid() {
        let w = render(notes(Sound::Done), 50);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        let riff = u32::from_le_bytes([w[4], w[5], w[6], w[7]]) as usize;
        assert_eq!(riff + 8, w.len());
    }

    #[test]
    fn sounds_are_short_and_never_clip() {
        for s in [Sound::Start, Sound::Done, Sound::Error, Sound::Tap] {
            let w = render(notes(s), 100);
            let secs = (w.len() - 44) as f32 / 2.0 / RATE as f32;
            assert!(secs < 1.2, "{s:?} lasts {secs}s");
            let peak = w[44..]
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs())
                .max()
                .unwrap();
            assert!(peak < i16::MAX as u16, "{s:?} clips");
            assert!(peak > 1000, "{s:?} is silent");
        }
    }

    #[test]
    fn zero_volume_is_silent() {
        let w = render(notes(Sound::Tap), 0);
        assert!(w[44..].iter().all(|&b| b == 0));
    }
}
