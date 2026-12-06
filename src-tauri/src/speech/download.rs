use super::{catalog, Service};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, WebviewWindow};

pub fn valid(path: &Path, file: &catalog::File) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == file.size)
}
pub fn verify(path: &Path, file: &catalog::File) -> Result<(), String> {
    if !valid(path, file) {
        return Err("Speech model is missing or incomplete. Download it again.".into());
    }
    let mut source = fs::File::open(path).map_err(|_| "Cannot open speech model")?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = source
            .read(&mut buffer)
            .map_err(|_| "Cannot verify speech model")?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    if format!("{:x}", hash.finalize()) != file.sha256 {
        return Err("Speech model checksum failed. Delete it and download it again.".into());
    }
    Ok(())
}
struct Temp(std::path::PathBuf);
fn progress(
    service: &Service,
    app: &tauri::AppHandle,
    id: &str,
    quant: &str,
    received: u64,
    total: u64,
) {
    let mut slot = service.download_progress.lock().unwrap();
    let previous = slot.as_ref();
    let value = serde_json::json!({"id":id,"quant":quant,"received":received,"total":total,"targetId":previous.and_then(|v|v.get("targetId")).cloned(),"targetQuant":previous.and_then(|v|v.get("targetQuant")).cloned()});
    *slot = Some(value.clone());
    drop(slot);
    let _ = app.emit("speech-download", value);
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
async fn one(
    service: &Service,
    app: &tauri::AppHandle,
    id: &str,
    quant: &str,
    cancel: &mut tokio::sync::watch::Receiver<bool>,
) -> Result<(), String> {
    let file = catalog::file(id, quant)?;
    let path = service.models.join(&file.filename);
    if valid(&path, file) && verify(&path, file).is_ok() {
        return Ok(());
    }
    fs::create_dir_all(&service.models).map_err(|_| "Cannot create speech model folder")?;
    let temp = Temp(path.with_extension("gguf.part"));
    let mut out = fs::File::create(&temp.0).map_err(|_| "Cannot create speech download")?;
    let request = service.client.get(catalog::url(id, quant)?);
    let response = tokio::select! {biased;_=cancel.changed()=>return Err("Download cancelled".into()),result=request.send()=>result.map_err(|_|"Cannot reach the speech model download server")?};
    if !response.status().is_success() {
        return Err(format!(
            "Speech download failed (HTTP {}). Try again later.",
            response.status().as_u16()
        ));
    }
    if response.content_length().is_some_and(|n| n != file.size) {
        return Err("Speech model size does not match its pinned catalog".into());
    }
    let mut stream = response.bytes_stream();
    let (mut size, mut hash, mut last) =
        (0u64, Sha256::new(), Instant::now() - Duration::from_secs(1));
    loop {
        let next = tokio::select! {biased;_=cancel.changed()=>return Err("Download cancelled".into()),next=stream.next()=>next};
        let Some(chunk) = next else {
            break;
        };
        if *cancel.borrow() {
            return Err("Download cancelled".into());
        }
        let chunk = chunk.map_err(|_| "Speech download was interrupted")?;
        size += chunk.len() as u64;
        if size > file.size {
            return Err("Speech download exceeded its expected size".into());
        }
        out.write_all(&chunk)
            .map_err(|_| "Cannot write speech model. Check free disk space.")?;
        hash.update(&chunk);
        if last.elapsed() >= Duration::from_millis(250) {
            last = Instant::now();
            progress(service, app, id, quant, size, file.size);
        }
    }
    if *cancel.borrow() {
        return Err("Download cancelled".into());
    }
    if size != file.size || format!("{:x}", hash.finalize()) != file.sha256 {
        return Err("Downloaded speech model failed integrity verification".into());
    }
    out.sync_all()
        .map_err(|_| "Cannot finish speech model download")?;
    drop(out);
    // No active worker can map the file while downloads mutate this directory.
    if path.exists() {
        fs::remove_file(&path).map_err(|_| "Cannot replace speech model")?;
    }
    fs::rename(&temp.0, &path).map_err(|_| "Cannot install speech model")?;
    progress(service, app, id, quant, size, file.size);
    Ok(())
}
#[tauri::command]
pub async fn speech_download(
    window: WebviewWindow,
    id: String,
    quant: String,
) -> Result<(), String> {
    super::access(&window, false)?;
    let s = window.state::<Service>();
    let m = catalog::model(&id)?;
    if m.role != "asr" {
        return Err("Choose a speech recognition model".into());
    }
    catalog::file(&id, &quant)?;
    let (cancel, mut receiver) = tokio::sync::watch::channel(false);
    {
        let _gate = s.gate.lock().unwrap();
        s.idle()?;
        let mut d = s.download.lock().unwrap();
        if d.is_some() {
            return Err("A speech download is already running".into());
        }
        *d = Some(cancel.clone());
        *s.download_progress.lock().unwrap() = Some(
            serde_json::json!({"id":id,"quant":quant,"targetId":id,"targetQuant":quant,"received":0,"total":catalog::file(&id,&quant)?.size}),
        );
    }
    let result = async {
        one(
            &s,
            window.app_handle(),
            "silero-vad-v6.2",
            "F32",
            &mut receiver,
        )
        .await?;
        one(&s, window.app_handle(), &id, &quant, &mut receiver).await
    }
    .await;
    *s.download.lock().unwrap() = None;
    *s.download_progress.lock().unwrap() = None;
    let _ = window.app_handle().emit("speech-models-changed", ());
    result
}
#[tauri::command]
pub fn speech_download_cancel(window: WebviewWindow) -> Result<(), String> {
    super::access(&window, false)?;
    if let Some(c) = window.state::<Service>().download.lock().unwrap().as_ref() {
        let _ = c.send(true);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checksum_detects_same_length_corruption() {
        let p = std::env::temp_dir().join(format!("buzu-speech-hash-{}.bin", std::process::id()));
        fs::write(&p, b"valid").unwrap();
        let f = catalog::File {
            filename: "test".into(),
            size: 5,
            sha256: format!("{:x}", Sha256::digest(b"valid")),
        };
        assert!(verify(&p, &f).is_ok());
        fs::write(&p, b"wrong").unwrap();
        assert!(verify(&p, &f).is_err());
        fs::remove_file(p).unwrap();
    }
}
