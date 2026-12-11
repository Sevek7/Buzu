//! Voice device control: volume and mute of the default sound output,
//! built-in screen brightness (laptops, through Windows' WMI brightness
//! methods; desktop monitors say they're unsupported), locking the PC and
//! sleep. Sleep only runs after the island confirmation card. The words the
//! model chose are parsed here into one fixed command; nothing else runs.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    Set(u8),
    Step(i16),
}
impl Level {
    pub(crate) fn apply(self, current: u8) -> u8 {
        match self {
            Self::Set(v) => v.min(100),
            Self::Step(d) => (i16::from(current) + d).clamp(0, 100) as u8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Volume(Level),
    Mute(bool),
    Brightness(Level),
    Lock,
    Sleep,
}

const STEP: i16 = 10;

fn has(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| text.contains(w))
}

fn number(text: &str) -> Option<u16> {
    text.split(|c: char| !c.is_ascii_digit())
        .find(|part| !part.is_empty())
        .and_then(|part| part.get(..part.len().min(4))?.parse().ok())
}

fn level(text: &str) -> Result<Level, String> {
    let up = has(
        text,
        &[
            "up", "raise", "increase", "louder", "higher", "more", "brighter",
        ],
    );
    let down = has(
        text,
        &[
            "down", "lower", "decrease", "quieter", "softer", "dim", "less", "reduce",
        ],
    );
    let amount = number(text);
    if amount.is_some_and(|n| n > 100) {
        return Err("Use a level from 0 to 100".into());
    }
    // "volume up to 80" / "turn it down to 20": a level, not a step.
    let to_level = amount
        .is_some_and(|n| text.contains(&format!("to {n}")) || text.contains(&format!("at {n}")));
    Ok(match (amount, up, down) {
        (Some(n), _, _) if to_level => Level::Set(n as u8),
        (_, true, true) => return Err("Say whether to turn it up or down".into()),
        (Some(n), true, false) => Level::Step(n as i16),
        (Some(n), false, true) => Level::Step(-(n as i16)),
        (Some(n), false, false) => Level::Set(n as u8),
        (None, true, false) => Level::Step(STEP),
        (None, false, true) => Level::Step(-STEP),
        (None, false, false) if has(text, &["max", "full"]) => Level::Set(100),
        (None, false, false) if has(text, &["min", "zero"]) => Level::Set(0),
        (None, false, false) => return Err("Say a level from 0 to 100, or up or down".into()),
    })
}

/// Parses the model's `text` for the device_control operation.
pub(crate) fn parse(text: &str) -> Result<Command, String> {
    let text = text.to_lowercase();
    if has(&text, &["unmute", "un-mute", "sound on"]) {
        return Ok(Command::Mute(false));
    }
    if has(&text, &["mute", "sound off"]) {
        return Ok(Command::Mute(true));
    }
    if has(&text, &["lock"]) {
        return Ok(Command::Lock);
    }
    if has(&text, &["sleep", "suspend"]) {
        return Ok(Command::Sleep);
    }
    if has(&text, &["bright", "dim", "screen", "display"]) {
        return level(&text).map(Command::Brightness);
    }
    if has(
        &text,
        &["volume", "sound", "loud", "quiet", "audio", "speaker"],
    ) {
        return level(&text).map(Command::Volume);
    }
    Err("Buzu can change the volume or brightness, mute, lock the PC or put it to sleep".into())
}

#[cfg(windows)]
mod platform {
    use windows::{
        core::{w, BSTR, PCWSTR},
        Win32::System::{
            Com::{
                CoCreateInstance, CoSetProxyBlanket, CLSCTX_INPROC_SERVER, EOAC_NONE,
                RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
            },
            Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
            Variant::{VariantToDouble, VARIANT},
            Wmi::{
                IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator,
                WBEM_FLAG_CONNECT_USE_MAX_WAIT, WBEM_FLAG_FORWARD_ONLY,
                WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE,
            },
        },
    };

    const UNSUPPORTED: &str = "This screen's brightness can't be changed by apps. Desktop monitors use their own buttons.";

