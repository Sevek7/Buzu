//! Buzu's voice worker: a separate, killable process that loads Kokoro once and
//! turns sentences into audio. Text comes in on stdin, 16-bit PCM goes out on
//! stdout; nothing is written to disk. The main app owns playback and decides
//! what to say, so a stuck synthesis can never block the window thread.
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    io::{self, BufRead, Write},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex},
    time::Instant,
};

pub const FLAG: &str = "--buzu-tts-worker";

#[derive(Deserialize, Serialize)]
pub struct Input {
    pub folder: PathBuf,
}
/// One line on stdin after [`Input`].
#[derive(Deserialize, Serialize, Debug, PartialEq)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Request {
    /// Synthesize one sentence.
    Say {
        id: u64,
        /// Requests of an older generation are dropped once it is cancelled.
        generation: u64,
        text: String,
        sid: i32,
        speed: f32,
    },
    /// Drop every waiting request older than `generation`.
    Cancel { generation: u64 },
}
#[derive(Clone, Deserialize, Serialize, Debug, PartialEq)]
#[serde(
    tag = "event",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Event {
    Ready {
        load_ms: u64,
    },
    Audio {
        id: u64,
        rate: u32,
        /// Little-endian 16-bit mono PCM, base64.
        pcm: String,
        synth_ms: u64,
    },
    /// Nothing to say for this request (only symbols, or cancelled).
    Empty {
        id: u64,
    },
    Error {
        id: Option<u64>,
        message: String,
    },
}
pub const PREFIX: &str = "BUZU_TTS:";
fn output(event: &Event) {
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "\n{PREFIX}{}", serde_json::to_string(event).unwrap());
    let _ = out.flush();
}

