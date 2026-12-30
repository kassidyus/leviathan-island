//! Показания железа. Чужие процессы не открываем: список и нагрузку отдаёт сама Windows.
use super::*;
use crate::model::*;
use std::collections::HashMap;
use windows::core::{s, PCSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::IO::DeviceIoControl;

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(c: u32, p: *mut u8, n: u32, r: *mut u32) -> i32;
}
fn query(class: u32) -> Vec<u64> {
    let mut n = 1 << 16;
    for _ in 0..8 {
        let mut b = vec![0u64; n / 8];
        let mut r = 0;
        let st = unsafe { NtQuerySystemInformation(class, b.as_mut_ptr() as _, n as u32, &mut r) };
        if st == 0 {
            b.truncate((r as usize).div_ceil(8));
            return b;
        }
        n = (n * 2).max(r as usize + 65536);
    }
    vec![]
}
struct Proc {
    pid: u32,
    name: String,
    time: i64,
    mem: usize,
}
fn procs() -> Vec<Proc> {
    let b = query(5);
    let (base, len) = (b.as_ptr() as *const u8, b.len() * 8);
    let (mut o, mut at) = (vec![], 0usize);
    unsafe {
        while at + 0xB8 <= len {
            let p = base.add(at);
            let rd = |x: usize| *(p.add(x) as *const u64);
            let next = *(p as *const u32) as usize;
            let (nl, nb) = (*(p.add(0x38) as *const u16) as usize / 2, rd(0x40) as *const u16);
            let inside = nb as usize >= base as usize && nb as usize + nl * 2 <= base as usize + len;
            let name = if nl > 0 && inside { String::from_utf16_lossy(std::slice::from_raw_parts(nb, nl)) } else { String::new() };
            // приватный рабочий набор (0x08) показывает и диспетчер задач
            let mem = if rd(0x08) > 0 { rd(0x08) } else { rd(0x90) };
            o.push(Proc { pid: rd(0x50) as u32, name: name.trim_end_matches(".exe").to_string(), time: (rd(0x28) + rd(0x30)) as i64, mem: mem as usize });
            if next == 0 {
                break;
            }
            at += next;
        }
    }
    o
}
pub fn names() -> HashMap<u32, String> {
    procs().into_iter().map(|p| (p.pid, p.name)).collect()
}
fn cores() -> Vec<(i64, i64)> {
    let b = query(8);
    b.chunks_exact(6).map(|c| (c[0] as i64, (c[1] + c[2]) as i64)).collect() // простой, всё время
}

