//! Island Home widgets: weather from Open-Meteo for a city the user typed,
//! CPU/RAM sampled only on request, and one persisted countdown.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

const GEOCODING: &str = "https://geocoding-api.open-meteo.com/v1/search";
const FORECAST: &str = "https://api.open-meteo.com/v1/forecast";
const WEATHER_FRESH_MS: u64 = 30 * 60_000;
const MAX_RESPONSE: usize = 64 * 1024;
const MAX_FILE: u64 = 8 * 1024;
const MAX_LABEL: usize = 40;
/// A countdown may be up to a year away.
const MAX_COUNTDOWN_MS: u64 = 366 * 24 * 3_600_000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn one_line(text: &str, limit: usize) -> Option<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    (text.chars().count() <= limit && !text.chars().any(char::is_control)).then_some(text)
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Location {
    pub name: String,
    /// Region and country, for telling same-named cities apart.
    pub detail: String,
    pub latitude: f64,
    pub longitude: f64,
}
impl Location {
    fn validated(self) -> Result<Self, String> {
        let name = one_line(&self.name, 80).filter(|n| !n.is_empty());
        let detail = one_line(&self.detail, 120);
        match (name, detail) {
            (Some(name), Some(detail))
                if (-90.0..=90.0).contains(&self.latitude)
                    && (-180.0..=180.0).contains(&self.longitude) =>
            {
                Ok(Self {
                    name,
                    detail,
                    ..self
                })
            }
            _ => Err("Choose a city from the search results".into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Countdown {
    pub label: String,
    pub target_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Store {
    location: Option<Location>,
    countdown: Option<Countdown>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Weather {
    pub location: String,
    /// Celsius; the island converts for °F.
    pub temperature: f64,
    pub high: Option<f64>,
    pub low: Option<f64>,
    /// WMO weather interpretation code.
    pub code: u8,
    pub is_day: bool,
    pub fetched_ms: u64,
}

// --- Open-Meteo responses ---------------------------------------------------

#[derive(Deserialize)]
struct GeoResponse {
    #[serde(default)]
    results: Vec<GeoResult>,
}
#[derive(Deserialize)]
struct GeoResult {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    admin1: Option<String>,
    #[serde(default)]
    country: Option<String>,
}

pub(crate) fn parse_geocoding(bytes: &[u8]) -> Result<Vec<Location>, String> {
    let response: GeoResponse = serde_json::from_slice(bytes)
        .map_err(|_| "The city search returned an unexpected answer")?;
    Ok(response
        .results
        .into_iter()
        .filter_map(|r| {
            let detail = [r.admin1, r.country]
                .into_iter()
                .flatten()
                .filter(|part| !part.trim().is_empty() && part != &r.name)
                .collect::<Vec<_>>()
                .join(", ");
            Location {
                name: r.name,
                detail,
                latitude: r.latitude,
                longitude: r.longitude,
            }
            .validated()
            .ok()
        })
        .take(5)
        .collect())
}

#[derive(Deserialize)]
struct ForecastResponse {
    current: Current,
    #[serde(default)]
    daily: Option<Daily>,
}
#[derive(Deserialize)]
struct Current {
    temperature_2m: f64,
    weather_code: u8,
    #[serde(default = "day")]
    is_day: u8,
}
fn day() -> u8 {
    1
}
#[derive(Deserialize)]
struct Daily {
    #[serde(default)]
    temperature_2m_max: Vec<Option<f64>>,
    #[serde(default)]
    temperature_2m_min: Vec<Option<f64>>,
}

pub(crate) fn parse_forecast(
    bytes: &[u8],
    location: &str,
    fetched_ms: u64,
) -> Result<Weather, String> {
    let response: ForecastResponse = serde_json::from_slice(bytes)
        .map_err(|_| "The weather service returned an unexpected answer")?;
    let finite = |v: f64| (v.is_finite() && (-100.0..=70.0).contains(&v)).then_some(v);
    let current = response.current;
    let temperature = finite(current.temperature_2m)
        .ok_or("The weather service returned an unexpected answer")?;
    let first = |values: Option<&Vec<Option<f64>>>| {
        values
            .and_then(|v| v.first().copied().flatten())
            .and_then(finite)
    };
    Ok(Weather {
        location: location.into(),
        temperature,
        high: first(response.daily.as_ref().map(|d| &d.temperature_2m_max)),
        low: first(response.daily.as_ref().map(|d| &d.temperature_2m_min)),
        code: current.weather_code,
        is_day: current.is_day != 0,
        fetched_ms,
    })
}

// --- CPU / memory -----------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SystemLoad {
    cpu: Option<u8>,
    memory_used: u64,
    memory_total: u64,
}

pub(crate) fn cpu_percent(before: (u64, u64), after: (u64, u64)) -> Option<u8> {
    let total = after.0.checked_sub(before.0)?;
    let idle = after.1.checked_sub(before.1)?;
    (total > 0).then(|| {
        (100. * total.saturating_sub(idle) as f64 / total as f64)
            .round()
            .clamp(0., 100.) as u8
    })
}

#[cfg(windows)]
fn system_times() -> Option<(u64, u64)> {
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    // Kernel time includes idle time.
    (unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0)
        .then(|| (ticks(kernel) + ticks(user), ticks(idle)))
}
#[cfg(not(windows))]
fn system_times() -> Option<(u64, u64)> {
    None
}

#[cfg(windows)]
fn memory() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return (0, 0);
    }
    (
        status.ullTotalPhys.saturating_sub(status.ullAvailPhys),
        status.ullTotalPhys,
    )
}
#[cfg(not(windows))]
fn memory() -> (u64, u64) {
    (0, 0)
}

// --- Service ----------------------------------------------------------------

pub(crate) struct Service {
    file: PathBuf,
    store: Mutex<Store>,
    weather: Mutex<Option<Weather>>,
    fetching: tokio::sync::Mutex<()>,
    last_times: Mutex<Option<(u64, u64)>>,
    client: reqwest::Client,
}

fn read(file: &Path) -> Store {
    let valid = |store: Store| {
        let location_ok = store
            .location
            .clone()
            .is_none_or(|l| l.clone().validated().is_ok_and(|v| v == l));
        let countdown_ok = store
            .countdown
            .as_ref()
            .is_none_or(|c| one_line(&c.label, MAX_LABEL).is_some_and(|l| l == c.label));
        (location_ok && countdown_ok).then_some(store)
    };
    fs::metadata(file)
        .ok()
        .filter(|m| m.len() <= MAX_FILE)
        .and_then(|_| fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice::<Store>(&bytes).ok())
        .and_then(valid)
        .unwrap_or_default()
}

impl Service {
    pub(crate) fn new(file: PathBuf) -> Result<Self, reqwest::Error> {
        Ok(Self {
            store: Mutex::new(read(&file)),
            file,
            weather: Mutex::new(None),
            fetching: tokio::sync::Mutex::new(()),
            last_times: Mutex::new(None),
            client: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(10))
                .build()?,
        })
    }
    fn modify(&self, change: impl FnOnce(&mut Store)) -> Result<Store, String> {
        let mut store = self.store.lock().unwrap();
        let mut next = store.clone();
        change(&mut next);
        crate::chat::write_local(&self.file, &next)
            .map_err(|_| "Buzu couldn't save the widget settings".to_string())?;
        *store = next.clone();
        Ok(next)
    }
    async fn get(&self, url: reqwest::Url) -> Result<Vec<u8>, String> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|_| "Couldn't reach Open-Meteo. Check your connection.")?;
        if !response.status().is_success() {
            return Err("Open-Meteo is unavailable right now".into());
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|_| "Couldn't read the weather answer")?;
        if bytes.len() > MAX_RESPONSE {
            return Err("The weather answer was too large".into());
        }
        Ok(bytes.to_vec())
    }
    fn load(&self) -> SystemLoad {
        let now = system_times();
        let mut last = self.last_times.lock().unwrap();
        let cpu = last.zip(now).and_then(|(a, b)| cpu_percent(a, b));
        *last = now;
        let (memory_used, memory_total) = memory();
        SystemLoad {
            cpu,
            memory_used,
            memory_total,
        }
    }
}

