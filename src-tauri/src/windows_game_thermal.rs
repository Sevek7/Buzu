//! Read the Windows graphics driver and an optional local CPU sensor off the UI thread.
use std::{
    mem::size_of,
    sync::{mpsc, Arc, Mutex},
    time::Duration,
};
use windows::{
    core::{w, BSTR, PCWSTR},
    Wdk::Graphics::Direct3D::{
        D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid, D3DKMTQueryAdapterInfo,
        D3DKMT_ADAPTER_PERFDATA, D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMLUID,
        D3DKMT_QUERYADAPTERINFO, KMTQAITYPE_ADAPTERPERFDATA,
    },
    Win32::{
        Graphics::Dxgi::{
            CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory6, DXGI_ADAPTER_FLAG_SOFTWARE,
            DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize,
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
            },
            Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
            Variant::{VariantToDouble, VARIANT},
            Wmi::{
                IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_CONNECT_USE_MAX_WAIT,
                WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
            },
        },
    },
};

#[derive(Clone, Copy, Default)]
pub(crate) struct Temperatures {
    pub cpu: Option<u16>,
    pub gpu: Option<u16>,
}

pub(crate) struct Thermals {
    values: Arc<Mutex<Temperatures>>,
    stop: mpsc::Sender<()>,
}

impl Thermals {
    pub fn start(cpu: bool, gpu: bool) -> Option<Self> {
        if !cpu && !gpu {
            return None;
        }
        let values = Arc::new(Mutex::new(Temperatures::default()));
        let samples = Arc::clone(&values);
        let (stop, cancel) = mpsc::channel();
        std::thread::Builder::new()
            .name("buzu-game-temperatures".into())
            .spawn(move || {
                let gpu = gpu.then(GpuSensor::open).flatten();
                let com = cpu.then(ComApartment::init).flatten();
                let cpu = com.as_ref().and_then(|_| CpuSensor::open());
                if cpu.is_none() && gpu.is_none() {
                    return;
                }
                while cancel.try_recv() == Err(mpsc::TryRecvError::Empty) {
                    let current = Temperatures {
                        gpu: gpu.as_ref().and_then(GpuSensor::sample),
                        cpu: cpu.as_ref().and_then(CpuSensor::sample),
                    };
                    *samples.lock().unwrap() = current;
                    if cancel.recv_timeout(Duration::from_secs(1))
                        != Err(mpsc::RecvTimeoutError::Timeout)
                    {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self { values, stop })
    }

    pub fn latest(&self) -> Temperatures {
        *self.values.lock().unwrap()
    }
}

impl Drop for Thermals {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

fn celsius(value: f64) -> Option<u16> {
    (1.0..=150.0).contains(&value).then(|| value.round() as u16)
}

struct GpuSensor(u32);

impl GpuSensor {
    fn open() -> Option<Self> {
        unsafe {
            let factory: IDXGIFactory6 = CreateDXGIFactory1().ok()?;
            for index in 0.. {
                let adapter: IDXGIAdapter1 = factory
                    .EnumAdapterByGpuPreference(index, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
                    .ok()?;
                let Ok(desc) = adapter.GetDesc1() else {
                    continue;
                };
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                let mut open = D3DKMT_OPENADAPTERFROMLUID {
                    AdapterLuid: desc.AdapterLuid,
                    ..Default::default()
                };
                if D3DKMTOpenAdapterFromLuid(&mut open).0 == 0 {
                    return Some(Self(open.hAdapter));
                }
            }
            None
        }
    }

    fn sample(&self) -> Option<u16> {
        let mut data = D3DKMT_ADAPTER_PERFDATA::default();
        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.0,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&mut data as *mut D3DKMT_ADAPTER_PERFDATA).cast(),
            PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
        };
        (unsafe { D3DKMTQueryAdapterInfo(&mut query).0 } == 0)
            .then(|| celsius(f64::from(data.Temperature) / 10.0))
            .flatten()
    }
}

impl Drop for GpuSensor {
    fn drop(&mut self) {
        let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: self.0 }) };
    }
}

struct ComApartment;

impl ComApartment {
    fn init() -> Option<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .ok()?;
        Some(Self)
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct CpuSensor(IWbemServices);

impl CpuSensor {
    fn open() -> Option<Self> {
        unsafe {
            let locator: IWbemLocator =
                CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
            let blank = BSTR::new();
            let services = locator
                .ConnectServer(
                    &BSTR::from(r"ROOT\LibreHardwareMonitor"),
                    &blank,
                    &blank,
                    &blank,
                    WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
                    &blank,
                    None,
                )
                .ok()?;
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
            .ok()?;
            Some(Self(services))
        }
    }

    fn sample(&self) -> Option<u16> {
        unsafe {
            let rows = self.0.ExecQuery(
                &BSTR::from("WQL"),
                &BSTR::from("SELECT Value FROM Sensor WHERE SensorType = 'Temperature' AND (Name = 'CPU Package' OR Name = 'Core (Tctl/Tdie)' OR Name = 'Core (Tdie)')"),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            ).ok()?;
            let mut returned = 0;
            let mut sensors = std::array::from_fn::<_, 16, _>(|_| None);
            rows.Next(250, &mut sensors, &mut returned).ok().ok()?;
            sensors
                .into_iter()
                .flatten()
                .filter_map(|sensor| {
                    let mut value = VARIANT::default();
                    sensor.Get(w!("Value"), 0, &mut value, None, None).ok()?;
                    celsius(VariantToDouble(&value).ok()?)
                })
                .max()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_and_invalid_temperature_data_is_never_displayed_as_measurement() {
        assert_eq!(celsius(43.6), Some(44));
        for invalid in [0., -1., 151., f64::NAN, f64::INFINITY] {
            assert_eq!(celsius(invalid), None);
        }
    }
}
