use super::{access, policy, storage, Active, ChatService};
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tokio::sync::watch;
pub struct Operation {
    app: AppHandle,
    id: String,
}
impl Operation {
    pub fn reserve(
        window: &WebviewWindow,
        id: String,
    ) -> Result<(Self, watch::Receiver<bool>), String> {
        Self::reserve_for(window.app_handle(), window.label(), id)
    }
    pub(super) fn reserve_for(
        app: &AppHandle,
        owner: &str,
        id: String,
    ) -> Result<(Self, watch::Receiver<bool>), String> {
        storage::valid_id(&id)?;
        let s = app.state::<ChatService>();
        let _lock = s.storage_lock.lock().unwrap();
        s.idle()?;
        let (tx, rx) = watch::channel(false);
        *s.active.lock().unwrap() = Some(Active {
            id: id.clone(),
            owner: owner.into(),
            cancel: tx,
            conversation: None,
        });
        if let Some(task) = s.idle_task.lock().unwrap().take() {
            task.abort()
        }
        Ok((
            Self {
                app: app.clone(),
                id,
            },
            rx,
        ))
    }
}
impl Drop for Operation {
    fn drop(&mut self) {
        let s = self.app.state::<ChatService>();
        {
            let _lock = s.storage_lock.lock().unwrap();
            let mut active = s.active.lock().unwrap();
            if active.as_ref().is_some_and(|a| a.id == self.id) {
                *active = None;
            }
        }
        schedule_idle(self.app.clone());
        schedule_cleanup(self.app.clone());
    }
}
pub fn schedule_idle(app: AppHandle) {
    let s = app.state::<ChatService>();
    if let Some(task) = s.idle_task.lock().unwrap().take() {
        task.abort()
    }
    if s.active.lock().unwrap().is_some() {
        return;
    }
    let seconds = s.policy.lock().unwrap().runtime_idle_seconds;
    let handle = app.clone();
    *s.idle_task.lock().unwrap() = Some(tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(seconds)).await;
        let s = handle.state::<ChatService>();
        let _lock = s.storage_lock.lock().unwrap();
        if s.active.lock().unwrap().is_none() {
            s.runtime.shutdown();
        }
    }));
}
pub fn cleanup(app: &AppHandle) -> Result<usize, String> {
    let s = app.state::<ChatService>();
    let _lock = s.storage_lock.lock().unwrap();
    if s.policy_error.lock().unwrap().is_some() {
        return Ok(0);
    }
    let active = s
        .active
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|a| a.conversation.clone());
    let p = s.policy.lock().unwrap().clone();
    let count = policy::purge(&s.root, &p, storage::now(), active.as_deref())?;
    if count > 0 {
        let _ = app.emit("chat-history-changed", ());
    }
    Ok(count)
}
pub fn schedule_cleanup(app: AppHandle) {
    let s = app.state::<ChatService>();
    if let Some(task) = s.cleanup_task.lock().unwrap().take() {
        task.abort()
    }
    if s.policy_error.lock().unwrap().is_some() {
        return;
    }
    let deadline = {
        let _lock = s.storage_lock.lock().unwrap();
        let p = s.policy.lock().unwrap().clone();
        let active = s
            .active
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|a| a.conversation.clone());
        storage::list(&s.root).ok().and_then(|list| {
            list.into_iter()
                .filter(|c| Some(c.id.as_str()) != active.as_deref())
                .map(|c| policy::expiry(c.updated, policy::days_for(&c.kind, p.retention_days)))
                .min()
        })
    };
    if let Some(deadline) = deadline {
        let delay = deadline
            .saturating_sub(storage::now())
            .clamp(60_000, policy::DAY_MS);
        let handle = app.clone();
        *s.cleanup_task.lock().unwrap() = Some(tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(delay)).await;
            if let Err(e) = cleanup(&handle) {
                let _ = handle.emit("chat-cleanup-error", e);
            }
            schedule_cleanup(handle);
        }));
    }
}
pub fn start(app: AppHandle) {
    if let Err(e) = cleanup(&app) {
        let _ = app.emit("chat-cleanup-error", e);
    }
    schedule_cleanup(app);
}
#[tauri::command]
pub fn chat_policy(window: WebviewWindow) -> Result<Value, String> {
    access(&window, false)?;
    let s = window.state::<ChatService>();
    let p = s.policy.lock().unwrap().clone();
    Ok(
        json!({"retentionDays":p.retention_days,"runtimeIdleSeconds":p.runtime_idle_seconds,"error":*s.policy_error.lock().unwrap()}),
    )
}
#[tauri::command]
pub fn chat_policy_preview(window: WebviewWindow, retention_days: u16) -> Result<usize, String> {
    access(&window, false)?;
    let s = window.state::<ChatService>();
    let _lock = s.storage_lock.lock().unwrap();
    let mut p = s.policy.lock().unwrap().clone();
    p.retention_days = retention_days;
    p.validate()?;
    let active = s
        .active
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|a| a.conversation.clone());
    Ok(policy::candidates(&s.root, &p, storage::now(), active.as_deref())?.len())
}
#[tauri::command]
pub fn chat_policy_set(
    window: WebviewWindow,
    retention_days: Option<u16>,
    runtime_idle_seconds: Option<u64>,
    confirm_deletion: bool,
) -> Result<Value, String> {
    access(&window, false)?;
    let s = window.state::<ChatService>();
    {
        let _lock = s.storage_lock.lock().unwrap();
        if s.policy_error.lock().unwrap().is_some() && retention_days.is_none() {
            return Err(
                "Repair Chat history settings in Privacy & Data before changing local AI sleep."
                    .into(),
            );
        }
        let mut p = s.policy.lock().unwrap().clone();
        if let Some(days) = retention_days {
            p.retention_days = days
        }
        if let Some(seconds) = runtime_idle_seconds {
            p.runtime_idle_seconds = seconds
        }
        p.validate()?;
        let active = s
            .active
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|a| a.conversation.clone());
        if retention_days.is_some()
            && !confirm_deletion
            && !policy::candidates(&s.root, &p, storage::now(), active.as_deref())?.is_empty()
        {
            return Err(
                "RETENTION_CONFIRMATION_REQUIRED: review the expired chat count before applying"
                    .into(),
            );
        }
        storage::write(&s.root.join("policy.json"), &p)?;
        *s.policy.lock().unwrap() = p;
        *s.policy_error.lock().unwrap() = None;
    }
    let app = window.app_handle();
    cleanup(app)?;
    schedule_cleanup(app.clone());
    schedule_idle(app.clone());
    let _ = app.emit("chat-policy-changed", ());
    chat_policy(window)
}