// ---------- NVIDIA ----------
type Dev = *mut core::ffi::c_void;
struct Nv {
    m: HMODULE,
    d: Dev,
    name: String,
}
impl Nv {
    unsafe fn f<T>(m: HMODULE, n: PCSTR) -> Option<T> {
        GetProcAddress(m, n).map(|f| std::mem::transmute_copy(&f))
    }
    fn open() -> Option<Nv> {
        unsafe {
            let m = LoadLibraryExW(windows::core::w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let init: unsafe extern "C" fn() -> i32 = Self::f(m, s!("nvmlInit_v2"))?;
            let get: unsafe extern "C" fn(u32, *mut Dev) -> i32 = Self::f(m, s!("nvmlDeviceGetHandleByIndex_v2"))?;
            let nm: unsafe extern "C" fn(Dev, *mut u8, u32) -> i32 = Self::f(m, s!("nvmlDeviceGetName"))?;
            let mut d = std::ptr::null_mut();
            if init() != 0 || get(0, &mut d) != 0 {
                return None;
            }
            let mut b = [0u8; 96];
            nm(d, b.as_mut_ptr(), 96);
            let n = b.iter().position(|c| *c == 0).unwrap_or(0);
            Some(Nv { m, d, name: String::from_utf8_lossy(&b[..n]).into() })
        }
    }
    fn read(&self) -> Gpu {
        unsafe {
            let u = |n: PCSTR| -> Option<u32> {
                let f: unsafe extern "C" fn(Dev, *mut u32) -> i32 = Self::f(self.m, n)?;
                let mut v = 0;
                (f(self.d, &mut v) == 0).then_some(v)
            };
            let (mut ut, mut mem, mut t) = ([0u32; 2], [0u64; 3], 0u32);
            if let Some(f) = Self::f::<unsafe extern "C" fn(Dev, *mut [u32; 2]) -> i32>(self.m, s!("nvmlDeviceGetUtilizationRates")) {
                f(self.d, &mut ut);
            }
            if let Some(f) = Self::f::<unsafe extern "C" fn(Dev, *mut [u64; 3]) -> i32>(self.m, s!("nvmlDeviceGetMemoryInfo")) {
                f(self.d, &mut mem);
            }
            if let Some(f) = Self::f::<unsafe extern "C" fn(Dev, u32, *mut u32) -> i32>(self.m, s!("nvmlDeviceGetTemperature")) {
                f(self.d, 0, &mut t);
            }
            let g = 1073741824.0;
            Gpu { name: self.name.clone(), load: ut[0] as f32, temp: (t > 0).then_some(t as f32), used: mem[2] as f64 / g, total: mem[0] as f64 / g, power: u(s!("nvmlDeviceGetPowerUsage")).map(|w| format!("{:.0} Вт", w as f32 / 1000.0)), fan: u(s!("nvmlDeviceGetFanSpeed")).map(|f| format!("{f}%")) }
        }
    }
}

// ---------- AMD, Intel и остальные: те же показания, что в диспетчере задач ----------
struct Any {
    q: PDH_HQUERY,
    load: PDH_HCOUNTER,
    ded: PDH_HCOUNTER,
    shr: PDH_HCOUNTER,
    luid: LUID,
    key: String,
    name: String,
    total: u64,
    own: bool, // память своя, а не занятая у системы
}
impl Any {
    fn open() -> Option<Any> {
        // в Wine счётчиков видеокарты нет
        #[cfg(feature = "frames")]
        if std::env::var_os("ISLAND_TEST").is_some() {
            return None;
        }
        unsafe {
            // из нескольких карт берём самую сильную, с наибольшей своей памятью
            let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let d = (0..).map_while(|i| f.EnumAdapters1(i).ok()).filter_map(|a| a.GetDesc1().ok()).filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0).max_by_key(|d| d.DedicatedVideoMemory)?;
            let own = d.DedicatedVideoMemory >= 2 << 30;
            let mut q = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut q) != 0 {
                return None;
            }
            let add = |n| { let mut c = PDH_HCOUNTER::default(); PdhAddEnglishCounterW(q, n, 0, &mut c); c };
            let a = Any {
                q,
                load: add(windows::core::w!("\\GPU Engine(*)\\Utilization Percentage")),
                ded: add(windows::core::w!("\\GPU Adapter Memory(*)\\Dedicated Usage")),
                shr: add(windows::core::w!("\\GPU Adapter Memory(*)\\Shared Usage")),
                luid: d.AdapterLuid,
                key: format!("luid_0x{:08X}_0x{:08X}_", d.AdapterLuid.HighPart, d.AdapterLuid.LowPart),
                name: String::from_utf16_lossy(&d.Description).trim_end_matches('\0').replace("(R)", "").replace("(TM)", ""),
                total: if own { d.DedicatedVideoMemory } else { d.DedicatedVideoMemory + d.SharedSystemMemory } as u64,
                own,
            };
            PdhCollectQueryData(q);
            Some(a)
        }
    }
    fn vals(&self, c: PDH_HCOUNTER) -> Vec<(String, f64)> {
        unsafe {
            let (mut n, mut k) = (0u32, 0u32);
            let fmt = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000);
            PdhGetFormattedCounterArrayW(c, fmt, &mut n, &mut k, None);
            if n == 0 {
                return vec![];
            }
            let mut b = vec![0u64; n as usize / 8 + 1];
            if PdhGetFormattedCounterArrayW(c, fmt, &mut n, &mut k, Some(b.as_mut_ptr() as _)) != 0 {
                return vec![];
            }
            std::slice::from_raw_parts(b.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, k as usize).iter().filter(|x| x.FmtValue.CStatus <= 1).map(|x| (x.szName.to_string().unwrap_or_default(), x.FmtValue.Anonymous.doubleValue)).collect()
        }
    }
    fn read(&self) -> Gpu {
        unsafe { PdhCollectQueryData(self.q); }
        let mem = |c| self.vals(c).iter().filter(|x| format!("{}_", x.0).contains(&self.key)).map(|x| x.1).sum::<f64>();
        let p = self.perf();
        let g = 1073741824.0;
        Gpu {
            name: self.name.clone(),
            load: gpu_load(&self.vals(self.load), &self.key),
            temp: p.map(|p| p.Temperature as f32 / 10.0).filter(|t| (1.0..150.0).contains(t)),
            used: (mem(self.ded) + if self.own { 0.0 } else { mem(self.shr) }) / g,
            total: self.total as f64 / g,
            power: p.filter(|p| p.Power > 0).map(|p| format!("{:.0}% нормы", p.Power as f32 / 10.0)),
            fan: p.filter(|p| p.FanRPM > 0).map(|p| format!("{} об/мин", p.FanRPM)),
        }
    }
    /// Температура, вентилятор и питание от драйвера. Есть не у всех карт.
    fn perf(&self) -> Option<D3DKMT_ADAPTER_PERFDATA> {
        unsafe {
            let mut o = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: self.luid, ..Default::default() };
            if D3DKMTOpenAdapterFromLuid(&mut o).is_err() {
                return None;
            }
            let mut d = D3DKMT_ADAPTER_PERFDATA::default();
            let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: o.hAdapter, Type: KMTQAITYPE_ADAPTERPERFDATA, pPrivateDriverData: &mut d as *mut _ as _, PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32 };
            let ok = D3DKMTQueryAdapterInfo(&mut q).is_ok();
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: o.hAdapter });
            ok.then_some(d)
        }
    }
}
impl Drop for Any {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.q); }
    }
}
#[cfg(feature = "frames")]
pub fn gpu_test() {
    let Some(a) = Any::open() else { return log("видеокарта: нет") };
    std::thread::sleep(Duration::from_millis(1100));
    let g = a.read();
    log(&format!("видеокарта: {} {}, показаний {}, нагрузка {:.1}, память {:.2} из {:.2}, {:?} {:?} {:?}", g.name, a.key, a.vals(a.load).len(), g.load, g.used, g.total, g.temp, g.power, g.fan));
}

