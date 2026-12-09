//! Pinned sherpa-onnx keyword-spotting model (Apache-2.0): the official
//! "kws-zipformer-gigaspeech-3.3M-2024-01-01" release archive. Only its four
//! int8 runtime files are kept; each is checked against SHA-256 before use.
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub const URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/kws-models/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01.tar.bz2";
pub const ARCHIVE_SIZE: u64 = 17_626_723;
const ARCHIVE_SHA256: &str = "f170013b4716e41b62b9bfd809687c207cef798ef9bc6534d524e17af9b6561a";
const PREFIX: &str = "sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01/";
pub const ENCODER: &str = "encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx";
pub const DECODER: &str = "decoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx";
pub const JOINER: &str = "joiner-epoch-12-avg-2-chunk-16-left-64.int8.onnx";
pub const TOKENS: &str = "tokens.txt";
pub const NAME: &str = "Zipformer keyword spotter (GigaSpeech, 3.3M) · sherpa-onnx";
pub const LICENSE: &str = "Apache-2.0";
pub const SOURCE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/tag/kws-models";
pub const FILES: [(&str, u64, &str); 4] = [
    (
        ENCODER,
        4_807_159,
        "1e721676515bcd42a186979733981213c66c80db680e1cc582dfedf3be76e678",
    ),
    (
        DECODER,
        277_985,
        "e40ff43297abe815e8898494c17e71bba2152d9d40fa3eb803f75d0f7533329a",
    ),
    (
        JOINER,
        163_380,
        "eae9da0c7e1e6c6a3f4cc42d167899c388f6c6701b94cb96320e4f55df79624c",
    ),
    (
        TOKENS,
        5_006,
        "fd2ded4050a55d2b1578870ba8697d02371980217806b7558bd0a5cc60f3ba53",
    ),
];
pub fn installed_size() -> u64 {
    FILES.iter().map(|(_, size, _)| size).sum()
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
/// Quick check (sizes) for settings views.
pub fn present(folder: &Path) -> bool {
    FILES.iter().all(|(name, size, _)| {
        fs::metadata(folder.join(name)).is_ok_and(|m| m.is_file() && m.len() == *size)
    })
}
/// Reported by the worker; Buzu then fetches the model again by himself.
pub const MISSING: &str = "The wake word model is missing. Buzu is fetching it again.";
pub const DAMAGED: &str = "The wake word model failed its checksum. Buzu is fetching it again.";
/// Full check (SHA-256) before the engine loads the files.
pub fn verify(folder: &Path) -> Result<(), String> {
    for (name, size, sha) in FILES {
        let bytes = fs::read(folder.join(name)).map_err(|_| MISSING)?;
        if bytes.len() as u64 != size || digest(&bytes) != sha {
            return Err(DAMAGED.into());
        }
    }
    Ok(())
}

/// Extracts only the pinned files from the verified archive bytes.
pub fn extract(archive: &[u8], folder: &Path) -> Result<(), String> {
    if archive.len() as u64 != ARCHIVE_SIZE || digest(archive) != ARCHIVE_SHA256 {
        return Err("The downloaded wake word model failed integrity verification".into());
    }
    let staging = folder.with_extension("part");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|_| "Cannot create the wake word model folder")?;
    let result = (|| {
        let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(archive));
        let mut found = 0;
        for entry in tar
            .entries()
            .map_err(|_| "Cannot read the wake word model archive")?
        {
            let mut entry = entry.map_err(|_| "Cannot read the wake word model archive")?;
            let path = entry
                .path()
                .map_err(|_| "Invalid archive entry")?
                .to_string_lossy()
                .into_owned();
            let Some(name) = path.strip_prefix(PREFIX) else {
                continue;
            };
            let Some((_, size, sha)) = FILES.iter().find(|(file, _, _)| *file == name) else {
                continue;
            };
            if entry.size() != *size {
                return Err("The wake word model archive has an unexpected file".into());
            }
            let mut bytes = Vec::with_capacity(*size as usize);
            entry
                .by_ref()
                .take(*size)
                .read_to_end(&mut bytes)
                .map_err(|_| "Cannot read the wake word model archive")?;
            if digest(&bytes) != *sha {
                return Err("A wake word model file failed its checksum".into());
            }
            fs::write(staging.join(name), &bytes)
                .map_err(|_| "Cannot save the wake word model. Check free disk space.")?;
            found += 1;
        }
        if found != FILES.len() {
            return Err("The wake word model archive is incomplete".into());
        }
        let _ = fs::remove_dir_all(folder);
        fs::rename(&staging, folder).map_err(|_| "Cannot install the wake word model".into())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Streams the archive into memory (17.6 MB, bounded), then verifies and extracts.
pub async fn download(
    client: &reqwest::Client,
    folder: PathBuf,
    cancel: &mut tokio::sync::watch::Receiver<bool>,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let response = tokio::select! {biased;_=cancel.changed()=>return Err("Download cancelled".into()),r=client.get(URL).send()=>r.map_err(|_|"Cannot reach the wake word model download server")?};
    if !response.status().is_success() {
        return Err(format!(
            "Wake word model download failed (HTTP {}). Try again later.",
            response.status().as_u16()
        ));
    }
    if response.content_length().is_some_and(|n| n != ARCHIVE_SIZE) {
        return Err("The wake word model size does not match its pinned release".into());
    }
    let mut stream = response.bytes_stream();
    let mut bytes = Vec::with_capacity(ARCHIVE_SIZE as usize);
    let mut last = Instant::now() - Duration::from_secs(1);
    loop {
        let next = tokio::select! {biased;_=cancel.changed()=>return Err("Download cancelled".into()),n=stream.next()=>n};
        let Some(chunk) = next else { break };
        if *cancel.borrow() {
            return Err("Download cancelled".into());
        }
        let chunk = chunk.map_err(|_| "The wake word model download was interrupted")?;
        if bytes.len() as u64 + chunk.len() as u64 > ARCHIVE_SIZE {
            return Err("The wake word model download exceeded its expected size".into());
        }
        bytes.write_all(&chunk).map_err(|_| "Out of memory")?;
        if last.elapsed() >= Duration::from_millis(250) {
            last = Instant::now();
            progress(bytes.len() as u64);
        }
    }
    progress(bytes.len() as u64);
    tauri::async_runtime::spawn_blocking(move || extract(&bytes, &folder))
        .await
        .map_err(|_| "Cannot install the wake word model".to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_an_archive_that_is_not_the_pinned_release() {
        let folder = std::env::temp_dir().join(format!("buzu-wake-model-{}", std::process::id()));
        assert!(extract(b"not the archive", &folder).is_err());
        assert!(!folder.exists() && !folder.with_extension("part").exists());
        assert!(!present(&folder));
        assert!(verify(&folder).is_err());
    }
    #[test]
    fn pinned_files_are_the_small_int8_runtime_set() {
        assert_eq!(FILES.len(), 4);
        assert!(installed_size() < 6_000_000);
        assert!(FILES.iter().all(|(_, _, sha)| sha.len() == 64));
        assert!(URL.starts_with("https://github.com/k2-fsa/sherpa-onnx/releases/download/"));
    }
}
