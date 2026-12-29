//! Вход «Sign in with ChatGPT»: чат отвечает за счёт подписки человека, без ключа.
//! Порядок шагов и адреса взяты из developers.openai.com/siwc/token-sharing-open-source.
use super::*;
use serde_json::Value;
use std::io::{Read, Write};
use std::sync::atomic::AtomicU64;

const AUTH: &str = "https://auth.openai.com";
const API: &str = "https://api.openai.com/v1";
const PLAN: &str = "chatgpt.tokens.use.direct";

/// Всё о входе. Лежит отдельно от настроек: ключи меняются сами, пока окно занято своим.
#[derive(serde::Serialize, serde::Deserialize, Default, Clone)]
#[serde(default)]
struct Cred {
    host: String, // постоянный номер этой установки, не секрет
    client: String,
    sub: String,
    email: String,
    id: String,
    access: String,
    refresh: String,
    till: f64,
    model: String,
}
type Guard = std::sync::MutexGuard<'static, Option<Cred>>;
static CRED: Mutex<Option<Cred>> = Mutex::new(None);
static TRY: AtomicU64 = AtomicU64::new(0); // номер попытки входа: новая отменяет прошлую

fn file() -> std::path::PathBuf {
    data_dir().join("chatgpt.dat")
}
fn lock() -> Guard {
    let mut g = CRED.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(std::fs::read(file()).ok().and_then(|b| crypt(&b, false)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
    }
    g
}
fn keep(c: &Cred) -> Result<(), String> {
    let b = crypt(&serde_json::to_vec(c).unwrap_or_default(), true).ok_or("Windows не зашифровал вход")?;
    write(&file(), &b).map_err(|e| format!("Вход не сохранился: {e}"))
}
/// Чей вход, если он есть. Почта прикрыта: окно может попасть на стрим.
pub fn who() -> Option<String> {
    let g = lock();
    g.as_ref().filter(|c| !c.refresh.is_empty()).map(|c| crate::ai::mask(&c.email))
}
fn rnd<const N: usize>() -> Result<[u8; N], String> {
    use windows::Win32::Security::Cryptography::*;
    let mut b = [0u8; N];
    if unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_err() { Err("Нет случайных чисел".into()) } else { Ok(b) }
}
fn form(f: &[(&str, &str)]) -> String {
    f.iter().map(|(k, v)| format!("{k}={}", net::enc(v))).collect::<Vec<_>>().join("&")
}
fn post(path: &str, f: &[(&str, &str)]) -> Result<(u32, Value), String> {
    let (c, b) = net::http("POST", &format!("{AUTH}{path}"), "content-type: application/x-www-form-urlencoded\r\naccept: application/json", Some(form(f).as_bytes()), 1 << 20)?;
    Ok((c, serde_json::from_slice(&b).unwrap_or_default()))
}

pub fn cancel(sh: &Shared) {
    TRY.fetch_add(1, Ordering::SeqCst);
    sh.with(|m| { m.gpt_wait = false; m.key_msg[AI_GPT].clear() });
}
pub fn login(sh: Shared) {
    let n = TRY.fetch_add(1, Ordering::SeqCst) + 1;
    sh.with(|m| { m.gpt_wait = true; m.key_msg[AI_GPT] = "Жду вход в браузере".into() });
    std::thread::spawn(move || {
        let r = flow(n);
        if TRY.load(Ordering::SeqCst) != n {
            return;
        }
        if let Err(e) = &r { log(&format!("Вход ChatGPT: {e}")) }
        sh.with(|m| {
            m.gpt_wait = false;
            match r {
                Ok(()) => { m.gpt = who(); m.key_msg[AI_GPT].clear(); m.ai_err.clear(); m.gpt_done = true }
                Err(e) => m.key_msg[AI_GPT] = e,
            }
        });
    });
}
fn flow(n: u64) -> Result<(), String> {
    let old = {
        let mut g = lock();
        let c = g.as_mut().unwrap();
        if c.host.is_empty() {
            let mut b = rnd::<16>()?;
            b[6] = b[6] & 15 | 64;
            b[8] = b[8] & 63 | 128;
            let h = hexs(&b);
            c.host = format!("urn:uuid:{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]);
            keep(c)?;
        }
        c.clone()
    };
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "Не открылся порт для ответа браузера")?;
    let back = format!("http://127.0.0.1:{}/auth/callback", l.local_addr().map_err(|e| e.to_string())?.port());
    let (ver, state, nonce) = (crate::ai::b64(&rnd::<32>()?), crate::ai::b64(&rnd::<32>()?), crate::ai::b64(&rnd::<32>()?));
    let chal = crate::ai::b64(&unhex(&net::sha256(ver.as_bytes())));
    let first = old.client.is_empty();
    let mut q = vec![("client_id", if first { "dynamic_agent_client" } else { &old.client }), ("ext_agent_host_id", &old.host), ("response_type", "code"), ("redirect_uri", &back), ("scope", "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct"), ("resource", API), ("state", &state), ("nonce", &nonce), ("code_challenge_method", "S256"), ("code_challenge", &chal)];
    if first {
        q.push(("agent_name_hint", "LEVIATHAN Island"));
    }
    open(&format!("{AUTH}/api/accounts/authorize?{}", form(&q)));
    let a = wait(&l, n, &state)?;
    let get = |k: &str| a.iter().find(|x| x.0 == k).map(|x| x.1.clone()).filter(|v| !v.is_empty());
    if let Some(e) = get("error") {
        return Err(if e == "access_denied" { "Вход отменён".into() } else { format!("OpenAI отказал: {}", e.chars().take(60).collect::<String>()) });
    }
    let client = match (get("client_id"), first) {
        (Some(c), true) => c,
        (Some(c), false) if c != old.client => return Err("OpenAI вернул чужую регистрацию, войди ещё раз".into()),
        (None, true) => return Err("OpenAI не зарегистрировал программу, попробуй ещё раз".into()),
        _ => old.client.clone(),
    };
    let code = get("code").ok_or("OpenAI не прислал код входа")?;
    let (c, v) = post("/api/accounts/oauth/token", &[("grant_type", "authorization_code"), ("client_id", &client), ("code", &code), ("code_verifier", &ver), ("redirect_uri", &back), ("resource", API)])?;
    if c != 200 {
        return Err(format!("OpenAI не принял вход, код {c}. Попробуй ещё раз"));
    }
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let id = s("id_token");
    let (sub, email) = person(&id, &client, &nonce)?;
    if !first && !old.sub.is_empty() && old.sub != sub {
        return Err("Это другой аккаунт. Сначала выйди из прежнего".into());
    }
    if !s("scope").split_whitespace().any(|x| x == PLAN) {
        return Err("Не разрешено пользоваться подпиской. Войди ещё раз и поставь это разрешение".into());
    }
    let mut new = Cred { host: old.host, client, sub, email, id, access: s("access_token"), refresh: s("refresh_token"), till: unix() + v["expires_in"].as_f64().unwrap_or(3600.0), model: String::new() };
    if new.access.is_empty() || new.refresh.is_empty() {
        return Err("OpenAI прислал неполный ответ, попробуй ещё раз".into());
    }
    new.model = model(&new.access)?;
    let mut g = lock();
    if TRY.load(Ordering::SeqCst) != n {
        return Err("Вход отменён".into());
    }
    keep(&new)?;
    *g = Some(new);
    Ok(())
}
/// Ждём, когда браузер вернётся на наш адрес с нужной меткой. Чужие запросы пропускаем.
fn wait(l: &std::net::TcpListener, n: u64, state: &str) -> Result<Vec<(String, String)>, String> {
    let _ = l.set_nonblocking(true);
    let end = Instant::now() + Duration::from_secs(600);
    while Instant::now() < end {
        if TRY.load(Ordering::SeqCst) != n {
            return Err("Вход отменён".into());
        }
        let Ok((mut s, _)) = l.accept() else {
            std::thread::sleep(Duration::from_millis(150));
            continue;
        };
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
        let (mut b, mut t) = (vec![], [0u8; 4096]);
        while b.len() < 65536 && !b.windows(4).any(|x| x == b"\r\n\r\n") {
            match s.read(&mut t) {
                Ok(k) if k > 0 => b.extend_from_slice(&t[..k]),
                _ => break,
            }
        }
        let a = crate::ai::callback(&String::from_utf8_lossy(&b)).filter(|a| a.iter().any(|x| x.0 == "state" && x.1 == state));
        let (code, text) = if a.is_some() { ("200 OK", "Готово. Вернись в LEVIATHAN Island, эту вкладку можно закрыть.") } else { ("404 Not Found", "") };
        let page = format!("<!doctype html><meta charset=utf-8><title>LEVIATHAN Island</title><body style=\"background:#050507;color:#f2f1ec;font:20px system-ui;display:grid;place-items:center;height:90vh\">{text}");
        let _ = s.write_all(format!("HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len()).as_bytes());
        if let Some(a) = a {
            return Ok(a);
        }
    }
    Err("Вход не завершён за 10 минут, попробуй ещё раз".into())
}
/// Проверяем подпись и содержимое удостоверения, получаем номер и почту.
fn person(id: &str, client: &str, nonce: &str) -> Result<(String, String), String> {
    let bad = || "Подпись OpenAI не сошлась, вход не принят".to_string();
    let (kid, signed, sig, body) = crate::ai::jwt(id).ok_or_else(bad)?;
    let (c, b) = net::http("GET", &format!("{AUTH}/.well-known/jwks.json"), "", None, 1 << 20)?;
    if c != 200 {
        return Err(format!("OpenAI не отдал ключи подписи, код {c}"));
    }
    let v: Value = serde_json::from_slice(&b).unwrap_or_default();
    let k = v["keys"].as_array().into_iter().flatten().find(|k| k["kid"] == kid.as_str() && k["kty"] == "RSA").ok_or_else(bad)?;
    let part = |n: &str| crate::ai::unb64(k[n].as_str().unwrap_or(""));
    if !rsa(&part("n").ok_or_else(bad)?, &part("e").ok_or_else(bad)?, &unhex(&net::sha256(signed.as_bytes())), &sig) {
        return Err(bad());
    }
    crate::ai::claims(&body, AUTH, client, nonce, unix()).map_err(|e| { log(&format!("Удостоверение ChatGPT: {e}")); bad() })
}
/// RS256 средствами Windows.
fn rsa(n: &[u8], e: &[u8], hash: &[u8], sig: &[u8]) -> bool {
    use windows::Win32::Security::Cryptography::*;
    let n = &n[n.iter().take_while(|b| **b == 0).count()..];
    if n.len() < 256 || e.is_empty() || hash.len() != 32 {
        return false;
    }
    let mut b = vec![];
    for x in [0x31415352u32, n.len() as u32 * 8, e.len() as u32, n.len() as u32, 0, 0] {
        b.extend_from_slice(&x.to_le_bytes());
    }
    b.extend_from_slice(e);
    b.extend_from_slice(n);
    unsafe {
        let mut k = BCRYPT_KEY_HANDLE::default();
        if BCryptImportKeyPair(BCRYPT_RSA_ALG_HANDLE, None, BCRYPT_RSAPUBLIC_BLOB, &mut k, &b, 0).is_err() {
            return false;
        }
        let p = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
        let r = BCryptVerifySignature(k, Some(&p as *const _ as _), hash, sig, BCRYPT_PAD_PKCS1);
        let _ = BCryptDestroyKey(k);
        r.is_ok()
    }
}
/// Модель из списка аккаунта: лёгкая, чтобы беречь лимит, иначе первая.
fn model(token: &str) -> Result<String, String> {
    let (c, b) = net::http("GET", &format!("{API}/models"), &format!("authorization: Bearer {token}"), None, 4 << 20)?;
    let v: Value = serde_json::from_slice(&b).unwrap_or_default();
    if c != 200 {
        return Err(crate::ai::fail(c, &v));
    }
    crate::ai::pick(&v).ok_or("В этой подписке нет доступных моделей".into())
}
/// Живой пропуск. Обновляем под замком: старый ключ обновления годится один раз.
fn token(force: Option<&str>) -> Result<(String, String), String> {
    let mut g = lock();
    let c = g.as_mut().unwrap();
    if c.refresh.is_empty() {
        return Err("Войди в ChatGPT заново".into());
    }
    if c.till - 120.0 < unix() || force == Some(c.access.as_str()) {
        let (s, v) = post("/api/accounts/oauth/token", &[("grant_type", "refresh_token"), ("client_id", &c.client), ("refresh_token", &c.refresh), ("resource", API)])?;
        if s != 200 {
            let e = v["error"]["code"].as_str().or(v["error"].as_str()).unwrap_or("");
            log(&format!("Обновление входа ChatGPT: {s} {e}"));
            if ["invalid_grant", "invalid_refresh_token", "token_expired", "refresh_token_expired", "refresh_token_invalidated", "refresh_token_reused"].contains(&e) {
                c.refresh.clear();
                c.access.clear();
                let _ = keep(c);
                return Err("Вход в ChatGPT устарел, войди заново".into());
            }
            return Err("ChatGPT не обновил вход, попробуй чуть позже".into());
        }
        if let Some(t) = v["access_token"].as_str() { c.access = t.into() }
        if let Some(t) = v["refresh_token"].as_str() { c.refresh = t.into() }
        if let Some(t) = v["id_token"].as_str() { c.id = t.into() }
        c.till = unix() + v["expires_in"].as_f64().unwrap_or(3600.0);
        if let Err(e) = keep(c) { log(&e) }
    }
    Ok((c.access.clone(), c.model.clone()))
}
pub fn ask(sys: &str, msgs: &[(bool, String)]) -> Result<String, String> {
    let (mut t, mut m) = token(None)?;
    let (mut light, mut fresh, mut other) = (true, false, false);
    loop {
        let b = crate::ai::plan(&m, sys, msgs, light).to_string();
        let (c, r) = net::http("POST", &format!("{API}/responses"), &format!("content-type: application/json\r\naccept: text/event-stream\r\nauthorization: Bearer {t}"), Some(b.as_bytes()), 8 << 20)?;
        if c == 200 {
            return crate::ai::stream(&String::from_utf8_lossy(&r));
        }
        let v: Value = serde_json::from_slice(&r).unwrap_or_default();
        log(&format!("ChatGPT: {c} {} {}", v["error"]["code"].as_str().unwrap_or(""), v["error"]["param"].as_str().unwrap_or("")));
        if c == 401 && !fresh {
            fresh = true;
            t = token(Some(&t))?.0;
        } else if c == 400 && light {
            light = false;
        } else if matches!(c, 400 | 404) && !other {
            // модель убрали из подписки: берём из свежего списка
            other = true;
            let n = model(&t)?;
            if n == m {
                return Err(crate::ai::fail(c, &v));
            }
            m = n;
            if let Some(x) = lock().as_mut() {
                x.model = m.clone();
                let _ = keep(x);
            }
        } else {
            return Err(crate::ai::fail(c, &v));
        }
    }
}
/// Выйти: здесь всё стираем сразу, у OpenAI отзываем следом.
pub fn logout() {
    TRY.fetch_add(1, Ordering::SeqCst);
    let old = {
        let mut g = lock();
        let c = g.take().unwrap_or_default();
        let new = Cred { host: c.host.clone(), ..Default::default() };
        if keep(&new).is_err() {
            let _ = std::fs::remove_file(file());
        }
        *g = Some(new);
        c
    };
    if !old.refresh.is_empty() {
        let r = post("/api/accounts/oauth/revoke", &[("client_id", &old.client), ("token", &old.refresh), ("token_type_hint", "refresh_token")]);
        if !matches!(r, Ok((200, _))) { log("ChatGPT: вход стёрт здесь, но отозвать его на сайте не вышло") }
    }
}
#[cfg(feature = "frames")]
pub fn selftest() {
    // подпись из примера A.2 в RFC 7515
    let n = "ofgWCuLjybRlzo0tZWJjNiuSfb4p4fAkd_wWJcyQoTbji9k0l8W26mPddxHmfHQp-Vaw-4qPCJrcS2mJPMEzP1Pt0Bm4d4QlL-yRT-SFd2lZS-pCgNMsD1W_YpRPEwOWvG6b32690r2jZ47soMZo9wGzjb_7OMg0LOL-bSf63kpaSHSXndS5z5rexMdbBYUsLA9e-KXBdQOS-UTo7WTBEMa2R2CapHg665xsmtdVMTBQY4uDZlxvb3qCo5ZwKh9kG4LT6_I5IhlJH7aGhyxXFvUK-DWNmoudF8NAco9_h9iaGNj8q2ethFkMLs91kzk2PAcDTW9gb54h4FRWyuXpoQ";
    let d = "eyJhbGciOiJSUzI1NiJ9.eyJpc3MiOiJqb2UiLA0KICJleHAiOjEzMDA4MTkzODAsDQogImh0dHA6Ly9leGFtcGxlLmNvbS9pc19yb290Ijp0cnVlfQ";
    let s = "cC4hiUPoj9Eetdgtv3hF80EGrhuB__dzERat0XF9g2VtQgr9PJbu3XOiZj5RZmh7AAuHIm4Bh-0Qc_lF5YKt_O8W2Fp5jujGbds9uJdbF9CUAr7t1dnZcAcQjbKBYNX4BAynRFdiuB--f_nZLgrnbyTyWzO75vRK5h6xBArLIARNPvkSjtQBMHlb1L07Qe7K0GarZRmB_eSN9383LcOLn6_dO--xi12jzDwusC-eOkHWEsqtFZESc6BfI7noOPqvhJ1phCnvWh6IeYI2w9QOYEUipUTI8np6LbgGY9Fs98rqVt5AXLIhWkWywlVmtVrBp0igcN_IoypGlUPQGe77Rw";
    let u = |x: &str| crate::ai::unb64(x).unwrap();
    let h = |x: &str| unhex(&net::sha256(x.as_bytes()));
    log(&format!("подпись: верная {}, подменённая {}", rsa(&u(n), &u("AQAB"), &h(d), &u(s)), rsa(&u(n), &u("AQAB"), &h(&d.replace("eyJpc3", "eyJpc4")), &u(s))));
    // браузер возвращается: сначала чужая метка, потом наша
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let a = l.local_addr().unwrap();
    let t = std::thread::spawn(move || ["/favicon.ico", "/auth/callback?code=1&state=bad", "/auth/callback?code=a%2Fb&state=good&client_id=oaiapp_1"].map(|p| {
        let mut s = std::net::TcpStream::connect(a).unwrap();
        let _ = s.write_all(format!("GET {p} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes());
        let mut o = String::new();
        let _ = s.read_to_string(&mut o);
        o.lines().next().unwrap_or("").to_string()
    }));
    let r = wait(&l, TRY.load(Ordering::SeqCst), "good");
    log(&format!("возврат из браузера: {r:?} {:?}", t.join().unwrap_or_default()));
    // шифрование и чтение входа обратно
    let c = Cred { host: "h".into(), refresh: "r".into(), email: "kassidy@mail.com".into(), ..Default::default() };
    let saved = std::fs::read(file()).ok();
    let k = keep(&c);
    *CRED.lock().unwrap() = None;
    log(&format!("вход на диске: {k:?} {:?}, открытым текстом {}", who(), std::fs::read(file()).unwrap_or_default().windows(7).any(|w| w == b"kassidy")));
    match saved { Some(b) => { let _ = std::fs::write(file(), b); } None => { let _ = std::fs::remove_file(file()); } }
    *CRED.lock().unwrap() = None;
    let (c, b) = net::http("GET", &format!("{AUTH}/.well-known/jwks.json"), "", None, 1 << 20).unwrap_or_default();
    let v: Value = serde_json::from_slice(&b).unwrap_or_default();
    log(&format!("ключи OpenAI: {c}, {:?}", v["keys"].as_array().map(|k| k.iter().map(|k| (k["kty"].clone(), k["alg"].clone())).collect::<Vec<_>>())));
    for (p, f) in [("token", vec![("grant_type", "authorization_code"), ("client_id", "x"), ("code", "x"), ("code_verifier", "x"), ("redirect_uri", "http://127.0.0.1:1455/auth/callback"), ("resource", API)]), ("token", vec![("grant_type", "refresh_token"), ("client_id", "x"), ("refresh_token", "x"), ("resource", API)])] {
        log(&format!("{p}: {:?}", post(&format!("/api/accounts/oauth/{p}"), &f)));
    }
}
