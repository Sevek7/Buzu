use super::{access, lifecycle::Operation, local_runtime, storage, ChatService};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager, WebviewWindow};
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub id: String,
    pub label: String,
    pub approximate_bytes: u64,
    pub recommended: bool,
    pub description: String,
}
pub fn offers() -> Vec<Offer> {
    serde_json::from_str(include_str!("../../../src/chat/localModels.json"))
        .expect("Compiled model catalog must be valid")
}
fn allowed(id: &str) -> Result<(), String> {
    if offers().iter().any(|o| o.id == id) {
        Ok(())
    } else {
        Err("Choose a model from the local catalog".into())
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress<'a> {
    pub request_id: &'a str,
    pub status: String,
    pub completed: u64,
    pub total: u64,
    pub stage: &'a str,
}
pub fn progress(
    window: &WebviewWindow,
    id: &str,
    stage: &str,
    status: &str,
    completed: u64,
    total: u64,
) {
    let _ = window.emit(
        "model-progress",
        Progress {
            request_id: id,
            status: status.into(),
            completed,
            total,
            stage,
        },
    );
}
#[tauri::command]
pub fn model_status(window: WebviewWindow) -> Result<Value, String> {
    access(&window, false)?;
    let s = window.state::<ChatService>();
    let root = s.runtime.root();
    Ok(
        json!({"runtimeInstalled":root.join("ollama/ollama.exe").is_file(),"runtimeBytes":1618244995u64,"installed":installed(&root),"catalog":offers()}),
    )
}
pub(super) fn installed(root: &Path) -> Vec<Value> {
    let mut installed = vec![];
    for offer in offers() {
        let (name, tag) = offer.id.split_once(':').unwrap();
        let manifest = root
            .join("models/manifests/registry.ollama.ai/library")
            .join(name)
            .join(tag);
        if let Ok(bytes) = fs::read(manifest) {
            if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
                let layers = value["layers"].as_array();
                if let Some(layers) = layers {
                    let complete = !layers.is_empty()
                        && layers.iter().all(|layer| {
                            layer["digest"]
                                .as_str()
                                .and_then(|d| d.strip_prefix("sha256:"))
                                .is_some_and(|hash| {
                                    hash.len() == 64
                                        && hash.bytes().all(|c| c.is_ascii_hexdigit())
                                        && root
                                            .join("models/blobs")
                                            .join(format!("sha256-{hash}"))
                                            .is_file()
                                })
                        });
                    if complete {
                        installed.push(json!({"id":offer.id,"bytes":layers.iter().filter_map(|v|v["size"].as_u64()).sum::<u64>()}));
                    }
                }
            }
        }
    }
    installed
}
#[tauri::command]
pub fn model_use(window: WebviewWindow, id: String) -> Result<Value, String> {
    access(&window, true)?;
    allowed(&id)?;
    let s = window.state::<ChatService>();
    if !installed(&s.runtime.root()).iter().any(|m| m["id"] == id) {
        return Err("Download this model first".into());
    }
    {
        let _lock = s.storage_lock.lock().unwrap();
        s.idle()?;
        let mut next = s.config.lock().unwrap().clone();
        let p = next
            .profiles
            .iter_mut()
            .find(|p| p.id == "local")
            .ok_or("Local provider settings missing")?;
        p.model = id;
        p.endpoint = local_runtime::ENDPOINT.into();
        next.selected = "local".into();
        storage::write(&s.root.join("models.json"), &next)?;
        *s.config.lock().unwrap() = next;
        *s.config_error.lock().unwrap() = None;
    }
    let _ = window.app_handle().emit("chat-settings-changed", ());
    Ok(s.view())
}
#[tauri::command]
pub async fn model_download(
    window: WebviewWindow,
    id: String,
    request_id: String,
) -> Result<Value, String> {
    access(&window, true)?;
    allowed(&id)?;
    let (_operation, mut cancel) = Operation::reserve(&window, request_id.clone())?;
    let s = window.state::<ChatService>();
    let execute = async {
        s.runtime.ensure(&s.client).await?;
        progress(
            &window,
            &request_id,
            "model",
            "Contacting the model registry",
            0,
            0,
        );
        let response = s
            .client
            .post(format!("{}/api/pull", local_runtime::ENDPOINT))
            .json(&json!({"model":id,"stream":true}))
            .send()
            .await
            .map_err(|_| "Cannot contact the local download service")?
            .error_for_status()
            .map_err(|_| "Model download request failed")?;
        let mut stream = response.bytes_stream();
        let mut pending = vec![];
        let mut last = Instant::now() - Duration::from_secs(1);
        let mut success = false;
        while let Some(bytes) = tokio::time::timeout(Duration::from_secs(120), stream.next())
            .await
            .map_err(|_| "Download stalled. Retry to resume.")?
        {
            pending
                .extend_from_slice(&bytes.map_err(|_| "Download interrupted. Retry to resume.")?);
            if pending.len() > 262144 {
                return Err("Invalid download progress response".into());
            }
            while let Some(end) = pending.iter().position(|b| *b == b'\n') {
                let line = pending.drain(..=end).collect::<Vec<_>>();
                let v: Value =
                    serde_json::from_slice(&line).map_err(|_| "Invalid download progress")?;
                if v.get("error").is_some() {
                    return Err("Model download failed. Check your connection and free disk space, then retry.".into());
                }
                let status = v["status"].as_str().unwrap_or("Downloading");
                if status == "success" {
                    success = true;
                }
                if last.elapsed() > Duration::from_millis(200) || success {
                    progress(
                        &window,
                        &request_id,
                        "model",
                        status,
                        v["completed"].as_u64().unwrap_or(0),
                        v["total"].as_u64().unwrap_or(0),
                    );
                    last = Instant::now();
                }
            }
        }
        if success {
            let status = model_status(window.clone())?;
            let _ = window.app_handle().emit("chat-settings-changed", ());
            Ok(status)
        } else {
            Err("Download ended before verification. Retry to resume.".into())
        }
    };
    tokio::select! {biased;_=cancel.changed()=>Err("Download cancelled. Download again to resume model layers.".into()),r=tokio::time::timeout(Duration::from_secs(7200),execute)=>r.map_err(|_|"Download exceeded two hours. Retry to resume.")?}
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_curated_local_tags_can_be_downloaded() {
        assert!(allowed("qwen3.5:4b").is_ok());
        for id in ["evil:latest", "../file", "qwen3.5:397b-cloud"] {
            assert!(allowed(id).is_err())
        }
        assert_eq!(offers().iter().filter(|m| m.recommended).count(), 1);
    }
}