pub fn name_of(pid: u32) -> String {
    procs().into_iter().find(|p| p.pid == pid).map_or(String::new(), |p| p.name)
}
pub fn run(sh: Shared) {
    let mut any = None;
    let mut nv = Nv::open();
    let cpu_name = reg_read("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString", true).unwrap_or_default().replace("(R)", "").replace("(TM)", "").replace(" CPU", "");
    let cpu_name = cpu_name.split(" @").next().unwrap_or("").trim().to_string();
    // датчик из отдельного процесса с правами
    let udp = std::net::UdpSocket::bind(("127.0.0.1", SENSOR_PORT)).ok();
    udp.as_ref().map(|u| u.set_nonblocking(true));
    let (mut temp, mut temp_at) = (None, 0.0);
    let mut c0 = cores();
    let mut p0: HashMap<u32, i64> = HashMap::new();
    let mut t0 = Instant::now();
    let mut n = 0u32;
    let mut top = vec![];
    loop {
        let open = sh.open();
        sh.wait(if open { 1000 } else if sh.hidden() { 6000 } else { 3000 });
        if t0.elapsed().as_millis() < 700 {
            continue;
        }
        let c1 = cores();
        let load: Vec<f32> = c0.iter().zip(&c1).map(|(a, b)| { let t = (b.1 - a.1) as f32; if t > 0.0 { (100.0 * (1.0 - (b.0 - a.0) as f32 / t)).clamp(0.0, 100.0) } else { 0.0 } }).collect();
        c0 = c1;
        let cpu = load.iter().sum::<f32>() / load.len().max(1) as f32;
        let dt = t0.elapsed().as_secs_f64();
        t0 = Instant::now();
        if open {
            let ps = procs();
            let nc = load.len().max(1) as f64;
            let mut by: HashMap<String, (f32, f64)> = HashMap::new();
            for p in ps.iter().filter(|p| p.pid != 0 && !p.name.is_empty()) {
                let used = p0.get(&p.pid).map_or(0, |t| p.time - t).max(0) as f64 / 1e7 / dt / nc * 100.0;
                let e = by.entry(p.name.clone()).or_default();
                e.0 += used as f32;
                e.1 += p.mem as f64 / 1048576.0;
            }
            p0 = ps.iter().map(|p| (p.pid, p.time)).collect();
            let mut v: Vec<_> = by.into_iter().map(|(n, (c, m))| (n, c, m)).collect();
            v.sort_by(|a, b| (b.1.round(), b.2).partial_cmp(&(a.1.round(), a.2)).unwrap());
            v.truncate(10);
            top = v;
        } else {
            p0.clear();
        }
        if let Some(u) = &udp {
            let mut b = [0u8; 32];
            while let Ok(n) = u.recv(&mut b) {
                if let Some(t) = std::str::from_utf8(&b[..n]).ok().and_then(|s| s.parse::<f32>().ok()).filter(|t| (1.0..130.0).contains(t)) {
                    (temp, temp_at) = (Some(t), unix());
                }
            }
        }
        if unix() - temp_at > 12.0 {
            temp = None;
        }
        if nv.is_none() && n % 60 == 59 {
            nv = Nv::open();
        }
        if nv.is_some() {
            any = None;
        } else if any.is_none() && n % 20 == 0 {
            any = Any::open();
        }
        n = n.wrapping_add(1);
        let gpu = nv.as_ref().map(|n| n.read()).or(any.as_ref().map(|a| a.read()));
        let mut ms = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let up = unsafe {
            let _ = GlobalMemoryStatusEx(&mut ms);
            GetTickCount64() / 1000
        };
        let g = 1073741824.0;
        sh.with(|m| {
            let mut h = std::mem::take(&mut m.sys.hist);
            let mut gh = std::mem::take(&mut m.sys.ghist);
            h.push(cpu);
            gh.push(gpu.as_ref().map_or(0.0, |g| g.load));
            for v in [&mut h, &mut gh] {
                if v.len() > 60 {
                    v.remove(0);
                }
            }
            m.sys = Sys { cpu_name: cpu_name.clone(), cpu, cores: load, temp, hist: h, ghist: gh, gpu, ram: ((ms.ullTotalPhys - ms.ullAvailPhys) as f64 / g, ms.ullTotalPhys as f64 / g), procs: top.clone(), up };
        });
    }
}

