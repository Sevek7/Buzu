//! Buzu's own trained wake word (openWakeWord architecture, 9 December 2026).
//! Three small ONNX models run in the wake worker only, through the ONNX
//! Runtime DLL that ships with Buzu: 16 kHz audio becomes 32-band mel frames,
//! 76 mel frames become one 96-value speech embedding, and the last 16
//! embeddings give the "Buzu" score. Everything stays in this process's memory.
//! The two feature models (Apache-2.0) are compiled into Buzu. The trained
//! "Buzu" classifier (CC BY-NC-SA 4.0, from its training data) is not part of
//! any installer: Buzu fetches the pinned file (size + SHA-256 checked) into
//! the models folder on first run, again if it goes missing or is damaged, and
//! the keyword spotter listens until then. A build made from this source tree
//! copies the local file instead of downloading.
use std::{borrow::Cow, fs, path::Path};

pub const NAME: &str = "Buzu wake word · trained for Buzu (openWakeWord)";
pub const LICENSE: &str = "CC BY-NC-SA 4.0";
pub const SOURCE: &str = "https://github.com/dscripka/openWakeWord";
pub fn bundled_size() -> u64 {
    (MELSPECTROGRAM.len() + EMBEDDING.len()) as u64 + BUZU_SIZE
}
/// The trained classifier, pinned. Store builds download it from the
/// project's own release (the user uploads this exact file there).
pub const BUZU_SIZE: u64 = 415_224;
pub const BUZU_SHA256: &str = "1f342fe386bd8f7aeca77070612cd548ece79ad55500f091322a85509cf41973";
pub const BUZU_URL: &str =
    "https://github.com/Sevek7/Buzu/releases/download/wake-model-1/buzu.onnx";
pub const BUZU_FILE: &str = "buzu-wake.onnx";

fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}
fn pinned(bytes: &[u8]) -> bool {
    bytes.len() as u64 == BUZU_SIZE && sha256(bytes) == BUZU_SHA256
}
/// Full check (SHA-256) of the downloaded copy.
pub fn verified(folder: &Path) -> bool {
    cfg!(feature = "bundled-wake") || fs::read(folder.join(BUZU_FILE)).is_ok_and(|b| pinned(&b))
}
/// Development builds: the file in this source tree, when it is the pinned one.
/// Installed copies on other PCs don't have it and download instead.
const SOURCE_COPY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/resources/wake/buzu.onnx");
pub fn copy_from_source(folder: &Path) -> bool {
    let Ok(bytes) = fs::read(SOURCE_COPY) else {
        return false;
    };
    pinned(&bytes) && save(folder, &bytes).is_ok()
}
fn save(folder: &Path, bytes: &[u8]) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|_| "Cannot create the wake word folder")?;
    let part = folder.join(format!("{BUZU_FILE}.part"));
    fs::write(&part, bytes).map_err(|_| "Cannot save the wake word model")?;
    fs::rename(&part, folder.join(BUZU_FILE)).map_err(|_| "Cannot save the wake word model".into())
}
/// The classifier bytes: compiled in, or the verified downloaded copy.
pub fn classifier(folder: &Path) -> Result<Cow<'static, [u8]>, String> {
    #[cfg(feature = "bundled-wake")]
    {
        let _ = folder;
        Ok(Cow::Borrowed(BUZU))
    }
    #[cfg(not(feature = "bundled-wake"))]
    {
        let bytes = fs::read(folder.join(BUZU_FILE))
            .map_err(|_| "The Buzu wake word model is not downloaded yet")?;
        if !pinned(&bytes) {
            return Err("The Buzu wake word model failed its checksum".into());
        }
        Ok(Cow::Owned(bytes))
    }
}
/// Fetches the pinned classifier (Store builds), checks it and writes it
/// through a temporary name. Bounded to its pinned size.
pub async fn download(client: &reqwest::Client, folder: &Path) -> Result<(), String> {
    let response = client
        .get(BUZU_URL)
        .timeout(std::time::Duration::from_secs(60))
        .send()
        .await
        .map_err(|_| "Cannot reach the wake word download server")?;
    if !response.status().is_success() {
        return Err(format!(
            "Wake word download failed (HTTP {})",
            response.status().as_u16()
        ));
    }
    if response.content_length().is_some_and(|n| n != BUZU_SIZE) {
        return Err("The wake word model size does not match its pinned release".into());
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "The wake word download was interrupted")?;
    if !pinned(&bytes) {
        return Err("The downloaded wake word model failed its checksum".into());
    }
    save(folder, &bytes)
}

