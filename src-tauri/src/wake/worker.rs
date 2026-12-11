//! Long-lived, killable wake-word listener. The microphone audio stays in this
//! process's memory only: it streams into Buzu's own trained wake word model
//! (sherpa-onnx keyword spotting only if that cannot load) and is dropped
//! chunk by chunk. Nothing is recorded, saved or sent anywhere. The
//! process exits on the first detection, so the microphone closes before the
//! (separate) command recording starts.
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, Read, Write},
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

pub const FLAG: &str = "--buzu-wake-worker";
const RATE: usize = 16_000;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Sensitivity {
    Low,
    #[default]
    Normal,
    High,
}
impl Sensitivity {
    /// (boost score, trigger threshold): a higher boost and a lower threshold
    /// hear "Buzu" more easily, at the cost of more false wake-ups.
    pub fn tuning(self) -> (f32, f32) {
        match self {
            Self::Low => (1.0, 0.35),
            Self::Normal => (1.5, 0.25),
            Self::High => (2.0, 0.15),
        }
    }
}

/// "Buzu" is not an English word, so the open-vocabulary spotter listens for a
/// few ways people actually say it ("boo-zoo"), with and without "Hey". Tokens
/// come from the model's own BPE vocabulary (gigaspeech, 500 pieces).
const PHRASES: [&str; 9] = [
    "▁HE Y ▁BU Z U",
    "▁HE Y ▁BO O Z O O",
    "▁HE Y ▁BU Z O O",
    "▁BU Z U",
    "▁BU Z Z U",
    "▁BO O Z O O",
    "▁BO O Z U",
    "▁BU Z O O",
    "▁BU Z Z O O",
];
pub fn keywords(sensitivity: Sensitivity) -> String {
    let (boost, threshold) = sensitivity.tuning();
    PHRASES
        .iter()
        .map(|tokens| {
            let label = if tokens.starts_with("▁HE Y") {
                "hey_buzu"
            } else {
                "buzu"
            };
            format!("{tokens} :{boost:.1} #{threshold:.2} @{label}\n")
        })
        .collect()
}

#[derive(Deserialize, Serialize)]
pub struct Input {
    pub folder: PathBuf,
    pub sensitivity: Sensitivity,
    pub device: Option<String>,
    // Technical proof only: public audio injected through this private worker
    // protocol, never a renderer path or capture API. Reports CPU cost.
    pub pcm: Option<Vec<f32>>,
}
#[derive(Clone, Deserialize, Serialize, Debug, PartialEq)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum Event {
    Listening,
    Detected {
        keyword: String,
    },
    Measured {
        audio_ms: u64,
        decode_ms: u64,
        detections: u32,
    },
    Error {
        message: String,
    },
}
fn output(event: &Event) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "\nBUZU_WAKE:{}", serde_json::to_string(event).unwrap());
    let _ = out.flush();
}

struct Feed(mpsc::SyncSender<Vec<f32>>);
impl handy_recorder::Sink for Feed {
    fn process_chunk(&mut self, chunk: handy_recorder::AudioChunk<'_>) {
        // Never block the delivery thread; a full queue drops this chunk.
        let _ = self
            .0
            .try_send(chunk.samples[..chunk.valid_frames].to_vec());
    }
}

#[cfg(windows)]
mod engine {
    use super::*;
    use sherpa_onnx::{KeywordSpotter, KeywordSpotterConfig, OnlineStream};
    pub struct Spotter {
        kws: KeywordSpotter,
        stream: OnlineStream,
    }
    impl Spotter {
        pub fn new(input: &Input) -> Result<Self, String> {
            let file = |name: &str| Some(input.folder.join(name).to_string_lossy().into_owned());
            let (boost, threshold) = input.sensitivity.tuning();
            let mut config = KeywordSpotterConfig::default();
            config.model_config.transducer.encoder = file(super::super::model::ENCODER);
            config.model_config.transducer.decoder = file(super::super::model::DECODER);
            config.model_config.transducer.joiner = file(super::super::model::JOINER);
            config.model_config.tokens = file(super::super::model::TOKENS);
            config.model_config.num_threads = 1;
            config.keywords_score = boost;
            config.keywords_threshold = threshold;
            config.keywords_buf = Some(keywords(input.sensitivity));
            let kws = KeywordSpotter::create(&config)
                .ok_or("Cannot start the wake word engine. Restart Buzu to try again.")?;
            let stream = kws.create_stream();
            Ok(Self { kws, stream })
        }
        /// Feeds audio and returns a detected keyword label, if any.
        pub fn feed(&mut self, samples: &[f32]) -> Option<String> {
            self.stream.accept_waveform(RATE as i32, samples);
            let mut found = None;
            while self.kws.is_ready(&self.stream) {
                self.kws.decode(&self.stream);
                if let Some(result) = self.kws.get_result(&self.stream) {
                    if !result.keyword.is_empty() {
                        self.kws.reset(&self.stream);
                        found.get_or_insert(result.keyword);
                    }
                }
            }
            found
        }
    }
}