pub fn encode(samples: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Requests waiting for synthesis. Cancellation is read on its own thread, so
/// it takes effect while a sentence is being synthesized.
#[derive(Default)]
pub struct Queue {
    waiting: VecDeque<(u64, u64, String, i32, f32)>,
    oldest: u64,
    closed: bool,
}
impl Queue {
    /// Applies one request; returns the ids it dropped.
    pub fn apply(&mut self, request: Request) -> Vec<u64> {
        match request {
            Request::Say {
                id,
                generation,
                text,
                sid,
                speed,
            } => {
                if generation < self.oldest {
                    return vec![id];
                }
                self.waiting.push_back((id, generation, text, sid, speed));
                vec![]
            }
            Request::Cancel { generation } => {
                self.oldest = self.oldest.max(generation);
                let oldest = self.oldest;
                let mut dropped = vec![];
                self.waiting.retain(|item| {
                    let keep = item.1 >= oldest;
                    if !keep {
                        dropped.push(item.0);
                    }
                    keep
                });
                dropped
            }
        }
    }
    pub fn next(&mut self) -> Option<(u64, u64, String, i32, f32)> {
        self.waiting.pop_front()
    }
    pub fn current(&self, generation: u64) -> bool {
        generation >= self.oldest
    }
}

#[cfg(windows)]
pub fn main() -> i32 {
    use sherpa_onnx::{GenerationConfig, OfflineTts, OfflineTtsConfig};
    let stdin = io::stdin();
    let mut first = String::new();
    if stdin.lock().read_line(&mut first).is_err() {
        return 2;
    }
    let Ok(input) = serde_json::from_str::<Input>(&first) else {
        output(&Event::Error {
            id: None,
            message: "Invalid voice worker input".into(),
        });
        return 2;
    };
    let started = Instant::now();
    if let Err(message) = super::model::verify(&input.folder) {
        output(&Event::Error { id: None, message });
        return 3;
    }
    let lexicon = match std::fs::read_to_string(input.folder.join(super::model::LEXICON)) {
        Ok(text) => super::text::parse_lexicon(&text),
        Err(_) => {
            output(&Event::Error {
                id: None,
                message: "Cannot read the voice dictionary".into(),
            });
            return 3;
        }
    };
    let file = |name: &str| Some(input.folder.join(name).to_string_lossy().into_owned());
    let mut config = OfflineTtsConfig::default();
    config.model.kokoro.model = file(super::model::MODEL);
    config.model.kokoro.voices = file(super::model::VOICES);
    config.model.kokoro.tokens = file(super::model::TOKENS);
    config.model.kokoro.lexicon = file(super::model::LEXICON);
    config.model.kokoro.length_scale = 1.0;
    config.model.num_threads = 4;
    config.model.provider = Some("cpu".into());
    config.max_num_sentences = 1;
    config.silence_scale = 0.2;
    let Some(tts) = OfflineTts::create(&config) else {
        output(&Event::Error {
            id: None,
            message: "Cannot load Buzu's voice".into(),
        });
        return 3;
    };
    output(&Event::Ready {
        load_ms: started.elapsed().as_millis() as u64,
    });
    let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
    let reader = queue.clone();
    std::thread::spawn(move || {
        let (lock, wake) = &*reader;
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            let Ok(request) = serde_json::from_str::<Request>(&line) else {
                output(&Event::Error {
                    id: None,
                    message: "Invalid voice request".into(),
                });
                continue;
            };
            let dropped = lock.lock().unwrap().apply(request);
            for id in dropped {
                output(&Event::Empty { id });
            }
            wake.notify_one();
        }
        lock.lock().unwrap().closed = true;
        wake.notify_one();
    });
    let (lock, wake) = &*queue;
    loop {
        let (id, generation, text, sid, speed) = {
            let mut q = lock.lock().unwrap();
            loop {
                if let Some(item) = q.next() {
                    break item;
                }
                if q.closed {
                    return 0;
                }
                q = wake.wait(q).unwrap();
            }
        };
        let started = Instant::now();
        let phones = super::text::phonemes(&text, &lexicon);
        if !phones.chars().any(char::is_alphabetic) {
            output(&Event::Empty { id });
            continue;
        }
        let codepoints: Vec<i32> = phones.chars().map(|c| c as i32).collect();
        let generation_config = GenerationConfig {
            sid,
            speed: speed.clamp(0.5, 2.0),
            phoneme_codepoints: Some(vec![codepoints]),
            ..Default::default()
        };
        let audio =
            tts.generate_with_config::<fn(&[f32], f32) -> bool>(&text, &generation_config, None);
        // Cancelled while synthesizing: the audio is no longer wanted.
        if !lock.lock().unwrap().current(generation) {
            output(&Event::Empty { id });
            continue;
        }
        match audio {
            Some(audio) if !audio.samples().is_empty() => output(&Event::Audio {
                id,
                rate: audio.sample_rate().max(1) as u32,
                pcm: encode(audio.samples()),
                synth_ms: started.elapsed().as_millis() as u64,
            }),
            _ => output(&Event::Error {
                id: Some(id),
                message: "Buzu couldn't say that".into(),
            }),
        }
    }
}
#[cfg(not(windows))]
pub fn main() -> i32 {
    2
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn audio_is_sixteen_bit_little_endian() {
        let encoded = encode(&[0.0, 1.0, -1.0, 2.0]);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap();
        assert_eq!(bytes, vec![0, 0, 0xff, 0x7f, 0x01, 0x80, 0xff, 0x7f]);
        let event = serde_json::to_string(&Event::Empty { id: 4 }).unwrap();
        assert_eq!(event, r#"{"event":"empty","id":4}"#);
        let ready = serde_json::to_string(&Event::Ready { load_ms: 9 }).unwrap();
        assert_eq!(ready, r#"{"event":"ready","loadMs":9}"#);
    }
    #[test]
    fn cancelling_drops_older_waiting_sentences_only() {
        let say = |id, generation| Request::Say {
            id,
            generation,
            text: "Hi.".into(),
            sid: 3,
            speed: 1.0,
        };
        let mut q = Queue::default();
        assert!(q.apply(say(1, 1)).is_empty());
        assert!(q.apply(say(2, 1)).is_empty());
        assert!(q.apply(say(3, 2)).is_empty());
        assert_eq!(q.apply(Request::Cancel { generation: 2 }), vec![1, 2]);
        assert!(!q.current(1) && q.current(2));
        assert_eq!(q.apply(say(4, 1)), vec![4]);
        assert_eq!(q.next().map(|item| item.0), Some(3));
        assert_eq!(q.next(), None);
        let line = r#"{"op":"cancel","generation":7}"#;
        assert_eq!(
            serde_json::from_str::<Request>(line).unwrap(),
            Request::Cancel { generation: 7 }
        );
    }
}
