//! Всё, что остров знает: показания, буфер, плеер, настройки.
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tiny_skia::Pixmap;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Откуда брать обновления. При сборке на GitHub подставляется само.
pub const REPO: Option<&str> = option_env!("GITHUB_REPOSITORY");

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Cfg {
    pub hover: bool,
    pub hide_full: bool,
    pub hide_cap: bool,
    pub game_cap: bool, // скрывать от записи и во время игры
    pub game_ai: bool, // чат с ИИ и во время игры
    pub clips: bool,
    pub lyrics: bool,
    pub upd: bool,
    pub sensor: bool,
    pub scale: f32,
    pub monitor: usize,
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    pub key: String, // ключ Claude, остальные в ai_keys
    pub ai: String, // чем отвечает чат, пусто — ещё не выбирали
    pub gpt_seen: bool, // объяснение про лимит подписки уже показывали
    pub ai_keys: std::collections::BTreeMap<String, String>,
    pub notes: Vec<String>,
    pub pins: Vec<String>,
    pub lang: String,
    pub deepl: String,
    pub mic: bool,
    pub replay: u32, // 0 — выключен, иначе секунды
    pub keep: u32,
    pub fps: u32,
    pub res: u32, // высота кадра, 0 — как на экране
    pub qual: u32,
    pub ru: bool, // говорят по-русски: своя точная модель; иначе Whisper с автоопределением
    pub mic_dev: String, // пусто — как в Windows
    pub mic_name: String,
    pub boost: bool,
    pub tiles: Vec<String>, // кнопки на главной по порядку, см. TILES
    pub hide: Vec<String>, // спрятанные разделы слева
    pub vpn: String, // что включать плиткой: warp или код страны
    pub keys: [u32; 7], // порядок как в KEYS, 0 — не назначено
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg { hover: false, hide_full: true, hide_cap: true, game_cap: false, game_ai: false, clips: true, lyrics: true, upd: true, sensor: false, scale: 1.0, monitor: 0, city: String::new(), lat: 0.0, lon: 0.0, key: String::new(), ai: String::new(), gpt_seen: false, ai_keys: Default::default(), notes: vec![String::new()], pins: vec![], lang: "en".into(), deepl: String::new(), mic: false, replay: 0, keep: 180, fps: 60, res: 0, qual: 1, ru: true, mic_dev: String::new(), mic_name: String::new(), boost: true, tiles: tiles0(), hide: vec![], vpn: String::new(), keys: KEYS0 }
    }
}

/// Плашки внизу настроек: значок, подпись, адрес.
pub const LINKS: [(&str, &str, &str); 6] = [
    ("send", "Telegram", "https://t.me/kassidytv"),
    ("rec", "Twitch", "https://twitch.tv/kassidyTV"),
    ("chat", "Discord", "https://discord.com/invite/X4NBcDF3Mr"),
    ("music", "TikTok", "https://www.tiktok.com/@kassidyTV"),
    ("tv", "YouTube", "https://www.youtube.com/@kassidyTTV"),
    ("heart", "Поддержка", "https://dalink.to/kassidytv"),
];
/// Кнопки главной: код, он же значок, и название.
pub const TILES: [(&str, &str); 12] = [("area", "Область"), ("screen", "Весь экран"), ("ocr", "Текст с экрана"), ("qr", "QR-код"), ("text", "Чистый текст"), ("rec", "Запись экрана"), ("replay", "Повтор"), ("down", "Сохр. повтор"), ("folder", "Папка снимков"), ("shield", "VPN"), ("pipette", "Пипетка"), ("gif", "GIF области")];
/// Сразу видно всё, кроме редкого: пипетки и GIF.
pub fn tiles0() -> Vec<String> {
    TILES.iter().take(10).map(|t| t.0.to_string()).collect()
}
/// Убрать, если есть; иначе поставить в конец.
pub fn flip(v: &mut Vec<String>, id: &str) {
    match v.iter().position(|x| x == id) {
        Some(i) => { v.remove(i); }
        None => v.push(id.to_string()),
    }
}

