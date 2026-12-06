use super::{
    spectrum::{Spectrum, SAMPLE_RATE},
    Command, MediaKind, Policy, Service, SpectrumStatus, Transport, View, BAND_COUNT as BANDS,
};
use std::{
    mem::{size_of, ManuallyDrop},
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use windows::{
    core::{implement, Interface, Ref, HSTRING},
    Foundation::TypedEventHandler,
    Media::{
        Control::{
            GlobalSystemMediaTransportControlsSession as Session,
            GlobalSystemMediaTransportControlsSessionManager as Sessions,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback,
        },
        MediaPlaybackType,
    },
    Win32::{
        Foundation::HANDLE,
        Media::Audio::*,
        System::{
            Com::{StructuredStorage::*, BLOB},
            Variant::VT_BLOB,
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
    },
};

struct Apartment;
impl Apartment {
    fn enter() -> windows::core::Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

fn wake(sender: &SyncSender<Command>) {
    let _ = sender.try_send(Command::Wake);
}

#[derive(Clone, Copy)]
struct PlaybackRequest {
    playing: bool,
    accepted_at: Instant,
}

struct Player {
    session: Session,
    playback: Option<i64>,
    properties: Option<i64>,
    playback_request: Option<PlaybackRequest>,
}

impl Player {
    fn new(session: Session, signals: &SyncSender<Command>) -> Self {
        let sender = signals.clone();
        let playback = session
            .PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                wake(&sender);
                Ok(())
            }))
            .ok();
        let sender = signals.clone();
        let properties = session
            .MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                wake(&sender);
                Ok(())
            }))
            .ok();
        Self {
            session,
            playback,
            properties,
            playback_request: None,
        }
    }

    fn view(&mut self) -> View {
        let info = self.session.GetPlaybackInfo().ok();
        let controls = info.as_ref().and_then(|info| info.Controls().ok());
        let reported_playing = info
            .as_ref()
            .and_then(|info| info.PlaybackStatus().ok())
            .map(|status| status == Playback::Playing);
        // SMTC can echo the new state and then briefly resend its previous value.
        if self.playback_request.is_some_and(|request| {
            Some(request.playing) == reported_playing
                && request.accepted_at.elapsed() >= Duration::from_secs(2)
        }) {
            self.playback_request = None;
        }
        let playing = self
            .playback_request
            .map(|request| request.playing)
            .or(reported_playing)
            .unwrap_or(false);
        let properties = self
            .session
            .TryGetMediaPropertiesAsync()
            .and_then(|operation| operation.join())
            .ok();
        let status_kind = info
            .as_ref()
            .and_then(|item| item.PlaybackType().ok())
            .and_then(|kind| kind.Value().ok());
        let content_kind = properties
            .as_ref()
            .and_then(|item| item.PlaybackType().ok())
            .and_then(|kind| kind.Value().ok());
        let mut title = safe_text(properties.as_ref().and_then(|item| item.Title().ok()));
        if title.is_empty() {
            title = "Windows media".into();
        }
        View {
            session: true,
            title,
            artist: safe_text(properties.as_ref().and_then(|item| item.Artist().ok())),
            source: self
                .session
                .SourceAppUserModelId()
                .ok()
                .map_or_else(String::new, |source| source.to_string_lossy()),
            playing,
            kind: media_kind(content_kind, status_kind),
            can_toggle: controls.as_ref().is_some_and(|control| {
                control.IsPlayPauseToggleEnabled().unwrap_or(false)
                    || self.playback_request.is_some()
                    || if playing {
                        control.IsPauseEnabled().unwrap_or(false)
                    } else {
                        control.IsPlayEnabled().unwrap_or(false)
                    }
            }),
            can_next: controls
                .as_ref()
                .is_some_and(|control| control.IsNextEnabled().unwrap_or(false)),
            can_previous: controls
                .as_ref()
                .is_some_and(|control| control.IsPreviousEnabled().unwrap_or(false)),
            ..View::default()
        }
    }

    fn control(&mut self, command: Transport) -> Result<(), String> {
        let mut requested_playing = None;
        let operation = match command {
            Transport::Toggle => {
                let info = self.session.GetPlaybackInfo().ok();
                let controls = info.as_ref().and_then(|info| info.Controls().ok());
                let reported_playing =
                    info.and_then(|info| info.PlaybackStatus().ok()) == Some(Playback::Playing);
                let playing = self
                    .playback_request
                    .map_or(reported_playing, |request| request.playing);
                requested_playing = Some(!playing);
                match controls {
                    Some(control)
                        if playing
                            && (self.playback_request.is_some()
                                || control.IsPauseEnabled().unwrap_or(false)) =>
                    {
                        self.session.TryPauseAsync()
                    }
                    Some(control)
                        if !playing
                            && (self.playback_request.is_some()
                                || control.IsPlayEnabled().unwrap_or(false)) =>
                    {
                        self.session.TryPlayAsync()
                    }
                    _ => self.session.TryTogglePlayPauseAsync(),
                }
            }
            Transport::Next => self.session.TrySkipNextAsync(),
            Transport::Previous => self.session.TrySkipPreviousAsync(),
        };
        if operation
            .and_then(|operation| operation.join())
            .unwrap_or(false)
        {
            // Some players handle the command before Windows updates PlaybackStatus.
            // Keep the accepted playback state until this session reports it.
            if let Some(playing) = requested_playing {
                self.playback_request = Some(PlaybackRequest {
                    playing,
                    accepted_at: Instant::now(),
                });
            }
            Ok(())
        } else {
            Err("The current media session did not accept this control".into())
        }
    }
}

