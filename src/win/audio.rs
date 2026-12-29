//! Громкость: общая, по программам, выбор устройства.
use super::*;
use crate::model::*;
use std::sync::mpsc::Receiver;
use windows::core::{Interface, GUID, HRESULT, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::*;

unsafe fn name(d: &IMMDevice) -> String {
    (|| {
        let p = d.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?;
        let s = PropVariantToStringAlloc(&p)?;
        let t = s.to_string().unwrap_or_default();
        CoTaskMemFree(Some(s.0 as _));
        windows::core::Result::Ok(t)
    })()
    .map(|s| short(&s))
    .unwrap_or_default()
}
/// «Динамики (Sound BlasterX G6)» → «Sound BlasterX G6».
fn short(s: &str) -> String {
    match (s.find('('), s.rfind(')')) {
        (Some(a), Some(b)) if b > a + 2 => s[a + 1..b].trim_start_matches(|c: char| c.is_ascii_digit() || c == '-' || c == ' ').to_string(),
        _ => s.to_string(),
    }
}
unsafe fn id(d: &IMMDevice) -> String {
    d.GetId().map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default()
}
/// Сделать устройство основным. Публичного способа у Windows нет, это тот же вызов, что у панели звука.
unsafe fn set_default(dev: &str) -> windows::core::Result<()> {
    let u: windows::core::IUnknown = CoCreateInstance(&GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL)?;
    let mut p = std::ptr::null_mut();
    u.query(&GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8), &mut p).ok()?;
    let vt = *(p as *const *const usize);
    let set: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute(*vt.add(13));
    let rel: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32 = std::mem::transmute(*vt.add(2));
    let n = w(dev);
    let r = (0..3).map(|role| set(p, PCWSTR(n.as_ptr()), role)).fold(HRESULT(0), |a, b| if a.is_err() { a } else { b });
    rel(p);
    r.ok()
}
unsafe fn sessions(d: &IMMDevice) -> Vec<(u32, ISimpleAudioVolume)> {
    let mut o = vec![];
    let _ = (|| {
        let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
        let e = m.GetSessionEnumerator()?;
        for i in 0..e.GetCount()? {
            let c: IAudioSessionControl2 = e.GetSession(i)?.cast()?;
            let pid = c.GetProcessId().unwrap_or(0);
            if pid != 0 && c.GetState()? != AudioSessionStateExpired {
                o.push((pid, c.cast()?));
            }
        }
        windows::core::Result::Ok(())
    })();
    o
}
pub fn run(sh: Shared, rx: Receiver<Act>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(en) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return log("Звук недоступен") };
        let mut n = 0u32;
        loop {
            let act = rx.recv_timeout(Duration::from_millis(if sh.open() { 500 } else { 2000 })).ok();
            let quiet = act.is_none();
            if sh.open() || n == 0 {
                if let Ok(c) = en.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) {
                    let l: Vec<_> = (0..c.GetCount().unwrap_or(0)).filter_map(|i| c.Item(i).ok()).map(|d| (id(&d), name(&d))).collect();
                    if sh.with_quiet(|m| m.mics != l) { sh.with(|m| m.mics = l) }
                }
            }
            let Ok(d) = en.GetDefaultAudioEndpoint(eRender, eMultimedia) else { continue };
            let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else { continue };
            let z = std::ptr::null();
            let mut a = act;
            while let Some(x) = a {
                match x {
                    Act::Vol(f) => { let _ = v.SetMasterVolumeLevelScalar(f, z); let _ = v.SetMute(false, z); }
                    Act::Mute => { let _ = v.SetMute(!v.GetMute().unwrap_or_default().as_bool(), z); }
                    Act::Dev(i) => if let Err(e) = set_default(&i) { log(&format!("Устройство не переключилось: {e}")); sh.with(|m| m.toast("vol", "Устройство не переключилось", Some(false))) },
                    Act::AppVol(p, f) => sessions(&d).into_iter().filter(|s| s.0 == p).for_each(|s| { let _ = s.1.SetMasterVolume(f, z); }),
                    Act::AppMute(p) => sessions(&d).into_iter().filter(|s| s.0 == p).for_each(|s| { let _ = s.1.SetMute(!s.1.GetMute().unwrap_or_default().as_bool(), z); }),
                    _ => {}
                }
                a = rx.try_recv().ok();
            }
            if !quiet && !matches!(rx.try_recv(), Err(_)) {
                continue;
            }
            let (vol, mute) = (v.GetMasterVolumeLevelScalar().unwrap_or(0.0), v.GetMute().unwrap_or_default().as_bool());
            let (mut apps, mut devs) = (vec![], None);
            if sh.open() || n == 0 {
                let names = sys::names();
                for (pid, s) in sessions(&d) {
                    if apps.iter().any(|a: &AppVol| a.pid == pid) {
                        continue;
                    }
                    let Some(nm) = names.get(&pid) else { continue };
                    apps.push(AppVol { pid, name: nm.clone(), vol: s.GetMasterVolume().unwrap_or(0.0), mute: s.GetMute().unwrap_or_default().as_bool() });
                }
                apps.sort_by_key(|a| a.name.to_lowercase());
                if let Ok(c) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
                    devs = Some((0..c.GetCount().unwrap_or(0)).filter_map(|i| c.Item(i).ok()).map(|d| (id(&d), name(&d))).collect::<Vec<_>>());
                }
            }
            n = n.wrapping_add(1);
            let dev = name(&d);
            sh.with(|m| {
                m.sound = Sound { vol, mute, dev, devs: devs.unwrap_or(std::mem::take(&mut m.sound.devs)), apps: if apps.is_empty() && !sh.open() { std::mem::take(&mut m.sound.apps) } else { apps } };
            });
        }
    }
}
