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
    pub clips: bool,
    pub lyrics: bool,
    pub upd: bool,
    pub sensor: bool,
    pub scale: f32,
    pub monitor: usize,
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    pub key: String,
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
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg { hover: false, hide_full: true, hide_cap: true, clips: true, lyrics: true, upd: true, sensor: false, scale: 1.0, monitor: 0, city: String::new(), lat: 0.0, lon: 0.0, key: String::new(), notes: vec![String::new()], pins: vec![], lang: "en".into(), deepl: String::new(), mic: false, replay: 0, keep: 180, fps: 60, res: 0, qual: 1 }
    }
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
    pub temp: f32,
    pub used: f64,
    pub total: f64,
    pub watt: f32,
    pub fan: Option<f32>,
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

#[derive(Default)]
pub struct Model {
    pub voice: Voice,
    pub level: f32,
    pub model: bool,
    pub said: Option<String>, // новый распознанный текст для поля
    pub trans: String,
    pub cfg: Cfg,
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
    pub has_key: bool,
    pub has_deepl: bool,
    pub asks: Vec<Ask>,
    pub toast: Option<Toast>,
    pub rec: Option<(f64, bool)>, // начало, это GIF
    pub claude: bool,
    pub autostart: bool,
    pub pawn: bool,
    pub screen: (u32, u32),
    pub warp: bool,
    pub warp_busy: bool,
    pub goto: Option<(usize, f32)>,
    pub upd: Upd,
    pub monitors: usize,
}
impl Model {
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
    SaveReplay,
    Plain,
    Vpn,
    Warp,
    Url(String),
    Folder,
    City(String),
    Weather,
    Ai,
    AiText(&'static str, String),
    Key(String),
    DeepL(String),
    Autostart,
    Sensor,
    Claude,
    Voice,
    VoiceGet,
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
