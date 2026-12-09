//! One-shot, killable native worker. Handy's recorder and inference engine;
//! Silero smoothing timings match Handy's offline dictation path (MIT).
use handy_recorder::{AudioChunk, Recorder, RecorderConfig, Sink};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, Read, Write},
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use transcribe_cpp::{Backend, Model, ModelOptions, RunOptions, SessionOptions, VadSessionOptions};
pub const FLAG: &str = "--buzu-speech-worker";
pub const RATE: usize = 16_000;
pub const MAX_SECONDS: usize = 60;
/// "Hey Buzu" requests end at the end of speech, and at most after 15 s.
pub const WAKE_SECONDS: usize = 15;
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
    /// Stop on its own at the end of speech (wake word requests).
    #[serde(default)]
    pub auto_stop: bool,
    /// Ignore audio for this long after the worker starts: the "ready" chime
    /// Buzu plays when he hears his name must not become part of the request.
    #[serde(default)]
    pub skip_ms: u32,
}
/// Wake requests skip the first part of the recording, covering the chime
/// (0.22 s, started within about 0.1 s of detection) plus a short margin.
pub const WAKE_SKIP_MS: u32 = 380;
/// Microphone level updates for the island, at most this often.
pub const LEVEL_INTERVAL: Duration = Duration::from_millis(50);
#[derive(Clone, Deserialize, Serialize, Debug)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum Event {
    Recording {
        seconds: u32,
    },
    /// Loudness (RMS) of the latest audio, for the island's level bar only.
    Level {
        rms: f32,
    },
    Processing,
    Ready {
        text: String,
    },
    Error {
        message: String,
    },
    /// A wake-word request ended without any speech; nothing to send.
    Silent,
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
    limit: usize,
    endpoint: Option<Endpoint>,
    skip_until: Option<Instant>,
    level_at: Option<Instant>,
}
/// Root mean square of a block of samples (0 for an empty block).
pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}
/// True while audio should still be dropped (the chime is playing).
pub fn skipping(skip_until: Option<Instant>, now: Instant) -> bool {
    skip_until.is_some_and(|until| now < until)
}
/// End-of-speech decision from Silero frame probabilities: speech must start
/// within a few seconds, then a pause of about 0.6 s ends the request (0.9 s
/// while the request is still under a second long, so a hesitation right after
/// the first word doesn't cut it short).
#[derive(Debug)]
pub struct Endpointer {
    frame_ms: usize,
    voiced_run: usize,
    silence_ms: usize,
    heard: bool,
    elapsed_ms: usize,
    /// Time since speech started.
    speaking_ms: usize,
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Endpointing {
    Continue,
    Finished,
    NoSpeech,
}
impl Endpointer {
    pub const START_WITHIN_MS: usize = 5000;
    pub const END_SILENCE_MS: usize = 600;
    pub const EARLY_END_SILENCE_MS: usize = 900;
    pub const EARLY_MS: usize = 1000;
    pub fn new(frame_samples: usize) -> Self {
        Self {
            frame_ms: (frame_samples * 1000 / RATE).max(1),
            voiced_run: 0,
            silence_ms: 0,
            heard: false,
            elapsed_ms: 0,
            speaking_ms: 0,
        }
    }
    pub fn push(&mut self, probability: f32) -> Endpointing {
        self.elapsed_ms += self.frame_ms;
        let voiced = probability > 0.5;
        if !self.heard {
            self.voiced_run = if voiced { self.voiced_run + 1 } else { 0 };
            if self.voiced_run * self.frame_ms >= 90 {
                self.heard = true;
            } else if self.elapsed_ms >= Self::START_WITHIN_MS {
                return Endpointing::NoSpeech;
            }
            return Endpointing::Continue;
        }
        self.speaking_ms += self.frame_ms;
        self.silence_ms = if voiced {
            0
        } else {
            self.silence_ms + self.frame_ms
        };
        let end = if self.speaking_ms - self.silence_ms < Self::EARLY_MS {
            Self::EARLY_END_SILENCE_MS
        } else {
            Self::END_SILENCE_MS
        };
        if self.silence_ms >= end {
            Endpointing::Finished
        } else {
            Endpointing::Continue
        }
    }
}
struct Endpoint {
    session: transcribe_cpp::VadSession,
    frame: usize,
    pending: Vec<f32>,
    decision: Endpointer,
    silent: std::sync::Arc<std::sync::atomic::AtomicBool>,
    stopped: bool,
}
impl Endpoint {
    fn feed(&mut self, samples: &[f32]) -> bool {
        if self.stopped {
            return false;
        }
        self.pending.extend_from_slice(samples);
        let whole = self.pending.len() / self.frame * self.frame;
        if whole == 0 {
            return false;
        }
        let frames: Vec<f32> = self.pending.drain(..whole).collect();
        let Ok(result) = self.session.stream_feed(&frames) else {
            return false;
        };
        for p in result.probs {
            match self.decision.push(p) {
                Endpointing::Continue => {}
                Endpointing::Finished => {
                    self.stopped = true;
                    return true;
                }
                Endpointing::NoSpeech => {
                    self.silent.store(true, std::sync::atomic::Ordering::SeqCst);
                    self.stopped = true;
                    return true;
                }
            }
        }
        false
    }
}
impl Sink for Collector {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        if self.first {
            self.first = false;
            output(&Event::Recording { seconds: 0 });
        }
        let now = Instant::now();
        if skipping(self.skip_until, now) {
            return;
        }
        self.skip_until = None;
        if self
            .level_at
            .is_none_or(|at| now.duration_since(at) >= LEVEL_INTERVAL)
        {
            self.level_at = Some(now);
            output(&Event::Level {
                rms: rms(&chunk.samples[..chunk.valid_frames]),
            });
        }
        let keep = chunk.valid_frames.min(self.limit - self.samples.len());
        self.samples.extend_from_slice(&chunk.samples[..keep]);
        if let Some(endpoint) = self.endpoint.as_mut() {
            if endpoint.feed(&chunk.samples[..keep]) {
                let _ = self.done.send(());
            }
        }
        let seconds = self.samples.len() / RATE;
        if seconds != self.seconds {
            self.seconds = seconds;
            output(&Event::Recording {
                seconds: seconds as u32,
            });
        }
        if self.samples.len() == self.limit {
            let _ = self.done.send(());
        }
    }
}
/// Captures the request; `Ok(None)` means a wake-word request heard no speech.
fn capture(input: &Input, started: Instant) -> Result<Option<Vec<f32>>, String> {
    let silent = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (limit, endpoint) = if input.auto_stop {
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
        let session = vad
            .vad_session_with(&VadSessionOptions { n_threads: 1 })
            .map_err(|e| e.to_string())?;
        (
            WAKE_SECONDS * RATE,
            Some(Endpoint {
                session,
                frame,
                pending: Vec::with_capacity(frame * 2),
                decision: Endpointer::new(frame),
                silent: silent.clone(),
                stopped: false,
            }),
        )
    } else {
        (MAX_SECONDS * RATE, None)
    };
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
            samples: Vec::with_capacity(limit),
            seconds: 0,
            done: tx,
            first: true,
            limit,
            endpoint,
            skip_until: (input.skip_ms > 0)
                .then(|| started + Duration::from_millis(input.skip_ms as u64)),
            level_at: None,
        })
        .map_err(|e| format!("Cannot start recording: {e}"))?;
    let _ = rx.recv_timeout(Duration::from_secs((limit / RATE) as u64 + 1));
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
    if silent.load(std::sync::atomic::Ordering::SeqCst) {
        return Ok(None);
    }
    Ok(Some(stopped.sink.samples))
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
fn finish(input: &Input, samples: Vec<f32>) -> Result<(), String> {
    output(&Event::Processing);
    let text = transcribe(input, &samples)?;
    output(&Event::Ready { text });
    Ok(())
}
pub fn main() -> i32 {
    let started = Instant::now();
    let run = || -> Result<(), String> {
        let mut line = String::new();
        io::stdin()
            .lock()
            .take(16_000_000)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        let input: Input =
            serde_json::from_str(&line).map_err(|_| "Invalid speech worker request")?;
        super::download::verify(&input.vad, super::catalog::vad())?;
        let file = super::catalog::file(&input.model_id, &input.quant)?;
        if !input.auto_stop {
            super::download::verify(&input.model, file)?;
            let samples = match &input.pcm {
                Some(pcm) => pcm.clone(),
                None => capture(&input, started)?
                    .ok_or("No audio was recorded. Check your microphone.")?,
            };
            return finish(&input, samples);
        }
        // A wake-word request opens the microphone at once and verifies the
        // large model meanwhile, so the start of the request is not lost.
        let model = input.model.clone();
        let verified = std::thread::spawn(move || super::download::verify(&model, file));
        let samples = match &input.pcm {
            Some(pcm) => Some(pcm.clone()),
            None => capture(&input, started)?,
        };
        verified
            .join()
            .map_err(|_| "Cannot verify speech model")??;
        match samples {
            Some(samples) => finish(&input, samples),
            None => {
                output(&Event::Silent);
                Ok(())
            }
        }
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
    fn wake_requests_skip_the_ready_chime_and_report_levels() {
        // The chime (0.22 s, started within ~0.1 s) ends before the 0.38 s skip does.
        let start = Instant::now();
        let until = Some(start + Duration::from_millis(WAKE_SKIP_MS as u64));
        assert!(skipping(until, start));
        assert!(skipping(until, start + Duration::from_millis(300)));
        assert!(!skipping(
            until,
            start + Duration::from_millis(WAKE_SKIP_MS as u64)
        ));
        assert!(!skipping(None, start));
        assert_eq!(rms(&[]), 0.0);
        assert!((rms(&[0.5, -0.5, 0.5, -0.5]) - 0.5).abs() < 1e-6);
        // Older requests without the field still parse, with no skip.
        let old: Input = serde_json::from_str(
            r#"{"model":"m","vad":"v","model_id":"x","quant":"q","language":"en","device":null,"pcm":null}"#,
        )
        .unwrap();
        assert_eq!(old.skip_ms, 0);
        let level = serde_json::to_string(&Event::Level { rms: 0.25 }).unwrap();
        assert_eq!(level, r#"{"phase":"level","rms":0.25}"#);
    }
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
    fn a_finished_sentence_ends_after_a_short_pause() {
        let frames = |ms: usize| ms / 32;
        let mut e = Endpointer::new(512); // 32 ms frames
        for _ in 0..frames(1500) {
            assert_eq!(e.push(0.9), Endpointing::Continue);
        }
        // Brief pauses between words keep listening.
        for _ in 0..frames(500) {
            assert_eq!(e.push(0.1), Endpointing::Continue);
        }
        e.push(0.9);
        let mut silent = 0;
        while e.push(0.05) == Endpointing::Continue {
            silent += 32;
            assert!(silent < 900, "a long request should end before 0.9 s");
        }
        assert!(silent + 32 >= Endpointer::END_SILENCE_MS);
        // A hesitation right after the first word still waits the longer pause.
        let mut early = Endpointer::new(512);
        for _ in 0..frames(300) {
            early.push(0.9);
        }
        for _ in 0..frames(800) {
            assert_eq!(early.push(0.1), Endpointing::Continue);
        }
    }
    #[test]
    fn wake_requests_end_after_a_pause_or_when_nobody_speaks() {
        let mut e = Endpointer::new(512); // 32 ms frames
        for _ in 0..3 {
            assert_eq!(e.push(0.9), Endpointing::Continue);
        }
        for _ in 0..27 {
            assert_eq!(e.push(0.1), Endpointing::Continue);
        }
        assert_eq!(e.push(0.9), Endpointing::Continue); // a short pause between words
        let mut result = Endpointing::Continue;
        for _ in 0..40 {
            result = e.push(0.05);
            if result != Endpointing::Continue {
                break;
            }
        }
        assert_eq!(result, Endpointing::Finished);
        let mut quiet = Endpointer::new(512);
        let mut result = Endpointing::Continue;
        for _ in 0..200 {
            result = quiet.push(0.0);
            if result != Endpointing::Continue {
                break;
            }
        }
        assert_eq!(result, Endpointing::NoSpeech);
        // A single noise click never counts as the start of a request.
        let mut click = Endpointer::new(512);
        click.push(0.95);
        click.push(0.0);
        assert!(!click.heard);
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
