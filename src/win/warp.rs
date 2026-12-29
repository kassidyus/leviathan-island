//! Бесплатный VPN Cloudflare WARP: ставим официальную программу и управляем ей через её же команды.
use super::*;
use std::os::windows::process::CommandExt;

fn cli() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or("C:\\Program Files".into())).join("Cloudflare\\Cloudflare WARP\\warp-cli.exe")
}
pub fn here() -> bool {
    cli().is_file()
}
fn run(a: &[&str]) -> (bool, String) {
    match std::process::Command::new(cli()).arg("--accept-tos").args(a).creation_flags(0x0800_0000).stdin(std::process::Stdio::null()).output() {
        Ok(o) => {
            let t = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            if !o.status.success() {
                log(&format!("WARP {a:?}: {}", t.trim()));
            }
            (o.status.success(), t)
        }
        Err(e) => { log(&format!("WARP: {e}")); (false, String::new()) }
    }
}
/// «Status update: Connected». Слово Disconnected содержит другое, поэтому сверяем целиком.
pub fn is_on(t: &str) -> bool {
    t.split(|c: char| !c.is_alphabetic()).any(|w| w == "Connected")
}
pub fn connected() -> bool {
    is_on(&run(&["status"]).1)
}
pub fn set(on: bool) -> bool {
    if !on {
        return run(&["disconnect"]).0;
    }
    if !run(&["registration", "show"]).0 {
        run(&["registration", "new"]);
    }
    run(&["mode", "warp"]);
    if !run(&["connect"]).0 {
        return false;
    }
    for _ in 0..25 {
        if connected() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(800));
    }
    // висящее подключение хуже выключенного: может оставить без интернета
    run(&["disconnect"]);
    false
}
pub fn install() -> bool {
    if here() {
        return true;
    }
    let r = quiet("winget", &["install", "--id", "Cloudflare.Warp", "-e", "--silent", "--accept-source-agreements", "--accept-package-agreements"]);
    log(&format!("Установка WARP: {r:?}, на месте: {}", here()));
    here()
}
pub fn get(sh: Shared) {
    if sh.with(|m| std::mem::replace(&mut m.warp_busy, true)) {
        return;
    }
    std::thread::spawn(move || {
        let ok = install();
        sh.with(|m| {
            m.warp_busy = false;
            m.warp = ok;
            if ok { m.toast("shield", "WARP готов, можно включать", Some(true)) } else { m.toast("shield", "Не вышло, открываю сайт WARP", Some(false)) }
        });
        if !ok {
            open("https://one.one.one.one/");
        }
    });
}