/// Сочетание хранится как (Alt 1, Ctrl 2, Shift 4, Win 8) << 16 | код клавиши Windows.
pub const KEYS0: [u32; 7] = [0x6_0078, 0x6_0079, 0x6_007A, 0x6_007B, 0x6_0077, 0x6_0076, 0x6_0075];
pub const KEYS: [(&str, &str); 7] = [("Открыть остров", "И закрыть его же"), ("Снимок области", "Выделить кусок экрана"), ("Текст с экрана", "Распознать и скопировать"), ("Пипетка", "Скопировать цвет под курсором"), ("Голосовой перевод", "Начать и закончить диктовку"), ("Запись экрана", "Начать и остановить"), ("Сохранить повтор", "Последние минуты в файл")];
pub fn combo(c: u32) -> String {
    if c == 0 {
        return "Не назначено".into();
    }
    let (m, v) = (c >> 16, c & 0xFFFF);
    let mut s = String::new();
    for (b, n) in [(2, "Ctrl+"), (4, "Shift+"), (1, "Alt+"), (8, "Win+")] {
        if m & b != 0 { s += n }
    }
    let k: String = match v {
        0x30..=0x39 | 0x41..=0x5A => (v as u8 as char).to_string(),
        0x60..=0x69 => format!("Num {}", v - 0x60),
        0x70..=0x87 => format!("F{}", v - 0x6F),
        _ => match v {
            0x08 => "Backspace", 0x09 => "Tab", 0x0D => "Enter", 0x13 => "Pause", 0x14 => "Caps Lock", 0x1B => "Esc", 0x20 => "Пробел", 0x21 => "PgUp", 0x22 => "PgDn", 0x23 => "End", 0x24 => "Home", 0x25 => "Влево", 0x26 => "Вверх", 0x27 => "Вправо", 0x28 => "Вниз", 0x2C => "PrtSc", 0x2D => "Ins", 0x2E => "Del",
            0x6A => "Num *", 0x6B => "Num +", 0x6D => "Num -", 0x6E => "Num .", 0x6F => "Num /", 0x90 => "Num Lock", 0x91 => "Scroll Lock",
            0xBA => ";", 0xBB => "=", 0xBC => ",", 0xBD => "-", 0xBE => ".", 0xBF => "/", 0xC0 => "~", 0xDB => "[", 0xDC => "\\", 0xDD => "]", 0xDE => "'",
            _ => return format!("{s}клавиша {v}"),
        }.into(),
    };
    s + &k
}
/// Кто может отвечать в чате. Порядок общий для ключей, вкладки и запросов.
pub struct Ai {
    pub id: &'static str,
    pub name: &'static str,
    pub tag: &'static str,
    pub site: &'static str, // где берут ключ
    pub hint: &'static str,
    pub about: [&'static str; 3],
}
pub const AIS: [Ai; 5] = [
    Ai { id: "groq", name: "Groq", tag: "бесплатно", site: "https://console.groq.com/keys", hint: "gsk_…", about: ["Бесплатно и быстро. Нужна только регистрация, карта не нужна.", "Лимит около 100 вопросов в день, до 10 в минуту.", "Отвечает открытая модель GPT-OSS 120B."] },
    Ai { id: "openrouter", name: "OpenRouter", tag: "бесплатно", site: "https://openrouter.ai/settings/keys", hint: "sk-or-v1-…", about: ["Бесплатно, без карты. Модель на каждый вопрос подбирается сама.", "Лимит 50 вопросов в день, до 20 в минуту. Качество ответов бывает разным.", "Бесплатные модели могут учиться на вопросах, личное туда не пиши."] },
    Ai { id: "claude", name: "Claude", tag: "платно", site: "https://platform.claude.com/settings/keys", hint: "sk-ant-…", about: ["Отвечает Claude Haiku от Anthropic.", "Оплата по расходу напрямую Anthropic, нужен баланс.", "Подписка на сам Claude сюда не подходит, у API отдельный счёт."] },
    Ai { id: "openai", name: "ChatGPT", tag: "подписка или ключ", site: "https://platform.openai.com/api-keys", hint: "sk-…", about: ["По подписке расходуется её лимит, отдельно платить не нужно.", "По ключу отвечает GPT-6 Luna, оплата идёт с баланса OpenAI.", "Есть Plus или Pro? Входи по подписке, ключ не нужен."] },
    Ai { id: "deepseek", name: "DeepSeek", tag: "платно", site: "https://platform.deepseek.com/api_keys", hint: "sk-…", about: ["Отвечает DeepSeek Flash.", "Оплата по расходу напрямую DeepSeek, нужен баланс.", "Сервис китайский, вопросы уходят на его серверы."] },
];
/// ChatGPT среди них: у него кроме ключа есть вход по подписке.
pub const AI_GPT: usize = 3;
/// Место ключа DeepL после ключей ИИ.
pub const DL: usize = AIS.len();
impl Cfg {
    /// Кто выбран. У тех, кто пользовался островом раньше, остаётся Claude.
    pub fn ai_i(&self) -> usize {
        let id = if self.ai.is_empty() && !self.key.is_empty() { "claude" } else { &self.ai };
        AIS.iter().position(|a| a.id == id).unwrap_or(0)
    }
    pub fn ai_key(&self, i: usize) -> &str {
        if AIS[i].id == "claude" { &self.key } else { self.ai_keys.get(AIS[i].id).map_or("", |s| s) }
    }
    pub fn ai_key_set(&mut self, i: usize, k: String) {
        if AIS[i].id == "claude" {
            self.key = k;
        } else if k.is_empty() {
            self.ai_keys.remove(AIS[i].id);
        } else {
            self.ai_keys.insert(AIS[i].id.into(), k);
        }
    }
}
/// Хвост разговора, который влезает в лимит сервиса. Начинается всегда с вопроса человека.
pub fn tail(h: &[(bool, String)], max: usize) -> Vec<(bool, String)> {
    let (mut n, mut from) = (0, h.len());
    for (i, x) in h.iter().enumerate().rev() {
        n += x.1.chars().count();
        if n > max && from < h.len() {
            break;
        }
        from = i;
    }
    while from + 1 < h.len() && !h[from].0 {
        from += 1;
    }
    h[from..].to_vec()
}
/// Похоже ли скопированное на ключ: номер из AIS или DL.
pub fn looks_key(which: usize, s: &str) -> bool {
    let s = s.trim();
    if which < DL {
        let p = |x: &str| s.starts_with(x);
        let start = match AIS[which].id {
            "groq" => p("gsk_"),
            "openrouter" => p("sk-or-"),
            "claude" => p("sk-ant-") && !p("sk-ant-admin"),
            "deepseek" => p("sk-") && s.len() < 60 && s[3..].bytes().all(|b| b.is_ascii_alphanumeric()),
            _ => p("sk-") && !["sk-ant-", "sk-or-", "sk-admin-"].iter().any(|x| p(x)),
        };
        return start && (if AIS[which].id == "deepseek" { 30 } else { 40 }..300).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    }
    let u = s.strip_suffix(":fx").unwrap_or(s);
    u.len() == 36 && u.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
}
/// Можно ли назначить; иначе причина для человека.
pub fn combo_ok(c: u32, i: usize, all: &[u32; 7]) -> Result<(), String> {
    let (m, v) = (c >> 16, c & 0xFFFF);
    // без Ctrl, Alt или Win годятся только клавиши, которыми не печатают
    if m & 11 == 0 && !matches!(v, 0x70..=0x87 | 0x13 | 0x2C | 0x91) {
        return Err("Добавь Ctrl, Alt или Win, иначе клавиша перестанет печатать".into());
    }
    if (m == 2 && matches!(v, 0x41 | 0x43 | 0x53 | 0x56 | 0x58 | 0x59 | 0x5A)) || (m == 1 && matches!(v, 0x09 | 0x73)) {
        return Err(format!("{} нужно самой Windows, возьми другое", combo(c)));
    }
    if let Some(j) = (0..7).find(|&j| j != i && all[j] == c) {
        return Err(format!("{} уже занято: {}", combo(c), KEYS[j].0));
    }
    Ok(())
}

#[derive(Clone, Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub app: String,
    pub playing: bool,
    pub pos: f64,
    pub at: f64, // когда pos был верен
    pub dur: f64,
    pub cover: Option<Arc<Pixmap>>,
}
#[derive(Clone)]
pub struct AppVol {
    pub pid: u32,
    pub name: String,
    pub vol: f32,
    pub mute: bool,
}
#[derive(Clone, Default)]
pub struct Sound {
    pub vol: f32,
    pub mute: bool,
    pub dev: String,
    pub devs: Vec<(String, String)>,
    pub apps: Vec<AppVol>,
}
#[derive(Clone, Default)]
pub struct Gpu {
    pub name: String,
    pub load: f32,
    pub temp: Option<f32>,
    pub used: f64,
    pub total: f64,
    pub power: Option<String>,
    pub fan: Option<String>,
}
#[derive(Clone, Default)]
pub struct Sys {
    pub cpu_name: String,
    pub cpu: f32,
    pub cores: Vec<f32>,
    pub temp: Option<f32>,
    pub hist: Vec<f32>,
    pub ghist: Vec<f32>,
    pub gpu: Option<Gpu>,
    pub ram: (f64, f64),
    pub procs: Vec<(String, f32, f64)>,
    pub up: u64,
}
#[derive(Clone, Default)]
pub struct Hour {
    pub h: String,
    pub code: i64,
    pub day: bool,
    pub t: f64,
    pub rain: i64,
}
#[derive(Clone, Default)]
pub struct Day {
    pub name: String,
    pub code: i64,
    pub min: f64,
    pub max: f64,
    pub rain: i64,
}
#[derive(Clone, Default)]
pub struct Weather {
    pub t: f64,
    pub feels: f64,
    pub hum: f64,
    pub press: f64,
    pub wind: f64,
    pub dir: f64,
    pub code: i64,
    pub day: bool,
    pub rise: String,
    pub set: String,
    pub sunpos: f32,
    pub uv: f64,
    pub rain: f64,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
}
#[derive(Clone)]
pub struct Clip {
    pub text: String,
    pub img: Option<Arc<Pixmap>>,
    pub dib: Option<Arc<Vec<u8>>>,
    pub at: f64,
}
#[derive(Clone, Default)]
pub struct Ask {
    pub id: u64,
    pub tool: String,
    pub what: String,
    pub dir: String,
}
#[derive(Clone)]
pub struct Toast {
    pub icon: &'static str,
    pub text: String,
    pub till: f64,
    pub good: Option<bool>,
}
#[derive(Clone, Default, PartialEq)]
pub enum Upd {
    #[default]
    None,
    Checking,
    Fresh,
    Ready(String),
    Loading,
    Fail(String),
}

