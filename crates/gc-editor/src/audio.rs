//! Sound out of the speakers (cpal). The UI thread pushes the emulator's 48 kHz samples; the
//! audio thread plays them at the device's own rate (linear resampling), and plays silence
//! when the queue runs dry, waiting for a little to build up again so it doesn't stutter.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// The emulator's rate (gc_core::audio::SAMPLE_RATE).
pub const RATE: f64 = gc_core::audio::SAMPLE_RATE as f64;
/// Queued once playing starts (50 ms; less for the piano, `set_prime`), and at most (250 ms;
/// older samples go).
const PRIME: usize = RATE as usize / 20;
const MOST: usize = RATE as usize / 4;

#[derive(Default)]
struct Queue {
    samples: VecDeque<f32>,
    /// Between the first two samples, 0-1.
    pos: f64,
    /// Emulator samples per device sample.
    step: f64,
    playing: bool,
    /// How much to queue before playing (None: PRIME).
    prime: Option<usize>,
}

impl Queue {
    fn next(&mut self) -> f32 {
        if !self.playing {
            if self.samples.len() < self.prime.unwrap_or(PRIME) {
                return 0.0;
            }
            self.playing = true;
        }
        if self.samples.len() < 2 {
            self.playing = false;
            self.pos = 0.0;
            return 0.0;
        }
        let (a, b) = (self.samples[0], self.samples[1]);
        let x = a + (b - a) * self.pos as f32;
        self.pos += self.step;
        while self.pos >= 1.0 && self.samples.len() > 1 {
            self.samples.pop_front();
            self.pos -= 1.0;
        }
        x
    }
}

pub struct Output {
    _stream: cpal::Stream,
    queue: Arc<Mutex<Queue>>,
    /// Set by the stream's error callback.
    failed: Arc<AtomicBool>,
}

impl Output {
    /// The default output device, in its default format.
    pub fn new() -> Result<Output, String> {
        let device = cpal::default_host().default_output_device().ok_or("there's no sound output device")?;
        let config = device.default_output_config().map_err(|e| format!("the sound device: {e}"))?;
        let queue = Arc::new(Mutex::new(Queue { step: RATE / config.sample_rate().0 as f64, ..Queue::default() }));
        let failed = Arc::new(AtomicBool::new(false));
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => build::<f32>(&device, &config.config(), &queue, &failed),
            cpal::SampleFormat::I16 => build::<i16>(&device, &config.config(), &queue, &failed),
            cpal::SampleFormat::U16 => build::<u16>(&device, &config.config(), &queue, &failed),
            f => Err(format!("the sound device wants {f:?} samples")),
        }?;
        stream.play().map_err(|e| format!("couldn't start the sound: {e}"))?;
        Ok(Output { _stream: stream, queue, failed })
    }

    /// Queue samples (-1 to 1, at RATE).
    pub fn push(&self, samples: &[f32]) {
        let Ok(mut q) = self.queue.lock() else { return };
        q.samples.extend(samples);
        let extra = q.samples.len().saturating_sub(MOST);
        q.samples.drain(..extra);
    }

    /// How much to queue before playing starts: small for sounds made as they're heard (the
    /// piano), None for the emulator's steady stream.
    pub fn set_prime(&self, samples: Option<usize>) {
        if let Ok(mut q) = self.queue.lock() {
            q.prime = samples;
        }
    }

    /// Samples waiting to be played.
    pub fn queued(&self) -> usize {
        self.queue.lock().map_or(0, |q| q.samples.len())
    }

    /// Stop at once.
    pub fn clear(&self) {
        if let Ok(mut q) = self.queue.lock() {
            q.samples.clear();
            q.playing = false;
            q.pos = 0.0;
        }
    }

    /// Whether the device has gone (unplugged, say): open a new Output.
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    queue: &Arc<Mutex<Queue>>,
    failed: &Arc<AtomicBool>,
) -> Result<cpal::Stream, String> {
    let channels = config.channels as usize;
    let queue = Arc::clone(queue);
    let failed = Arc::clone(failed);
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                let Ok(mut q) = queue.lock() else { return };
                for frame in data.chunks_mut(channels) {
                    let x = T::from_sample(q.next());
                    frame.fill(x);
                }
            },
            move |e| {
                eprintln!("sound: {e}");
                failed.store(true, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|e| format!("couldn't open the sound device: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_queue_primes_resamples_and_runs_dry() {
        let mut q = Queue { step: 0.5, ..Queue::default() };
        q.samples.extend([0.0; 10]);
        assert_eq!(q.next(), 0.0, "waits for enough to start");
        q.samples.clear();
        q.samples.extend((0..PRIME).map(|i| i as f32));
        let out: Vec<f32> = (0..6).map(|_| q.next()).collect();
        assert_eq!(out, [0.0, 0.5, 1.0, 1.5, 2.0, 2.5], "twice the rate: halfway samples");
        while q.samples.len() > 1 {
            q.next();
        }
        assert_eq!(q.next(), 0.0);
        assert!(!q.playing, "dry: it waits to prime again");
        assert_eq!(q.pos, 0.0, "and starts again on a sample, not between two");
    }
}
