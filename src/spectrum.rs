//! Loudness of low to high tones in what the computer plays.

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::Result;

pub const BANDS: usize = 28;
const RATE: u32 = 44_100;
/// Samples for one picture, a power of two.
const SAMPLES: usize = 2048;

#[derive(Default)]
struct Shared {
    wanted: AtomicBool,
    bands: Mutex<Vec<f32>>,
    /// Number of beats heard so far.
    beats: AtomicU32,
}

/// Listens only while somebody watches.
#[derive(Default)]
pub struct Spectrum {
    shared: Arc<Shared>,
    started: bool,
}

impl Spectrum {
    pub fn want(&mut self, wanted: bool) {
        self.shared.wanted.store(wanted, Relaxed);
        if wanted && !self.started {
            self.started = true;
            let shared = self.shared.clone();
            std::thread::spawn(move || work(&shared));
        }
    }

    pub fn get(&self) -> Vec<f32> {
        self.shared.bands.lock().unwrap().clone()
    }

    pub fn beats(&self) -> u32 {
        self.shared.beats.load(Relaxed)
    }
}

/// Finds the beats of the drum and the bass in the lowest tones.
#[derive(Default)]
struct Rhythm {
    /// Loudness of the last half a second.
    past: VecDeque<f32>,
    /// Rounds since the last beat.
    quiet: u32,
}

impl Rhythm {
    /// Every round of 25 ms. True when a beat has come.
    fn hear(&mut self, bands: &[f32]) -> bool {
        /// Bands up to 145 Hz.
        const LOW: usize = 6;
        const ROUNDS: usize = 20;
        /// How much louder than before the beat has to be.
        const RISE: f32 = 0.05;
        /// Nobody nods more often than after 0.25 s.
        const SHORTEST: u32 = 10;
        let loudness = bands[..LOW].iter().sum::<f32>() / LOW as f32;
        let average = self.past.iter().sum::<f32>() / ROUNDS as f32;
        let rises = self.past.back().is_some_and(|last| loudness > *last);
        self.past.push_back(loudness);
        if self.past.len() > ROUNDS {
            self.past.pop_front();
        }
        self.quiet += 1;
        let beat = rises && loudness > average + RISE && self.quiet >= SHORTEST;
        if beat {
            self.quiet = 0;
        }
        beat
    }
}

fn work(shared: &Shared) {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
        .ok()
        .expect("a new thread has no other mode");
    loop {
        if shared.wanted.load(Relaxed) {
            // Ends when the output changes; then it starts again with the new one.
            let _ = listen(shared);
            shared.bands.lock().unwrap().clear();
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn listen(shared: &Shared) -> Result<()> {
    const FLOAT: u16 = 3;
    let format = WAVEFORMATEX {
        wFormatTag: FLOAT,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let id = device.GetId()?.to_hstring();
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let length = 2_000_000; // 0.2 s in units of 100 ns
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, length, 0, &format, None)?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut samples = vec![0.0f32; SAMPLES];
        let mut bands = vec![0.0f32; BANDS];
        let mut rhythm = Rhythm::default();
        let mut rounds = 0;
        while shared.wanted.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(25));
            rounds += 1;
            // About once per second.
            if rounds % 40 == 0 {
                let now = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
                if now.GetId()?.to_hstring() != id {
                    return Ok(());
                }
            }
            let mut heard = false;
            while capture.GetNextPacketSize()? > 0 {
                let (mut data, mut count, mut flags) = (std::ptr::null_mut(), 0, 0);
                capture.GetBuffer(&mut data, &mut count, &mut flags, None, None)?;
                let new = std::slice::from_raw_parts(data.cast::<f32>(), count as usize);
                samples.extend(new);
                capture.ReleaseBuffer(count)?;
                heard = true;
            }
            // Nothing comes when nothing plays.
            if !heard {
                samples.extend([0.0; RATE as usize / 40]);
            }
            samples.drain(..samples.len() - SAMPLES);
            let heard = loudness(&samples);
            if rhythm.hear(&heard) {
                shared.beats.fetch_add(1, Relaxed);
            }
            for (band, new) in bands.iter_mut().zip(heard) {
                // Up at once, down slowly.
                *band = new.max(*band * 0.82);
            }
            shared.bands.lock().unwrap().clone_from(&bands);
        }
        client.Stop()
    }
}

