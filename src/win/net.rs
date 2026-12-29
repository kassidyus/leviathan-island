//! Сеть: HTTPS через системный WinHTTP, погода, слова песен, ИИ, обновления.
use super::*;
use crate::model::*;
use serde_json::{json, Value};
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::*;

struct H(*mut core::ffi::c_void);
impl Drop for H {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { let _ = WinHttpCloseHandle(self.0); }
        }
    }
}
pub fn http(method: &str, url: &str, head: &str, body: Option<&[u8]>, max: usize) -> Result<(u32, Vec<u8>), String> {
    let mut out = vec![];
    let c = fetch(method, url, head, body, &mut |_, b| {
        out.extend_from_slice(b);
        if out.len() > max { Err("Ответ слишком большой".into()) } else { Ok(()) }
    })?;
    Ok((c, out))
}
/// Большой файл сразу на диск; progress получает проценты. После обрыва докачивает с того же места.
pub fn download(url: &str, to: &std::path::Path, size: u64, sha: &str, mut progress: impl FnMut(u8)) -> Result<(), String> {
    use std::io::Write;
    let mut n = std::fs::metadata(to).map_or(0, |m| m.len());
    if n > size {
        n = 0;
    }
    let (mut last, mut err, mut tries) = (255, String::new(), 0);
    while n < size {
        if tries == 6 {
            return Err(if err.is_empty() { "Скачивание прервалось, попробуй ещё раз".into() } else { err });
        }
        if tries > 0 {
            std::thread::sleep(Duration::from_secs(tries * 2));
        }
        tries += 1;
        let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(n == 0).open(to).map_err(|e| e.to_string())?;
        std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(n)).map_err(|e| e.to_string())?;
        let from = n;
        let r = fetch("GET", url, &if from > 0 { format!("Range: bytes={from}-") } else { String::new() }, None, &mut |code, b| {
            if code == 200 && from > 0 && n == from {
                // сервер не умеет докачку: начинаем заново
                std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(0)).map_err(|e| e.to_string())?;
                n = 0;
            } else if code != 200 && code != 206 {
                return Err(format!("Сайт ответил ошибкой {code}"));
            }
            n += b.len() as u64;
            if n > size {
                return Err("Файл больше ожидаемого".into());
            }
            f.write_all(b).map_err(|_| "Не хватает места на диске".to_string())?;
            let p = (n * 100 / size.max(1)) as u8;
            if p != last {
                last = p;
                progress(p);
            }
            Ok(())
        });
        err = r.err().unwrap_or_default();
        if n > size || err.contains("места") {
            let _ = std::fs::remove_file(to);
            return Err(err);
        }
    }
    let b = std::fs::read(to).map_err(|e| e.to_string())?;
    if sha256(&b) != sha {
        let _ = std::fs::remove_file(to);
        return Err("Файл скачался с ошибкой, попробуй ещё раз".into());
    }
    Ok(())
}
/// DeepL. Ключи бесплатного тарифа кончаются на «:fx» и живут на отдельном адресе.
pub fn deepl(key: &str, t: &str, to: &str) -> Result<String, String> {
    let host = if key.ends_with(":fx") { "api-free.deepl.com" } else { "api.deepl.com" };
    let lang = match to { "en" => "EN-US".to_string(), "zh" => "ZH-HANS".into(), l => l.to_uppercase() };
    let b = json!({"text": [t], "target_lang": lang}).to_string();
    let (c, r) = http("POST", &format!("https://{host}/v2/translate"), &format!("content-type: application/json\r\nauthorization: DeepL-Auth-Key {key}"), Some(b.as_bytes()), 4 << 20)?;
    let v: Value = serde_json::from_slice(&r).unwrap_or_default();
    match c {
        200 => v["translations"][0]["text"].as_str().map(String::from).ok_or("DeepL прислал непонятный ответ".into()),
        400 => Err("lang".into()), // такого языка у DeepL нет
        403 => Err("Ключ DeepL не подошёл. Проверь его в настройках".into()),
        429 => Err("DeepL просит подождать, попробуй через минуту".into()),
        456 => Err("Лимит знаков DeepL кончился".into()),
        _ => Err(format!("DeepL ответил ошибкой {c}")),
    }
}
/// Перевод без ключа: mymemory.translated.net, бесплатный дневной лимит.
pub fn translate(t: &str, from: &str, to: &str) -> Result<String, String> {
    let code = |l: &str| match l { "" => "Autodetect".to_string(), "zh" => "zh-CN".into(), l => l.into() };
    let mut out = String::new();
    for part in pieces(t, 450) {
        let v = get(&format!("https://api.mymemory.translated.net/get?q={}&langpair={}%7C{}", enc(&part), code(from), code(to))).map_err(|e| if e.contains("429") { LIMIT.to_string() } else { e })?;
        let ok = v["responseStatus"].as_i64().or_else(|| v["responseStatus"].as_str()?.parse().ok()) == Some(200);
        let s = v["responseData"]["translatedText"].as_str().unwrap_or("");
        if !ok || s.is_empty() || s.starts_with("MYMEMORY WARNING") {
            return Err(LIMIT.into());
        }
        out.push_str(s);
        out.push(' ');
    }
    Ok(out.trim().to_string())
}
const LIMIT: &str = "Бесплатный лимит перевода на сегодня кончился. Подключи ключ DeepL";
/// Куски не длиннее n байт, по концам предложений или словам.
pub fn pieces(t: &str, n: usize) -> Vec<String> {
    let (mut o, mut cur) = (vec![], String::new());
    for w in t.split_whitespace() {
        let end = cur.ends_with(['.', '!', '?', '…']);
        if !cur.is_empty() && (cur.len() + w.len() + 1 > n || (end && cur.len() > n * 2 / 3)) {
            o.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        for c in w.chars() {
            if cur.len() + 4 > n {
                o.push(std::mem::take(&mut cur));
            }
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        o.push(cur);
    }
    o
}
fn fetch(method: &str, url: &str, head: &str, body: Option<&[u8]>, sink: &mut dyn FnMut(u32, &[u8]) -> Result<(), String>) -> Result<u32, String> {
    let rest = url.strip_prefix("https://").ok_or("Нужен https")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let e = |_: windows::core::Error| "Нет связи с сайтом".to_string();
    unsafe {
        let ua = w(concat!("LEVIATHAN-Island/", env!("CARGO_PKG_VERSION")));
        let s = H(WinHttpOpen(PCWSTR(ua.as_ptr()), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0));
        if s.0.is_null() {
            return Err("Нет связи с сайтом".into());
        }
        let _ = WinHttpSetTimeouts(s.0, 8000, 8000, 15000, 60000);
        let c = H(WinHttpConnect(s.0, PCWSTR(w(host).as_ptr()), 443, 0));
        let q = H(WinHttpOpenRequest(c.0, PCWSTR(w(method).as_ptr()), PCWSTR(w(&format!("/{path}")).as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE));
        if q.0.is_null() {
            return Err("Нет связи с сайтом".into());
        }
        let hs: Vec<u16> = head.encode_utf16().collect();
        let b = body.unwrap_or(&[]);
        WinHttpSendRequest(q.0, if hs.is_empty() { None } else { Some(&hs) }, if b.is_empty() { None } else { Some(b.as_ptr() as _) }, b.len() as u32, b.len() as u32, 0).map_err(e)?;
        WinHttpReceiveResponse(q.0, std::ptr::null_mut()).map_err(e)?;
        let (mut code, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(q.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut u32 as _), &mut len, std::ptr::null_mut()).map_err(e)?;
        let mut buf = vec![0u8; 65536];
        loop {
            let mut n = 0;
            WinHttpReadData(q.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n).map_err(e)?;
            if n == 0 {
                break;
            }
            sink(code, &buf[..n as usize])?;
        }
        Ok(code)
    }
}
fn get(url: &str) -> Result<Value, String> {
    let (c, b) = http("GET", url, "", None, 4 << 20)?;
    if c != 200 {
        return Err(format!("Сайт ответил ошибкой {c}"));
    }
    serde_json::from_slice(&b).map_err(|_| "Непонятный ответ сайта".into())
}
pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

// ---------- погода: open-meteo.com ----------
pub fn city(name: &str) -> Result<(String, f64, f64), String> {
    let v = get(&format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=ru&format=json", enc(name)))?;
    let r = &v["results"][0];
    match (r["name"].as_str(), r["latitude"].as_f64(), r["longitude"].as_f64()) {
        (Some(n), Some(a), Some(b)) => Ok((n.into(), a, b)),
        _ => Err("Такой город не нашёлся".into()),
    }
}
pub fn weather(lat: f64, lon: f64) -> Result<Weather, String> {
    let v = get(&format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,relative_humidity_2m,apparent_temperature,is_day,weather_code,surface_pressure,wind_speed_10m,wind_direction_10m&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,uv_index_max,precipitation_sum,precipitation_probability_max&timezone=auto&wind_speed_unit=ms&forecast_days=7"))?;
    parse_weather(&v).ok_or("Непонятный ответ сайта".into())
}
pub fn parse_weather(v: &Value) -> Option<Weather> {
    let (c, h, d) = (&v["current"], &v["hourly"], &v["daily"]);
    let f = |k: &str| c[k].as_f64().unwrap_or(0.0);
    let hm = |s: &Value| s.as_str().and_then(|s| s.split('T').nth(1)).unwrap_or("").to_string();
    let now = c["time"].as_str()?;
    let times = h["time"].as_array()?;
    let i0 = times.iter().position(|t| t.as_str().is_some_and(|t| t > now)).unwrap_or(1).max(1) - 1;
    let hours = (i0..(i0 + 12).min(times.len())).map(|i| Hour { h: if i == i0 { "Сейчас".into() } else { hm(&times[i])[..2].to_string() }, code: h["weather_code"][i].as_i64().unwrap_or(0), day: h["is_day"][i].as_i64() == Some(1), t: h["temperature_2m"][i].as_f64().unwrap_or(0.0), rain: h["precipitation_probability"][i].as_i64().unwrap_or(0) }).collect();
    let days = d["time"].as_array()?.iter().enumerate().map(|(i, t)| Day { name: if i == 0 { "Сегодня".into() } else { weekday(t.as_str().unwrap_or("")).into() }, code: d["weather_code"][i].as_i64().unwrap_or(0), min: d["temperature_2m_min"][i].as_f64().unwrap_or(0.0), max: d["temperature_2m_max"][i].as_f64().unwrap_or(0.0), rain: d["precipitation_probability_max"][i].as_i64().unwrap_or(0) }).collect();
    Some(Weather { t: c["temperature_2m"].as_f64()?, feels: f("apparent_temperature"), hum: f("relative_humidity_2m"), press: f("surface_pressure"), wind: f("wind_speed_10m"), dir: f("wind_direction_10m"), code: f("weather_code") as i64, day: f("is_day") > 0.0, rise: hm(&d["sunrise"][0]), set: hm(&d["sunset"][0]), sunpos: 0.0, uv: d["uv_index_max"][0].as_f64().unwrap_or(0.0), rain: d["precipitation_sum"][0].as_f64().unwrap_or(0.0), hours, days })
}
fn weekday(s: &str) -> &'static str {
    let p: Vec<i64> = s.split('-').filter_map(|x| x.parse().ok()).collect();
    let [mut y, m, d] = p[..] else { return "" };
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    if m < 3 {
        y -= 1;
    }
    ["вс", "пн", "вт", "ср", "чт", "пт", "сб"][((y + y / 4 - y / 100 + y / 400 + t[(m.clamp(1, 12) - 1) as usize] + d) % 7) as usize]
}

// ---------- слова: lrclib.net ----------
pub fn lyrics(title: &str, artist: &str, dur: f64) -> Vec<(f64, String)> {
    let base = "https://lrclib.net/api/";
    let v = get(&format!("{base}get?track_name={}&artist_name={}&duration={}", enc(title), enc(artist), dur.round())).or_else(|_| {
        let v = get(&format!("{base}search?track_name={}&artist_name={}", enc(title), enc(artist)))?;
        let a = v.as_array().cloned().unwrap_or_default();
        let near = |x: &&Value| dur < 1.0 || (x["duration"].as_f64().unwrap_or(0.0) - dur).abs() < 8.0;
        a.iter().filter(near).find(|x| x["syncedLyrics"].is_string()).or(a.iter().find(near)).cloned().ok_or(String::new())
    });
    let Ok(v) = v else { return vec![] };
    if let Some(s) = v["syncedLyrics"].as_str() {
        return lrc(s);
    }
    v["plainLyrics"].as_str().map(|s| s.lines().map(|l| (0.0, l.trim().to_string())).collect()).unwrap_or_default()
}
pub fn lrc(s: &str) -> Vec<(f64, String)> {
    let mut o = vec![];
    for l in s.lines() {
        let (mut r, mut ts) = (l.trim(), vec![]);
        while let Some((t, rest)) = r.strip_prefix('[').and_then(|x| x.split_once(']')) {
            if let Some((m, s)) = t.split_once(':') {
                if let (Ok(m), Ok(s)) = (m.parse::<f64>(), s.parse::<f64>()) {
                    ts.push(m * 60.0 + s);
                }
            }
            r = rest.trim();
        }
        o.extend(ts.into_iter().map(|t| (t, r.to_string())));
    }
    o.sort_by(|a, b| a.0.total_cmp(&b.0));
    o
}

// ---------- ИИ ----------
/// Ответ выбранного сервиса, i — номер в AIS.
pub fn ai(i: usize, key: &str, sys: &str, msgs: &[(bool, String)]) -> Result<String, String> {
    // у бесплатного Groq лимит слов в минуту, длинный разговор туда целиком не влезет
    let msgs = tail(msgs, if AIS[i].id == "groq" { 8000 } else { 60000 });
    if i == AI_GPT && key.is_empty() { gpt::ask(sys, &msgs) } else if AIS[i].id == "claude" { claude(key, sys, &msgs) } else { other(AIS[i].id, key, sys, &msgs) }
}
fn other(id: &str, key: &str, sys: &str, msgs: &[(bool, String)]) -> Result<String, String> {
    let (url, body) = crate::ai::ask(id, sys, msgs);
    let (c, r) = http("POST", url, &format!("content-type: application/json\r\nauthorization: Bearer {key}"), Some(body.to_string().as_bytes()), 4 << 20)?;
    crate::ai::text(c, &serde_json::from_slice(&r).unwrap_or_default())
}
fn claude(key: &str, sys: &str, msgs: &[(bool, String)]) -> Result<String, String> {
    let m: Vec<Value> = msgs.iter().map(|(me, t)| json!({"role": if *me { "user" } else { "assistant" }, "content": t})).collect();
    let b = json!({"model": "claude-haiku-5-5", "max_tokens": 2000, "system": sys, "messages": m}).to_string();
    let (c, r) = http("POST", "https://api.anthropic.com/v1/messages", &format!("content-type: application/json\r\nanthropic-version: 2023-06-01\r\nx-api-key: {key}"), Some(b.as_bytes()), 4 << 20)?;
    let v: Value = serde_json::from_slice(&r).unwrap_or_default();
    match c {
        200 => {
            let t: String = v["content"].as_array().into_iter().flatten().filter_map(|x| x["text"].as_str()).collect();
            if t.is_empty() { Err("Пустой ответ, попробуй ещё раз".into()) } else { Ok(t) }
        }
        _ => Err(crate::ai::fail(c, &v)),
    }
}

/// Подходит ли ключ; если нет, то почему. Запросы бесплатные: список моделей и остаток знаков.
pub fn key_ok(which: usize, k: &str) -> Result<Result<(), &'static str>, String> {
    let (u, h) = if which < DL {
        let b = format!("authorization: Bearer {k}");
        match AIS[which].id {
            "claude" => ("https://api.anthropic.com/v1/models".to_string(), format!("anthropic-version: 2023-06-01\r\nx-api-key: {k}")),
            "groq" => ("https://api.groq.com/openai/v1/models".into(), b),
            "openai" => ("https://api.openai.com/v1/models".into(), b),
            "deepseek" => ("https://api.deepseek.com/models".into(), b),
            _ => ("https://openrouter.ai/api/v1/key".into(), b),
        }
    } else {
        (format!("https://{}/v2/usage", if k.ends_with(":fx") { "api-free.deepl.com" } else { "api.deepl.com" }), format!("authorization: DeepL-Auth-Key {k}"))
    };
    match http("GET", &u, &h, None, 4 << 20)?.0 {
        200 => Ok(Ok(())),
        403 if which < DL => Ok(Err("Сервис не пустил: нет доступа или твоя страна")),
        401 | 403 => Ok(Err("Ключ не подошёл, скопируй его заново")),
        c => Err(format!("ответ {c}")),
    }
}

/// Без настоящих ключей: доходит ли запрос до каждого сервиса и понятен ли отказ.
#[cfg(feature = "frames")]
pub fn ai_test() {
    gpt::selftest();
    for (i, a) in AIS.iter().enumerate() {
        super::log(&format!("проба ИИ {}: ключ {:?}, вопрос {:?}", a.name, key_ok(i, "sk-0000"), ai(i, "sk-0000", "Отвечай коротко", &[(true, "Привет".into())])));
    }
}

// ---------- обновления с GitHub Releases ----------
pub struct Rel {
    pub ver: String,
    url: String,
    sha: String,
}
fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| s.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect::<Vec<u32>>();
    p(a) > p(b)
}
pub fn check() -> Result<Option<Rel>, String> {
    let repo = REPO.ok_or("Эта сборка ещё не привязана к GitHub")?;
    let v = match get(&format!("https://api.github.com/repos/{repo}/releases/latest")) {
        Err(e) if e.contains("404") => return Ok(None),
        x => x?,
    };
    let ver = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    if !newer(&ver, VERSION) {
        return Ok(None);
    }
    let a = v["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("Setup.exe"))).ok_or("В новой версии нет установщика")?;
    let sha = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or("У новой версии нет контрольной суммы, ставить не буду")?;
    Ok(Some(Rel { ver, url: a["browser_download_url"].as_str().unwrap_or("").into(), sha: sha.to_lowercase() }))
}
/// Скачивает установщик, сверяет SHA-256 и запускает его без вопросов. Он сам закроет и заново откроет остров.
pub fn install(r: &Rel) -> Result<(), String> {
    let (c, b) = http("GET", &r.url, "", None, 80 << 20)?;
    if c != 200 {
        return Err(format!("GitHub ответил ошибкой {c}"));
    }
    if sha256(&b) != r.sha {
        return Err("Файл скачался с ошибкой, контрольная сумма не сошлась".into());
    }
    let p = data_dir().join("LEVIATHAN-Island-Setup.exe");
    std::fs::write(&p, &b).map_err(|e| e.to_string())?;
    std::process::Command::new(&p).arg("/S").spawn().map(|_| ()).map_err(|e| format!("Установщик не запустился: {e}"))
}
pub fn sha256(b: &[u8]) -> String {
    use windows::Win32::Security::Cryptography::*;
    let mut h = [0u8; 32];
    let ok = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut h) };
    if ok.is_err() { String::new() } else { h.iter().map(|x| format!("{x:02x}")).collect() }
}

// ---------- запросы Claude Code ----------
pub const PORT: u16 = 47811;
pub type Answers = Arc<(Mutex<Vec<(u64, Option<bool>)>>, std::sync::Condvar)>;
pub fn hooks(sh: Shared, token: String, ans: Answers) {
    let Ok(l) = std::net::TcpListener::bind(("127.0.0.1", PORT)) else { return log("Порт Claude Code занят") };
    let next = std::sync::atomic::AtomicU64::new(1);
    let next = Arc::new(next);
    for s in l.incoming().flatten() {
        let (sh, token, ans, next) = (sh.clone(), token.clone(), ans.clone(), next.clone());
        std::thread::spawn(move || {
            let _ = hook_one(s, sh, &token, ans, next.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        });
    }
}
fn hook_one(mut s: std::net::TcpStream, sh: Shared, token: &str, ans: Answers, id: u64) -> std::io::Result<()> {
    use std::io::{Read, Write};
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    let (mut b, mut t) = (vec![], [0u8; 8192]);
    let (head, body) = loop {
        let n = s.read(&mut t)?;
        if n == 0 || b.len() > 4 << 20 {
            return Ok(());
        }
        b.extend_from_slice(&t[..n]);
        if let Some(i) = b.windows(4).position(|x| x == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&b[..i]).to_string();
            let len: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())).unwrap_or(0);
            if b.len() >= i + 4 + len {
                break (head, b[i + 4..i + 4 + len].to_vec());
            }
        }
    };
    let ok = head.starts_with("POST /claude ") && head.lines().any(|l| l.split_once(':').is_some_and(|(k, v)| k.eq_ignore_ascii_case("authorization") && v.trim() == format!("Bearer {token}")));
    if !ok {
        return s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    let v: Value = serde_json::from_slice(&body).unwrap_or_default();
    let mut out = String::new();
    match v["hook_event_name"].as_str().unwrap_or("") {
        "PermissionRequest" => {
            let i = &v["tool_input"];
            let what = ["command", "file_path", "url", "query", "pattern"].iter().find_map(|k| i[*k].as_str()).map(String::from).unwrap_or_else(|| i.to_string());
            sh.with(|m| m.asks.push(Ask { id, tool: v["tool_name"].as_str().unwrap_or("").into(), what, dir: v["cwd"].as_str().unwrap_or("").into() }));
            s.set_nonblocking(true)?;
            let end = Instant::now() + Duration::from_secs(590);
            let r = loop {
                let g = ans.0.lock().unwrap();
                let (mut g, _) = ans.1.wait_timeout(g, Duration::from_millis(400)).unwrap();
                if let Some(p) = g.iter().position(|a| a.0 == id) {
                    break g.remove(p).1;
                }
                drop(g);
                // ответили в терминале — соединение закрылось
                let gone = matches!(s.peek(&mut [0u8; 1]), Ok(0)) || matches!(s.peek(&mut [0u8; 1]), Err(e) if e.kind() != std::io::ErrorKind::WouldBlock);
                if gone || Instant::now() > end {
                    break None;
                }
            };
            s.set_nonblocking(false)?;
            sh.with(|m| m.asks.retain(|a| a.id != id));
            if let Some(y) = r {
                let d = if y { json!({"behavior": "allow"}) } else { json!({"behavior": "deny", "message": "Пользователь запретил это действие"}) };
                out = json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": d}}).to_string();
            }
        }
        "Stop" => sh.with(|m| m.toast("term", "Claude Code закончил", Some(true))),
        "Notification" if v["notification_type"] != "permission_prompt" => sh.with(|m| m.toast("term", "Claude Code ждёт тебя", None)),
        _ => {}
    }
    s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes())
}
fn hook_file() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("USERPROFILE")?).join(".claude").join("settings.json"))
}
fn ours(h: &Value) -> bool {
    h["hooks"].as_array().is_some_and(|a| a.iter().any(|x| x["url"].as_str().is_some_and(|u| u.contains(&format!("127.0.0.1:{PORT}/claude")))))
}
pub fn hook_on() -> bool {
    hook_file().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).is_some_and(|v| v["hooks"]["PermissionRequest"].as_array().is_some_and(|a| a.iter().any(ours)))
}
/// Дописывает (или убирает) свои три пункта в настройки Claude Code, чужое не трогает.
pub fn hook_set(on: bool, token: &str) -> Result<(), String> {
    let p = hook_file().ok_or("Не нашлась папка пользователя")?;
    let mut v = match std::fs::read(&p) {
        Ok(b) => {
            let v = serde_json::from_slice::<Value>(&b).map_err(|_| "Файл настроек Claude Code повреждён, не трогаю")?;
            let _ = std::fs::write(p.with_extension("json.island-backup"), b);
            v
        }
        Err(_) if on => json!({}),
        Err(_) => return Ok(()),
    };
    if !v.is_object() || !(v["hooks"].is_null() || v["hooks"].is_object()) {
        return Err("Файл настроек Claude Code непривычного вида, не трогаю".into());
    }
    if v["hooks"].is_null() {
        v["hooks"] = json!({});
    }
    for e in ["PermissionRequest", "Stop", "Notification"] {
        let mut a = v["hooks"][e].as_array().cloned().unwrap_or_default();
        a.retain(|h| !ours(h));
        if on {
            a.push(json!({"hooks": [{"type": "http", "url": format!("http://127.0.0.1:{PORT}/claude"), "timeout": 600, "headers": {"Authorization": format!("Bearer {token}")}}]}));
        }
        if a.is_empty() {
            v["hooks"].as_object_mut().unwrap().remove(e);
        } else {
            v["hooks"][e] = json!(a);
        }
    }
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    super::write(&p, serde_json::to_string_pretty(&v).unwrap().as_bytes()).map_err(|e| e.to_string())
}

