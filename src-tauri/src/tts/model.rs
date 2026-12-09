//! Pinned Kokoro v1.0 voice model (Apache-2.0), full precision (the int8 build is
//! three times slower on CPU), from the official
//! sherpa-onnx "tts-models" release. Only the English runtime files are kept,
//! each checked against SHA-256 before use. Buzu prepares them in the
//! background and fetches them again
//! if they go missing or fail their checksum.
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub const URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-multi-lang-v1_0.tar.bz2";
pub const ARCHIVE_SIZE: u64 = 349_886_476;
const ARCHIVE_SHA256: &str = "60703707bc05ccd48d60e1eb723f38b07d6e474795a0b6a588d7220400e0f7a4";
const PREFIX: &str = "kokoro-multi-lang-v1_0/";
pub const MODEL: &str = "model.onnx";
pub const VOICES: &str = "voices.bin";
pub const TOKENS: &str = "tokens.txt";
pub const LEXICON: &str = "lexicon-us-en.txt";
pub const NAME: &str = "Kokoro 82M v1.0 · sherpa-onnx";
pub const LICENSE: &str = "Apache-2.0";
pub const SOURCE: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models";
pub const FILES: [(&str, u64, &str); 5] = [
    (
        MODEL,
        325_560_556,
        "b40f62b166ac8164b0627ef48a0b358eda0985e272fb03ef5252e7206305da11",
    ),
    (
        VOICES,
        28_200_960,
        "1c5a5b983d3d50d8586d437a51f3faa2da7919ce76a013c081e65671a3447c29",
    ),
    (
        TOKENS,
        687,
        "6ebb6bb288f20f3ae8d004d3c2ca27697da27c037d75e81a60e2a6a663f95425",
    ),
    (
        LEXICON,
        5_956_885,
        "7daaab53a181be9885b853a8582bf1838186317e5dadacbcef9c426d6fa0da14",
    ),
    (
        "LICENSE",
        11_358,
        "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30",
    ),
];
/// The worker reports this when the files fail their checksum, so Buzu fetches them again.
pub const DAMAGED: &str = "Buzu's voice files are damaged. Buzu is fetching them again.";
pub fn installed_size() -> u64 {
    FILES.iter().map(|(_, size, _)| size).sum()
}

fn digest_file(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let n = file.read(&mut buffer).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Some(format!("{:x}", hasher.finalize()))
}
/// Quick check (sizes) for settings views.
pub fn present(folder: &Path) -> bool {
    FILES.iter().all(|(name, size, _)| {
        fs::metadata(folder.join(name)).is_ok_and(|m| m.is_file() && m.len() == *size)
    })
}
/// Full check (SHA-256) before the engine loads the files.
pub fn verify(folder: &Path) -> Result<(), String> {
    for (name, size, sha) in FILES {
        let path = folder.join(name);
        if fs::metadata(&path).map(|m| m.len()).ok() != Some(size)
            || digest_file(&path).as_deref() != Some(sha)
        {
            return Err(DAMAGED.into());
        }
    }
    Ok(())
}