/// Samples per step (80 ms); each step yields 8 mel frames and one score.
pub const STEP: usize = 1280;
const CONTEXT: usize = 480;
const MEL_BINS: usize = 32;
const MEL_WINDOW: usize = 76;
const EMB: usize = 96;
pub const EMB_WINDOW: usize = 16;
/// After a detection, ignore the next scores for this many steps (~1.3 s).
const REFRACTORY: u32 = 16;

pub static MELSPECTROGRAM: &[u8] = include_bytes!("../../resources/wake/melspectrogram.onnx");
pub static EMBEDDING: &[u8] = include_bytes!("../../resources/wake/embedding_model.onnx");
#[cfg(feature = "bundled-wake")]
pub static BUZU: &[u8] = include_bytes!("../../resources/wake/buzu.onnx");

/// Score a step must reach for each sensitivity. Measured 9 December 2026 on
/// 2,019 held-out synthetic "Buzu" clips and openWakeWord's 10.7 h validation
/// set: Low 52% heard / 0.19 false per hour, Normal 56% / 0.37, High 58% / 0.65
/// (the earlier keyword spotter heard 55% of the same clips).
pub fn threshold(sensitivity: super::worker::Sensitivity) -> f32 {
    use super::worker::Sensitivity::*;
    match sensitivity {
        Low => 0.7,
        Normal => 0.3,
        High => 0.15,
    }
}

/// Rolling feature state, independent of the inference backend so it can be
/// unit tested without the ONNX Runtime DLL.
pub struct Frames {
    raw: Vec<f32>,
    pending: Vec<f32>,
    mels: Vec<[f32; MEL_BINS]>,
    embeddings: Vec<[f32; EMB]>,
    quiet: u32,
}
impl Default for Frames {
    fn default() -> Self {
        Self {
            raw: Vec::new(),
            pending: Vec::new(),
            // openWakeWord starts its mel buffer with ones.
            mels: vec![[1.0; MEL_BINS]; MEL_WINDOW],
            embeddings: vec![[0.0; EMB]; EMB_WINDOW],
            quiet: 0,
        }
    }
}
impl Frames {
    /// Queues audio in [-1, 1]; returns the audio windows ready for the mel
    /// model, one per 80 ms step (`STEP + CONTEXT` samples each).
    pub fn push(&mut self, samples: &[f32]) -> Vec<Vec<f32>> {
        self.pending
            .extend(samples.iter().map(|x| x.clamp(-1.0, 1.0) * 32767.0));
        let mut out = Vec::new();
        while self.pending.len() >= STEP {
            let step: Vec<f32> = self.pending.drain(..STEP).collect();
            self.raw.extend(step);
            let keep = STEP * 3 + CONTEXT;
            if self.raw.len() > keep {
                self.raw.drain(..self.raw.len() - keep);
            }
            if self.raw.len() >= STEP + CONTEXT {
                out.push(self.raw[self.raw.len() - STEP - CONTEXT..].to_vec());
            }
        }
        out
    }
    /// Adds mel model output (raw values) and returns the embedding input.
    pub fn add_mels(&mut self, mel: &[f32]) -> Vec<f32> {
        let (frames, _) = mel.as_chunks::<MEL_BINS>();
        for frame in frames {
            self.mels.push(frame.map(|x| x / 10.0 + 2.0));
        }
        let extra = self.mels.len().saturating_sub(MEL_WINDOW);
        self.mels.drain(..extra);
        self.mels.iter().flatten().copied().collect()
    }
    /// Adds one embedding and returns the classifier input.
    pub fn add_embedding(&mut self, embedding: &[f32]) -> Vec<f32> {
        let mut row = [0.0; EMB];
        row.iter_mut().zip(embedding).for_each(|(d, s)| *d = *s);
        self.embeddings.push(row);
        let extra = self.embeddings.len().saturating_sub(EMB_WINDOW);
        self.embeddings.drain(..extra);
        self.embeddings.iter().flatten().copied().collect()
    }
    /// Applies the threshold with a short refractory period.
    pub fn decide(&mut self, score: f32, threshold: f32) -> bool {
        if self.quiet > 0 {
            self.quiet -= 1;
            return false;
        }
        if score >= threshold {
            self.quiet = REFRACTORY;
            return true;
        }
        false
    }
}

#[cfg(windows)]
pub mod engine {
    use super::*;
    use ort::{session::Session, value::Tensor};