#[cfg(feature = "frames")]
pub fn selftest() {
    let l = "Первое предложение. ".repeat(60);
    let p = pieces(&l, 450);
    log(&format!("куски: {} самый длинный {} целы {}", p.len(), p.iter().map(|x| x.len()).max().unwrap(), p.join(" ") == l.trim()));
    log(&format!("слова: {:?}", lrc("[00:12.50]Раз\n[ar:Кто-то]\n[00:01.00][01:02.00]Два")));
    let v: Value = serde_json::from_str(&std::fs::read_to_string("C:\\P\\w.json").unwrap_or_default()).unwrap_or_default();
    log(&format!("погода: {:?}", parse_weather(&v).map(|w| (w.t, w.hours.len(), w.hours[0].h.clone(), w.hours[1].h.clone(), w.days.len(), w.rise, w.set, w.press))));
    log(&format!("sha: {} версии: {} {}", sha256(b"abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", newer("v1.0.10", "1.0.9"), newer("1.0.0", "1.0.0")));
    log(&format!("день: {}", weekday("2026-12-29")));
    if let Ok(v) = std::env::var("ISLAND_DL") {
        // адрес|размер|sha256; второй заход докачивает обрезанный файл
        let x: Vec<&str> = v.split('|').collect();
        let (p, n) = (std::path::Path::new("C:\\P\\dl.bin"), x[1].parse().unwrap());
        let _ = std::fs::remove_file(p);
        log(&format!("скачивание: {:?}", download(x[0], p, n, x[2], |_| {})));
        let b = std::fs::read(p).unwrap_or_default();
        let _ = std::fs::write(p, &b[..b.len() / 3]);
        let mut c = 0;
        log(&format!("докачка: {:?}", download(x[0], p, n, x[2], |p| if c == 0 { c = p })));
        log(&format!("докачка началась с {c}%"));
    }
}
