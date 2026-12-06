use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::AppHandle;
use tokio::sync::watch;

pub(crate) const TOOL: &str = "desktop_action";
pub(crate) const INSTRUCTIONS: &str = " Use desktop_action for direct Windows requests in any language, including audio and playback controls. Copy the latest user's exact opening command words into request_excerpt without translating or rephrasing them. A target is required only for a named window or a laser message. How-to questions, translations, quotes and examples are conversation.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Operation {
    Screenshot,
    ScreenshotAll,
    SnipRegion,
    CloseWindow,
    MinimizeWindow,
    MaximizeWindow,
    RestoreWindow,
    FocusWindow,
    ListWindows,
    ShowDesktop,
    VolumeUp,
    VolumeDown,
    MuteToggle,
    MediaToggle,
    MediaNext,
    MediaPrevious,
    OpenDownloads,
    OpenDocuments,
    OpenScreenshots,
    LaserMessage,
}

impl Operation {
    const ALL: [Self; 20] = [
        Self::Screenshot,
        Self::ScreenshotAll,
        Self::SnipRegion,
        Self::CloseWindow,
        Self::MinimizeWindow,
        Self::MaximizeWindow,
        Self::RestoreWindow,
        Self::FocusWindow,
        Self::ListWindows,
        Self::ShowDesktop,
        Self::VolumeUp,
        Self::VolumeDown,
        Self::MuteToggle,
        Self::MediaToggle,
        Self::MediaNext,
        Self::MediaPrevious,
        Self::OpenDownloads,
        Self::OpenDocuments,
        Self::OpenScreenshots,
        Self::LaserMessage,
    ];

    fn needs_target(self) -> bool {
        matches!(
            self,
            Self::CloseWindow
                | Self::MinimizeWindow
                | Self::MaximizeWindow
                | Self::RestoreWindow
                | Self::FocusWindow
                | Self::LaserMessage
        )
    }
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub(crate) operation: Operation,
    #[serde(default)]
    pub(crate) request_excerpt: String,
    target: Option<String>,
}

impl Request {
    pub(crate) fn parse(input: &str) -> Result<Self, String> {
        let mut request: Self = serde_json::from_str(input)
            .map_err(|_| "The model returned an invalid desktop action")?;
        request.request_excerpt = request.request_excerpt.trim().to_owned();
        request.target = request
            .target
            .take()
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty());
        if (!matches!(request.operation, Operation::ListWindows)
            && request.request_excerpt.chars().count() < 3)
            || request.request_excerpt.len() > 360
            || request.request_excerpt.chars().any(char::is_control)
            || (!matches!(request.operation, Operation::LaserMessage)
                && request.operation.needs_target() != request.target.is_some())
            || request.target.as_ref().is_some_and(|text| {
                text.chars().count() > 120 || text.chars().any(char::is_control)
            })
        {
            return Err("The desktop action needs a clear request and valid target".into());
        }
        Ok(request)
    }

    pub(crate) fn target(&self) -> &str {
        self.target.as_deref().unwrap_or_default()
    }
}

pub(crate) fn definition() -> Value {
    json!({"type":"function","function":{
        "name":TOOL,
        "description":"Perform one requested Windows action. screenshot captures the current monitor, screenshot_all captures all displays, snip_region selects a region. list_windows shows open windows. volume_up makes sound louder (صوت أعلى); volume_down makes sound quieter (وطّي الصوت); mute_toggle flips mute. media_toggle pauses or resumes the current music (إيقاف مؤقت أو استئناف); media_next skips one track; media_previous goes back one track. open_downloads opens Downloads, open_documents opens Documents, open_screenshots opens Buzu's screenshot folder. laser_message shows target as temporary screen text.",
        "parameters":{"type":"object","properties":{
            "operation":{"type":"string","enum":Operation::ALL},
            "target":{"type":"string","description":"Name of the window for a window command, or the literal message text for laser_message. Use an empty string for other operations."},
            "request_excerpt":{"type":"string","description":"Exact command words from the start of the latest user message, in its language."}
        },"required":["operation","request_excerpt","target"],"additionalProperties":false}
    }})
}

pub(crate) fn allowed(app: &AppHandle, revision: u64, cancel: &watch::Receiver<bool>) -> bool {
    if *cancel.borrow() || crate::computer::desktop_action_revision(app) != Some(revision) {
        return false;
    }
    let state = crate::snapshot(app);
    state.visible && !state.suspended && !state.paused && !state.settings.companion.privacy
}

pub(crate) async fn run(
    app: &AppHandle,
    request: Request,
    revision: u64,
    cancel: watch::Receiver<bool>,
    arabic: bool,
    latest_text: &str,
) -> Result<String, String> {
    if !allowed(app, revision, &cancel) {
        return Err("Desktop action was cancelled or disabled".into());
    }
    if matches!(request.operation, Operation::LaserMessage) {
        let requested = latest_text.split_once([':', '：']).map(|(_, text)| {
            text.trim()
                .trim_matches(['"', '\'', '«', '»', '“', '”', '‘', '’'])
        });
        let message = requested
            .filter(|text| {
                !text.is_empty()
                    && text.chars().count() <= 120
                    && !text.chars().any(char::is_control)
                    && (request.target().is_empty()
                        || (crate::chat::excerpt_matches(text, request.target())
                            && crate::chat::excerpt_matches(request.target(), text)))
            })
            .unwrap_or_else(|| request.target());
        if message.is_empty() {
            return Err("Specify the message to display".into());
        }
        let shown = crate::screen_message::show(
            app,
            message,
            crate::screen_message::Style::Laser,
            true,
            || allowed(app, revision, &cancel),
        )
        .await?;
        if !shown {
            return Err("Desktop message was cancelled".into());
        }
        return Ok(if arabic {
            "عرضت الرسالة على الشاشة."
        } else {
            "I displayed the message on screen."
        }
        .into());
    }
    #[cfg(windows)]
    {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            crate::windows_tools::run(&app, &request, revision, &cancel, arabic)
        })
        .await
        .map_err(|_| "Windows could not complete the action".to_owned())?
    }
    #[cfg(not(windows))]
    Err("Desktop actions require Windows".into())
}

pub(crate) fn clear_message(app: &AppHandle) {
    crate::screen_message::clear(app, Some("message"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_targets_are_typed_and_bounded() {
        assert_eq!(
            definition()["function"]["parameters"]["properties"]["operation"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            20
        );
        for bad in [
            r#"{"operation":"run_shell","request_excerpt":"run shell"}"#,
            r#"{"operation":"close_window","request_excerpt":"close it"}"#,
            r#"{"operation":"screenshot","target":"ignored","request_excerpt":"take a screenshot"}"#,
            r#"{"operation":"laser_message","target":"a\nb","request_excerpt":"show the message"}"#,
            r#"{"operation":"volume_up","request_excerpt":"raise volume","steps":30}"#,
        ] {
            assert!(Request::parse(bad).is_err(), "{bad}");
        }
        let close = Request::parse(
            r#"{"operation":"close_window","target":"Notepad","request_excerpt":"close Notepad"}"#,
        )
        .unwrap();
        assert_eq!(close.operation, Operation::CloseWindow);
        assert_eq!(close.target(), "Notepad");
    }
}