    fn connect() -> Result<IWbemServices, String> {
        let failed = |_| "Windows couldn't reach its display settings".to_string();
        unsafe {
            let locator: IWbemLocator =
                CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).map_err(failed)?;
            let blank = BSTR::new();
            let services = locator
                .ConnectServer(
                    &BSTR::from(r"ROOT\WMI"),
                    &blank,
                    &blank,
                    &blank,
                    WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
                    &blank,
                    None,
                )
                .map_err(failed)?;
            CoSetProxyBlanket(
                &services,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
            .map_err(failed)?;
            Ok(services)
        }
    }

    fn first(services: &IWbemServices, query: &str) -> Option<IWbemClassObject> {
        unsafe {
            let rows = services
                .ExecQuery(
                    &BSTR::from("WQL"),
                    &BSTR::from(query),
                    WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                    None,
                )
                .ok()?;
            let mut found = [None];
            let mut returned = 0;
            rows.Next(2_000, &mut found, &mut returned).ok().ok()?;
            found[0].take()
        }
    }

    pub(crate) fn brightness(level: super::Level) -> Result<u8, String> {
        let _apartment =
            crate::start_apps::Apartment::enter().ok_or("Windows couldn't start COM")?;
        let services = connect()?;
        let monitor = first(
            &services,
            "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active = TRUE",
        )
        .ok_or(UNSUPPORTED)?;
        let current = unsafe {
            let mut value = VARIANT::default();
            monitor
                .Get(w!("CurrentBrightness"), 0, &mut value, None, None)
                .ok()
                .and_then(|_| VariantToDouble(&value).ok())
        }
        .ok_or(UNSUPPORTED)?
        .clamp(0.0, 100.0) as u8;
        let target = level.apply(current);
        let methods = first(
            &services,
            "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active = TRUE",
        )
        .ok_or(UNSUPPORTED)?;
        let failed = |_| "Windows didn't accept the new brightness".to_string();
        unsafe {
            let mut path = VARIANT::default();
            methods
                .Get(w!("__PATH"), 0, &mut path, None, None)
                .map_err(failed)?;
            let path = BSTR::try_from(&path).map_err(failed)?;
            let mut class = None;
            services
                .GetObject(
                    &BSTR::from("WmiMonitorBrightnessMethods"),
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    Some(&mut class),
                    None,
                )
                .map_err(failed)?;
            let class = class.ok_or(UNSUPPORTED)?;
            let mut input = None;
            let mut output = None;
            class
                .GetMethod(w!("WmiSetBrightness"), 0, &mut input, &mut output)
                .map_err(failed)?;
            let params = input.ok_or(UNSUPPORTED)?.SpawnInstance(0).map_err(failed)?;
            params
                .Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0)
                .map_err(failed)?;
            params
                .Put(w!("Brightness"), 0, &VARIANT::from(target), 0)
                .map_err(failed)?;
            services
                .ExecMethod(
                    &path,
                    &BSTR::from("WmiSetBrightness"),
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    &params,
                    None,
                    None,
                )
                .map_err(failed)?;
        }
        Ok(target)
    }

    pub(crate) fn lock() -> Result<(), String> {
        if unsafe { windows_sys::Win32::System::Shutdown::LockWorkStation() } == 0 {
            return Err("Windows couldn't lock the PC".into());
        }
        Ok(())
    }