fn media_kind(content: Option<MediaPlaybackType>, status: Option<MediaPlaybackType>) -> MediaKind {
    let reported = [content, status];
    if reported.contains(&Some(MediaPlaybackType::Video)) {
        MediaKind::Video
    } else if reported.contains(&Some(MediaPlaybackType::Music)) {
        MediaKind::Music
    } else {
        MediaKind::Unknown
    }
}

fn safe_text(value: Option<HSTRING>) -> String {
    value.map_or_else(String::new, |value| {
        value
            .to_string_lossy()
            .chars()
            .filter(|ch| !ch.is_control())
            .take(160)
            .collect()
    })
}

impl Drop for Player {
    fn drop(&mut self) {
        if let Some(token) = self.playback {
            let _ = self.session.RemovePlaybackInfoChanged(token);
        }
        if let Some(token) = self.properties {
            let _ = self.session.RemoveMediaPropertiesChanged(token);
        }
    }
}

struct Monitor {
    manager: Sessions,
    player: Option<Player>,
    current_event: Option<i64>,
    sessions_event: Option<i64>,
}

impl Monitor {
    fn new(signals: &SyncSender<Command>) -> windows::core::Result<Self> {
        let manager = Sessions::RequestAsync()?.join()?;
        let sender = signals.clone();
        let current_event = manager
            .CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
                let _ = sender.try_send(Command::CurrentSessionChanged);
                Ok(())
            }))
            .ok();
        let sender = signals.clone();
        let sessions_event = manager
            .SessionsChanged(&TypedEventHandler::new(move |_, _| {
                let _ = sender.try_send(Command::CurrentSessionChanged);
                Ok(())
            }))
            .ok();
        Ok(Self {
            manager,
            player: None,
            current_event,
            sessions_event,
        })
    }

    fn refresh(&mut self, signals: &SyncSender<Command>, previous: &View) -> bool {
        let current = self.manager.GetCurrentSession().ok();
        if self.player.as_ref().map(|player| &player.session) == current.as_ref() {
            return false;
        }
        let mut next = current.map(|session| Player::new(session, signals));
        if let (Some(current), Some(next)) = (&self.player, &mut next) {
            if let Some(request) = current.playback_request {
                let same_source = current.session.SourceAppUserModelId().is_ok_and(|source| {
                    !source.is_empty()
                        && next.session.SourceAppUserModelId().ok().as_ref() == Some(&source)
                });
                if same_source {
                    let actual = next.view();
                    if actual.title == previous.title && actual.artist == previous.artist {
                        next.playback_request = Some(request);
                    }
                }
            }
        }
        self.player = next;
        true
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        if let Some(token) = self.current_event {
            let _ = self.manager.RemoveCurrentSessionChanged(token);
        }
        if let Some(token) = self.sessions_event {
            let _ = self.manager.RemoveSessionsChanged(token);
        }
    }
}

struct MtaAudioClient(IAudioClient);

// WASAPI completes activation on an MTA thread, and the only receiver runs in
// that same COM apartment. The client is then used exclusively by the receiver.
// IAudioClient does not register a proxy for crossing into another apartment.
unsafe impl Send for MtaAudioClient {}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Activation(SyncSender<windows::core::Result<MtaAudioClient>>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Activation_Impl {
    fn ActivateCompleted(
        &self,
        operation: Ref<IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        let result = (|| {
            let mut status = windows::core::HRESULT(0);
            let mut value = None;
            unsafe { operation.ok()?.GetActivateResult(&mut status, &mut value) }?;
            status.ok()?;
            let client: IAudioClient = value
                .ok_or_else(|| {
                    windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL)
                })?
                .cast()?;
            Ok(MtaAudioClient(client))
        })();
        let _ = self.0.try_send(result);
        Ok(())
    }
}