// ---------- температура процессора через подписанный драйвер PawnIO ----------
pub const SENSOR_PORT: u16 = 47812;
const LOAD: u32 = (41394 << 16) | (0x821 << 2);
const EXEC: u32 = (41394 << 16) | (0x841 << 2);
pub fn pawn() -> bool {
    reg_read("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\PawnIO", "DisplayVersion", true).is_some()
}
struct Pawn(HANDLE);
impl Pawn {
    fn open(module: &[u8]) -> Option<Pawn> {
        unsafe {
            let h = CreateFileW(windows::core::w!("\\\\?\\GLOBALROOT\\Device\\PawnIO"), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).ok()?;
            if DeviceIoControl(h, LOAD, Some(module.as_ptr() as _), module.len() as u32, None, 0, None, None).is_err() {
                let _ = CloseHandle(h);
                return None;
            }
            Some(Pawn(h))
        }
    }
    fn call(&self, f: &str, a: u64) -> Option<u64> {
        let mut i = [0u8; 40];
        i[..f.len()].copy_from_slice(f.as_bytes());
        i[32..].copy_from_slice(&a.to_le_bytes());
        let (mut o, mut n) = (0u64, 0u32);
        unsafe { DeviceIoControl(self.0, EXEC, Some(i.as_ptr() as _), 40, Some(&mut o as *mut u64 as _), 8, Some(&mut n), None).ok()? };
        (n == 8).then_some(o)
    }
}
/// Отдельный процесс с правами администратора: только читает температуру и шлёт её острову.
pub fn sensor() {
    if !single("Global\\LEVIATHAN-Island-Sensor") {
        return;
    }
    let amd = reg_read("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "VendorIdentifier", true).is_some_and(|v| v.contains("AMD"));
    let Ok(u) = std::net::UdpSocket::bind("127.0.0.1:0") else { return };
    loop {
        let m: &[u8] = if amd { include_bytes!("../../assets/AMDFamily17.bin") } else { include_bytes!("../../assets/IntelMSR.bin") };
        if let Some(p) = Pawn::open(m) {
            let max = if amd { 0 } else { p.call("ioctl_read_msr", 0x1A2).map_or(100, |v| (v >> 16) & 0xFF) };
            let mut bad = 0;
            while bad < 5 {
                let t = if amd { p.call("ioctl_read_smn", 0x59800).map(amd_temp) } else { p.call("ioctl_read_msr", 0x1B1).and_then(|v| intel_temp(v, max)) };
                match t {
                    Some(t) => {
                        bad = 0;
                        let _ = u.send_to(format!("{t:.1}").as_bytes(), ("127.0.0.1", SENSOR_PORT));
                    }
                    None => bad += 1,
                }
                std::thread::sleep(Duration::from_secs(2));
            }
            unsafe { let _ = CloseHandle(p.0); }
        }
        std::thread::sleep(Duration::from_secs(20));
    }
}
fn intel_temp(v: u64, max: u64) -> Option<f32> {
    (v & 0x8000_0000 != 0).then(|| max as f32 - ((v >> 16) & 0x7F) as f32)
}
fn amd_temp(v: u64) -> f32 {
    let t = ((v >> 21) & 0x7FF) as f32 * 0.125;
    if v & 0x80000 != 0 { t - 49.0 } else { t }
}
const TASK: &str = "LEVIATHAN Island Sensor";
fn sensor_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or("C:\\Program Files".into())).join("LEVIATHAN Island")
}
pub fn sensor_on() -> bool {
    sensor_dir().join("sensor.exe").exists()
}
/// Официальный установщик драйвера, версия 2.2.0. Качаем в папку, куда без прав не записать, и сверяем сумму.
fn pawn_install(d: &std::path::Path) -> Result<(), String> {
    let f = d.join("PawnIO_setup.exe");
    let _ = std::fs::remove_file(&f);
    net::download("https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe", &f, 3_410_960, "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032", |_| {})?;
    let r = quiet(&f.display().to_string(), &["-install", "-silent"]);
    let _ = std::fs::remove_file(&f);
    r.map_err(|e| e.to_string())?;
    if pawn() { Ok(()) } else { Err("драйвер не установился".into()) }
}
/// Запускается с правами администратора. Файл датчика кладём в Program Files:
/// оттуда его не подменит программа без прав.
pub fn sensor_setup(on: bool) {
    let d = sensor_dir();
    let exe = d.join("sensor.exe");
    let _ = quiet("schtasks", &["/End", "/TN", TASK]);
    std::thread::sleep(Duration::from_millis(500));
    if !on {
        let _ = quiet("schtasks", &["/Delete", "/TN", TASK, "/F"]);
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::remove_dir(&d);
        return;
    }
    if !pawn() {
        let _ = std::fs::create_dir_all(&d);
        if let Err(e) = pawn_install(&d) {
            let _ = std::fs::remove_dir(&d);
            return log(&format!("PawnIO: {e}"));
        }
    }
    let r = std::fs::create_dir_all(&d).and_then(|_| std::fs::copy(std::env::current_exe()?, &exe));
    if let Err(e) = r {
        return log(&format!("Датчик не установлен: {e}"));
    }
    let x = format!("<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\"><Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers><Principals><Principal id=\"A\"><GroupId>S-1-5-32-544</GroupId><RunLevel>HighestAvailable</RunLevel></Principal></Principals><Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>7</Priority></Settings><Actions Context=\"A\"><Exec><Command>{}</Command><Arguments>--sensor</Arguments></Exec></Actions></Task>", exe.display().to_string().replace('&', "&amp;"));
    let f = d.join("task.xml");
    let b: Vec<u8> = std::iter::once(0xFEFFu16).chain(x.encode_utf16()).flat_map(|c| c.to_le_bytes()).collect();
    let _ = std::fs::write(&f, b);
    let _ = quiet("schtasks", &["/Create", "/TN", TASK, "/XML", &f.display().to_string(), "/F"]);
    let _ = std::fs::remove_file(&f);
    let _ = quiet("schtasks", &["/Run", "/TN", TASK]);
}

#[cfg(test)]
mod t {
    #[test]
    fn temps() {
        assert_eq!(super::intel_temp(0x8000_0000 | 39 << 16, 100), Some(61.0));
        assert_eq!(super::intel_temp(39 << 16, 100), None);
        assert_eq!(super::amd_temp(488 << 21), 61.0);
        assert_eq!(super::amd_temp((880 << 21) | 0x80000), 61.0);
    }
}