    /// Enables the user's shutdown privilege (present but off by default),
    /// then asks Windows to sleep. Hibernate and forced sleep are never used.
    pub(crate) fn sleep() -> Result<(), String> {
        use windows_sys::Win32::{
            Foundation::{CloseHandle, HANDLE, LUID},
            Security::{
                AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES,
                SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES,
                TOKEN_QUERY,
            },
            System::{
                Power::SetSuspendState,
                Threading::{GetCurrentProcess, OpenProcessToken},
            },
        };
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                &mut token,
            ) != 0
            {
                let mut luid = LUID::default();
                if LookupPrivilegeValueW(std::ptr::null(), SE_SHUTDOWN_NAME, &mut luid) != 0 {
                    let privileges = TOKEN_PRIVILEGES {
                        PrivilegeCount: 1,
                        Privileges: [LUID_AND_ATTRIBUTES {
                            Luid: luid,
                            Attributes: SE_PRIVILEGE_ENABLED,
                        }],
                    };
                    AdjustTokenPrivileges(
                        token,
                        0,
                        &privileges,
                        0,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    );
                }
                CloseHandle(token);
            }
            if !SetSuspendState(false, false, false) {
                return Err(
                    "Windows didn't go to sleep (sleep may be turned off on this PC)".into(),
                );
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
pub(crate) use platform::{brightness, lock, sleep};

#[cfg(not(windows))]
pub(crate) fn brightness(_: Level) -> Result<u8, String> {
    Err("Device control is Windows-only".into())
}
#[cfg(not(windows))]
pub(crate) fn lock() -> Result<(), String> {
    Err("Device control is Windows-only".into())
}
#[cfg(not(windows))]
pub(crate) fn sleep() -> Result<(), String> {
    Err("Device control is Windows-only".into())
}

#[cfg(windows)]
use crate::dock_system::voice_volume as volume;
#[cfg(not(windows))]
fn volume(_: Option<&dyn Fn(u8) -> u8>, _: Option<bool>) -> Result<(u8, bool), String> {
    Err("Device control is Windows-only".into())
}

/// Runs a command that needs no confirmation (everything except sleep) and
/// returns the reply. Blocking: call from a blocking task.
pub(crate) fn run(command: Command, arabic: bool) -> Result<String, String> {
    let say = |en: String, ar: String| if arabic { ar } else { en };
    match command {
        Command::Volume(level) => {
            let (value, _) = volume(Some(&|c| level.apply(c)), None)?;
            Ok(say(
                format!("Volume is at {value}%."),
                format!("الصوت دلوقتي {value}%."),
            ))
        }
        Command::Mute(on) => {
            volume(None, Some(on))?;
            Ok(if on {
                say("Sound muted.".into(), "كتمت الصوت.".into())
            } else {
                say("Sound is back on.".into(), "رجعت الصوت.".into())
            })
        }
        Command::Brightness(level) => {
            let value = brightness(level)?;
            Ok(say(
                format!("Brightness is at {value}%."),
                format!("السطوع دلوقتي {value}%."),
            ))
        }
        Command::Lock => {
            lock()?;
            Ok(say("Locked.".into(), "قفلت الجهاز.".into()))
        }
        Command::Sleep => Err("Sleep needs confirmation".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_device_commands() {
        assert_eq!(parse("volume 40"), Ok(Command::Volume(Level::Set(40))));
        assert_eq!(parse("Volume up"), Ok(Command::Volume(Level::Step(10))));
        assert_eq!(
            parse("volume up to 80"),
            Ok(Command::Volume(Level::Set(80)))
        );
        assert_eq!(
            parse("turn it up by 20 volume"),
            Ok(Command::Volume(Level::Step(20)))
        );
        assert_eq!(
            parse("turn the volume down by 25"),
            Ok(Command::Volume(Level::Step(-25)))
        );
        assert_eq!(parse("louder"), Ok(Command::Volume(Level::Step(10))));
        assert_eq!(parse("quieter"), Ok(Command::Volume(Level::Step(-10))));
        assert_eq!(parse("mute"), Ok(Command::Mute(true)));
        assert_eq!(parse("unmute the sound"), Ok(Command::Mute(false)));
        assert_eq!(
            parse("brightness 70%"),
            Ok(Command::Brightness(Level::Set(70)))
        );
        assert_eq!(
            parse("brightness up"),
            Ok(Command::Brightness(Level::Step(10)))
        );
        assert_eq!(
            parse("dim the screen"),
            Ok(Command::Brightness(Level::Step(-10)))
        );
        assert_eq!(
            parse("max brightness"),
            Ok(Command::Brightness(Level::Set(100)))
        );
        assert_eq!(parse("lock the screen"), Ok(Command::Lock));
        assert_eq!(parse("sleep"), Ok(Command::Sleep));
        assert!(parse("volume 150").is_err());
        assert!(parse("brightness").is_err());
        assert!(parse("shut down").is_err());
    }

    #[test]
    fn levels_stay_in_range() {
        assert_eq!(Level::Step(10).apply(95), 100);
        assert_eq!(Level::Step(-30).apply(20), 0);
        assert_eq!(Level::Set(55).apply(5), 55);
    }

    /// Reads the volume and re-applies the current brightness (no change).
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn reads_this_pc() {
        let (volume, muted) = volume(None, None).unwrap();
        println!("volume {volume}% muted {muted}");
        println!("brightness {:?}", brightness(Level::Step(0)));
    }
}
