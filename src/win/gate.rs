//! VPN на вкладке: WARP одной кнопкой и другие страны через VPN Gate.
//! К VPN Gate Windows подключается сама по SSTP, ставить ничего не нужно.
use super::*;
use crate::model::*;
use std::net::{SocketAddr, TcpStream};

const NAME: &str = "LEVIATHAN VPN Gate";
static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static LIST: Mutex<Vec<Srv>> = Mutex::new(Vec::new());

/// Как мир видит этот компьютер: (адрес, страна, идёт ли через WARP).
fn trace(host: &str) -> Option<(String, String, bool)> {
    let (c, b) = net::http("GET", &format!("https://{host}/cdn-cgi/trace"), "", None, 1 << 16).ok()?;
    if c != 200 { return None }
    trace_parse(&String::from_utf8_lossy(&b))
}
/// Через медленный сервер ответ может идти полминуты: столько не ждём.
fn trace_in(host: &'static str, secs: u64) -> Option<(String, String, bool)> {
    let (tx, rx) = channel();
    std::thread::spawn(move || { let _ = tx.send(trace(host)); });
    rx.recv_timeout(Duration::from_secs(secs)).ok().flatten()
}
const V4: &str = "1.1.1.1";
const ANY: &str = "www.cloudflare.com";

pub fn list(sh: Shared) {
    if sh.with(|m| std::mem::replace(&mut m.gate_load, true)) {
        return;
    }
    std::thread::spawn(move || {
        let r = load();
        sh.with(|m| {
            m.gate_load = false;
            m.gate_at = unix();
            match r {
                Ok(c) => { m.gate_err.clear(); m.countries = c }
                Err(e) => { log(&format!("VPN Gate: {e}")); m.gate_err = e }
            }
        });
    });
}
fn load() -> Result<Vec<(String, String, usize)>, String> {
    let (c, b) = net::http("GET", "https://www.vpngate.net/api/iphone/", "", None, 16 << 20)?;
    if c != 200 {
        return Err(format!("VPN Gate ответил ошибкой {c}"));
    }
    let l = gate_parse(&String::from_utf8_lossy(&b));
    if l.is_empty() {
        return Err("Список серверов пуст, попробуй позже".into());
    }
    let c = gate_countries(&l);
    *LIST.lock().unwrap() = l;
    Ok(c)
}
fn ps(cmd: &str) -> bool {
    quiet("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", cmd]).unwrap_or(false)
}
/// rasdial умеет ждать минуту: столько не нужно.
fn dial(a: &[&str], secs: u64) -> Option<i32> {
    use std::os::windows::process::CommandExt;
    let n = std::process::Stdio::null;
    let mut c = std::process::Command::new("rasdial").args(a).creation_flags(0x0800_0000).stdin(n()).stdout(n()).stderr(n()).spawn().ok()?;
    let t = Instant::now();
    loop {
        if let Ok(Some(s)) = c.try_wait() {
            return s.code();
        }
        if t.elapsed().as_secs() >= secs || CANCEL.load(Ordering::SeqCst) {
            let _ = c.kill();
            let _ = c.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
pub fn drop_gate() {
    let _ = quiet("rasdial", &[NAME, "/disconnect"]);
}
/// При удалении программы убираем и свой профиль VPN.
pub fn forget() {
    drop_gate();
    ps(&format!("Get-VpnConnection | Where-Object Name -eq '{NAME}' | Remove-VpnConnection -Force"));
}
fn try_one(s: &Srv, before: &Option<(String, String, bool)>, step: &dyn Fn(&str)) -> Result<(String, bool), String> {
    let ip = format!("{}:{}", s.ip, s.port).parse::<SocketAddr>().map_err(|e| e.to_string())?;
    TcpStream::connect_timeout(&ip, Duration::from_millis(2500)).map_err(|_| "не отвечает".to_string())?;
    let host = if s.port == 443 { format!("{}.opengw.net", s.host) } else { format!("{}.opengw.net:{}", s.host, s.port) };
    // host и port проверены при разборе списка: в команду попадают только буквы, цифры и дефис
    if !ps(&format!("$ErrorActionPreference='Stop'; Get-VpnConnection | Where-Object Name -eq '{NAME}' | Remove-VpnConnection -Force; Add-VpnConnection -Name '{NAME}' -ServerAddress '{host}' -TunnelType Sstp -AuthenticationMethod MSChapv2 -EncryptionLevel Optional -Force")) {
        return Err("Windows не создала подключение".into());
    }
    step("профиль создан");
    match dial(&[NAME, "vpn", "vpn"], 20) {
        Some(0) => step("соединение есть"),
        c => { drop_gate(); return Err(format!("rasdial {c:?}")) }
    }
    // подключиться мало: интернет должен идти именно через сервер
    for _ in 0..2 {
        if let Some((ip, cc, _)) = trace_in(V4, 5) {
            if before.as_ref().is_some_and(|b| b.0 == ip) {
                break;
            }
            let leak = trace_in(ANY, 4).is_some_and(|t| t.0.contains(':'));
            return Ok((cc, leak));
        }
        std::thread::sleep(Duration::from_millis(700));
    }
    drop_gate();
    Err("подключился, но интернет через него не идёт или еле ползёт".into())
}
fn gate(sh: &Shared, cc: &str, skip: &str) -> Result<(), String> {
    let t = Instant::now();
    let step = |s: &str| log(&format!("VPN: {s}, {:.1} с", t.elapsed().as_secs_f32()));
    if warp::here() && warp::connected() {
        warp::set(false);
    }
    drop_gate();
    step("прошлое отключено");
    if LIST.lock().unwrap().is_empty() || sh.with_quiet(|m| unix() - m.gate_at > 1200.0) {
        sh.with(|m| m.vpn_busy = "Качаю список".into());
        let c = load();
        step("список получен");
        sh.with(|m| if let Ok(c) = &c { m.countries = c.clone(); m.gate_at = unix(); });
        if LIST.lock().unwrap().is_empty() {
            c?;
        }
    }
    let l: Vec<Srv> = LIST.lock().unwrap().iter().filter(|s| s.cc == cc && s.host != skip).take(8).cloned().collect();
    let n = l.len();
    let before = trace_in(V4, 5);
    for (i, s) in l.iter().enumerate() {
        if CANCEL.load(Ordering::SeqCst) {
            return Err(String::new());
        }
        sh.with(|m| m.vpn_busy = format!("Сервер {} из {n}", i + 1));
        match try_one(s, &before, &step) {
            Ok((exit, leak)) => {
                log(&format!("VPN Gate: {} ({cc}), выход {exit}, мимо идёт IPv6: {leak}", s.host));
                let v = vpn();
                sh.with(|m| { m.gate = Some((cc.into(), s.host.clone())); m.exit = exit; m.leak = leak; m.vpn = v.or(Some(NAME.into())); });
                return Ok(());
            }
            Err(e) => log(&format!("VPN Gate {} ({cc}): {e}", s.host)),
        }
    }
    Err(if CANCEL.load(Ordering::SeqCst) { String::new() } else { "Живых серверов не нашлось, выбери другую страну".into() })
}
fn warp_on(sh: &Shared) -> Result<(), String> {
    drop_gate();
    sh.with(|m| m.gate = None);
    if !warp::here() {
        sh.with(|m| m.vpn_busy = "Ставлю WARP".into());
        if !warp::install() {
            open("https://one.one.one.one/");
            return Err("WARP не поставился, открыл его сайт".into());
        }
        sh.with(|m| m.warp = true);
        // служба поднимается не сразу
        std::thread::sleep(Duration::from_secs(3));
    }
    sh.with(|m| m.vpn_busy = "Подключаю WARP".into());
    if !warp::set(true) {
        return Err("WARP не подключился. Возможно, его блокирует провайдер".into());
    }
    for _ in 0..5 {
        if let Some((_, cc, true)) = trace(ANY) {
            let v = vpn();
            sh.with(|m| { m.exit = cc; m.leak = false; m.vpn = v.or(Some("CloudflareWARP".into())); });
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    warp::set(false);
    Err("WARP включился, но интернет через него не идёт. Выключил".into())
}
/// what: «warp» или код страны.
pub fn on(sh: Shared, what: String, skip: String) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    CANCEL.store(false, Ordering::SeqCst);
    sh.with(|m| { m.vpn_busy = "Подключаю".into(); m.vpn_err.clear(); });
    std::thread::spawn(move || {
        let again = !skip.is_empty();
        let r = if what == "warp" { warp_on(&sh) } else { gate(&sh, &what, &skip) };
        let v = if r.is_err() { Some(vpn()) } else { None };
        sh.with(|m| {
            m.vpn_busy.clear();
            if let Some(v) = v { m.vpn = v }
            match r {
                Ok(_) => {
                    m.cfg.vpn = what.clone();
                    m.vpn_save = true;
                    m.toast("shield", format!("VPN включён, выход: {}", country(&m.exit)), Some(true));
                }
                Err(e) => {
                    m.gate = None;
                    if !e.is_empty() {
                        log(&format!("VPN: {e}"));
                        let t = if again { "VPN отвалился, интернет идёт напрямую".to_string() } else { "VPN не подключился".into() };
                        m.vpn_err = if again { t.clone() } else { e };
                        m.toast("shield", t, Some(false));
                    }
                }
            }
        });
        BUSY.store(false, Ordering::SeqCst);
    });
}
pub fn off(sh: Shared) {
    if BUSY.load(Ordering::SeqCst) {
        CANCEL.store(true, Ordering::SeqCst);
        return sh.with(|m| m.vpn_busy = "Отменяю".into());
    }
    BUSY.store(true, Ordering::SeqCst);
    std::thread::spawn(move || {
        let g = sh.with(|m| { m.vpn_busy = "Выключаю".into(); m.vpn_err.clear(); m.gate.take() });
        if g.is_some() { drop_gate() }
        if warp::here() && warp::connected() { warp::set(false); }
        std::thread::sleep(Duration::from_millis(400));
        let v = vpn();
        sh.with(|m| {
            m.vpn_busy.clear();
            m.leak = false;
            m.exit.clear();
            m.vpn = v;
            if m.vpn.is_some() { m.vpn_err = "Работает другой VPN, выключи его в его программе".into() } else { m.toast("shield", "VPN выключен", Some(true)) }
        });
        BUSY.store(false, Ordering::SeqCst);
    });
}
/// Раз в полминуты: живой ли сервер. Умер, значит ищем другой в той же стране.
pub fn watch(sh: &Shared, bad: &mut u32) {
    let Some((cc, host)) = sh.with_quiet(|m| m.gate.clone()) else { *bad = 0; return };
    if BUSY.load(Ordering::SeqCst) {
        return;
    }
    if vpn().is_some() && trace_in(V4, 10).is_some() {
        *bad = 0;
        return;
    }
    *bad += 1;
    if (*bad >= 2 || vpn().is_none()) && sh.with_quiet(|m| m.gate.is_some()) {
        *bad = 0;
        log(&format!("VPN Gate: {host} пропал"));
        sh.with(|m| m.toast("shield", "Сервер VPN пропал, ищу другой", Some(false)));
        on(sh.clone(), cc, host);
    }
}

#[cfg(feature = "frames")]
pub fn selftest(warp_too: bool) {
    let sh = Shared(Arc::new(Inner { m: Mutex::new(Model::default()), hwnd: AtomicIsize::new(0), open: AtomicBool::new(false), hidden: AtomicBool::new(false), cv: Default::default() }));
    log(&format!("vpn до: {:?} {:?}", trace(V4), trace(ANY)));
    let wait = |s: &str| {
        let t = Instant::now();
        while BUSY.load(Ordering::SeqCst) && t.elapsed().as_secs() < 240 { std::thread::sleep(Duration::from_millis(100)) }
        sh.with(|m| log(&format!("vpn {s}: {:.1} с, сеть {:?}, сервер {:?}, выход {:?}, мимо {}, ошибка {:?}, сообщение {:?}", t.elapsed().as_secs_f32(), m.vpn, m.gate, m.exit, m.leak, m.vpn_err, m.toast.as_ref().map(|t| t.text.clone()))));
    };
    for cc in ["JP", "KR"] {
        on(sh.clone(), cc.into(), String::new());
        wait(cc);
        log(&format!("vpn проверка: {:?}", trace(V4)));
    }
    log(&format!("vpn страны: {:?}", sh.with(|m| m.countries.clone())));
    // сервер «пропал»: рвём связь за спиной у острова
    drop_gate();
    let mut bad = 0;
    std::thread::sleep(Duration::from_secs(1));
    watch(&sh, &mut bad);
    wait("после обрыва");
    off(sh.clone());
    wait("выключен");
    log(&format!("vpn после: {:?}", trace(V4)));
    if warp_too {
        on(sh.clone(), "warp".into(), String::new());
        wait("warp");
        log(&format!("vpn warp: {:?}", trace(ANY)));
        off(sh.clone());
        wait("warp выключен");
        log(&format!("vpn конец: {:?}", trace(ANY)));
    }
}