struct Event(windows_sys::Win32::Foundation::HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

struct Loopback {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    _packet_ready: Event,
    spectrum: Spectrum,
    last: [f32; BANDS],
}

impl Loopback {
    fn open() -> windows::core::Result<Self> {
        let mut activation = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: std::process::id(),
                    ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
                },
            },
        };
        // The activation call borrows this stack buffer. A normal PROPVARIANT
        // destructor would pass the buffer to PropVariantClear as owned memory.
        let property = ManuallyDrop::new(PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_BLOB,
                    Anonymous: PROPVARIANT_0_0_0 {
                        blob: BLOB {
                            cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                            pBlobData: (&mut activation as *mut AUDIOCLIENT_ACTIVATION_PARAMS)
                                .cast(),
                        },
                    },
                    ..Default::default()
                }),
            },
        });
        let (tx, rx) = mpsc::sync_channel(1);
        let handler: IActivateAudioInterfaceCompletionHandler = Activation(tx).into();
        let _operation = unsafe {
            ActivateAudioInterfaceAsync(
                VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
                &IAudioClient::IID,
                Some(&*property),
                &handler,
            )
        }?;
        let MtaAudioClient(client) = rx.recv_timeout(Duration::from_secs(2)).map_err(|_| {
            windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL)
        })??;
        let format = WAVEFORMATEX {
            wFormatTag: 1, // Stereo PCM16, converted by the shared engine.
            nChannels: 2,
            nSamplesPerSec: SAMPLE_RATE as u32,
            nAvgBytesPerSec: (SAMPLE_RATE * 4) as u32,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK
                    | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                    | AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
                0,
                0,
                &format,
                None,
            )
        }?;
        let capture: IAudioCaptureClient = unsafe { client.GetService() }?;
        let ready = unsafe {
            windows_sys::Win32::System::Threading::CreateEventW(
                std::ptr::null(),
                0,
                0,
                std::ptr::null(),
            )
        };
        if ready.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        let ready = Event(ready);
        unsafe {
            client.SetEventHandle(HANDLE(ready.0))?;
            client.Start()?
        };
        Ok(Self {
            client,
            capture,
            _packet_ready: ready,
            spectrum: Spectrum::new(),
            last: [0.0; BANDS],
        })
    }

    fn update(&mut self) -> windows::core::Result<Option<[f32; BANDS]>> {
        let mut fresh = false;
        for _ in 0..32 {
            if unsafe { self.capture.GetNextPacketSize()? } == 0 {
                break;
            }
            let mut data = std::ptr::null_mut();
            let mut frames = 0;
            let mut flags = 0;
            unsafe {
                self.capture
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
            }?;
            fresh |= frames > 0;
            if data.is_null() || flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                for _ in 0..frames.min(1024) {
                    self.spectrum.push(0.0);
                }
            } else {
                let stereo =
                    unsafe { std::slice::from_raw_parts(data.cast::<i16>(), frames as usize * 2) };
                // Only the last FFT window of a packet is needed.
                for &[left, right] in stereo
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .skip(frames.saturating_sub(1024) as usize)
                {
                    self.spectrum
                        .push((f32::from(left) + f32::from(right)) / 65536.0);
                }
            }
            unsafe { self.capture.ReleaseBuffer(frames) }?;
        }
        let next = self.spectrum.frame(fresh);
        if next == self.last {
            return Ok(None);
        }
        self.last = next;
        Ok(Some(next))
    }

    fn has_signal(&self) -> bool {
        self.last.iter().any(|&level| level > 0.0)
    }

    fn interval(&self, policy: Policy) -> Duration {
        let fps = if self.has_signal() { policy.fps } else { 8 };
        Duration::from_millis(1000 / fps)
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        let _ = unsafe { self.client.Stop() };
    }
}

