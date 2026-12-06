//! Local wall-clock announcements, independent of the model and heartbeat.
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tauri::{AppHandle, Manager};

use super::{allows_attention, Service};
use crate::screen_message::{self, ClockStyle, Style};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct QuietHours {
    pub(super) start: u16,
    pub(super) end: u16,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Preferences {
    pub(super) enabled: bool,
    pub(super) sound: bool,
    face: ClockStyle,
    quiet_hours: Option<QuietHours>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            sound: true,
            face: ClockStyle::default(),
            quiet_hours: None,
        }
    }
}

impl Preferences {
    pub(super) fn validate(self) -> Result<(), String> {
        if self
            .quiet_hours
            .is_some_and(|hours| hours.start > 23 || hours.end > 23 || hours.start == hours.end)
        {
            return Err("Choose different quiet hours between 0 and 23".into());
        }
        Ok(())
    }

    fn quiet_at(self, hour: u16) -> bool {
        self.quiet_hours.is_some_and(|hours| {
            if hours.start < hours.end {
                (hours.start..hours.end).contains(&hour)
            } else {
                hour >= hours.start || hour < hours.end
            }
        })
    }
}

#[derive(Clone, Copy)]
struct WallClock {
    // Date and local hour. This also deduplicates a repeated hour at the DST boundary.
    key: [u16; 4],
    offset_ms: u32,
}

impl WallClock {
    fn until_next_hour(self) -> Duration {
        Duration::from_millis(u64::from(3_600_000 - self.offset_ms))
    }

    fn reached(self, next: Self) -> bool {
        self.key != next.key && next.offset_ms < 2_500
    }

    fn hour(self) -> u16 {
        self.key[3]
    }
}

fn local_time() -> Option<WallClock> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
        let mut time = SYSTEMTIME::default();
        unsafe { GetLocalTime(&mut time) };
        Some(WallClock {
            key: [time.wYear, time.wMonth, time.wDay, time.wHour],
            offset_ms: u32::from(time.wMinute) * 60_000
                + u32::from(time.wSecond.min(59)) * 1000
                + u32::from(time.wMilliseconds),
        })
    }
    #[cfg(not(windows))]
    None
}

fn may_announce(app: &AppHandle, hour: u16, preview: bool) -> bool {
    let service = app.state::<Service>();
    let gate = *service.gate.borrow();
    if preview {
        return gate.background_allowed;
    }
    let store = service.store.lock().unwrap();
    let now = super::now();
    store.clock.enabled
        && !store.clock.quiet_at(hour)
        && allows_attention(gate, &store.preferences)
        && !store
            .reminders
            .iter()
            .any(|reminder| reminder.focus && reminder.due_at > now)
}

async fn announce(
    app: &AppHandle,
    hour: u16,
    face: ClockStyle,
    preview: bool,
    sound: bool,
) -> Result<bool, String> {
    let shown = screen_message::show(
        app,
        if preview { "Preview" } else { "On the hour" },
        Style::Clock {
            hour,
            face,
            preview,
        },
        preview,
        || may_announce(app, hour, preview),
    )
    .await?;
    if shown && sound {
        let app = app.clone();
        let playback = tauri::async_runtime::spawn_blocking(move || {
            let snapshot = crate::snapshot(&app);
            let service = app.state::<Service>();
            let sound_enabled = preview || service.store.lock().unwrap().clock.sound;
            if sound_enabled
                && !snapshot.settings.muted
                && snapshot.settings.island.volume > 0
                && app.state::<crate::speech::Service>().idle().is_ok()
                && may_announce(&app, hour, preview)
            {
                sound::play(snapshot.settings.island.volume)
            } else {
                true
            }
        });
        if preview && !playback.await.map_err(|_| "Clock preview audio stopped")? {
            return Err("Windows could not play the clock sound".into());
        }
    }
    Ok(shown)
}

pub(super) async fn preview(app: &AppHandle, face: ClockStyle, sound: bool) -> Result<(), String> {
    if announce(app, 12, face, true, sound).await? {
        Ok(())
    } else {
        Err("Show and resume Buzu to preview the clock".into())
    }
}

pub(super) fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let service = app.state::<Service>();
        if service.load_error.is_some() {
            return;
        }
        let mut gate = service.gate.subscribe();
        let mut announced = Vec::with_capacity(25);
        loop {
            let scope = *gate.borrow_and_update();
            let active = scope.background_allowed && service.store.lock().unwrap().clock.enabled;
            let sample = active.then(local_time).flatten();
            tokio::select! {
                biased;
                _ = gate.changed() => continue,
                _ = service.clock_wake.notified() => continue,
                _ = async {
                    if let Some(sample) = sample {
                        tokio::time::sleep(sample.until_next_hour()).await;
                    } else {
                        std::future::pending::<()>().await;
                    }
                } => {}
            }
            let Some(time) = local_time() else { continue };
            if !sample.is_some_and(|before| before.reached(time)) || announced.contains(&time.key) {
                continue;
            }
            announced.retain(|key: &[u16; 4]| key[..3] == time.key[..3]);
            announced.push(time.key);
            let preferences = service.store.lock().unwrap().clock;
            let _ = announce(
                &app,
                time.hour(),
                preferences.face,
                false,
                preferences.sound,
            )
            .await;
        }
    });
}

