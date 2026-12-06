//! Catalog adapted from Handy aca8985 (MIT; licenses/Handy-MIT.txt).
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Clone, Deserialize, Serialize)]
pub struct File {
    pub filename: String,
    pub size: u64,
    pub sha256: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Model {
    pub id: String,
    pub name: String,
    pub description: String,
    pub repository: String,
    pub revision: String,
    pub license: String,
    pub family: String,
    pub languages: Vec<String>,
    pub quant: String,
    pub role: String,
    pub curated: bool,
    pub min_engine: String,
    pub files: BTreeMap<String, File>,
    #[serde(default)]
    pub benchmarks: Option<Benchmarks>,
    #[serde(default)]
    pub capabilities: Capabilities,
}
#[derive(Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub streaming: bool,
    pub language_detection: bool,
    pub translate: bool,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Benchmarks {
    pub quant: String,
    pub errors: BTreeMap<String, f64>,
    pub cpu_speed: Option<f64>,
}
pub fn benchmark_source() -> &'static serde_json::Value {
    static VALUE: OnceLock<serde_json::Value> = OnceLock::new();
    VALUE.get_or_init(|| {
        serde_json::from_str(include_str!("benchmark-source.json"))
            .expect("Compiled benchmark source")
    })
}
#[derive(Deserialize)]
struct Catalog {
    models: Vec<Model>,
}
pub fn all() -> &'static [Model] {
    static VALUE: OnceLock<Vec<Model>> = OnceLock::new();
    VALUE.get_or_init(|| {
        serde_json::from_str::<Catalog>(include_str!("catalog.json"))
            .expect("Compiled Handy model catalog")
            .models
    })
}
pub fn model(id: &str) -> Result<&'static Model, String> {
    all()
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| "Choose a speech model from the catalog".into())
}
pub fn file(id: &str, quant: &str) -> Result<&'static File, String> {
    model(id)?
        .files
        .get(quant)
        .ok_or_else(|| "Choose an available model size".into())
}
pub fn vad() -> &'static File {
    file("silero-vad-v6.2", "F32").expect("Compiled VAD model")
}
pub fn url(id: &str, quant: &str) -> Result<String, String> {
    let m = model(id)?;
    let f = file(id, quant)?;
    Ok(format!(
        "https://huggingface.co/{}/resolve/{}/{}",
        m.repository, m.revision, f.filename
    ))
}
pub fn supports(m: &Model, language: &str) -> bool {
    language == "auto"
        || m.languages
            .iter()
            .any(|l| l == language || l.split('-').next() == Some(language))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_benchmarks_are_explicit_and_separate_from_supported_languages() {
        let m = model("whisper-small").unwrap();
        let b = m.benchmarks.as_ref().unwrap();
        assert_eq!(b.quant, "Q8_0");
        assert_eq!(b.errors["en"], 6.51);
        assert_eq!(b.errors["ar"], 32.15);
        assert_eq!(b.cpu_speed, Some(5.86));
        assert_eq!(benchmark_source()["backend"], "cpu");
        assert_eq!(benchmark_source()["dataset"], "fleurs");
        for m in all() {
            if let Some(b) = &m.benchmarks {
                assert!(m.files.contains_key(&b.quant));
                assert!(b.errors.values().all(|e| e.is_finite() && *e >= 0.));
                assert!(b.cpu_speed.is_none_or(|v| v.is_finite() && v >= 0.));
            }
        }
    }
    #[test]
    fn pinned_catalog_has_only_safe_download_paths_and_checksums() {
        assert_eq!(all().iter().filter(|m| m.role == "asr").count(), 73);
        for m in all() {
            assert!(matches!(m.role.as_str(), "asr" | "vad"));
            assert!(m.repository.starts_with("handy-computer/"));
            assert!(m.revision.len() == 40 && m.revision.bytes().all(|b| b.is_ascii_hexdigit()));
            for (q, f) in &m.files {
                assert!(!f.filename.contains(['/', '\\', ':']));
                assert_eq!(f.sha256.len(), 64);
                assert!(f.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
                assert!(f.size > 0);
                assert!(url(&m.id, q)
                    .unwrap()
                    .starts_with("https://huggingface.co/handy-computer/"));
            }
        }
    }
    #[test]
    fn languages_and_non_asr_models_are_distinct() {
        assert!(supports(model("whisper-small").unwrap(), "ar"));
        assert!(!supports(model("parakeet-unified-en-0.6b").unwrap(), "ar"));
        assert_eq!(model("silero-vad-v6.2").unwrap().role, "vad");
        assert!(file("../outside", "Q8_0").is_err());
    }
}