/// The DLLs are delay-loaded; check for them first so a broken install reports
/// a clear message instead of failing inside the loader.
fn engine_present() -> Result<(), String> {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .ok_or("Cannot locate Buzu")?;
    for dll in ["sherpa-onnx-c-api.dll", "onnxruntime.dll"] {
        if !dir.join(dll).is_file() {
            return Err("The wake word engine is missing from this copy of Buzu. Reinstall Buzu to use “Hey Buzu”.".into());
        }
    }
    Ok(())
}

/// Buzu's own model first; the open-vocabulary spotter is a fallback.
#[cfg(windows)]
enum Listener {
    Own(Box<super::oww::engine::Spotter>),
    Fallback(engine::Spotter),
}
#[cfg(windows)]
impl Listener {
    fn open(input: &Input) -> Result<Self, String> {
        engine_present()?;
        match super::oww::engine::Spotter::new(input.sensitivity, &input.folder) {
            Ok(own) => Ok(Self::Own(Box::new(own))),
            Err(e) => {
                eprintln!("wake: own model unavailable ({e}); using the keyword spotter");
                super::model::verify(&input.folder)?;
                Ok(Self::Fallback(engine::Spotter::new(input)?))
            }
        }
    }
    fn feed(&mut self, samples: &[f32]) -> Option<String> {
        match self {
            Self::Own(s) => s.feed(samples),
            Self::Fallback(s) => s.feed(samples),
        }
    }
}

#[cfg(windows)]
fn run(input: Input) -> Result<(), String> {
    let mut spotter = Listener::open(&input)?;
    if let Some(pcm) = &input.pcm {
        if pcm.len() > 600 * RATE || pcm.iter().any(|x| !x.is_finite()) {
            return Err("Invalid test audio".into());
        }
        let started = Instant::now();
        let mut detections = 0;
        for chunk in pcm.chunks(RATE / 10) {
            if spotter.feed(chunk).is_some() {
                detections += 1;
            }
        }
        output(&Event::Measured {
            audio_ms: (pcm.len() * 1000 / RATE) as u64,
            decode_ms: started.elapsed().as_millis() as u64,
            detections,
        });
        return Ok(());
    }
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let stop = stop_tx.clone();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = io::stdin().read_line(&mut line);
        let _ = stop.send(());
    });
    let (audio_tx, audio_rx) = mpsc::sync_channel::<Vec<f32>>(64);
    let (error_tx, error_rx) = mpsc::channel::<String>();
    let recorder = handy_recorder::Recorder::open_with_failure_handler(
        handy_recorder::RecorderConfig {
            device: input.device.clone(),
            ..handy_recorder::RecorderConfig::speech()
        },
        move |e| {
            let _ = error_tx.send(e.to_string());
            let _ = stop_tx.send(());
        },
    )
    .map_err(|e| format!("Cannot open the microphone: {e}"))?;
    recorder
        .start(Feed(audio_tx))
        .map_err(|e| format!("Cannot start listening: {e}"))?;
    output(&Event::Listening);
    let result = loop {
        if stop_rx.try_recv().is_ok() {
            break Ok(None);
        }
        match audio_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(samples) => {
                if let Some(keyword) = spotter.feed(&samples) {
                    break Ok(Some(keyword));
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break Err("The microphone stopped".to_string())
            }
        }
    };
    // Close the microphone before reporting, so the command recording can open it.
    let _ = recorder.stop();
    drop(recorder);
    drop(audio_rx);
    if let Ok(e) = error_rx.try_recv() {
        return Err(format!("Microphone stopped: {e}"));
    }
    if let Some(keyword) = result? {
        output(&Event::Detected { keyword });
    }
    Ok(())
}
#[cfg(not(windows))]
fn run(_: Input) -> Result<(), String> {
    Err("The wake word is currently Windows-only".into())
}

pub fn main() -> i32 {
    let mut line = String::new();
    let parsed = io::stdin()
        .lock()
        .take(48_000_000)
        .read_line(&mut line)
        .map_err(|e| e.to_string())
        .and_then(|_| {
            serde_json::from_str::<Input>(&line).map_err(|_| "Invalid wake worker request".into())
        });
    match parsed.and_then(run) {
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
    fn keyword_list_covers_buzu_variants_and_scales_with_sensitivity() {
        let normal = keywords(Sensitivity::Normal);
        assert_eq!(normal.lines().count(), PHRASES.len());
        assert!(normal.contains("▁HE Y ▁BU Z U :1.5 #0.25 @hey_buzu"));
        assert!(normal.contains("▁BU Z U :1.5 #0.25 @buzu"));
        let (low_boost, low_threshold) = Sensitivity::Low.tuning();
        let (high_boost, high_threshold) = Sensitivity::High.tuning();
        assert!(high_boost > low_boost && high_threshold < low_threshold);
        for line in keywords(Sensitivity::High).lines() {
            assert!(line.ends_with("@buzu") || line.ends_with("@hey_buzu"));
        }
    }
    #[test]
    fn events_use_a_stable_wire_format() {
        let text = serde_json::to_string(&Event::Detected {
            keyword: "buzu".into(),
        })
        .unwrap();
        assert_eq!(text, r#"{"event":"detected","keyword":"buzu"}"#);
        assert_eq!(
            serde_json::from_str::<Event>(&text).unwrap(),
            Event::Detected {
                keyword: "buzu".into()
            }
        );
    }
}