pub(super) use sound::stop as stop_sound;

#[cfg(windows)]
mod sound {
    use std::{
        ptr::null,
        sync::atomic::{AtomicBool, Ordering},
    };
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};

    static PLAYING: AtomicBool = AtomicBool::new(false);

    pub(super) fn play(volume: u32) -> bool {
        if PLAYING.swap(true, Ordering::AcqRel) {
            return true;
        }
        // PlaySound reads the in-memory WAV synchronously. Keep its storage alive
        // for the entire call and never change system-wide volume.
        let samples = tick_tock(volume);
        let played = unsafe {
            PlaySoundW(
                samples.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_SYNC | SND_MEMORY | SND_NODEFAULT,
            )
        } != 0;
        PLAYING.store(false, Ordering::Release);
        played
    }

    pub(in super::super) fn stop() {
        if PLAYING.load(Ordering::Acquire) {
            unsafe { PlaySoundW(null(), std::ptr::null_mut(), SND_SYNC) };
        }
    }

    pub(super) fn tick_tock(volume: u32) -> Vec<i16> {
        const RATE: u32 = 24_000;
        const NOTES: [(u32, f32); 4] = [(0, 920.0), (180, 570.0), (390, 920.0), (570, 570.0)];
        const LENGTH: u32 = 680 * RATE / 1000;
        let gain = volume.min(100) as f32 / 100.0 * 0.18;
        let mut wave = Vec::with_capacity(22 + LENGTH as usize);
        let mut header = Vec::with_capacity(44);
        header.extend(b"RIFF");
        header.extend((36 + LENGTH * 2).to_le_bytes());
        header.extend(b"WAVEfmt ");
        header.extend(16u32.to_le_bytes());
        header.extend(1u16.to_le_bytes()); // PCM
        header.extend(1u16.to_le_bytes()); // Mono
        header.extend(RATE.to_le_bytes());
        header.extend((RATE * 2).to_le_bytes());
        header.extend(2u16.to_le_bytes());
        header.extend(16u16.to_le_bytes());
        header.extend(b"data");
        header.extend((LENGTH * 2).to_le_bytes());
        wave.extend(
            header
                .as_chunks::<2>()
                .0
                .iter()
                .map(|bytes| i16::from_le_bytes(*bytes)),
        );
        wave.resize(22 + LENGTH as usize, 0);
        for (start, frequency) in NOTES {
            let start = (start * RATE / 1000) as usize;
            for i in 0..(RATE / 11) as usize {
                let t = i as f32 / RATE as f32;
                let attack_and_decay = (t * 900.0).min(1.0) * (-68.0 * t).exp();
                let phase = t * frequency * std::f32::consts::TAU;
                let tone = phase.sin() * 0.76 + (phase * 2.17).sin() * 0.24;
                wave[22 + start + i] = (i16::MAX as f32 * gain * attack_and_decay * tone) as i16;
            }
        }
        wave
    }
}

#[cfg(not(windows))]
mod sound {
    pub(super) fn play(_: u32) -> bool {
        false
    }
    pub(in super::super) fn stop() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_the_next_whole_hour_and_rejects_stale_deadlines() {
        let before = WallClock {
            key: [2026, 11, 22, 9],
            offset_ms: 3_599_250,
        };
        assert_eq!(before.until_next_hour(), Duration::from_millis(750));
        assert!(before.reached(WallClock {
            key: [2026, 11, 22, 10],
            offset_ms: 120
        }));
        assert!(!before.reached(WallClock {
            key: [2026, 11, 22, 10],
            offset_ms: 62_000
        }));
        assert!(!before.reached(WallClock {
            key: before.key,
            offset_ms: 0
        }));
    }

    #[test]
    fn quiet_hours_can_wrap_midnight() {
        let settings = Preferences {
            quiet_hours: Some(QuietHours { start: 22, end: 8 }),
            ..Default::default()
        };
        assert!(settings.validate().is_ok());
        assert!(settings.quiet_at(23) && settings.quiet_at(0) && settings.quiet_at(7));
        assert!(!settings.quiet_at(8) && !settings.quiet_at(21));
    }

    #[cfg(windows)]
    #[test]
    fn ticks_are_bounded_and_respect_volume() {
        let silent = sound::tick_tock(0);
        let audible = sound::tick_tock(100);
        assert!(silent[22..].iter().all(|sample| *sample == 0));
        assert_eq!(silent.len(), audible.len());
        let peak = audible[22..]
            .iter()
            .map(|&sample| sample.abs())
            .max()
            .unwrap();
        assert!((1500..6000).contains(&peak));
        for offset_ms in [0, 180, 390, 570] {
            let start = 22 + offset_ms * 24;
            assert!(audible[start..start + 240]
                .iter()
                .any(|sample| sample.abs() > 500));
        }
    }
}