pub(super) fn run(app: AppHandle, signals: SyncSender<Command>, commands: Receiver<Command>) {
    let service = app.state::<Service>();
    let Ok(_apartment) = Apartment::enter() else {
        service.publish(
            &app,
            View {
                unavailable: true,
                ..View::default()
            },
        );
        return;
    };
    let mut input = Some(Command::Wake);
    let mut monitor = None::<Monitor>;
    let mut capture = None::<Loopback>;
    let mut view = View::default();
    let mut capture_failed = false;
    while !service.stopping.load(Ordering::Acquire) {
        let policy = service.policy();
        if !policy.active {
            monitor = None;
            capture = None;
            capture_failed = false;
            view = View::default();
            if let Some(Command::Transport(_, _, reply)) = input {
                let _ = reply.send(Err("Media controls are paused".into()));
            }
        } else if let Some(command) = input {
            let opening = monitor.is_none();
            if opening {
                monitor = Monitor::new(&signals).ok();
            }
            if let Some(monitor) = &mut monitor {
                // A new Windows wrapper does not necessarily mean a new session.
                // Keep one subscription until Windows signals a session change.
                if (opening || matches!(command, Command::CurrentSessionChanged))
                    && monitor.refresh(&signals, &view)
                {
                    capture_failed = false;
                }
                if let Command::Transport(action, expected, reply) = command {
                    let result = if service.policy().active {
                        let current = expected
                            .as_ref()
                            .and_then(|_| monitor.manager.GetCurrentSession().ok());
                        monitor
                            .player
                            .as_mut()
                            .ok_or_else(|| "No active Windows media session".to_owned())
                            .and_then(|player| {
                                if let Some(expected) = expected {
                                    if current.as_ref() != Some(&player.session) {
                                        return Err("The current media has changed".into());
                                    }
                                    let actual = player.view();
                                    if !actual.can_toggle
                                        || actual.source != expected.source
                                        || actual.title != expected.title
                                        || actual.artist != expected.artist
                                        || actual.playing != expected.playing
                                    {
                                        return Err("The current media has changed".into());
                                    }
                                }
                                player.control(action)
                            })
                    } else {
                        Err("Media controls are paused".into())
                    };
                    let _ = reply.send(result);
                }
                view = monitor
                    .player
                    .as_mut()
                    .map_or_else(View::default, Player::view);
            } else {
                if let Command::Transport(_, _, reply) = command {
                    let _ = reply.send(Err("Windows media controls are unavailable".into()));
                }
                view = View {
                    unavailable: true,
                    ..View::default()
                };
            }
            // Playback metadata is optional. VLC and other desktop players can
            // render sound without registering a media transport session.
            if !policy.spectrum {
                capture = None;
                capture_failed = false;
            } else if capture.is_none() && !capture_failed {
                capture = Loopback::open().ok();
                capture_failed = capture.is_none();
            }
            view.spectrum = if capture.as_ref().is_some_and(Loopback::has_signal) {
                SpectrumStatus::Live
            } else if capture_failed {
                SpectrumStatus::Unavailable
            } else {
                SpectrumStatus::Idle
            };
            service.publish(&app, view.clone());
        } else if let Some(audio) = capture.as_mut() {
            match audio.update() {
                Ok(Some(levels)) if service.policy() == policy => {
                    *service.levels.lock().unwrap() = levels;
                    let status = if audio.has_signal() {
                        SpectrumStatus::Live
                    } else {
                        SpectrumStatus::Idle
                    };
                    if view.spectrum != status {
                        view.spectrum = status;
                        service.publish(&app, view.clone());
                    }
                    let _ = app.emit_to(policy.owner, "buzu-spectrum", levels);
                }
                Ok(_) => {}
                Err(_) => {
                    capture = None;
                    capture_failed = true;
                    view.spectrum = SpectrumStatus::Unavailable;
                    service.publish(&app, view.clone());
                }
            }
        }
        input = if let Some(capture) = &capture {
            match commands.recv_timeout(capture.interval(policy)) {
                Ok(command) => Some(command),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match commands.recv() {
                Ok(command) => Some(command),
                Err(_) => break,
            }
        };
    }
}

#[cfg(test)]
mod tests {
    use super::{media_kind, Apartment, Loopback, MediaKind, MediaPlaybackType};

    #[test]
    fn recognizes_video_from_either_windows_media_type_field() {
        let video = Some(MediaPlaybackType::Video);
        let music = Some(MediaPlaybackType::Music);
        assert!(matches!(media_kind(video, music), MediaKind::Video));
        assert!(matches!(media_kind(None, video), MediaKind::Video));
        assert!(matches!(media_kind(music, None), MediaKind::Music));
        assert!(matches!(media_kind(None, None), MediaKind::Unknown));
    }

    #[test]
    #[ignore = "requires a Windows session with WASAPI process loopback"]
    fn windows_loopback_smoke() {
        let _apartment = Apartment::enter().unwrap();
        let mut capture = Loopback::open().unwrap();
        capture.update().unwrap();
        drop(capture);
        drop(Loopback::open().unwrap());
    }
}