    pub struct Spotter {
        mel: Session,
        emb: Session,
        cls: Session,
        frames: Frames,
        threshold: f32,
    }
    fn session(env: &ort::environment::Environment, bytes: &[u8]) -> Result<Session, String> {
        Session::builder(env)
            .and_then(|b| b.with_intra_threads(1).map_err(Into::into))
            .and_then(|b| b.with_inter_threads(1).map_err(Into::into))
            .and_then(|mut b| b.commit_from_memory(bytes))
            .map_err(|e| format!("Cannot load the wake word model: {e}"))
    }
    fn first(outputs: &ort::session::SessionOutputs<'_>) -> Result<Vec<f32>, String> {
        let (_, data) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| e.to_string())?;
        Ok(data.to_vec())
    }
    impl Spotter {
        pub fn new(
            sensitivity: super::super::worker::Sensitivity,
            folder: &Path,
        ) -> Result<Self, String> {
            let classifier = classifier(folder)?;
            let dll = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("onnxruntime.dll")))
                .ok_or("Cannot locate Buzu")?;
            let env = ort::init_from(&dll)
                .map_err(|e| format!("Cannot load ONNX Runtime: {e}"))?
                .with_name("buzu-wake")
                .build()
                .map_err(|e| format!("Cannot start ONNX Runtime: {e}"))?;
            Ok(Self {
                mel: session(&env, MELSPECTROGRAM)?,
                emb: session(&env, EMBEDDING)?,
                cls: session(&env, &classifier)?,
                frames: Frames::default(),
                threshold: threshold(sensitivity),
            })
        }
        fn score(&mut self, window: Vec<f32>) -> Result<f32, String> {
            let len = window.len();
            let input = Tensor::from_array(([1usize, len], window)).map_err(|e| e.to_string())?;
            let mel = first(
                &self
                    .mel
                    .run(ort::inputs![input])
                    .map_err(|e| e.to_string())?,
            )?;
            let mels = self.frames.add_mels(&mel);
            let input = Tensor::from_array(([1usize, MEL_WINDOW, MEL_BINS, 1], mels))
                .map_err(|e| e.to_string())?;
            let emb = first(
                &self
                    .emb
                    .run(ort::inputs![input])
                    .map_err(|e| e.to_string())?,
            )?;
            let embs = self.frames.add_embedding(&emb);
            let input =
                Tensor::from_array(([1usize, EMB_WINDOW, EMB], embs)).map_err(|e| e.to_string())?;
            let out = first(
                &self
                    .cls
                    .run(ort::inputs![input])
                    .map_err(|e| e.to_string())?,
            )?;
            Ok(out.first().copied().unwrap_or(0.0))
        }
        /// Feeds audio and returns a detected keyword label, if any.
        pub fn feed(&mut self, samples: &[f32]) -> Option<String> {
            let mut found = None;
            for window in self.frames.push(samples) {
                let score = self.score(window).unwrap_or(0.0);
                if self.frames.decide(score, self.threshold) {
                    found.get_or_insert_with(|| "buzu".to_string());
                }
            }
            found
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steps_audio_into_mel_windows_with_context() {
        let mut f = Frames::default();
        assert!(f.push(&vec![0.0; STEP - 1]).is_empty());
        // First full step is not enough context yet (needs STEP + CONTEXT).
        assert!(f.push(&[0.0]).is_empty());
        let windows = f.push(&vec![0.5; STEP * 2]);
        assert_eq!(windows.len(), 2);
        assert!(windows.iter().all(|w| w.len() == STEP + CONTEXT));
        assert!((windows[1][STEP + CONTEXT - 1] - 0.5 * 32767.0).abs() < 1e-3);
    }
    #[test]
    fn keeps_fixed_mel_and_embedding_windows() {
        let mut f = Frames::default();
        let mels = f.add_mels(&vec![10.0; MEL_BINS * 8]);
        assert_eq!(mels.len(), MEL_WINDOW * MEL_BINS);
        assert_eq!(*mels.last().unwrap(), 3.0); // 10 / 10 + 2
        assert_eq!(mels[0], 1.0);
        let embs = f.add_embedding(&[1.0; EMB]);
        assert_eq!(embs.len(), EMB_WINDOW * EMB);
        assert_eq!(*embs.last().unwrap(), 1.0);
    }
    #[test]
    fn detection_has_a_refractory_period() {
        let mut f = Frames::default();
        assert!(f.decide(0.9, 0.5));
        assert!((0..REFRACTORY).all(|_| !f.decide(0.9, 0.5)));
        assert!(f.decide(0.9, 0.5));
        assert!(!f.decide(0.1, 0.5));
    }
    #[test]
    fn bundled_models_are_present_and_small() {
        for bytes in [MELSPECTROGRAM, EMBEDDING] {
            assert!(bytes.len() > 1000 && bytes.len() < 8 << 20);
        }
        assert!(BUZU_URL.starts_with("https://github.com/Sevek7/Buzu/releases/download/"));
    }
    #[test]
    fn the_shipped_classifier_is_the_pinned_one() {
        // The public source may leave the file out; then only the check runs.
        if let Ok(shipped) = std::fs::read(SOURCE_COPY) {
            assert!(pinned(&shipped));
        }
        assert!(!pinned(b"not the model"));
    }
}