/// Extracts only the pinned files from the verified archive on disk.
pub fn extract(archive: &Path, folder: &Path) -> Result<(), String> {
    if fs::metadata(archive).map(|m| m.len()).ok() != Some(ARCHIVE_SIZE)
        || digest_file(archive).as_deref() != Some(ARCHIVE_SHA256)
    {
        return Err("The downloaded voice model failed integrity verification".into());
    }
    let staging = folder.with_extension("part");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|_| "Cannot create the voice model folder")?;
    let result = (|| {
        let file = fs::File::open(archive).map_err(|_| "Cannot read the voice model archive")?;
        let mut tar = tar::Archive::new(bzip2::read::BzDecoder::new(std::io::BufReader::new(file)));
        let mut found = 0;
        for entry in tar
            .entries()
            .map_err(|_| "Cannot read the voice model archive")?
        {
            let mut entry = entry.map_err(|_| "Cannot read the voice model archive")?;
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
                return Err("The voice model archive has an unexpected file".into());
            }
            let target = staging.join(name);
            let mut out = fs::File::create(&target)
                .map_err(|_| "Cannot save the voice model. Check free disk space.")?;
            let mut hasher = Sha256::new();
            let mut buffer = vec![0; 1 << 20];
            let mut left = *size;
            while left > 0 {
                let n = entry
                    .read(&mut buffer[..(left.min(1 << 20)) as usize])
                    .map_err(|_| "Cannot read the voice model archive")?;
                if n == 0 {
                    return Err("The voice model archive is truncated".into());
                }
                hasher.update(&buffer[..n]);
                out.write_all(&buffer[..n])
                    .map_err(|_| "Cannot save the voice model. Check free disk space.")?;
                left -= n as u64;
            }
            if format!("{:x}", hasher.finalize()) != *sha {
                return Err("A voice model file failed its checksum".into());
            }
            found += 1;
        }
        if found != FILES.len() {
            return Err("The voice model archive is incomplete".into());
        }
        let _ = fs::remove_dir_all(folder);
        fs::rename(&staging, folder).map_err(|_| "Cannot install the voice model".into())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Streams the archive (350 MB, bounded) to a temporary file, then verifies and
/// extracts it. The temporary file is always removed.
pub async fn download(
    client: &reqwest::Client,
    folder: PathBuf,
    cancel: &mut tokio::sync::watch::Receiver<bool>,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let temp = folder.with_extension("download");
    let result = async {
        let response = tokio::select! {biased;_=cancel.changed()=>return Err("Download cancelled".into()),r=client.get(URL).send()=>r.map_err(|_|"Cannot reach the voice model download server")?};
        if !response.status().is_success() {
            return Err(format!(
                "Voice model download failed (HTTP {}). Try again later.",
                response.status().as_u16()
            ));
        }
        if response.content_length().is_some_and(|n| n != ARCHIVE_SIZE) {
            return Err("The voice model size does not match its pinned release".into());
        }
        if let Some(parent) = temp.parent() {
            fs::create_dir_all(parent).map_err(|_| "Cannot create the voice model folder")?;
        }
        let mut file = fs::File::create(&temp).map_err(|_| "Cannot save the voice model. Check free disk space.")?;
        let mut stream = response.bytes_stream();
        let mut received = 0u64;
        let mut last = Instant::now() - Duration::from_secs(1);
        loop {
            let next = tokio::select! {biased;_=cancel.changed()=>return Err("Download cancelled".into()),n=stream.next()=>n};
            let Some(chunk) = next else { break };
            if *cancel.borrow() {
                return Err("Download cancelled".into());
            }
            let chunk = chunk.map_err(|_| "The voice model download was interrupted")?;
            received += chunk.len() as u64;
            if received > ARCHIVE_SIZE {
                return Err("The voice model download exceeded its expected size".into());
            }
            file.write_all(&chunk)
                .map_err(|_| "Cannot save the voice model. Check free disk space.")?;
            if last.elapsed() >= Duration::from_millis(250) {
                last = Instant::now();
                progress(received);
            }
        }
        progress(received);
        drop(file);
        let archive = temp.clone();
        tauri::async_runtime::spawn_blocking(move || extract(&archive, &folder))
            .await
            .map_err(|_| "Cannot install the voice model".to_string())?
    }
    .await;
    let _ = fs::remove_file(&temp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_an_archive_that_is_not_the_pinned_release() {
        let root = std::env::temp_dir().join(format!("buzu-tts-model-{}", std::process::id()));
        let folder = root.join("voice");
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("fake.tar.bz2");
        fs::write(&archive, b"not the archive").unwrap();
        assert!(extract(&archive, &folder).is_err());
        assert!(!folder.exists() && !folder.with_extension("part").exists());
        assert!(!present(&folder));
        assert!(verify(&folder).is_err());
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn pinned_files_are_the_english_runtime_set() {
        assert_eq!(FILES.len(), 5);
        assert!(installed_size() < 370_000_000);
        assert!(FILES.iter().all(|(_, _, sha)| sha.len() == 64));
        assert!(URL.starts_with("https://github.com/k2-fsa/sherpa-onnx/releases/download/"));
    }
}