/// From the lowest band to the highest, 0 to 1.
fn loudness(samples: &[f32]) -> Vec<f32> {
    let count = samples.len();
    let mut values: Vec<(f32, f32)> = samples
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            // Without fading at the ends, false tones would appear.
            let turn = 2.0 * PI * index as f32 / count as f32;
            (sample * (0.5 - 0.5 * turn.cos()), 0.0)
        })
        .collect();
    transform(&mut values);
    // Each band is the same number of tones wide, as the ear hears it.
    let edge = |band: usize| {
        let tone = 45.0 * (12_000.0f32 / 45.0).powf(band as f32 / BANDS as f32);
        (tone * count as f32 / RATE as f32) as usize
    };
    (0..BANDS)
        .map(|band| {
            let (from, to) = (edge(band), edge(band + 1).max(edge(band) + 1));
            let power = |&(a, b): &(f32, f32)| (a * a + b * b).sqrt();
            let loudest = values[from..to].iter().map(power).fold(0.0, f32::max);
            let decibels = 20.0 * (loudest * 4.0 / count as f32).max(1e-6).log10();
            // High tones are always weaker.
            let lifted = decibels + 12.0 * band as f32 / BANDS as f32;
            ((lifted + 62.0) / 58.0).clamp(0.0, 1.0)
        })
        .collect()
}

/// Fast Fourier transform in place.
fn transform(values: &mut [(f32, f32)]) {
    let count = values.len();
    let bits = count.trailing_zeros();
    for index in 0..count {
        let other = index.reverse_bits() >> (usize::BITS - bits);
        if index < other {
            values.swap(index, other);
        }
    }
    let mut size = 2;
    while size <= count {
        for start in (0..count).step_by(size) {
            for index in 0..size / 2 {
                let (sin, cos) = (-2.0 * PI * index as f32 / size as f32).sin_cos();
                let (a, b) = (values[start + index], values[start + index + size / 2]);
                let turned = (b.0 * cos - b.1 * sin, b.0 * sin + b.1 * cos);
                values[start + index] = (a.0 + turned.0, a.1 + turned.1);
                values[start + index + size / 2] = (a.0 - turned.0, a.1 - turned.1);
            }
        }
        size *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_loudest_tone() {
        let tone = |hertz: f32| -> usize {
            let samples: Vec<f32> = (0..SAMPLES)
                .map(|index| (2.0 * PI * hertz * index as f32 / RATE as f32).sin() * 0.5)
                .collect();
            let bands = loudness(&samples);
            let loudest = bands.iter().copied().fold(0.0, f32::max);
            bands.iter().position(|band| *band == loudest).unwrap()
        };
        assert!(tone(80.0) < 5);
        assert!((12..18).contains(&tone(1000.0)), "{}", tone(1000.0));
        assert!(tone(9000.0) > 24);
    }

    /// Beats found in 10 seconds of a drum with a quiet high tone.
    fn beats(per_minute: f32, drum: f32) -> usize {
        let length = 60.0 / per_minute;
        let sound: Vec<f32> = (0..RATE as usize * 10)
            .map(|index| {
                let time = index as f32 / RATE as f32;
                let since = time % length;
                let hit = (2.0 * PI * 60.0 * since).sin() * (-since * 18.0).exp();
                hit * drum + (2.0 * PI * 900.0 * time).sin() * 0.1
            })
            .collect();
        let mut rhythm = Rhythm::default();
        (0..sound.len() - SAMPLES)
            .step_by(RATE as usize / 40)
            .filter(|from| rhythm.hear(&loudness(&sound[*from..from + SAMPLES])))
            .count()
    }

    #[test]
    fn hears_the_beat() {
        assert!(
            (18..=21).contains(&beats(120.0, 0.6)),
            "{}",
            beats(120.0, 0.6)
        );
        assert!(
            (13..=16).contains(&beats(90.0, 0.3)),
            "{}",
            beats(90.0, 0.3)
        );
        assert!(
            (26..=30).contains(&beats(174.0, 0.5)),
            "{}",
            beats(174.0, 0.5)
        );
        assert!(beats(120.0, 0.0) <= 1, "{}", beats(120.0, 0.0));
    }
}
