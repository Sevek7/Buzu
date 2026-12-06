//! One-shot, killable native worker. Handy's recorder and inference engine;
//! Silero smoothing timings match Handy's offline dictation path (MIT).
use handy_recorder::{AudioChunk, Recorder, RecorderConfig, Sink};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, Read, Write},
    path::PathBuf,
    sync::mpsc,
    time::Duration,
};
use transcribe_cpp::{Backend, Model, ModelOptions, RunOptions, SessionOptions, VadSessionOptions};
pub const FLAG: &str = "--buzu-speech-worker";
pub const RATE: usize = 16_000;
pub const MAX_SECONDS: usize = 60;
#[derive(Deserialize, Serialize)]
pub struct Input {
    pub model: PathBuf,
    pub vad: PathBuf,
    pub model_id: String,
    pub quant: String,
    pub language: String,
    pub device: Option<String>,
    // Internal PCM injection exercises the actual worker without opening a mic.
    // Native UI commands never accept audio buffers or file paths.
    pub pcm: Option<Vec<f32>>,
}
#[derive(Clone, Deserialize, Serialize, Debug)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum Event {
    Recording { seconds: u32 },
    Processing,
    Ready { text: String },
    Error { message: String },
}
pub fn output(event: &Event) {
    let mut out = io::stdout().lock();
    let _ = writeln!(
        out,
        "\nBUZU_SPEECH:{}",
        serde_json::to_string(event).unwrap()
    );
    let _ = out.flush();
}
struct Collector {
    samples: Vec<f32>,
    seconds: usize,
    done: mpsc::Sender<()>,
    first: bool,
}
impl Sink for Collector {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        if self.first {
            self.first = false;
            output(&Event::Recording { seconds: 0 });
        }
        let keep = chunk
            .valid_frames
            .min(MAX_SECONDS * RATE - self.samples.len());
        self.samples.extend_from_slice(&chunk.samples[..keep]);
        let seconds = self.samples.len() / RATE;
        if seconds != self.seconds {
            self.seconds = seconds;
            output(&Event::Recording {
                seconds: seconds as u32,
            });
        }
        if self.samples.len() == MAX_SECONDS * RATE {
            let _ = self.done.send(());
        }
    }
}
fn capture(input: &Input) -> Result<Vec<f32>, String> {
    let (tx, rx) = mpsc::channel();
    let stop = tx.clone();
    std::thread::spawn(move || {
        let mut s = String::new();
        let _ = io::stdin().read_line(&mut s);
        let _ = stop.send(());
    });
    let (error_tx, error_rx) = mpsc::channel();
    let fail = tx.clone();
    let recorder = Recorder::open_with_failure_handler(
        RecorderConfig {
            device: input.device.clone(),
            ..RecorderConfig::speech()
        },
        move |e| {
            let _ = error_tx.send(e.to_string());
            let _ = fail.send(());
        },
    )
    .map_err(|e| format!("Cannot open the microphone: {e}"))?;
    recorder
        .start(Collector {
            samples: Vec::with_capacity(MAX_SECONDS * RATE),
            seconds: 0,
            done: tx,
            first: true,
        })
        .map_err(|e| format!("Cannot start recording: {e}"))?;
    let _ = rx.recv_timeout(Duration::from_secs(MAX_SECONDS as u64));
    let stopped = recorder
        .stop()
        .map_err(|e| format!("Cannot finish recording: {e}"))?;
    drop(recorder);
    if let Ok(e) = error_rx.try_recv() {
        return Err(format!("Microphone stopped: {e}"));
    }
    if !stopped.is_complete() {
        return Err("Audio was lost or the microphone disconnected. Please record again.".into());
    }
    Ok(stopped.sink.samples)
}
/// Handy: two consecutive positive frames, 450 ms pre-roll and 450 ms tail.
/// Kept ranges never overlap, preserving soft word boundaries without repeats.
pub fn speech_ranges(probs: &[f32], frame: usize, length: usize) -> Vec<std::ops::Range<usize>> {
    let pad = (450 * RATE).div_ceil(frame * 1000);
    let onset = (60 * RATE).div_ceil(frame * 1000);
    let (mut consecutive, mut hang, mut active, mut emitted) = (0, 0, false, 0);
    let mut ranges: Vec<std::ops::Range<usize>> = vec![];
    for (i, &p) in probs.iter().enumerate() {
        let voiced = p > 0.3;
        let mut start = i;
        if !active {
            consecutive = if voiced { consecutive + 1 } else { 0 };
            if consecutive < onset {
                continue;
            }
            active = true;
            hang = pad;
            consecutive = 0;
            start = i.saturating_sub(pad).max(emitted);
        } else if voiced {
            hang = pad;
        } else if hang > 0 {
            hang -= 1;
        } else {
            active = false;
            continue;
        }
        let from = (start * frame).min(length);
        let end = ((i + 1) * frame).min(length);
        if from >= end {
            continue;
        }
        if let Some(last) = ranges.last_mut().filter(|last| last.end == from) {
            last.end = end;
        } else {
            ranges.push(from..end);
        }
        emitted = i + 1;
    }
    ranges
}
pub fn transcribe(input: &Input, pcm: &[f32]) -> Result<String, String> {
    if pcm.is_empty() {
        return Err("No audio was recorded. Check your microphone.".into());
    }
    if pcm.len() > MAX_SECONDS * RATE || pcm.iter().any(|x| !x.is_finite()) {
        return Err("Invalid or oversized microphone audio".into());
    }
    transcribe_cpp::disable_logging();
    transcribe_cpp::init_backends_default()
        .map_err(|e| format!("Speech engine initialization failed: {e}"))?;
    let options = ModelOptions {
        backend: Backend::Cpu,
        ..Default::default()
    };
    let vad = Model::load_with(&input.vad, &options)
        .map_err(|e| format!("Cannot load Silero VAD: {e}"))?;
    let frame = vad.vad_info().map_err(|e| e.to_string())?.frame_samples as usize;
    if frame == 0 || frame > 4096 {
        return Err("Unsupported VAD frame format".into());
    }
    let mut vs = vad
        .vad_session_with(&VadSessionOptions { n_threads: 1 })
        .map_err(|e| e.to_string())?;
    let mut padded = pcm.to_vec();
    padded.resize(pcm.len().div_ceil(frame) * frame, 0.);
    let probs = vs.stream_feed(&padded).map_err(|e| e.to_string())?.probs;
    let ranges = speech_ranges(&probs, frame, pcm.len());
    drop(vs);
    drop(vad);
    drop(padded);
    if ranges.is_empty() {
        return Err("No speech detected. Try again closer to the microphone.".into());
    }
    let model = Model::load_with(&input.model, &options)
        .map_err(|e| format!("Cannot load the selected speech model: {e}"))?;
    let languages = model.capabilities().map_err(|e| e.to_string())?.languages;
    let language = languages
        .iter()
        .find(|l| **l == input.language || l.split('-').next() == Some(input.language.as_str()))
        .cloned();
    let threads = std::thread::available_parallelism().map_or(2, |n| n.get().min(4)) as i32;
    let mut session = model
        .session_with(&SessionOptions {
            n_threads: threads,
            ..Default::default()
        })
        .map_err(|e| e.to_string())?;
    let run = RunOptions {
        language,
        ..Default::default()
    };
    let mut text = String::new();
    // Bounded dictation: keep contiguous VAD speech together. The engine accepts
    // a complete clip; no translation, generated post-processing or cloud call.
    for chunk in super::chunking::chunks(&probs, frame, pcm.len()) {
        let filtered: Vec<f32> = ranges
            .iter()
            .filter_map(|r| {
                let from = r.start.max(chunk.start);
                let end = r.end.min(chunk.end);
                (from < end).then_some(from..end)
            })
            .flat_map(|r| pcm[r].iter().copied())
            .collect();
        if filtered.is_empty() {
            continue;
        }
        let result = session
            .run(&filtered, &run)
            .map_err(|e| format!("Speech transcription failed: {e}"))?;
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(result.text.trim());
        if text.len() > 8_000 {
            return Err(
                "Transcript is too long for one chat message. Record a shorter message.".into(),
            );
        }
    }
    if text.trim().is_empty() {
        return Err("The model returned no words. Try another recording or model.".into());
    }
    Ok(text)
}
pub fn main() -> i32 {
    let run = || -> Result<(), String> {
        let mut line = String::new();
        io::stdin()
            .lock()
            .take(16_000_000)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        let input: Input =
            serde_json::from_str(&line).map_err(|_| "Invalid speech worker request")?;
        super::download::verify(
            &input.model,
            super::catalog::file(&input.model_id, &input.quant)?,
        )?;
        super::download::verify(&input.vad, super::catalog::vad())?;
        let samples = match &input.pcm {
            Some(pcm) => pcm.clone(),
            None => capture(&input)?,
        };
        output(&Event::Processing);
        let text = transcribe(&input, &samples)?;
        output(&Event::Ready { text });
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(message) => {
            output(&Event::Error { message });
            1
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vad_keeps_preroll_tail_and_never_duplicates_samples() {
        let mut probs = vec![0.; 30];
        probs[18] = 0.9;
        probs[19] = 0.9;
        probs[25] = 0.9;
        probs[26] = 0.9;
        let ranges = speech_ranges(&probs, 512, 30 * 512);
        assert_eq!(ranges, vec![4 * 512..30 * 512]);
    }
    #[test]
    fn vad_rejects_silence_and_single_noise_impulses() {
        assert!(speech_ranges(&[0.; 80], 512, 80 * 512).is_empty());
        assert!(speech_ranges(&[0., 0.9, 0.], 512, 1536).is_empty());
    }
    #[test]
    fn vad_handles_separate_phrases_and_a_partial_last_frame() {
        let mut probs = vec![0.; 100];
        probs[15..20].fill(0.9);
        probs[80..85].fill(0.9);
        let r = speech_ranges(&probs, 512, 99 * 512 + 13);
        assert!(r.len() == 2 && r[0].end <= r[1].start);
        assert!(r.last().unwrap().end <= 99 * 512 + 13);
    }
}
