//! Small reusable FFT buffers. Only band levels leave the audio worker.
use std::f32::consts::TAU;

use super::BAND_COUNT as BANDS;
pub(super) const SAMPLE_RATE: usize = 44_100;
const FFT_SIZE: usize = 1024;
const EDGES: [usize; BANDS + 1] = [1, 2, 3, 5, 7, 10, 14, 20, 28, 39, 55, 78, 110, 155, 231];

pub(super) struct Spectrum {
    samples: [f32; FFT_SIZE],
    window: [f32; FFT_SIZE],
    real: [f32; FFT_SIZE],
    imaginary: [f32; FFT_SIZE],
    twist: [(f32, f32); FFT_SIZE / 2],
    write: usize,
    levels: [f32; BANDS],
}

impl Spectrum {
    pub(super) fn new() -> Self {
        Self {
            samples: [0.0; FFT_SIZE],
            window: std::array::from_fn(|i| {
                0.5 - 0.5 * (TAU * i as f32 / (FFT_SIZE - 1) as f32).cos()
            }),
            real: [0.0; FFT_SIZE],
            imaginary: [0.0; FFT_SIZE],
            twist: std::array::from_fn(|i| {
                let (sin, cos) = (-TAU * i as f32 / FFT_SIZE as f32).sin_cos();
                (cos, sin)
            }),
            write: 0,
            levels: [0.0; BANDS],
        }
    }

    pub(super) fn push(&mut self, sample: f32) {
        self.samples[self.write] = sample;
        self.write = (self.write + 1) & (FFT_SIZE - 1);
    }

    pub(super) fn frame(&mut self, fresh: bool) -> [f32; BANDS] {
        let audible = fresh && self.samples.iter().any(|sample| sample.abs() > 0.00025);
        let bands = if audible {
            self.transform();
            std::array::from_fn(|band| {
                let peak = (EDGES[band]..EDGES[band + 1])
                    .map(|bin| self.real[bin].hypot(self.imaginary[bin]))
                    .fold(0.0, f32::max);
                let amplitude = peak * 4.0 / FFT_SIZE as f32;
                ((20.0 * amplitude.max(0.000001).log10() + 68.0) / 62.0).clamp(0.0, 1.0)
            })
        } else {
            [0.0; BANDS]
        };
        for (level, band) in self.levels.iter_mut().zip(bands) {
            let mix = if band > *level { 0.68 } else { 0.24 };
            *level += (band - *level) * mix;
            if *level < 0.012 {
                *level = 0.0;
            }
        }
        self.levels.map(|value| (value * 100.0).round() / 100.0)
    }

    fn transform(&mut self) {
        for i in 0..FFT_SIZE {
            let reversed = i.reverse_bits() >> (usize::BITS - FFT_SIZE.ilog2());
            self.real[reversed] = self.samples[(self.write + i) & (FFT_SIZE - 1)] * self.window[i];
            self.imaginary[reversed] = 0.0;
        }
        let mut span = 2;
        while span <= FFT_SIZE {
            let half = span / 2;
            for start in (0..FFT_SIZE).step_by(span) {
                for i in 0..half {
                    let (cos, sin) = self.twist[i * FFT_SIZE / span];
                    let a = start + i;
                    let b = a + half;
                    let re = self.real[b] * cos - self.imaginary[b] * sin;
                    let im = self.real[b] * sin + self.imaginary[b] * cos;
                    self.real[b] = self.real[a] - re;
                    self.imaginary[b] = self.imaginary[a] - im;
                    self.real[a] += re;
                    self.imaginary[a] += im;
                }
            }
            span *= 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dominant(frequency: f32) -> usize {
        let mut spectrum = Spectrum::new();
        for sample in 0..FFT_SIZE {
            spectrum.push(0.08 * (TAU * frequency * sample as f32 / SAMPLE_RATE as f32).sin());
        }
        spectrum
            .frame(true)
            .into_iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0
    }

    #[test]
    fn tone_frequencies_activate_distinct_bands() {
        assert_eq!(dominant(440.0), 5);
        assert_eq!(dominant(2_800.0), 10);
    }

    #[test]
    fn quiet_output_is_idle_and_existing_levels_decay_to_zero() {
        let mut spectrum = Spectrum::new();
        assert_eq!(spectrum.frame(true), [0.0; BANDS]);
        for i in 0..FFT_SIZE {
            spectrum.push(0.1 * (TAU * 440.0 * i as f32 / SAMPLE_RATE as f32).sin());
        }
        assert!(spectrum.frame(true).iter().any(|&value| value > 0.1));
        for _ in 0..24 {
            spectrum.frame(false);
        }
        assert_eq!(spectrum.frame(false), [0.0; BANDS]);
    }
}
