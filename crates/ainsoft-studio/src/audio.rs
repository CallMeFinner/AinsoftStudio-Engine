//! Script sounds: tones made in code, so no asset files. Plays through
//! AAudio on Android; other targets stay silent.

const RATE: i32 = 48_000;
#[cfg(target_os = "android")]
const MAX_VOICES: usize = 8;

/// Mono samples of a tone sliding from `from` to `to` hertz.
fn tone(from: f32, to: f32, seconds: f32) -> Vec<f32> {
    let count = (seconds * RATE as f32) as usize;
    let fade = (RATE / 200) as f32; // 5 ms, so it does not click
    let mut phase = 0.0_f32;
    (0..count)
        .map(|i| {
            let t = i as f32 / count as f32;
            phase += (from + (to - from) * t) / RATE as f32;
            let edge = (i as f32 / fade).min((count - i) as f32 / fade).min(1.0);
            (phase.fract() * std::f32::consts::TAU).sin() * edge * 0.25
        })
        .collect()
}

#[cfg(not(target_os = "android"))]
pub(crate) fn play(from: f32, to: f32, seconds: f32) {
    let _ = tone(from, to, seconds);
}

#[cfg(not(target_os = "android"))]
pub(crate) fn stop() {}

#[cfg(target_os = "android")]
pub(crate) use android::{play, stop};

#[cfg(target_os = "android")]
mod android {
    use super::{tone, MAX_VOICES, RATE};
    use ndk::audio::{
        AudioCallbackResult, AudioDirection, AudioFormat, AudioStream, AudioStreamBuilder,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    /// (samples, next index) of each sound still playing.
    type Voices = Arc<Mutex<Vec<(Vec<f32>, usize)>>>;

    struct Player {
        _stream: AudioStream,
        voices: Voices,
        lost: Arc<AtomicBool>,
    }

    // SAFETY: an AAudio stream may move between threads; the mutex around
    // PLAYER keeps two threads from calling into it at once.
    unsafe impl Send for Player {}

    static PLAYER: Mutex<Option<Player>> = Mutex::new(None);

    fn open() -> Result<Player, ndk::audio::AudioError> {
        let voices: Voices = Default::default();
        let lost = Arc::new(AtomicBool::new(false));
        let (mixing, failed) = (voices.clone(), lost.clone());
        let stream = AudioStreamBuilder::new()?
            .direction(AudioDirection::Output)
            .format(AudioFormat::PCM_Float)
            .channel_count(1)
            .sample_rate(RATE)
            .data_callback(Box::new(move |_, data, frames| {
                // SAFETY: the stream is mono float, so `data` holds
                // exactly `frames` f32 values for this callback.
                let out =
                    unsafe { std::slice::from_raw_parts_mut(data.cast::<f32>(), frames as usize) };
                out.fill(0.0);
                // Never block the audio thread: skip this buffer instead.
                if let Ok(mut voices) = mixing.try_lock() {
                    for (samples, next) in voices.iter_mut() {
                        for (o, s) in out.iter_mut().zip(&samples[*next..]) {
                            *o = (*o + s).clamp(-1.0, 1.0);
                        }
                        *next = (*next + out.len()).min(samples.len());
                    }
                }
                AudioCallbackResult::Continue
            }))
            // Headphones plugged or unplugged: reopen on the next sound.
            .error_callback(Box::new(move |_, _| failed.store(true, Ordering::Relaxed)))
            .open_stream()?;
        stream.request_start()?;
        Ok(Player {
            _stream: stream,
            voices,
            lost,
        })
    }

    /// Closes the stream so it does not keep the audio path awake.
    pub(crate) fn stop() {
        if let Ok(mut player) = PLAYER.lock() {
            *player = None;
        }
    }

    pub(crate) fn play(from: f32, to: f32, seconds: f32) {
        let Ok(mut player) = PLAYER.lock() else {
            return;
        };
        if player
            .as_ref()
            .is_none_or(|p| p.lost.load(Ordering::Relaxed))
        {
            *player = open()
                .map_err(|e| log::warn!("audio unavailable: {e:?}"))
                .ok();
        }
        let Some(player) = player.as_ref() else {
            return;
        };
        if let Ok(mut voices) = player.voices.lock() {
            voices.retain(|(samples, next)| *next < samples.len());
            if voices.len() < MAX_VOICES {
                voices.push((tone(from, to, seconds), 0));
            }
        };
    }
}