fn private(app: &AppHandle) -> bool {
    crate::snapshot(app).settings.companion.privacy
}
fn check(window: &WebviewWindow) -> Result<(), String> {
    crate::settings_window(window)?;
    if private(window.app_handle()) {
        return Err("Turn Privacy Shield off to use widgets".into());
    }
    Ok(())
}
fn changed(app: &AppHandle) {
    let _ = app.emit("buzu-widgets-changed", ());
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct State {
    location: Option<Location>,
    countdown: Option<Countdown>,
}

#[tauri::command]
pub(crate) fn widgets_state(window: WebviewWindow) -> Result<State, String> {
    check(&window)?;
    let store = window.state::<Service>().store.lock().unwrap().clone();
    Ok(State {
        location: store.location,
        countdown: store.countdown,
    })
}

#[tauri::command]
pub(crate) async fn widgets_geocode(
    window: WebviewWindow,
    query: String,
) -> Result<Vec<Location>, String> {
    check(&window)?;
    if window.label() != "dashboard" {
        return Err("Open Buzu Settings first".into());
    }
    let query = one_line(&query, 80)
        .filter(|q| q.chars().count() >= 2)
        .ok_or("Type at least two letters of your city")?;
    let url = reqwest::Url::parse_with_params(
        GEOCODING,
        &[
            ("name", query.as_str()),
            ("count", "5"),
            ("language", "en"),
            ("format", "json"),
        ],
    )
    .map_err(|_| "Invalid city name")?;
    let service = window.state::<Service>();
    parse_geocoding(&service.get(url).await?)
}

#[tauri::command]
pub(crate) fn widgets_set_location(
    window: WebviewWindow,
    location: Option<Location>,
) -> Result<(), String> {
    check(&window)?;
    if window.label() != "dashboard" {
        return Err("Open Buzu Settings first".into());
    }
    let location = location.map(Location::validated).transpose()?;
    let service = window.state::<Service>();
    service.modify(|store| store.location = location)?;
    *service.weather.lock().unwrap() = None;
    changed(window.app_handle());
    Ok(())
}

/// Returns cached weather while fresh (30 minutes), otherwise fetches it once.
#[tauri::command]
pub(crate) async fn widgets_weather(window: WebviewWindow) -> Result<Option<Weather>, String> {
    check(&window)?;
    weather(window.app_handle()).await
}

/// The chosen city's weather (cached 30 minutes), or None without a city.
pub(crate) async fn weather(app: &AppHandle) -> Result<Option<Weather>, String> {
    if private(app) {
        return Err("Turn Privacy Shield off to use widgets".into());
    }
    let service = app.state::<Service>();
    let Some(location) = service.store.lock().unwrap().location.clone() else {
        return Ok(None);
    };
    let fresh = |service: &Service| {
        service.weather.lock().unwrap().clone().filter(|w| {
            w.location == location.name && now_ms().saturating_sub(w.fetched_ms) < WEATHER_FRESH_MS
        })
    };
    if let Some(weather) = fresh(&service) {
        return Ok(Some(weather));
    }
    let _guard = service.fetching.lock().await;
    if let Some(weather) = fresh(&service) {
        return Ok(Some(weather));
    }
    let (latitude, longitude) = (
        location.latitude.to_string(),
        location.longitude.to_string(),
    );
    let url = reqwest::Url::parse_with_params(
        FORECAST,
        &[
            ("latitude", latitude.as_str()),
            ("longitude", longitude.as_str()),
            ("current", "temperature_2m,weather_code,is_day"),
            ("daily", "temperature_2m_max,temperature_2m_min"),
            ("timezone", "auto"),
            ("forecast_days", "1"),
        ],
    )
    .map_err(|_| "Invalid location")?;
    let bytes = service.get(url).await?;
    if private(app) {
        return Err("Turn Privacy Shield off to use widgets".into());
    }
    let weather = parse_forecast(&bytes, &location.name, now_ms())?;
    *service.weather.lock().unwrap() = Some(weather.clone());
    Ok(Some(weather))
}

/// A short spoken description, e.g. "In Cairo it's 21°C and partly cloudy,
/// with a high of 24 and a low of 15."
pub(crate) fn describe(w: &Weather, fahrenheit: bool) -> String {
    let t = |c: f64| {
        let v = if fahrenheit { c * 9.0 / 5.0 + 32.0 } else { c };
        format!("{}", v.round() as i64)
    };
    let sky = match w.code {
        0 => "clear",
        1 => "mostly clear",
        2 => "partly cloudy",
        3 => "cloudy",
        45 | 48 => "foggy",
        51..=57 => "drizzling",
        61..=67 | 80..=82 => "raining",
        71..=77 | 85 | 86 => "snowing",
        95..=99 => "stormy",
        _ => "",
    };
    let unit = if fahrenheit { "°F" } else { "°C" };
    let mut out = format!("In {} it's {}{unit}", w.location, t(w.temperature));
    if !sky.is_empty() {
        out += &format!(" and {sky}");
    }
    if let (Some(high), Some(low)) = (w.high, w.low) {
        out += &format!(", with a high of {} and a low of {}", t(high), t(low));
    }
    out + "."
}

/// One CPU/RAM sample; the island calls this every two seconds only while the widget is visible.
#[tauri::command]
pub(crate) fn widgets_system(window: WebviewWindow) -> Result<SystemLoad, String> {
    check(&window)?;
    Ok(window.state::<Service>().load())
}

#[tauri::command]
pub(crate) fn widgets_set_countdown(
    window: WebviewWindow,
    countdown: Option<Countdown>,
) -> Result<(), String> {
    check(&window)?;
    let countdown = match countdown {
        None => None,
        Some(c) => {
            let label = one_line(&c.label, MAX_LABEL)
                .ok_or("Keep the countdown label to one short line")?;
            let now = now_ms();
            if c.target_ms <= now + 1_000 || c.target_ms > now + MAX_COUNTDOWN_MS {
                return Err("Choose a time in the future, within a year".into());
            }
            Some(Countdown {
                label,
                target_ms: c.target_ms,
            })
        }
    };
    window
        .state::<Service>()
        .modify(|store| store.countdown = countdown)?;
    changed(window.app_handle());
    Ok(())
}

/// The voice assistant starts a countdown of `minutes` with a short label.
pub(crate) fn start_countdown(app: &AppHandle, label: &str, minutes: u32) -> Result<(), String> {
    let label = one_line(label, MAX_LABEL)
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "Timer".into());
    let target_ms = now_ms() + u64::from(minutes.clamp(1, 1440)) * 60_000;
    app.state::<Service>()
        .modify(|store| store.countdown = Some(Countdown { label, target_ms }))?;
    changed(app);
    Ok(())
}