/// Голосовой перевод.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Voice {
    #[default]
    Idle,
    Rec(f64),
    Hear,
    Trans,
    Load(u8),
}
pub const LANGS: [(&str, &str, &str); 12] = [("en", "Английский", "English"), ("pl", "Польский", "Polish"), ("ru", "Русский", "Russian"), ("be", "Белорусский", "Belarusian"), ("uk", "Украинский", "Ukrainian"), ("de", "Немецкий", "German"), ("es", "Испанский", "Spanish"), ("fr", "Французский", "French"), ("it", "Итальянский", "Italian"), ("tr", "Турецкий", "Turkish"), ("zh", "Китайский", "Chinese"), ("ja", "Японский", "Japanese")];

/// Сервер VPN Gate, к которому Windows подключается по SSTP.
#[derive(Clone, Debug, PartialEq)]
pub struct Srv {
    pub host: String,
    pub ip: String,
    pub port: u16,
    pub cc: String,
    pub name: String,
    pub score: u64,
}
fn b64(s: &str) -> Vec<u8> {
    let (mut o, mut a, mut n) = (vec![], 0u32, 0);
    for c in s.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
        a = a << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            o.push((a >> n) as u8);
        }
    }
    o
}
/// Порт SSTP тот же, что у OpenVPN по TCP: сервер слушает его всеми протоколами сразу.
pub fn gate_parse(csv: &str) -> Vec<Srv> {
    let mut o: Vec<Srv> = csv.lines().filter(|l| !l.starts_with(['*', '#'])).filter_map(|l| {
        let f: Vec<&str> = l.splitn(8, ',').collect();
        let conf = String::from_utf8(b64(l.rsplit(',').next()?.trim())).ok()?;
        let key = |k: &str| conf.lines().find_map(|x| x.trim().strip_prefix(k).map(|x| x.trim().to_string()));
        if f.len() < 8 || key("proto ")? != "tcp" {
            return None;
        }
        let ip = f[1].parse::<std::net::Ipv4Addr>().ok()?.to_string();
        let ok = |s: &str| !s.is_empty() && s.len() < 60 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if !ok(f[0]) || f[6].len() != 2 || !ok(f[6]) {
            return None;
        }
        Some(Srv { host: f[0].into(), ip, port: key("remote ")?.split_whitespace().nth(1)?.parse().ok()?, cc: f[6].to_uppercase(), name: f[5].into(), score: f[2].parse().unwrap_or(0) })
    }).collect();
    o.sort_by_key(|s| std::cmp::Reverse(s.score));
    o
}
/// (код, название, сколько серверов), сначала где их больше.
pub fn gate_countries(l: &[Srv]) -> Vec<(String, String, usize)> {
    let mut o: Vec<(String, String, usize)> = vec![];
    for s in l {
        match o.iter_mut().find(|x| x.0 == s.cc) {
            Some(x) => x.2 += 1,
            None => o.push((s.cc.clone(), match country(&s.cc) { n if n == s.cc => s.name.clone(), n => n }, 1)),
        }
    }
    o.sort_by(|a, b| b.2.cmp(&a.2).then(a.1.cmp(&b.1)));
    o
}
pub fn country(cc: &str) -> String {
    const C: &str = "JP Япония,KR Южная Корея,US США,TH Таиланд,VN Вьетнам,AU Австралия,NZ Новая Зеландия,RO Румыния,MM Мьянма,CA Канада,SG Сингапур,KZ Казахстан,LT Литва,LV Латвия,EE Эстония,RU Россия,BY Беларусь,UA Украина,PL Польша,DE Германия,FR Франция,GB Великобритания,NL Нидерланды,BE Бельгия,CH Швейцария,AT Австрия,CZ Чехия,SK Словакия,HU Венгрия,BG Болгария,RS Сербия,HR Хорватия,GR Греция,TR Турция,IT Италия,ES Испания,PT Португалия,SE Швеция,NO Норвегия,FI Финляндия,DK Дания,IE Ирландия,IS Исландия,MD Молдова,GE Грузия,AM Армения,AZ Азербайджан,UZ Узбекистан,KG Киргизия,MN Монголия,CN Китай,HK Гонконг,TW Тайвань,IN Индия,ID Индонезия,MY Малайзия,PH Филиппины,KH Камбоджа,LA Лаос,IL Израиль,AE ОАЭ,EG Египет,ZA ЮАР,BR Бразилия,AR Аргентина,CL Чили,CO Колумбия,PE Перу,MX Мексика";
    C.split(',').find_map(|x| x.strip_prefix(cc)?.strip_prefix(' ')).unwrap_or(cc).to_string()
}
/// Ответ Cloudflare: (адрес, страна, идёт ли через WARP).
pub fn trace_parse(t: &str) -> Option<(String, String, bool)> {
    let k = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim().to_string();
    let (ip, cc) = (k("ip="), k("loc="));
    (!ip.is_empty() && !cc.is_empty()).then(|| (ip, cc, matches!(k("warp=").as_str(), "on" | "plus")))
}
/// Как слышно человека.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Loud {
    #[default]
    Fine,
    Quiet,
    Clip,
}
/// Куски по 100 мс: (громкость, доля упёршихся в потолок). Смотрим на последние две с половиной секунды.
pub fn loudness(h: &[(f32, f32)]) -> Loud {
    let l = &h[h.len().saturating_sub(25)..];
    if l.iter().filter(|x| x.1 > 0.01).count() >= 3 {
        Loud::Clip
    } else if l.len() >= 25 && l.iter().all(|x| x.0 < 160.0) {
        Loud::Quiet
    } else {
        Loud::Fine
    }
}
/// Показание полоски: от -55 до -15 дБ.
pub fn bar(rms: f32) -> f32 {
    ((20.0 * (rms.max(1.0) / 32768.0).log10() + 55.0) / 40.0).clamp(0.0, 1.0)
}
/// Тихую запись подтянуть. Громкую не трогаем, шум в пустой записи тоже.
pub fn boost(s: &mut [i16]) -> f32 {
    let mut a: Vec<u16> = s.iter().map(|v| v.unsigned_abs()).collect();
    if a.is_empty() {
        return 1.0;
    }
    let k = a.len() * 199 / 200;
    let p = *a.select_nth_unstable(k.min(s.len() - 1)).1 as f32;
    if !(60.0..3000.0).contains(&p) {
        return 1.0;
    }
    let g = (9000.0 / p).min(16.0);
    s.iter_mut().for_each(|v| *v = (*v as f32 * g).clamp(-32768.0, 32767.0) as i16);
    g
}
/// Длинную запись режем в самых тихих местах: модель рассчитана на куски до 25 секунд.
pub fn split(s: &[i16]) -> Vec<&[i16]> {
    const R: usize = 16000;
    let (mut o, mut s) = (vec![], s);
    while s.len() > 25 * R {
        let at = (15 * R..24 * R).step_by(R / 20).min_by_key(|&i| s[i..i + R / 4].iter().map(|v| v.unsigned_abs() as u64).sum::<u64>()).unwrap() + R / 8;
        o.push(&s[..at]);
        s = &s[at..];
    }
    o.push(s);
    o
}
#[derive(Default)]
pub struct Model {
    pub voice: Voice,
    pub level: f32,
    pub loud: Loud,
    pub mics: Vec<(String, String)>,
    pub model: bool,
    pub said: Option<String>, // новый распознанный текст для поля
    pub trans: String,
    pub cfg: Cfg,
    pub key_bad: [bool; 7], // сочетание забрала другая программа
    pub now: f64,
    pub clock: String,
    pub date: String,
    pub media: Option<Media>,
    pub lyrics: Vec<(f64, String)>,
    pub lyr_state: &'static str,
    pub sound: Sound,
    pub sys: Sys,
    pub weather: Option<Weather>,
    pub weather_err: String,
    pub clips: Vec<Clip>,
    pub vpn: Option<String>,
    pub ai: Vec<(bool, String)>, // true — человек
    pub ai_wait: bool,
    pub gpt: Option<String>, // почта вошедшего по подписке ChatGPT
    pub gpt_wait: bool,
    pub gpt_done: bool, // только что вошли, окну пора сохранить выбор
    pub ai_err: String, // почему нет ответа
    pub ai_back: Option<String>, // вопрос, на который не ответили: вернётся в поле ввода
    pub has_ai: [bool; AIS.len()], // у кого из AIS есть ключ
    pub has_deepl: bool,
    pub key_msg: [String; DL + 1], // что с ключом: AIS, потом DeepL
    pub key_in: Option<(usize, String)>, // проверенный ключ, пора сохранить
    pub asks: Vec<Ask>,
    pub toast: Option<Toast>,
    pub rec: Option<(f64, bool)>, // начало, это GIF
    pub claude: bool,
    pub autostart: bool,
    pub pawn: bool,
    pub game: bool, // идёт игра на весь экран
    pub screen: (u32, u32),
    pub warp: bool,
    pub vpn_busy: String, // чем занят, пусто — ничем
    pub vpn_err: String,
    pub vpn_save: bool,
    pub gate: Option<(String, String)>, // страна и сервер VPN Gate
    pub exit: String, // код страны, где выходим в интернет
    pub leak: bool, // IPv6 идёт мимо
    pub countries: Vec<(String, String, usize)>,
    pub gate_load: bool,
    pub gate_err: String,
    pub gate_at: f64,
    pub goto: Option<(usize, f32)>,
    pub upd: Upd,
    pub monitors: usize,
}
impl Model {
    /// Закрыт ли ИИ на время игры.
    pub fn ai_shut(&self) -> bool {
        self.game && !self.cfg.game_ai
    }
    pub fn ai_on(&self, i: usize) -> bool {
        self.has_ai[i] || i == AI_GPT && self.gpt.is_some()
    }
    pub fn toast(&mut self, icon: &'static str, text: impl Into<String>, good: Option<bool>) {
        self.toast = Some(Toast { icon, text: text.into(), till: self.now + 2.6, good });
    }
    pub fn media_pos(&self) -> f64 {
        self.media.as_ref().map_or(0.0, |m| (m.pos + if m.playing { self.now - m.at } else { 0.0 }).clamp(0.0, m.dur.max(0.0)))
    }
    pub fn lyric(&self) -> Option<usize> {
        let p = self.media_pos() + 0.25;
        self.lyrics.iter().rposition(|l| l.0 <= p)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Play,
    Next,
    Prev,
    Seek(f64),
    Vol(f32),
    Mute,
    Dev(String),
    AppVol(u32, f32),
    AppMute(u32),
    Copy(String),
    CopyClip(usize),
    Shot(&'static str), // area full ocr qr pick gif rec
    StopRec,
    Replay(u32),
    RecCfg,
    Keys,
    SaveReplay,
    Plain,
    Vpn,
    VpnOn(String),
    VpnOff,
    VpnList,
    Url(String),
    Folder,
    City(String),
    Weather,
    Ai,
    AiText(&'static str, String),
    GptIn,
    GptStop,
    GptOut,
    Key(usize, String), // номер из AIS или DL; пустая строка удаляет
    Autostart,
    Sensor,
    Claude,
    Voice,
    VoiceGet,
    Mic,
    Speech,
    Trans(String),
    Answer(u64, Option<bool>),
    Upd,
    Save,
    Moved,
    Quit,
}

pub fn wmo(c: i64, day: bool) -> (&'static str, &'static str) {
    match c {
        0 | 1 => (if day { "w_sun" } else { "w_moon" }, "Ясно"),
        2 => ("w_part", "Облачно с прояснениями"),
        3 => ("w_cloud", "Пасмурно"),
        45 | 48 => ("w_fog", "Туман"),
        51..=57 => ("w_rain", "Морось"),
        71..=77 | 85 | 86 => ("w_snow", "Снег"),
        95.. => ("w_storm", "Гроза"),
        _ => ("w_rain", "Дождь"),
    }
}
pub fn deg(v: f64) -> String {
    let r = v.round() as i64;
    format!("{}{}°", if r < 0 { "−" } else { "" }, r.abs())
}
pub fn mmss(t: f64) -> String {
    let t = t.max(0.0) as i64;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{}:{:02}", t / 60, t % 60) }
}
pub fn ago(s: f64) -> String {
    let m = (s / 60.0) as i64;
    if m < 1 { "сейчас".into() } else if m < 60 { format!("{m} мин") } else { format!("{} ч", m / 60) }
}

/// Размер кадра записи: не больше выбранной высоты, пропорции экрана, стороны чётные.
pub fn rec_size(w: u32, h: u32, res: u32) -> (u32, u32) {
    if res == 0 || res >= h { (w & !1, h & !1) } else { (((w as u64 * res as u64 / h as u64) as u32 + 1) & !1, res) }
}
/// Бит в секунду: обычное, высокое, максимум.
pub fn bitrate(size: (u32, u32), fps: u32, qual: u32) -> u32 {
    let bpp = [6u64, 11, 18][qual.min(2) as usize];
    // вдвое больше кадров не требует вдвое больше данных
    let f = if fps > 60 { 60 + (fps as u64 - 60) / 2 } else { fps as u64 };
    ((size.0 as u64 * size.1 as u64 * f * bpp / 100) as u32).clamp(3_000_000, 80_000_000)
}

/// Русский или английский. Русская фраза с английскими словами остаётся русской.
pub fn tongue(t: &str) -> &'static str {
    let ru = t.chars().filter(|c| matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')).count();
    if t.chars().filter(|c| c.is_ascii_alphabetic()).count() > ru * 3 { "en" } else { "ru" }
}
/// Похоже ли полноэкранное окно на игру. Смотрим только на вид окна: сам процесс игры не открываем, античитам это не нравится.
pub fn game_like(class: &str) -> bool {
    const NOT: [&str; 20] = ["Chrome_WidgetWin", "Mozilla", "Qt", "ApplicationFrameWindow", "Windows.UI.", "mpv", "MediaPlayerClassic", "PotPlayer", "PPTFrameClass", "screenClass", "CabinetWClass", "TscShellContainerClass", "WindowsScreenSaverClass", "Progman", "WorkerW", "Shell_", "LEVIATHAN", "XamlExplorerHostIslandWindow", "ForegroundStaging", "MultitaskingViewFrame"];
    !class.is_empty() && !NOT.iter().any(|n| class.starts_with(n))
}
/// Окно известного игрового движка: такая игра узнаётся и в обычном окне.
pub fn engine(class: &str) -> bool {
    ["UnrealWindow", "UnityWndClass", "SDL_app", "Valve001", "Respawn001", "CryENGINE", "RiotWindowClass", "GLFW30", "LWJGL", "grcWindow"].contains(&class)
}
/// Общая нагрузка видеокарты: у каждого блока складываем процессы и берём самый занятый блок, как диспетчер задач.
/// Имя показания: pid_1_luid_0x0_0xAB_phys_0_eng_3_engtype_3D.
pub fn gpu_load(v: &[(String, f64)], luid: &str) -> f32 {
    let mut m = std::collections::HashMap::<&str, f64>::new();
    for (n, x) in v {
        if let Some(i) = n.find(luid) {
            *m.entry(&n[i..]).or_default() += x;
        }
    }
    m.into_values().fold(0.0, f64::max).clamp(0.0, 100.0) as f32
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn keys() {
        let c = format!("sk-ant-api03-{}", "aB3_-".repeat(18));
        assert!(looks_key(2, &format!(" {c}\n")));
        assert!(!looks_key(2, "sk-ant-api03-..."));
        assert!(!looks_key(2, &c.replace("api03", "admin01")));
        assert!(!looks_key(2, &format!("{c} и текст")));
        assert!(looks_key(DL, "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0:fx"));
        assert!(looks_key(DL, "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0"));
        assert!(!looks_key(DL, "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1fz"));
        assert!(!looks_key(DL, &c));
        // каждый сервис узнаёт только свой ключ
        let g = format!("gsk_{}", "aB3x".repeat(13));
        let o = format!("sk-or-v1-{}", "0a1b".repeat(16));
        let p = format!("sk-proj-{}", "aB3_-".repeat(20));
        let d = format!("sk-{}", "0a1b2c3d".repeat(4));
        for (n, k) in [&g, &o, &c, &p, &d].iter().enumerate() {
            for i in 0..AIS.len() {
                assert_eq!(looks_key(i, k), i == n, "{} {k}", AIS[i].id);
            }
        }
        assert!(!looks_key(4, "sk-ключ"));
    }
    #[test]
    fn games() {
        for c in ["UnrealWindow", "UnityWndClass", "SDL_app", "Valve001", "GLFW30"] {
            assert!(game_like(c), "{c}");
        }
        for c in ["Chrome_WidgetWin_1", "MozillaWindowClass", "Qt683QWindowIcon", "Shell_TrayWnd", "LEVIATHAN-Island-Select", ""] {
            assert!(!game_like(c), "{c}");
        }
        assert!(engine("UnrealWindow") && !engine("Chrome_WidgetWin_1"));
        let mut m = Model { game: true, ..Default::default() };
        assert!(m.ai_shut());
        m.cfg.game_ai = true;
        assert!(!m.ai_shut());
    }
    #[test]
    fn tongues() {
        assert_eq!((tongue("Включи voice mode"), tongue("Hold the stairs"), tongue("Рестарт, okay"), tongue("123")), ("ru", "en", "ru", "ru"));
    }
    #[test]
    fn gpu() {
        let v: Vec<_> = [("pid_1_luid_0x0_0xAB_phys_0_eng_0_engtype_3D", 30.0), ("pid_22_luid_0x0_0xAB_phys_0_eng_0_engtype_3D", 15.0), ("pid_1_luid_0x0_0xAB_phys_0_eng_5_engtype_VideoEncode", 40.0), ("pid_1_luid_0x0_0xCD_phys_0_eng_0_engtype_3D", 99.0)].iter().map(|x| (x.0.to_string(), x.1)).collect();
        assert_eq!(gpu_load(&v, "luid_0x0_0xAB_"), 45.0);
        assert_eq!(gpu_load(&v, "luid_0x0_0xEE_"), 0.0);
    }
    #[test]
    fn ais() {
        let old: Cfg = serde_json::from_str(r#"{"key":"ab"}"#).unwrap();
        assert_eq!(AIS[old.ai_i()].id, "claude");
        assert_eq!(AIS[AI_GPT].id, "openai");
        assert_eq!(old.ai_key(2), "ab");
        let mut c = Cfg::default();
        assert_eq!(c.ai_i(), 0);
        c.ai_key_set(0, "x".into());
        c.ai = "deepseek".into();
        assert_eq!((c.ai_i(), c.ai_key(0), c.ai_key(4)), (4, "x", ""));
        c.ai_key_set(0, String::new());
        assert!(c.ai_keys.is_empty());
        let h: Vec<_> = (0..9).map(|i| (i % 2 == 0, "а".repeat(10))).collect();
        assert_eq!(tail(&h, 1000).len(), 9);
        assert_eq!(tail(&h, 35).len(), 3);
        assert_eq!(tail(&h, 45).len(), 3); // ответ без вопроса в начало не попадает
        assert_eq!(tail(&h, 1).len(), 1);
    }
    #[test]
    fn mic() {
        assert_eq!(loudness(&[(20.0, 0.0); 10]), Loud::Fine); // рано судить
        assert_eq!(loudness(&[(20.0, 0.0); 30]), Loud::Quiet);
        let mut h = vec![(20.0, 0.0); 30];
        h.push((900.0, 0.0));
        assert_eq!(loudness(&h), Loud::Fine);
        assert_eq!(loudness(&[(9000.0, 0.05); 4]), Loud::Clip);
        let mut q: Vec<i16> = (0..16000).map(|i| ((i as f32 * 0.1).sin() * 700.0) as i16).collect();
        assert!(boost(&mut q) > 10.0 && q.iter().all(|v| v.abs() < 9500));
        let mut l = vec![8000i16; 100];
        assert_eq!(boost(&mut l), 1.0);
        assert_eq!(boost(&mut [3i16; 100]), 1.0);
        let mut long = vec![3000i16; 16000 * 60];
        long[16000 * 20..16000 * 20 + 8000].fill(0);
        let p = split(&long);
        assert_eq!(p.iter().map(|x| x.len()).sum::<usize>(), long.len());
        assert!(p.iter().all(|x| x.len() <= 25 * 16000));
        assert!((16000 * 20..16000 * 20 + 8000).contains(&p[0].len()));
        assert_eq!(split(&long[..5000]).len(), 1);
    }
    #[test]
    fn gate() {
        let c = |p: &str| { // base64 без библиотеки
            const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
            format!("# x\r\nproto {p}\r\nremote 1.2.3.4 1590\r\n").as_bytes().chunks(3).map(|b| { let n = (b[0] as u32) << 16 | (*b.get(1).unwrap_or(&0) as u32) << 8 | *b.get(2).unwrap_or(&0) as u32; (0..4).map(|i| if i > b.len() { '=' } else { A[(n >> (18 - 6 * i) & 63) as usize] as char }).collect::<String>() }).collect::<String>()
        };
        let row = |h: &str, s: u32, cc: &str, p: &str| format!("{h},1.2.3.4,{s},5,100,Name,{cc},1,2,3,4,2weeks,own,er,msg,{}\r\n", c(p));
        let t = format!("*vpn_servers\r\n#HostName,IP\r\n{}{}{}{}{}*\r\n", row("a1", 5, "JP", "tcp"), row("b2", 9, "KR", "tcp"), row("c3", 7, "JP", "tcp"), row("d4", 99, "US", "udp"), row("e'; calc", 99, "US", "tcp"));
        let l = gate_parse(&t);
        assert_eq!(l.iter().map(|s| s.host.as_str()).collect::<Vec<_>>(), ["b2", "c3", "a1"]);
        assert_eq!(l[0].port, 1590);
        assert_eq!(gate_countries(&l), [("JP".into(), "Япония".into(), 2), ("KR".into(), "Южная Корея".into(), 1)]);
        assert_eq!(trace_parse("fl=1\nip=1.2.3.4\nloc=PL\nwarp=on\n"), Some(("1.2.3.4".into(), "PL".into(), true)));
        assert_eq!(trace_parse("<html>"), None);
    }
    #[test]
    fn tiles() {
        // настройки от прошлых версий: новых полей нет, лишнего не прячем
        let c: Cfg = serde_json::from_str(r#"{"hover":true,"city":"Осло"}"#).unwrap();
        assert!(c.hover && c.tiles == tiles0() && c.hide.is_empty());
        assert!(!c.tiles.iter().any(|t| t == "gif" || t == "pipette"));
        let mut v = c.tiles;
        flip(&mut v, "area");
        flip(&mut v, "gif");
        flip(&mut v, "area");
        assert_eq!(v[0], "screen");
        assert_eq!(v[v.len() - 2..], ["gif", "area"]);
    }
    #[test]
    fn combos() {
        assert_eq!(combo(KEYS0[6]), "Ctrl+Shift+F6");
        assert!(combo_ok(0x41, 0, &KEYS0).is_err());
        assert!(combo_ok(2 << 16 | 0x43, 0, &KEYS0).is_err());
        assert!(combo_ok(KEYS0[1], 0, &KEYS0).is_err());
        assert!(combo_ok(0x74, 0, &KEYS0).is_ok());
    }
}