/// The companion reports a countdown that reached zero; true only for the
/// first report of that exact target, so the celebration happens once.
#[tauri::command]
pub(crate) fn widgets_finish_countdown(
    window: WebviewWindow,
    target_ms: u64,
) -> Result<bool, String> {
    if window.label() != "companion" {
        return Err("Unknown widget window".into());
    }
    let service = window.state::<Service>();
    let due = service
        .store
        .lock()
        .unwrap()
        .countdown
        .as_ref()
        .is_some_and(|c| c.target_ms == target_ms && c.target_ms <= now_ms() + 1_000);
    if due {
        service.modify(|store| store.countdown = None)?;
        changed(window.app_handle());
    }
    Ok(due)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_geocoding_results_and_drops_invalid_ones() {
        let fixture = br#"{"results":[
          {"id":1,"name":"Cairo","latitude":30.06263,"longitude":31.24967,"country":"Egypt","admin1":"Cairo","timezone":"Africa/Cairo"},
          {"id":2,"name":"Cairo","latitude":30.87,"longitude":-84.2,"country":"United States","admin1":"Georgia"},
          {"id":3,"name":"Nowhere","latitude":120.0,"longitude":0.0},
          {"id":4,"name":"A","latitude":1,"longitude":1},{"id":5,"name":"B","latitude":1,"longitude":1},
          {"id":6,"name":"C","latitude":1,"longitude":1},{"id":7,"name":"D","latitude":1,"longitude":1}
        ],"generationtime_ms":0.5}"#;
        let results = parse_geocoding(fixture).unwrap();
        assert_eq!(results.len(), 5);
        assert_eq!(results[0].name, "Cairo");
        assert_eq!(results[0].detail, "Egypt");
        assert_eq!(results[1].detail, "Georgia, United States");
        assert!(results.iter().all(|r| r.name != "Nowhere"));
        assert_eq!(
            parse_geocoding(br#"{"generationtime_ms":0.1}"#).unwrap(),
            vec![]
        );
        assert!(parse_geocoding(b"<html>").is_err());
    }

    #[test]
    fn parses_forecast_current_and_daily_values() {
        let fixture = br#"{"latitude":30.0,"longitude":31.25,"timezone":"Africa/Cairo",
          "current_units":{"temperature_2m":"C"},
          "current":{"time":"2026-12-08T05:00","interval":900,"temperature_2m":17.4,"weather_code":2,"is_day":0},
          "daily":{"time":["2026-12-08"],"temperature_2m_max":[23.1],"temperature_2m_min":[13.0]}}"#;
        let weather = parse_forecast(fixture, "Cairo", 42).unwrap();
        assert_eq!(
            weather,
            Weather {
                location: "Cairo".into(),
                temperature: 17.4,
                high: Some(23.1),
                low: Some(13.0),
                code: 2,
                is_day: false,
                fetched_ms: 42
            }
        );
        let partial = br#"{"current":{"temperature_2m":-3.5,"weather_code":73},"daily":{"temperature_2m_max":[null]}}"#;
        let weather = parse_forecast(partial, "Oslo", 0).unwrap();
        assert_eq!(
            (weather.high, weather.low, weather.is_day),
            (None, None, true)
        );
        assert!(parse_forecast(
            br#"{"current":{"temperature_2m":900,"weather_code":0}}"#,
            "x",
            0
        )
        .is_err());
        assert!(parse_forecast(br#"{"error":true,"reason":"bad"}"#, "x", 0).is_err());
    }

    #[test]
    fn cpu_percent_uses_the_busy_share_of_the_delta() {
        assert_eq!(cpu_percent((100, 50), (300, 100)), Some(75));
        assert_eq!(cpu_percent((100, 50), (100, 50)), None);
        assert_eq!(cpu_percent((300, 50), (100, 50)), None);
    }

    #[test]
    fn store_reload_rejects_damaged_or_unbounded_values() {
        let dir = std::env::temp_dir().join(format!("buzu-widgets-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("widgets.json");
        let service = Service::new(file.clone()).unwrap();
        let location = Location {
            name: "Cairo".into(),
            detail: "Egypt".into(),
            latitude: 30.0,
            longitude: 31.2,
        };
        service
            .modify(|s| {
                s.location = Some(location.clone());
                s.countdown = Some(Countdown {
                    label: "Tea".into(),
                    target_ms: 99,
                });
            })
            .unwrap();
        assert_eq!(read(&file).location, Some(location));
        assert_eq!(read(&file).countdown.unwrap().label, "Tea");
        fs::write(
            &file,
            br#"{"location":{"name":"x","detail":"","latitude":500,"longitude":0}}"#,
        )
        .unwrap();
        assert_eq!(read(&file), Store::default());
        let _ = fs::remove_dir_all(dir);
    }
}
