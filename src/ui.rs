//! Интерфейс: пилюля, уведомления и панель. Рисует и сразу разбирает клики.
use crate::gfx::*;
use crate::model::*;
use std::collections::HashMap;

pub const PW: f32 = 924.0;
pub const PH: f32 = 520.0;
const RAIL: f32 = 158.0;
pub const TABS: [(&str, &str); 10] = [("home", "Главная"), ("clip", "Буфер"), ("music", "Музыка"), ("note", "Заметки"), ("lang", "Перевод"), ("ai", "Чат с ИИ"), ("cloud", "Погода"), ("chip", "Система"), ("shield", "VPN"), ("gear", "Настройки")];

/// «Поле», которое ждёт сочетание клавиш.
pub const BIND: &str = "hotkey";

/// Поля в несколько строк.
const AREAS: [&str; 2] = ["note", "said"];

#[derive(Default, Clone)]
pub struct Edit {
    pub s: String,
    pub cur: usize,
    pub all: bool,
}
/// Где человек видит расход подписки ChatGPT.
const USAGE: &str = "https://chatgpt.com/settings/usage";
impl Edit {
    pub fn set(&mut self, s: &str) {
        self.s = s.into();
        self.cur = s.len();
        self.all = false;
    }
    pub fn put(&mut self, t: &str) {
        if self.all {
            self.set("");
        }
        self.s.insert_str(self.cur, t);
        self.cur += t.len();
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Back,
    Del,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Enter,
    All,
}

pub struct Ui {
    pub open: bool,
    pub pin: bool,
    pub tab: usize,
    pub m: (f32, f32),
    pub down: bool,
    pub press: bool,
    pub click: bool,
    pub wheel: f32,
    pub drag: Option<String>,
    pub focus: Option<&'static str>,
    pub edits: HashMap<&'static str, Edit>,
    pub scroll: HashMap<&'static str, f32>,
    pub acts: Vec<Act>,
    pub w: f32,
    pub h: f32,
    pub v: (f32, f32),
    pub grow: f32, // 0 пилюля … 1 панель
    pub hand: bool,
    pub note: usize,
    pub sel: usize,
    pub devs: bool,
    pub mics: bool,
    pub edit: bool, // открыт выбор кнопок главной
    pub week: bool,
    pub submit: Option<&'static str>,
    pub blink: f32,
    pub bind: usize, // какое сочетание ждём, пока фокус на BIND
    pub bind_msg: String,
}
impl Default for Ui {
    fn default() -> Self {
        Ui { open: false, pin: false, tab: 0, m: (-1.0, -1.0), down: false, press: false, click: false, wheel: 0.0, drag: None, focus: None, edits: HashMap::new(), scroll: HashMap::new(), acts: vec![], w: 190.0, h: 34.0, v: (0.0, 0.0), grow: 0.0, hand: false, note: 0, sel: 0, devs: false, mics: false, edit: false, week: false, submit: None, blink: 1.0, bind: 0, bind_msg: String::new() }
    }
}
impl Ui {
    pub fn ed(&mut self, id: &'static str) -> &mut Edit {
        self.edits.entry(id).or_default()
    }
    pub fn typed(&mut self, t: &str) {
        if let Some(f) = self.focus {
            let one = !AREAS.contains(&f);
            let t: String = t.chars().filter(|c| !c.is_control() || (*c == '\n' && !one)).collect();
            self.ed(f).put(&t);
        }
    }
    pub fn key(&mut self, k: Key) {
        let Some(f) = self.focus else { return };
        let e = self.ed(f);
        let prev = e.s[..e.cur].char_indices().next_back().map_or(0, |c| c.0);
        let next = e.s[e.cur..].chars().next().map_or(e.cur, |c| e.cur + c.len_utf8());
        if e.all && matches!(k, Key::Back | Key::Del) {
            return e.set("");
        }
        let line = |s: &str, c: usize| (s[..c].rfind('\n').map_or(0, |i| i + 1), s[c..].find('\n').map_or(s.len(), |i| c + i));
        let (a, b) = line(&e.s, e.cur);
        match k {
            Key::Back => {
                e.s.replace_range(prev..e.cur, "");
                e.cur = prev;
            }
            Key::Del => e.s.replace_range(e.cur..next, ""),
            Key::Left => e.cur = prev,
            Key::Right => e.cur = next,
            Key::Home => e.cur = a,
            Key::End => e.cur = b,
            Key::Up | Key::Down => {
                let col = e.s[a..e.cur].chars().count();
                let to = if k == Key::Up { (a > 0).then(|| line(&e.s, a - 1)) } else { (b < e.s.len()).then(|| line(&e.s, b + 1)) };
                if let Some((x, y)) = to {
                    e.cur = e.s[x..y].char_indices().nth(col).map_or(y, |c| x + c.0);
                }
            }
            Key::Enter => {
                if AREAS.contains(&f) {
                    e.put("\n");
                } else {
                    self.submit = Some(f);
                }
                return;
            }
            Key::All => {
                e.all = !e.s.is_empty();
                return;
            }
        }
        e.all = false;
    }
    /// Размер, к которому остров стремится.
    pub fn goal(&self, m: &Model, tw: &dyn Fn(F, f32, &str) -> f32) -> (f32, f32) {
        if !m.asks.is_empty() {
            return (560.0, 172.0);
        }
        if self.open {
            return (PW, PH);
        }
        let hov = self.m.0 >= 0.0;
        let h = if hov { 38.0 } else { 34.0 };
        if m.rec.is_some() {
            return (236.0, h);
        }
        if m.voice != Voice::Idle && !matches!(m.voice, Voice::Load(_)) {
            return (if m.loud == Loud::Fine { 212.0 } else { 266.0 }, h);
        }
        if let Some(t) = &m.toast {
            return ((tw(F::Bold, 16.0, &t.text) + 72.0).clamp(150.0, 520.0), h);
        }
        if let Some(x) = m.media.as_ref().filter(|x| x.playing) {
            return ((tw(F::Bold, 16.0, &x.title) + tw(F::Text, 16.0, &x.artist) + 126.0).clamp(200.0, 420.0), h);
        }
        (if m.weather.is_some() { 196.0 } else { 146.0 }, h)
    }
    /// Пружина. true — ещё движется.
    pub fn step(&mut self, goal: (f32, f32), dt: f32) -> bool {
        let dt = dt.min(0.034);
        let n = 4;
        for _ in 0..n {
            let d = dt / n as f32;
            for (x, v, g) in [(&mut self.w, &mut self.v.0, goal.0), (&mut self.h, &mut self.v.1, goal.1)] {
                *v += ((g - *x) * 420.0 - *v * 36.0) * d;
                *x += *v * d;
            }
        }
        let g = ((self.h - 60.0) / (PH - 60.0)).clamp(0.0, 1.0);
        self.grow = g;
        let still = (self.w - goal.0).abs() < 0.4 && (self.h - goal.1).abs() < 0.4 && self.v.0.abs() < 4.0 && self.v.1.abs() < 4.0;
        if still {
            (self.w, self.h) = goal;
            self.v = (0.0, 0.0);
        }
        !still
    }
}

pub struct Cx<'a, 'b> {
    pub c: &'a mut Canvas<'b>,
    pub u: &'a mut Ui,
    pub m: &'a mut Model,
}

pub fn draw(c: &mut Canvas, u: &mut Ui, m: &mut Model) {
    let (w, h) = (u.w, u.h);
    let big = u.open || !m.asks.is_empty();
    let wing = 7.0 + 4.0 * u.grow;
    let k = 9.0 + 13.0 * u.grow;
    let shape = hull(w, h, wing, k);
    c.fill(&shape, DEEP, 1.0);
    u.hand = false;
    if u.click || u.press {
        // фокус снимется, если нажали мимо поля
        if u.press && u.focus.is_some() && big {
            u.focus = None;
        }
    }
    let mut x = Cx { c, u, m };
    if !x.m.asks.is_empty() {
        x.c.alpha = ((h - 60.0) / 90.0).clamp(0.0, 1.0);
        x.ask(w);
    } else if x.u.open || x.u.grow > 0.12 {
        x.c.alpha = ((x.u.grow - 0.25) / 0.6).clamp(0.0, 1.0);
        x.c.ox = (w - PW) / 2.0;
        x.panel();
        x.c.ox = 0.0;
    }
    if !big && x.u.grow < 0.12 {
        x.c.alpha = (1.0 - (h - 40.0) / 30.0).clamp(0.0, 1.0);
        x.pill(w, h);
    }
    x.c.alpha = 1.0;
    c.keep(&shape);
    // светлая кромка по низу корпуса
    let e = poly(&[(wing, h - k * 0.55), (wing + k * 0.55, h - 0.6), (w - wing - k.min(h * 0.45), h - 0.6), (w - wing - 0.6, h - k.min(h * 0.45)), (w - wing - 0.6, wing)], false);
    c.stroke(&e, mix(SEAM, FOG, 0.25), 0.9, 1.0);
    c.stroke(&poly(&[(wing + 0.6, wing), (wing + 0.6, h - k * 0.55)], false), SEAM, 0.9, 1.0);
    u.click = false;
    u.press = false;
    u.wheel = 0.0;
    u.submit = None;
    if !u.down {
        u.drag = None;
    }
}

impl Cx<'_, '_> {
    // ---------- кирпичики ----------
    fn mp(&self) -> (f32, f32) {
        (self.u.m.0 - self.c.ox, self.u.m.1)
    }
    fn hot(&mut self, q: R) -> bool {
        self.u.drag.is_none() && q.has(self.mp())
    }
    fn hit(&mut self, q: R) -> bool {
        let h = self.hot(q);
        self.u.hand |= h;
        h && self.u.click
    }
    fn act(&mut self, a: Act) {
        self.u.acts.push(a);
    }
    fn btn(&mut self, q: R, ic: &str, t: &str, main: bool) -> bool {
        let h = self.hot(q);
        let (bg, fg) = if main { (if h { [255; 3] } else { BONE }, DEEP) } else { (if h { LIFT } else { HULL }, BONE) };
        self.c.cut(q, 8.0, bg, 1.0);
        if !main {
            self.c.cut_line(q, 8.0, if h { DIM } else { SEAM }, 1.0);
        }
        let tw = if t.is_empty() { 0.0 } else { self.c.tw(F::Bold, 16.0, t) };
        let iw = if ic.is_empty() { 0.0 } else { 18.0 };
        let gap = if iw > 0.0 && tw > 0.0 { 8.0 } else { 0.0 };
        let x = q.x + (q.w - tw - iw - gap) / 2.0;
        if iw > 0.0 {
            self.c.icon(ic, x, q.y + (q.h - 18.0) / 2.0, 18.0, fg, 1.0);
        }
        self.c.text(x + iw + gap, q.y + q.h / 2.0 + 5.5, F::Bold, 16.0, fg, t);
        self.hit(q)
    }
    fn ico(&mut self, q: R, ic: &str, z: f32, c: Rgb) -> bool {
        let h = self.hot(q);
        self.c.icon(ic, q.x + (q.w - z) / 2.0, q.y + (q.h - z) / 2.0, z, if h { BONE } else { c }, 1.0);
        self.hit(q)
    }
    fn head(&mut self, x: f32, y: f32, t: &str) -> f32 {
        self.c.text(x, y, F::Head, 25.0, BONE, t)
    }
    fn hr(&mut self, x: f32, y: f32, w: f32) {
        self.c.rect(r(x, y, w, 1.0), [29, 30, 33], 1.0);
    }
    /// Ползунок 0..1; Some(новое значение), пока тянут.
    fn slider(&mut self, id: &str, q: R, v: f32, col: Rgb) -> Option<f32> {
        let area = r(q.x - 4.0, q.y - 8.0, q.w + 8.0, q.h + 16.0);
        let h = self.hot(area);
        self.u.hand |= h;
        if h && self.u.press {
            self.u.drag = Some(id.into());
        }
        let on = self.u.drag.as_deref() == Some(id);
        let v = v.clamp(0.0, 1.0);
        self.c.fill(&skew(q, 3.0), LIFT, 1.0);
        if v > 0.005 {
            self.c.fill(&skew(r(q.x, q.y, (q.w * v).max(6.0), q.h), 3.0), col, 1.0);
        }
        let kx = q.x + q.w * v;
        let g = if on || h { 3.0 } else { 1.0 };
        self.c.fill(&skew(r(kx - 5.0, q.y - 4.0 - g, 10.0, q.h + 8.0 + 2.0 * g), 4.0), BONE, 1.0);
        on.then(|| ((self.mp().0 - q.x) / q.w).clamp(0.0, 1.0))
    }
    fn meter(&mut self, q: R, v: f32, col: Rgb) {
        self.c.fill(&skew(q, 3.0), LIFT, 1.0);
        self.c.fill(&skew(r(q.x, q.y, (q.w * v.clamp(0.0, 1.0)).max(5.0), q.h), 3.0), col, 1.0);
    }
    fn switch(&mut self, q: R, on: bool) {
        self.c.fill(&skew(r(q.x, q.y, 54.0, 26.0), 7.0), if on { OK } else { LIFT }, 1.0);
        self.c.fill(&skew(r(q.x + if on { 26.0 } else { 4.0 }, q.y + 4.0, 24.0, 18.0), 5.0), if on { DEEP } else { DIM }, 1.0);
    }
    fn gem(&mut self, x: f32, y: f32, z: f32, c: Rgb) {
        self.c.fill(&poly(&[(x, y - z), (x + z, y), (x, y + z), (x - z, y)], true), c, 1.0);
    }
    /// Прокрутка: возвращает смещение, выставляет обрезку. После списка вызвать clip(None).
    fn scroll(&mut self, id: &'static str, q: R, full: f32) -> f32 {
        let max = (full - q.h).max(0.0);
        let hot = q.has(self.mp());
        let wh = self.u.wheel;
        let s = self.u.scroll.entry(id).or_default();
        if hot {
            *s -= wh * 60.0;
        }
        *s = s.clamp(0.0, max);
        let s = *s;
        if max > 0.0 {
            let h = (q.h * q.h / full).max(26.0);
            self.c.rect(r(q.right() + 5.0, q.y + (q.h - h) * s / max, 3.0, h), DIM, 0.8);
        }
        self.c.clip(Some(q));
        s
    }
    fn field(&mut self, id: &'static str, q: R, hint: &str, secret: bool) -> bool {
        let h = self.hot(q);
        if h && self.u.press {
            self.u.focus = Some(id);
        }
        let on = self.u.focus == Some(id);
        self.c.cut(q, 7.0, [11, 11, 13], 1.0);
        self.c.cut_line(q, 7.0, if on { BONE } else if h { DIM } else { SEAM }, 1.0);
        let e = self.u.ed(id).clone();
        let show = if secret { "•".repeat(e.s.chars().count()) } else { e.s.clone() };
        let cur = if secret { e.s[..e.cur].chars().count() * '•'.len_utf8() } else { e.cur };
        let (x, by) = (q.x + 12.0, q.y + q.h / 2.0 + 5.5);
        if show.is_empty() {
            self.c.text(x, by, F::Text, 16.0, DIM, hint);
        }
        self.c.clip(Some(r(q.x + 8.0, q.y, q.w - 16.0, q.h)));
        let cw = self.c.tw(F::Text, 16.0, &show[..cur]);
        let off = (cw - (q.w - 30.0)).max(0.0);
        if on && e.all {
            let w = self.c.tw(F::Text, 16.0, &show);
            self.c.rect(r(x - off, q.y + 6.0, w, q.h - 12.0), DIM, 0.6);
        }
        self.c.text(x - off, by, F::Text, 16.0, BONE, &show);
        if on {
            self.c.rect(r(x - off + cw, q.y + 8.0, 1.5, q.h - 16.0), BONE, 1.0);
        }
        self.c.clip(None);
        self.u.submit == Some(id)
    }
    fn empty(&mut self, q: R, a: &str, b: &str) {
        let y = q.y + q.h / 2.0;
        self.c.text_c(q.x + q.w / 2.0, y - 4.0, F::Bold, 18.0, FOG, a);
        for (i, l) in self.c.wrap(F::Text, 16.0, b, q.w - 40.0).into_iter().enumerate() {
            self.c.text_c(q.x + q.w / 2.0, y + 19.0 + i as f32 * 20.0, F::Text, 16.0, DIM, l.1.trim());
        }
    }

    // ---------- свёрнутый остров ----------
    fn pill(&mut self, w: f32, h: f32) {
        let q = r(0.0, 0.0, w, h);
        let by = h / 2.0 + 5.0;
        if self.hit(q) {
            if self.m.rec.is_some() { self.act(Act::StopRec) } else if matches!(self.m.voice, Voice::Rec(_)) { self.act(Act::Voice) } else { self.u.open = true }
        }
        if let Some((t0, gif)) = self.m.rec {
            let t = self.m.now - t0;
            let a = if t.fract() < 0.6 { 1.0 } else { 0.35 };
            self.c.fill(&poly(&[(26.0, h / 2.0 - 6.0), (32.0, h / 2.0), (26.0, h / 2.0 + 6.0), (20.0, h / 2.0)], true), RED, a);
            self.c.text(42.0, by, F::Bold, 16.0, BONE, &format!("{} {}", if gif { "GIF" } else { "Запись" }, mmss(t)));
            self.c.text_r(w - 22.0, by, F::Bold, 16.0, RED, "Стоп");
            return;
        }
        let v = self.m.voice;
        if v != Voice::Idle && !matches!(v, Voice::Load(_)) {
            let rec = matches!(v, Voice::Rec(_));
            self.c.icon("mic", 20.0, h / 2.0 - 9.0, 18.0, if rec { RED } else { FOG }, 1.0);
            self.c.text(46.0, by, F::Bold, 16.0, BONE, match v { Voice::Rec(_) => ["Говори", "Плохо слышно", "Слишком громко"][self.m.loud as usize], Voice::Hear => "Распознаю", _ => "Перевожу" });
            for i in 0..12 {
                let p = (self.m.now * 9.0 + i as f64 * 0.9).sin().abs() as f32;
                let bh = 3.0 + 16.0 * if rec { self.m.level.min(1.0) } else { 0.35 } * (0.35 + 0.65 * p);
                self.c.rect(r(w - 82.0 + i as f32 * 5.0, h / 2.0 - bh / 2.0, 3.0, bh), if rec && self.m.loud != Loud::Fine { RED } else if rec { BONE } else { DIM }, 1.0);
            }
            return;
        }
        if let Some(t) = self.m.toast.clone() {
            let c = match t.good { Some(true) => OK, Some(false) => RED, None => BONE };
            self.c.icon(t.icon, 20.0, h / 2.0 - 8.5, 17.0, c, 1.0);
            let s = self.c.fit(F::Bold, 16.0, &t.text, w - 66.0);
            self.c.text(46.0, by, F::Bold, 16.0, BONE, &s);
            return;
        }
        if let Some(x) = self.m.media.clone().filter(|x| x.playing) {
            let q = r(17.0, h / 2.0 - 11.0, 22.0, 22.0);
            match &x.cover {
                Some(i) => self.c.image(q, i, 5.0),
                None => self.c.icon("music", q.x + 2.0, q.y + 2.0, 18.0, BONE, 1.0),
            }
            let room = w - 104.0;
            let t = self.c.fit(F::Bold, 16.0, &x.title, room);
            let d = self.c.text(47.0, by, F::Bold, 16.0, BONE, &t);
            if room - d > 40.0 {
                let a = self.c.fit(F::Text, 16.0, &x.artist, room - d - 8.0);
                self.c.text(47.0 + d + 8.0, by, F::Text, 16.0, FOG, &a);
            }
            let vol = if self.m.sound.mute { 0.15 } else { 1.0 };
            for i in 0..5 {
                let f = i as f64;
                let p = ((self.m.now * (3.1 + f * 0.83) + f * 1.7).sin() * 0.5 + (self.m.now * (5.3 - f * 0.6) + f).sin() * 0.5).abs() as f32;
                let bh = 3.0 + 13.0 * p * vol;
                self.c.rect(r(w - 42.0 + i as f32 * 5.0, h / 2.0 - bh / 2.0, 3.0, bh), BONE, 1.0);
            }
            return;
        }
        let b = self.u.blink;
        self.c.beast_tiny(17.0, h / 2.0 - 10.5, 24.0, b);
        let clock = self.m.clock.clone();
        if let Some(x) = self.m.weather.clone() {
            self.c.text_c(w / 2.0 + 1.0, by + 0.5, F::Bold, 18.0, BONE, &clock);
            self.c.icon(wmo(x.code, x.day).0, w - 63.0, h / 2.0 - 8.5, 17.0, FOG, 1.0);
            self.c.text_r(w - 18.0, by, F::Text, 16.0, FOG, &deg(x.t));
        } else {
            self.c.text_c(w / 2.0 + 13.0, by + 0.5, F::Bold, 18.0, BONE, &clock);
        }
    }

    // ---------- запрос Claude Code ----------
    fn ask(&mut self, w: f32) {
        let a = self.m.asks[0].clone();
        self.c.icon("term", 30.0, 20.0, 22.0, BONE, 1.0);
        self.c.text(62.0, 37.0, F::Head, 24.0, BONE, "Claude Code просит разрешение");
        let n = self.m.asks.len();
        let d = if n > 1 { format!("ещё {}", n - 1) } else { a.dir.rsplit(['\\', '/']).next().unwrap_or("").to_string() };
        let d = self.c.fit(F::Text, 16.0, &d, 150.0);
        self.c.text_r(w - 32.0, 36.0, F::Text, 16.0, FOG, &d);
        let q = r(30.0, 54.0, w - 62.0, 54.0);
        self.c.cut(q, 8.0, HULL, 1.0);
        self.c.text(42.0, 74.0, F::Bold, 16.0, GOLD, &a.tool);
        let l = self.c.wrap(F::Text, 16.0, &a.what.replace('\n', " "), q.w - 24.0);
        let more = l.len() > 1;
        let s = self.c.fit(F::Text, 16.0, &a.what, q.w - 24.0);
        self.c.text(42.0, 97.0, F::Text, 16.0, BONE, &s);
        let y = 120.0;
        if self.btn(r(30.0, y, 150.0, 36.0), "check", "Разрешить", true) {
            self.act(Act::Answer(a.id, Some(true)));
        }
        if self.btn(r(188.0, y, 150.0, 36.0), "x", "Запретить", false) {
            self.act(Act::Answer(a.id, Some(false)));
        }
        // длинную команду одобрять вслепую не предлагаем: прямо говорим, что показана не вся
        if self.btn(r(346.0, y, w - 378.0, 36.0), "", if more { "Показано не всё: в терминал" } else { "Решу в терминале" }, false) {
            self.act(Act::Answer(a.id, None));
        }
    }

    // ---------- панель ----------
    fn panel(&mut self) {
        // левая рубка: змей, название, разделы
        self.c.beast(24.0, 15.0, 50.0, 14, 0.0);
        self.c.text(82.0, 38.0, F::Head, 24.0, BONE, "LEVIATHAN");
        self.c.text(82.0, 57.0, F::Text, 16.0, FOG, "Island");
        let mut y = 76.0;
        for (i, (ic, t)) in TABS.iter().enumerate() {
            // спрятанный раздел виден, только пока открыт
            if self.u.tab != i && self.m.cfg.hide.iter().any(|x| x == ic) {
                continue;
            }
            let q = r(20.0, y, RAIL - 8.0, 35.0);
            let on = self.u.tab == i;
            let h = self.hot(q);
            if on {
                self.c.cut(q, 9.0, BONE, 1.0);
            } else if h {
                self.c.cut(q, 9.0, HULL, 1.0);
            }
            let c = if on { DEEP } else if h { BONE } else { FOG };
            self.c.icon(ic, q.x + 12.0, y + 8.0, 19.0, c, 1.0);
            self.c.text(q.x + 42.0, y + 23.5, F::Bold, 17.0, c, t);
            if self.hit(q) && !on {
                self.u.tab = i;
                self.u.edit = false;
                self.u.focus = None;
                self.u.devs = false;
                self.u.mics = false;
            }
            y += 38.0;
        }
        // низ рубки: время и булавка
        let ck = self.m.clock.clone();
        self.c.text(32.0, 490.0, F::Head, 30.0, BONE, &ck);
        let dt = self.m.date.clone();
        self.c.text(94.0, 489.0, F::Text, 16.0, FOG, &dt);
        let p = r(142.0, 468.0, 30.0, 30.0);
        let pin = self.u.pin;
        if self.ico(p, "pin", 18.0, if pin { OK } else { DIM }) {
            self.u.pin = !pin;
        }
        let gx = 20.0 + RAIL;
        self.c.rect(r(gx + 6.0, 16.0, 1.0, PH - 32.0), [29, 30, 33], 1.0);
        let q = r(gx + 26.0, 20.0, PW - gx - 26.0 - 34.0, PH - 40.0);
        match self.u.tab {
            0 => self.home(q),
            1 => self.clips(q),
            2 => self.music(q),
            3 => self.notes(q),
            4 => self.translate(q),
            5 => self.ai(q),
            6 => self.weather(q),
            7 => self.system(q),
            8 => self.vpn(q),
            _ => self.settings(q),
        }
        self.c.clip(None);
    }

    fn player(&mut self, x: f32, y: f32, w: f32) {
        let m = self.m.media.clone().unwrap_or_default();
        let cx = x + w / 2.0;
        if self.ico(r(cx - 62.0, y, 36.0, 36.0), "prev", 19.0, FOG) {
            self.act(Act::Prev);
        }
        let q = r(cx - 20.0, y - 2.0, 40.0, 40.0);
        let h = self.hot(q);
        self.c.cut(q, 9.0, if h { [255; 3] } else { BONE }, 1.0);
        self.c.icon(if m.playing { "pause" } else { "play" }, cx - 9.0, y + 9.0, 18.0, DEEP, 1.0);
        if self.hit(q) {
            self.act(Act::Play);
        }
        if self.ico(r(cx + 26.0, y, 36.0, 36.0), "next", 19.0, FOG) {
            self.act(Act::Next);
        }
    }
    fn seek(&mut self, x: f32, y: f32, w: f32) {
        let (d, p) = (self.m.media.as_ref().map_or(0.0, |m| m.dur), self.m.media_pos());
        if d <= 0.0 {
            return;
        }
        self.c.text(x, y + 6.0, F::Text, 15.0, FOG, &mmss(p));
        self.c.text_r(x + w, y + 6.0, F::Text, 15.0, FOG, &mmss(d));
        if let Some(v) = self.slider("seek", r(x + 42.0, y - 2.0, w - 84.0, 5.0), (p / d) as f32, BONE) {
            if self.u.press || !self.u.down {
                self.act(Act::Seek(v as f64 * d));
            }
            let now = self.m.now;
            if let Some(m) = &mut self.m.media {
                m.pos = v as f64 * d;
                m.at = now;
            }
            self.u.acts.retain(|a| !matches!(a, Act::Seek(_)));
            self.act(Act::Seek(v as f64 * d));
        }
    }
    fn volume(&mut self, x: f32, y: f32, w: f32) {
        let s = self.m.sound.clone();
        if self.ico(r(x, y, 30.0, 30.0), if s.mute { "mute" } else { "vol" }, 19.0, if s.mute { RED } else { FOG }) {
            self.act(Act::Mute);
        }
        let dw = 178.0;
        let sw = w - 40.0 - 44.0 - dw - 14.0;
        if let Some(v) = self.slider("vol", r(x + 42.0, y + 12.0, sw, 6.0), s.vol, if s.mute { DIM } else { BONE }) {
            self.m.sound.vol = v;
            self.act(Act::Vol(v));
        }
        self.c.text_r(x + 42.0 + sw + 40.0, y + 20.5, F::Bold, 17.0, BONE, &format!("{}", (s.vol * 100.0).round()));
        let q = r(x + w - dw, y - 1.0, dw, 32.0);
        let h = self.hot(q);
        self.c.cut(q, 7.0, if h { LIFT } else { HULL }, 1.0);
        let t = self.c.fit(F::Text, 16.0, &s.dev, dw - 40.0);
        self.c.text(q.x + 12.0, y + 20.5, F::Text, 16.0, BONE, &t);
        self.c.icon("chev", q.right() - 25.0, y + 8.0, 15.0, FOG, 1.0);
        if self.hit(q) && s.devs.len() > 1 {
            self.u.devs = !self.u.devs;
            self.u.click = false;
        }
    }
    /// Список устройств поверх остального; вызывать последним.
    fn devlist(&mut self, x: f32, y: f32) {
        if !self.u.devs {
            return;
        }
        let s = self.m.sound.clone();
        let q = r(x - 90.0, y, 268.0, 12.0 + 32.0 * s.devs.len() as f32);
        self.c.cut(q, 9.0, LIFT, 1.0);
        self.c.cut_line(q, 9.0, DIM, 1.0);
        for (i, (id, n)) in s.devs.iter().enumerate() {
            let l = r(q.x + 6.0, q.y + 6.0 + 32.0 * i as f32, q.w - 12.0, 32.0);
            if self.hot(l) {
                self.c.cut(l, 6.0, SEAM, 1.0);
            }
            let on = *n == s.dev;
            if on {
                self.gem(l.x + 12.0, l.y + 16.0, 4.0, OK);
            }
            let t = self.c.fit(F::Text, 16.0, n, l.w - 34.0);
            self.c.text(l.x + 24.0, l.y + 21.5, F::Text, 16.0, BONE, &t);
            if self.hit(l) {
                self.act(Act::Dev(id.clone()));
                self.m.sound.dev = n.clone();
                self.u.devs = false;
                self.u.mics = false;
            }
        }
        if self.u.click && !q.has(self.mp()) {
            self.u.devs = false;
        }
    }
    fn clip_row(&mut self, i: usize, q: R, full: bool) -> bool {
        let c = self.m.clips[i].clone();
        let h = self.hot(q);
        if h {
            self.c.cut(q, 7.0, HULL, 1.0);
        }
        let mut x = q.x + 10.0;
        let by = q.y + q.h / 2.0 + 5.5;
        let right = if full && h { 76.0 } else { 62.0 };
        if let Some(im) = &c.img {
            self.c.image(r(x, q.y + 4.0, 44.0, q.h - 8.0), im, 4.0);
            x += 54.0;
        } else if let Some(k) = hex(&c.text) {
            self.c.cut(r(x, q.y + q.h / 2.0 - 8.0, 16.0, 16.0), 4.0, k, 1.0);
            x += 25.0;
        }
        let t = self.c.fit(F::Text, 17.0, c.text.trim(), q.right() - right - x);
        self.c.text(x, by, F::Text, 17.0, BONE, &t);
        if !(full && h) {
            let pin = self.m.cfg.pins.contains(&c.text) && c.img.is_none();
            if pin {
                self.c.icon("pin", q.right() - 24.0, q.y + q.h / 2.0 - 8.0, 16.0, GOLD, 1.0);
            } else {
                self.c.text_r(q.right() - 8.0, by, F::Text, 15.0, DIM, &ago(self.m.now - c.at));
            }
        }
        self.hit(q)
    }

    /// Что показывать на главной и слева.
    fn arrange(&mut self, q: R) {
        self.head(q.x, q.y + 22.0, "Кнопки на главной");
        self.c.text(q.x, q.y + 46.0, F::Text, 16.0, FOG, "Нажми, чтобы убрать или вернуть. Возвращённая встаёт в конец, так меняется порядок");
        let w = (q.w - 24.0) / 4.0;
        for (i, (id, t)) in TILES.iter().enumerate() {
            let k = r(q.x + (i % 4) as f32 * (w + 8.0), q.y + 62.0 + (i / 4) as f32 * 80.0, w, 72.0);
            let at = self.m.cfg.tiles.iter().position(|x| x == id);
            let h = self.hot(k);
            let c = if at.is_some() { BONE } else { DIM };
            self.c.cut(k, 11.0, if h { LIFT } else if at.is_some() { HULL } else { DEEP }, 1.0);
            self.c.cut_line(k, 11.0, if at.is_some() { OK } else { SEAM }, 1.0);
            self.c.icon(id, k.x + 13.0, k.y + 11.0, 21.0, c, 1.0);
            if let Some(n) = at {
                self.c.text_r(k.right() - 13.0, k.y + 27.0, F::Bold, 16.0, OK, &(n + 1).to_string());
            }
            self.c.text(k.x + 13.0, k.b() - 11.0, F::Bold, 17.0, c, t);
            if self.hit(k) {
                flip(&mut self.m.cfg.tiles, id);
                self.act(Act::Save);
            }
        }
        let y = q.y + 62.0 + 240.0 + 24.0;
        self.head(q.x, y, "Разделы слева");
        let tabs = &TABS[1..TABS.len() - 1];
        for (i, (id, t)) in tabs.iter().enumerate() {
            let k = r(q.x + (i % 4) as f32 * (w + 8.0), y + 14.0 + (i / 4) as f32 * 44.0, w, 36.0);
            let on = !self.m.cfg.hide.iter().any(|x| x == id);
            let h = self.hot(k);
            let c = if on { BONE } else { DIM };
            self.c.cut(k, 9.0, if h { LIFT } else if on { HULL } else { DEEP }, 1.0);
            self.c.cut_line(k, 9.0, if on { OK } else { SEAM }, 1.0);
            self.c.icon(id, k.x + 11.0, k.y + 9.0, 18.0, c, 1.0);
            self.c.text(k.x + 38.0, k.y + 24.0, F::Bold, 16.0, c, t);
            if self.hit(k) {
                flip(&mut self.m.cfg.hide, id);
                self.act(Act::Save);
            }
        }
        let b = q.b() - 38.0;
        if self.btn(r(q.x, b, 160.0, 38.0), "", "Готово", true) {
            self.u.edit = false;
        }
        if (self.m.cfg.tiles != tiles0() || !self.m.cfg.hide.is_empty()) && self.btn(r(q.x + 170.0, b, 160.0, 38.0), "", "Вернуть как было", false) {
            self.m.cfg.tiles = tiles0();
            self.m.cfg.hide.clear();
            self.act(Act::Save);
        }
    }

    fn home(&mut self, q: R) {
        if self.u.edit {
            return self.arrange(q);
        }
        let lw = 418.0;
        // плеер
        let p = r(q.x, q.y, lw, 122.0);
        self.c.cut(p, 12.0, HULL, 1.0);
        if let Some(m) = self.m.media.clone() {
            let k = r(p.x + 12.0, p.y + 12.0, 64.0, 64.0);
            match &m.cover {
                Some(i) => self.c.image(k, i, 8.0),
                None => {
                    self.c.cut(k, 8.0, LIFT, 1.0);
                    self.c.icon("music", k.x + 20.0, k.y + 20.0, 24.0, FOG, 1.0);
                }
            }
            let t = self.c.fit(F::Bold, 20.0, &m.title, 178.0);
            self.c.text(p.x + 90.0, p.y + 39.0, F::Bold, 20.0, BONE, &t);
            let t = self.c.fit(F::Text, 16.0, &m.artist, 178.0);
            self.c.text(p.x + 90.0, p.y + 61.0, F::Text, 16.0, FOG, &t);
            self.player(p.x + 272.0, p.y + 26.0, 140.0);
            self.seek(p.x + 14.0, p.y + 98.0, lw - 28.0);
        } else {
            self.c.clip(Some(p));
            self.c.beast(p.right() - 176.0, p.y + 10.0, 170.0, 14, 0.0);
            self.c.clip(None);
            self.c.text(p.x + 18.0, p.y + 57.0, F::Head, 25.0, BONE, "Тихо на глубине");
            self.c.text(p.x + 18.0, p.y + 81.0, F::Text, 16.0, FOG, "Включи музыку, и она всплывёт тут");
        }
        self.volume(q.x + 4.0, q.y + 138.0, lw - 4.0);
        // буфер
        let y = q.y + 184.0;
        self.head(q.x, y + 21.0, "Недавно скопировано");
        let n = self.m.clips.len().min(5);
        for i in 0..n {
            if self.clip_row(i, r(q.x - 4.0, y + 36.0 + i as f32 * 36.0, lw + 4.0, 34.0), false) {
                self.act(Act::CopyClip(i));
            }
        }
        if n == 0 {
            let t = if self.m.cfg.clips { ("Пока пусто", "Скопируй что-нибудь, и оно появится здесь") } else { ("История выключена", "Включить можно в настройках") };
            self.empty(r(q.x, y + 40.0, lw, 130.0), t.0, t.1);
        }
        // сводка одной строкой
        let y = q.b() - 26.0;
        self.hr(q.x, y - 8.0, lw);
        let s = self.m.sys.clone();
        let mut x = q.x;
        let mut items = vec![("CPU", format!("{}%", s.cpu.round()), s.temp)];
        if let Some(g) = &s.gpu {
            items.push(("GPU", format!("{}%", g.load.round()), g.temp));
        }
        items.push(("ОЗУ", format!("{:.0}%", s.ram.0 / s.ram.1.max(0.1) * 100.0), None));
        for (a, b, t) in items {
            x += self.c.text(x, y + 18.0, F::Text, 16.0, FOG, a) + 6.0;
            x += self.c.text(x, y + 18.0, F::Bold, 17.0, BONE, &b) + 6.0;
            if let Some(t) = t {
                x += self.c.text(x, y + 18.0, F::Bold, 17.0, heat(t), &format!("{}°", t.round())) + 6.0;
            }
            x += 18.0;
        }
        // быстрые действия
        let tx = q.x + lw + 22.0;
        let tw = (q.right() - tx - 8.0) / 2.0;
        let vpn = self.m.vpn.clone();
        let rep = self.m.cfg.replay;
        let keep = self.m.cfg.keep;
        let rt = if rep == 0 { "Повтор".to_string() } else if rep < 60 { format!("Повтор {rep} с") } else { format!("Повтор {} мин", rep / 60) };
        let ids: Vec<String> = self.m.cfg.tiles.iter().filter(|x| TILES.iter().any(|t| t.0 == **x)).cloned().collect();
        let rows = ids.len().div_ceil(2).max(1) as f32;
        let th = ((q.h - 40.0 - 8.0 * (rows - 1.0)) / rows).min(92.0);
        for (i, id) in ids.iter().enumerate() {
            let rec = self.m.rec.is_some_and(|r| !r.1);
            let (t, a): (&str, Act) = match id.as_str() {
                "area" => ("Область", Act::Shot("area")),
                "screen" => ("Весь экран", Act::Shot("full")),
                "ocr" => ("Текст с экрана", Act::Shot("ocr")),
                "qr" => ("QR-код", Act::Shot("qr")),
                "pipette" => ("Пипетка", Act::Shot("pick")),
                "text" => ("Чистый текст", Act::Plain),
                "rec" => (if rec { "Остановить" } else { "Запись экрана" }, if self.m.rec.is_some() { Act::StopRec } else { Act::Shot("rec") }),
                "replay" => (&rt, Act::Replay(if rep > 0 { 0 } else { keep })),
                "down" => ("Сохр. повтор", Act::SaveReplay),
                "gif" => ("GIF области", Act::Shot("gif")),
                "folder" => ("Папка снимков", Act::Folder),
                _ => (if vpn.is_some() { "VPN включён" } else { "VPN" }, Act::Vpn),
            };
            let k = r(tx + (i % 2) as f32 * (tw + 8.0), q.y + (i / 2) as f32 * (th + 8.0), tw, th);
            let h = self.hot(k);
            let on = (id == "shield" && vpn.is_some()) || (id == "replay" && rep > 0);
            let live = id == "rec" && rec;
            let dim = id == "down" && rep == 0;
            self.c.cut(k, 11.0, if on { [16, 44, 31] } else if h { LIFT } else { HULL }, 1.0);
            if h || on {
                self.c.cut_line(k, 11.0, if on { OK } else { DIM }, 1.0);
            }
            self.c.icon(id, k.x + 14.0, k.y + 11.0, 22.0, if live { RED } else if on { OK } else if dim { DIM } else { BONE }, 1.0);
            let t = self.c.fit(F::Bold, 17.0, t, tw - 16.0);
            self.c.text(k.x + 14.0, k.b() - 11.0, F::Bold, 17.0, if live { RED } else if on { OK } else if dim { DIM } else { BONE }, &t);
            if self.hit(k) {
                if let Act::Replay(n) = &a {
                    self.m.cfg.replay = *n;
                }
                self.act(a);
            }
        }
        if self.btn(r(tx, q.b() - 31.0, tw * 2.0 + 8.0, 31.0), "gear", "Настроить кнопки", false) {
            self.u.edit = true;
        }
        self.devlist(q.x + lw - 178.0, q.y + 172.0);
    }

    fn clips(&mut self, q: R) {
        let lw = 400.0;
        self.field("find", r(q.x, q.y, lw, 36.0), "Найти в скопированном", false);
        let f = self.u.ed("find").s.to_lowercase();
        let pins = &self.m.cfg.pins;
        let mut ids: Vec<usize> = (0..self.m.clips.len()).filter(|&i| f.is_empty() || self.m.clips[i].text.to_lowercase().contains(&f)).collect();
        ids.sort_by_key(|&i| !pins.contains(&self.m.clips[i].text));
        let l = r(q.x - 4.0, q.y + 46.0, lw + 4.0, q.h - 46.0);
        if ids.is_empty() {
            let t = if !self.m.cfg.clips { ("История выключена", "Включить можно в настройках") } else if f.is_empty() { ("Пока пусто", "Пароли из менеджеров паролей сюда не попадают, а после выхода история стирается") } else { ("Не нашлось", "Попробуй другое слово") };
            return self.empty(l, t.0, t.1);
        }
        let s = self.scroll("clips", l, ids.len() as f32 * 42.0);
        for (n, &i) in ids.iter().enumerate() {
            let y = l.y + n as f32 * 42.0 - s;
            if y < l.y - 42.0 || y > l.b() {
                continue;
            }
            let k = r(l.x, y, l.w, 40.0);
            let vis = l.has(self.mp());
            if self.u.sel == i {
                self.c.cut(k, 7.0, LIFT, 1.0);
            }
            if self.clip_row(i, k, true) && vis {
                self.u.sel = i;
                self.act(Act::CopyClip(i));
            }
        }
        self.c.clip(None);
        // подробно
        let x = q.x + lw + 26.0;
        let w = q.right() - x;
        let i = self.u.sel.min(self.m.clips.len() - 1);
        let c = self.m.clips[i].clone();
        self.head(x, q.y + 25.0, if c.img.is_some() { "Картинка" } else { "Текст" });
        let b = r(x, q.y + 46.0, w, 230.0);
        self.c.cut(b, 10.0, HULL, 1.0);
        if let Some(im) = &c.img {
            let z = ((b.w - 20.0) / im.width() as f32).min((b.h - 20.0) / im.height() as f32);
            let (iw, ih) = (im.width() as f32 * z, im.height() as f32 * z);
            self.c.image(r(b.x + (b.w - iw) / 2.0, b.y + (b.h - ih) / 2.0, iw, ih), im, 0.0);
        } else {
            let t: String = c.text.chars().take(900).collect();
            for (n, (_, s)) in self.c.wrap(F::Text, 16.0, &t.replace(['\t', '\r'], " "), b.w - 24.0).into_iter().take(10).enumerate() {
                self.c.text(b.x + 12.0, b.y + 25.0 + n as f32 * 21.0, F::Text, 16.0, BONE, &s);
            }
        }
        let y = b.b() + 10.0;
        let hw = (w - 8.0) / 2.0;
        if self.btn(r(x, y, hw, 36.0), "copy", "Скопировать", true) {
            self.act(Act::CopyClip(i));
        }
        let pinned = self.m.cfg.pins.contains(&c.text);
        if c.img.is_none() {
            if self.btn(r(x + hw + 8.0, y, hw, 36.0), "pin", if pinned { "Открепить" } else { "Закрепить" }, false) {
                if pinned { self.m.cfg.pins.retain(|p| *p != c.text) } else { self.m.cfg.pins.push(c.text.clone()) }
                self.act(Act::Save);
            }
            self.c.text(x, y + 63.0, F::Text, 16.0, FOG, "Переделать через ИИ и сразу скопировать");
            for (n, (t, a)) in [("Исправить", "fix"), ("Короче", "short"), ("На русский", "ru"), ("На английский", "en")].into_iter().enumerate() {
                let k = r(x + (n % 2) as f32 * (hw + 8.0), y + 74.0 + (n / 2) as f32 * 42.0, hw, 34.0);
                if self.btn(k, "", t, false) {
                    self.act(Act::AiText(a, c.text.clone()));
                }
            }
        }
        if self.btn(r(x, q.b() - 34.0, w, 34.0), "trash", "Стереть эту запись", false) {
            self.m.cfg.pins.retain(|p| *p != c.text);
            self.m.clips.remove(i);
            self.u.sel = 0;
            self.act(Act::Save);
        }
    }

    fn music(&mut self, q: R) {
        let lw = 330.0;
        let m = self.m.media.clone();
        if let Some(m) = &m {
            let k = r(q.x, q.y, 128.0, 128.0);
            match &m.cover {
                Some(i) => self.c.image(k, i, 13.0),
                None => {
                    self.c.cut(k, 13.0, HULL, 1.0);
                    self.c.icon("music", k.x + 44.0, k.y + 44.0, 40.0, DIM, 1.0);
                }
            }
            let mut y = q.y + 34.0;
            for (_, l) in self.c.wrap(F::Head, 26.0, &m.title, lw - 146.0).into_iter().take(3) {
                self.c.text(q.x + 146.0, y, F::Head, 26.0, BONE, &l);
                y += 27.0;
            }
            let t = self.c.fit(F::Text, 17.0, &m.artist, lw - 146.0);
            self.c.text(q.x + 146.0, y, F::Text, 17.0, FOG, &t);
            let t = self.c.fit(F::Text, 15.0, &m.app, lw - 146.0);
            self.c.text(q.x + 146.0, q.y + 126.0, F::Text, 15.0, DIM, &t);
            self.seek(q.x, q.y + 152.0, lw);
            self.player(q.x, q.y + 170.0, lw);
        } else {
            self.empty(r(q.x, q.y, lw, 190.0), "Ничего не играет", "Подойдёт любой плеер: Spotify, браузер, Яндекс Музыка, VK");
        }
        // громкость по программам
        let y = q.y + 226.0;
        self.head(q.x, y + 20.0, "Громкость программ");
        let s = self.m.sound.clone();
        let l = r(q.x, y + 32.0, lw, q.b() - y - 32.0);
        let rows = s.apps.len() as f32 + 1.0;
        let sc = self.scroll("mix", l, rows * 38.0);
        let all = AppVol { pid: 0, name: "Общая".into(), vol: s.vol, mute: s.mute };
        for (i, a) in std::iter::once(&all).chain(s.apps.iter()).enumerate() {
            let y = l.y + i as f32 * 38.0 - sc;
            if y < l.y - 38.0 || y > l.b() {
                continue;
            }
            if self.ico(r(l.x - 4.0, y + 4.0, 28.0, 28.0), if a.mute { "mute" } else { "vol" }, 17.0, if a.mute { RED } else { FOG }) {
                self.act(if a.pid == 0 { Act::Mute } else { Act::AppMute(a.pid) });
            }
            let t = self.c.fit(F::Text, 17.0, &a.name, 112.0);
            self.c.text(l.x + 30.0, y + 24.0, F::Text, 17.0, BONE, &t);
            if let Some(v) = self.slider(&format!("app{}", a.pid), r(l.x + 152.0, y + 15.0, lw - 194.0, 6.0), a.vol, if a.mute { DIM } else { BONE }) {
                if a.pid == 0 {
                    self.m.sound.vol = v;
                    self.act(Act::Vol(v));
                } else {
                    self.m.sound.apps.iter_mut().filter(|x| x.pid == a.pid).for_each(|x| x.vol = v);
                    self.act(Act::AppVol(a.pid, v));
                }
            }
            self.c.text_r(l.right(), y + 24.0, F::Bold, 16.0, FOG, &format!("{}", (a.vol * 100.0).round()));
        }
        self.c.clip(None);
        // слова
        let x = q.x + lw + 30.0;
        let k = r(x, q.y, q.right() - x, q.h);
        self.c.cut(k, 14.0, HULL, 1.0);
        let k = k.inset(18.0);
        if m.is_none() || self.m.lyrics.is_empty() {
            let s = self.m.lyr_state;
            return self.empty(k, "Текст песни", if m.is_none() { "Появится, когда заиграет трек" } else if s.is_empty() { "Ищу слова" } else { s });
        }
        let cur = self.m.lyric();
        let synced = self.m.lyrics.last().is_some_and(|l| l.0 > 0.0);
        let mut ls = vec![];
        let (mut h, mut cy) = (0.0, 0.0);
        for (i, (_, t)) in self.m.lyrics.iter().enumerate() {
            if t.is_empty() {
                h += 14.0;
                continue;
            }
            let on = synced && cur == Some(i);
            let w = self.c.wrap(F::Bold, 20.0, t, k.w);
            if on {
                cy = h + w.len() as f32 * 12.0;
            }
            for (_, s) in w {
                ls.push((h, s, on, i));
                h += 25.0;
            }
            h += 7.0;
        }
        let off = if synced {
            self.c.clip(Some(k));
            let want = (cy - k.h / 2.0).clamp(0.0, (h - k.h).max(0.0));
            let s = self.u.scroll.entry("lyr").or_insert(want);
            *s += (want - *s) * 0.16;
            *s
        } else {
            self.scroll("lyrp", k, h)
        };
        for (y, s, on, i) in ls {
            let y = k.y + y - off;
            if y > k.y - 25.0 && y < k.b() {
                let c = if on || !synced { BONE } else if cur.is_some_and(|c| i < c) { [74, 75, 80] } else { DIM };
                self.c.text(k.x, y + 19.0, F::Bold, 20.0, c, &s);
            }
        }
    }

    fn notes(&mut self, q: R) {
        let lw = 200.0;
        if self.btn(r(q.x, q.y, lw, 36.0), "note", "Новая заметка", false) {
            self.m.cfg.notes.insert(0, String::new());
            self.u.note = 0;
            self.u.ed("note").set("");
            self.u.focus = Some("note");
            self.act(Act::Save);
        }
        if self.m.cfg.notes.is_empty() {
            self.m.cfg.notes.push(String::new());
        }
        let n = self.u.note.min(self.m.cfg.notes.len() - 1);
        self.u.note = n;
        if self.u.focus != Some("note") && self.u.ed("note").s != self.m.cfg.notes[n] {
            let t = self.m.cfg.notes[n].clone();
            self.u.ed("note").set(&t);
        } else if self.u.ed("note").s != self.m.cfg.notes[n] {
            self.m.cfg.notes[n] = self.u.ed("note").s.clone();
            self.act(Act::Save);
        }
        let l = r(q.x, q.y + 46.0, lw, q.h - 46.0);
        let notes = self.m.cfg.notes.clone();
        let s = self.scroll("notes", l, notes.len() as f32 * 40.0);
        let vis = l.has(self.mp());
        for (i, t) in notes.iter().enumerate() {
            let k = r(l.x, l.y + i as f32 * 40.0 - s, lw, 38.0);
            let h = self.hot(k) && vis;
            if i == n || h {
                self.c.cut(k, 8.0, if i == n { LIFT } else { HULL }, 1.0);
            }
            let e = t.trim().is_empty();
            let t = self.c.fit(F::Text, 17.0, if e { "Пустая" } else { t.trim().lines().next().unwrap_or("") }, lw - 24.0);
            self.c.text(k.x + 12.0, k.y + 24.5, F::Text, 17.0, if e { DIM } else { BONE }, &t);
            if self.hit(k) && vis && i != n {
                self.u.note = i;
                self.u.focus = None;
                self.u.ed("note").set(&notes[i]);
            }
        }
        self.c.clip(None);
        let k = r(q.x + lw + 22.0, q.y, q.w - lw - 22.0, q.h - 46.0);
        let e = self.area("note", "nt", k, "Нажми и пиши. Сохраняется само");
        let y = q.b() - 36.0;
        if self.btn(r(k.x, y, 150.0, 36.0), "copy", "Скопировать", false) {
            self.act(Act::Copy(e.s.clone()));
        }
        if self.btn(r(k.right() - 130.0, y, 130.0, 36.0), "trash", "Удалить", false) {
            self.m.cfg.notes.remove(n);
            self.u.focus = None;
            self.u.note = 0;
            self.act(Act::Save);
        }
    }

    fn area(&mut self, id: &'static str, sid: &'static str, k: R, hint: &str) -> Edit {
        let on = self.u.focus == Some(id);
        self.c.cut(k, 13.0, HULL, 1.0);
        self.c.cut_line(k, 13.0, if on { DIM } else { HULL }, 1.0);
        let b = k.inset(16.0);
        let e = self.u.ed(id).clone();
        let ls = self.c.wrap(F::Text, 18.0, &e.s, b.w);
        let li = ls.iter().rposition(|l| l.0 <= e.cur).unwrap_or(0);
        let full = ls.len() as f32 * 24.0;
        if on && self.u.wheel == 0.0 {
            let s = self.u.scroll.entry(sid).or_default();
            *s = s.clamp((li as f32 * 24.0 + 26.0 - b.h).max(0.0), (li as f32 * 24.0).max(0.0));
        }
        let s = self.scroll(sid, b, full);
        if self.hot(k) && self.u.press {
            self.u.focus = Some(id);
            let p = self.mp();
            let i = (((p.1 - b.y + s) / 24.0).max(0.0) as usize).min(ls.len() - 1);
            let (at, t) = &ls[i];
            let mut c = t.len();
            for (j, ch) in t.char_indices() {
                if self.c.tw(F::Text, 18.0, &t[..j + ch.len_utf8()]) > p.0 - b.x + 3.0 {
                    c = j;
                    break;
                }
            }
            let e = self.u.ed(id);
            e.cur = (at + c).min(e.s.len());
            e.all = false;
        }
        if e.s.is_empty() && !on {
            self.c.text(b.x, b.y + 17.0, F::Text, 18.0, DIM, hint);
        }
        for (i, (at, t)) in ls.iter().enumerate() {
            let y = b.y + i as f32 * 24.0 - s;
            if y < b.y - 24.0 || y > b.b() {
                continue;
            }
            if on && e.all {
                let w = self.c.tw(F::Text, 18.0, t).max(6.0);
                self.c.rect(r(b.x, y, w, 23.0), DIM, 0.6);
            }
            self.c.text(b.x, y + 17.0, F::Text, 18.0, BONE, t);
            if on && i == li {
                let w = self.c.tw(F::Text, 18.0, &t[..(e.cur - at).min(t.len())]);
                self.c.rect(r(b.x + w, y + 2.0, 1.5, 19.0), BONE, 1.0);
            }
        }
        self.c.clip(None);
        e
    }

    fn translate(&mut self, q: R) {
        if let Some(t) = self.m.said.take() {
            self.u.ed("said").set(&t);
        }
        // на какой язык
        let mut x = q.x;
        let mut y = q.y;
        for (id, name, _) in LANGS {
            let w = self.c.tw(F::Bold, 16.0, name) + 24.0;
            if x + w > q.right() {
                x = q.x;
                y += 38.0;
            }
            let k = r(x, y, w, 32.0);
            let on = self.m.cfg.lang == id;
            let h = self.hot(k);
            self.c.cut(k, 7.0, if on { BONE } else if h { LIFT } else { HULL }, 1.0);
            self.c.text(x + 12.0, y + 21.5, F::Bold, 16.0, if on { DEEP } else { BONE }, name);
            if self.hit(k) && !on {
                self.m.cfg.lang = id.into();
                self.act(Act::Save);
                let t = self.u.ed("said").s.clone();
                if !t.trim().is_empty() && self.m.voice == Voice::Idle {
                    self.act(Act::Trans(t));
                }
            }
            x += w + 6.0;
        }
        let y = y + 48.0;
        let cw = (q.w - 16.0) / 2.0;
        let bh = q.b() - 46.0 - y - 30.0;
        self.head(q.x, y + 20.0, "Ты сказал");
        self.head(q.x + cw + 16.0, y + 20.0, "Перевод");
        // язык речи и микрофон
        let free = self.m.voice == Voice::Idle;
        let k = r(q.x + cw - 118.0, y - 2.0, 118.0, 27.0);
        let h = self.hot(k);
        self.c.cut(k, 6.0, if h { LIFT } else { HULL }, 1.0);
        let t = if self.m.cfg.ru { "Речь: рус и англ" } else { "Речь: другая" };
        let tw = self.c.tw(F::Bold, 15.0, t);
        self.c.text(k.x + (k.w - tw) / 2.0, k.y + 18.5, F::Bold, 15.0, BONE, t);
        if self.hit(k) && free {
            self.m.cfg.ru = !self.m.cfg.ru;
            self.act(Act::Speech);
        }
        let mk = r(k.x - 130.0, k.y, 124.0, 27.0);
        let h = self.hot(mk);
        self.c.cut(mk, 6.0, if h { LIFT } else { HULL }, 1.0);
        let t = if self.m.cfg.mic_dev.is_empty() { "Микрофон".to_string() } else { self.m.cfg.mic_name.clone() };
        let t = self.c.fit(F::Text, 15.0, &t, mk.w - 32.0);
        self.c.text(mk.x + 10.0, mk.y + 18.5, F::Text, 15.0, BONE, &t);
        self.c.icon("chev", mk.right() - 20.0, mk.y + 7.0, 13.0, FOG, 1.0);
        if self.hit(mk) && free {
            self.u.mics = !self.u.mics;
            self.u.click = false;
        }
        // список ловит щелчок раньше, чем поля под ним
        let list = r(mk.x - 60.0, mk.b() + 4.0, 268.0, 12.0 + 32.0 * (1 + self.m.mics.len()) as f32);
        let pick = self.u.mics && self.u.click;
        if self.u.mics && (self.u.click || self.u.press) && list.has(self.mp()) {
            self.u.press = false;
        }
        if pick {
            self.u.click = false;
        }
        let (ka, kb) = (r(q.x, y + 30.0, cw, bh), r(q.x + cw + 16.0, y + 30.0, cw, bh));
        let said = self.area("said", "sa", ka, "Надиктуй или напиши сюда").s;
        self.c.cut(kb, 13.0, HULL, 1.0);
        let b = kb.inset(16.0);
        let busy = match self.m.voice {
            Voice::Trans => "Перевожу",
            _ => "",
        };
        let t = self.m.trans.clone();
        if t.is_empty() && busy.is_empty() && !self.m.has_deepl {
            self.c.text(b.x, b.y + 20.0, F::Bold, 20.0, BONE, "Подключи DeepL");
            for (i, l) in self.c.wrap(F::Text, 17.0, "Переводит точно и живо. Зарегистрируйся в DeepL API на бесплатном тарифе и скопируй ключ, остров подхватит его сам. Пока ключа нет, переводит MyMemory, он попроще.", b.w).iter().enumerate() {
                self.c.text(b.x, b.y + 48.0 + i as f32 * 23.0, F::Text, 17.0, FOG, &l.1);
            }
            let fy = b.b() - 86.0;
            let km = self.c.fit(F::Bold, 16.0, &self.m.key_msg[DL].clone(), b.w);
            self.c.text(b.x, fy - 12.0, F::Bold, 16.0, BONE, &km);
            let go = self.field("deepl", r(b.x, fy, b.w, 38.0), "Ключ DeepL", true);
            let hw = (b.w - 8.0) / 2.0;
            let save = self.btn(r(b.x, fy + 48.0, hw, 38.0), "", "Сохранить", true);
            if (go || save) && !self.u.ed("deepl").s.trim().is_empty() {
                let k = self.u.ed("deepl").s.trim().to_string();
                self.u.ed("deepl").set("");
                self.act(Act::Key(DL, k));
            }
            if self.btn(r(b.x + hw + 8.0, fy + 48.0, hw, 38.0), "", "Где взять ключ", false) {
                self.act(Act::Url("https://www.deepl.com/pro-api#api-pricing".into()));
            }
        } else if t.is_empty() || !busy.is_empty() {
            self.c.text(b.x, b.y + 17.0, F::Text, 18.0, DIM, if busy.is_empty() { "Появится здесь и сразу скопируется" } else { busy });
        } else {
            let ls = self.c.wrap(F::Text, 18.0, &t, b.w);
            let s = self.scroll("tr", b, ls.len() as f32 * 24.0);
            for (i, (_, l)) in ls.iter().enumerate() {
                let y = b.y + i as f32 * 24.0 - s;
                if y > b.y - 24.0 && y < b.b() {
                    self.c.text(b.x, y + 17.0, F::Text, 18.0, BONE, l);
                }
            }
            self.c.clip(None);
        }
        // низ: микрофон
        let y = q.b() - 40.0;
        let v = self.m.voice;
        if !self.m.model {
            let (t, on) = match v { Voice::Load(p) => (if p >= 100 { "Распаковываю модель".into() } else { format!("Скачиваю модель речи: {p}%") }, true), _ => (format!("Скачать модель речи, {} МБ", if self.m.cfg.ru { 167 } else { 190 }), false) };
            if self.btn(r(q.x, y, 280.0, 40.0), if on { "" } else { "down" }, &t, !on) && !on {
                self.act(Act::VoiceGet);
            }
            if let Voice::Load(p) = v {
                self.meter(r(q.x + 296.0, y + 17.0, cw - 296.0 + 0.1, 6.0), p as f32 / 100.0, BONE);
            }
        } else {
            let (ic, t) = match v { Voice::Rec(t0) => ("", format!("Готово, {}", mmss(self.m.now - t0))), Voice::Hear => ("", "Распознаю".into()), _ => ("mic", "Говорить".into()) };
            let k = r(q.x, y, 180.0, 40.0);
            if matches!(v, Voice::Rec(_)) {
                self.c.cut(k, 8.0, RED, 1.0);
                let tw = self.c.tw(F::Bold, 16.0, &t);
                self.c.text(k.x + (k.w - tw) / 2.0, k.y + 25.5, F::Bold, 16.0, DEEP, &t);
                if self.hit(k) {
                    self.act(Act::Voice);
                }
                let l = self.m.level;
                for i in 0..22 {
                    let p = (self.m.now * 9.0 + i as f64 * 0.9).sin().abs() as f32;
                    let h = 3.0 + 28.0 * l.min(1.0) * (0.35 + 0.65 * p);
                    self.c.rect(r(k.right() + 16.0 + i as f32 * 6.0, k.y + 20.0 - h / 2.0, 3.0, h), if self.m.loud == Loud::Fine { BONE } else { RED }, 1.0);
                }
                let t = ["", "Плохо слышно, ближе к микрофону", "Слишком громко, отодвинься"][self.m.loud as usize];
                self.c.text(q.x + 16.0, y - 24.0, F::Bold, 16.0, RED, t);
            } else {
                if self.btn(k, ic, &t, v == Voice::Idle) && v == Voice::Idle {
                    self.act(Act::Voice);
                }
                self.c.text(k.right() + 14.0, y + 25.5, F::Text, 15.0, DIM, &if self.m.cfg.keys[4] > 0 { combo(self.m.cfg.keys[4]) } else { String::new() });
            }
        }
        if self.btn(r(kb.x, y, 150.0, 40.0), "lang", "Перевести", false) && !said.trim().is_empty() && v == Voice::Idle {
            self.act(Act::Trans(said));
        }
        if self.btn(r(kb.right() - 150.0, y, 150.0, 40.0), "copy", "Скопировать", false) && !t.is_empty() {
            self.act(Act::Copy(t));
        }
        if self.u.mics {
            self.miclist(list, pick);
        }
    }
    fn miclist(&mut self, q: R, pick: bool) {
        self.c.cut(q, 9.0, LIFT, 1.0);
        self.c.cut_line(q, 9.0, DIM, 1.0);
        let mut v = vec![(String::new(), "Как в Windows".to_string())];
        v.extend(self.m.mics.iter().cloned());
        for (i, (id, n)) in v.into_iter().enumerate() {
            let l = r(q.x + 6.0, q.y + 6.0 + 32.0 * i as f32, q.w - 12.0, 32.0);
            let h = self.hot(l);
            if h {
                self.c.cut(l, 6.0, SEAM, 1.0);
            }
            if id == self.m.cfg.mic_dev {
                self.gem(l.x + 12.0, l.y + 16.0, 4.0, OK);
            }
            let t = self.c.fit(F::Text, 16.0, &n, l.w - 34.0);
            self.c.text(l.x + 24.0, l.y + 21.5, F::Text, 16.0, BONE, &t);
            if pick && h {
                self.m.cfg.mic_dev = id;
                self.m.cfg.mic_name = n;
                self.act(Act::Mic);
            }
        }
        if pick {
            self.u.mics = false;
        }
    }

    /// Кто отвечает в чате, его ключ и сам разговор.
    fn ai(&mut self, q: R) {
        if self.m.ai_shut() {
            self.head(q.x, q.y + 25.0, "Идёт игра, чат выключен");
            for (i, s) in ["Античиты настороженно относятся к ИИ рядом с игрой.", "Закроешь игру, и чат включится сам. Переписка на месте."].iter().enumerate() {
                self.c.text(q.x, q.y + 58.0 + i as f32 * 24.0, F::Text, 17.0, FOG, s);
            }
            if self.btn(r(q.x, q.y + 104.0, 230.0, 38.0), "", "Всё равно включить", false) {
                self.m.cfg.game_ai = true;
                self.act(Act::Save);
            }
            self.c.text(q.x, q.y + 168.0, F::Text, 16.0, DIM, "Вернуть обратно: Настройки, «Чат с ИИ в играх».");
            self.c.beast(q.right() - 250.0, q.b() - 220.0, 250.0, 20, 0.0);
            return;
        }
        // кто отвечает: выбранный светлый, у остальных точка, если ключ уже есть
        let cur = self.m.cfg.ai_i();
        let cw = (q.w - 6.0 * (AIS.len() - 1) as f32) / AIS.len() as f32;
        for (i, a) in AIS.iter().enumerate() {
            let k = r(q.x + i as f32 * (cw + 6.0), q.y, cw, 34.0);
            if self.btn(k, "", a.name, i == cur) && i != cur && !self.m.ai_wait {
                self.m.cfg.ai = a.id.into();
                self.m.ai_err.clear();
                self.u.ed("key").set("");
                self.act(Act::Save);
            }
            if i != cur && self.m.ai_on(i) {
                self.c.cut(r(k.right() - 15.0, k.y + 14.0, 6.0, 6.0), 2.0, FOG, 1.0);
            }
        }
        let q = r(q.x, q.y + 46.0, q.w, q.h - 46.0);
        let ai = &AIS[cur];
        let plan = cur == AI_GPT && self.m.gpt.is_some();
        if plan && !self.m.cfg.gpt_seen {
            self.head(q.x, q.y + 25.0, "Ты пользуешься своей подпиской ChatGPT");
            for (i, s) in ["Вопросы из острова тратят лимит твоей подписки, отдельной платы нет.", "Расход и недельный потолок для острова смотри в настройках ChatGPT."].iter().enumerate() {
                self.c.text(q.x, q.y + 58.0 + i as f32 * 24.0, F::Text, 17.0, FOG, s);
            }
            if self.btn(r(q.x, q.y + 104.0, 130.0, 38.0), "", "Понятно", true) {
                self.m.cfg.gpt_seen = true;
                self.act(Act::Save);
            }
            if self.btn(r(q.x + 140.0, q.y + 104.0, 210.0, 38.0), "", "Настройки ChatGPT", false) {
                self.act(Act::Url(USAGE.into()));
            }
            return;
        }
        if !self.m.ai_on(cur) {
            let x = self.head(q.x, q.y + 25.0, &format!("Подключи {}", ai.name));
            self.c.text(q.x + x + 12.0, q.y + 25.0, F::Bold, 17.0, FOG, ai.tag);
            for (i, s) in ai.about.iter().enumerate() {
                self.c.text(q.x, q.y + 56.0 + i as f32 * 24.0, F::Text, 17.0, FOG, s);
            }
            let mut q = q;
            let mut km = self.m.key_msg[cur].clone();
            if cur == AI_GPT {
                let wait = self.m.gpt_wait;
                if self.btn(r(q.x, q.y + 120.0, 230.0, 38.0), "", if wait { "Отменить вход" } else { "Продолжить с ChatGPT" }, !wait) {
                    self.act(if wait { Act::GptStop } else { Act::GptIn });
                }
                let s = if km.is_empty() { "Вход на сайте OpenAI, пароль остров не видит".to_string() } else { std::mem::take(&mut km) };
                let s = self.c.fit(F::Bold, 16.0, &s, q.w - 246.0);
                self.c.text(q.x + 244.0, q.y + 145.0, F::Bold, 16.0, BONE, &s);
                q.y += 54.0;
                q.h -= 54.0;
            }
            let go = self.field("key", r(q.x, q.y + 120.0, 420.0, 38.0), &format!("Вставь ключ: {}", ai.hint), true);
            if (self.btn(r(q.x + 430.0, q.y + 120.0, 120.0, 38.0), "", "Сохранить", cur != AI_GPT) || go) && !self.u.ed("key").s.trim().is_empty() {
                let k = self.u.ed("key").s.trim().to_string();
                self.u.ed("key").set("");
                self.act(Act::Key(cur, k));
            }
            if self.btn(r(q.x, q.y + 168.0, 190.0, 36.0), "", "Где взять ключ", false) {
                self.act(Act::Url(ai.site.into()));
            }
            let km = self.c.fit(F::Bold, 16.0, &km, q.w - 210.0);
            self.c.text(q.x + 204.0, q.y + 192.0, F::Bold, 16.0, BONE, &km);
            for (i, s) in ["Скопируешь ключ на сайте, и остров подхватит его сам.", "Хранится на этом компьютере в зашифрованном виде."].iter().enumerate() {
                self.c.text(q.x, q.y + 232.0 + i as f32 * 22.0, F::Text, 16.0, DIM, s);
            }
            self.c.beast(q.right() - 250.0, q.b() - 220.0, 250.0, 20, 0.0);
            return;
        }
        let err = self.m.ai_err.clone();
        let l = r(q.x, q.y, q.w, q.h - if err.is_empty() { 50.0 } else { 80.0 });
        if !err.is_empty() {
            let s = self.c.fit(F::Bold, 16.0, &err, q.w);
            self.c.text(q.x, q.b() - 52.0, F::Bold, 16.0, RED, &s);
        }
        let msgs = self.m.ai.clone();
        if msgs.is_empty() && !self.m.ai_wait {
            self.empty(l, "Спроси что угодно", &format!("Отвечает {}. Разговор живёт до закрытия программы", ai.name));
        } else {
            let mut v = vec![];
            let mut h = 0.0;
            for (me, t) in &msgs {
                let w = self.c.wrap(F::Text, 17.0, &t.replace("**", ""), q.w - 90.0);
                let bw = w.iter().map(|x| self.c.tw(F::Text, 17.0, &x.1)).fold(0.0, f32::max) + 26.0;
                let bh = w.len() as f32 * 22.0 + 16.0;
                v.push((*me, h, bw, bh, w));
                h += bh + 10.0;
            }
            if self.m.ai_wait {
                h += 30.0;
            }
            let key = "ai";
            if self.u.scroll.get("ain").copied().unwrap_or(0.0) != h {
                self.u.scroll.insert("ain", h);
                self.u.scroll.insert(key, 1e9);
            }
            let s = self.scroll(key, l, h);
            for (n, (me, y, bw, bh, w)) in v.into_iter().enumerate() {
                let k = r(if me { l.right() - bw } else { l.x }, l.y + y - s, bw, bh);
                if k.b() < l.y || k.y > l.b() {
                    continue;
                }
                self.c.cut(k, 9.0, if me { BONE } else { HULL }, 1.0);
                for (i, (_, t)) in w.iter().enumerate() {
                    self.c.text(k.x + 13.0, k.y + 24.0 + i as f32 * 22.0, F::Text, 17.0, if me { DEEP } else { BONE }, t);
                }
                if !me && self.ico(r(k.right() + 6.0, k.y, 28.0, 28.0), "copy", 16.0, DIM) {
                    self.act(Act::Copy(msgs[n].1.clone()));
                }
            }
            if self.m.ai_wait {
                self.c.text(l.x, l.y + h - s - 10.0, F::Text, 17.0, FOG, "Думаю");
            }
            self.c.clip(None);
        }
        if let Some(t) = self.m.ai_back.take() {
            if self.u.ed("ask").s.is_empty() { self.u.ed("ask").set(&t) }
        }
        let y = q.b() - 40.0;
        let lim = if plan { 90.0 } else { 0.0 };
        let go = self.field("ask", r(q.x, y, q.w - 104.0 - lim, 40.0), "Напиши вопрос", false);
        if plan && self.btn(r(q.right() - 130.0, y, 82.0, 40.0), "", "Лимиты", false) {
            self.act(Act::Url(USAGE.into()));
        }
        let snd = self.btn(r(q.right() - 96.0 - lim, y, 48.0, 40.0), "send", "", true);
        if self.btn(r(q.right() - 40.0, y, 40.0, 40.0), "trash", "", false) {
            self.m.ai.clear();
            self.m.ai_err.clear();
        }
        let t = self.u.ed("ask").s.trim().to_string();
        if (go || snd) && !t.is_empty() && !self.m.ai_wait {
            self.u.ed("ask").set("");
            self.m.ai.push((true, t));
            self.m.ai_wait = true;
            self.m.ai_err.clear();
            self.act(Act::Ai);
        }
    }

    fn weather(&mut self, q: R) {
        let y = q.y;
        let go = self.field("city", r(q.right() - 250.0, y, 206.0, 34.0), "Другой город", false);
        if (self.ico(r(q.right() - 36.0, y, 34.0, 34.0), "refresh", 18.0, FOG) || go) && true {
            let c = self.u.ed("city").s.trim().to_string();
            self.u.ed("city").set("");
            self.act(if c.is_empty() { Act::Weather } else { Act::City(c) });
        }
        let Some(w) = self.m.weather.clone() else {
            let t = if self.m.cfg.city.is_empty() { ("Выбери город", "Впиши его справа сверху и нажми Enter".to_string()) } else { ("Погоды пока нет", if self.m.weather_err.is_empty() { "Загружаю".to_string() } else { self.m.weather_err.clone() }) };
            return self.empty(q, t.0, &t.1);
        };
        let city = self.m.cfg.city.clone();
        self.head(q.x, y + 25.0, &city);
        let (ic, name) = wmo(w.code, w.day);
        self.c.icon(ic, q.x, y + 48.0, 76.0, BONE, 1.0);
        let d = self.c.text(q.x + 94.0, y + 112.0, F::Head, 82.0, BONE, &deg(w.t));
        self.c.text(q.x + 112.0 + d, y + 80.0, F::Bold, 20.0, BONE, name);
        self.c.text(q.x + 112.0 + d, y + 105.0, F::Text, 17.0, FOG, &format!("Ощущается как {}", deg(w.feels)));
        // факты справа
        let dirs = ["северный", "северо-восточный", "восточный", "юго-восточный", "южный", "юго-западный", "западный", "северо-западный"];
        let dir = dirs[((w.dir + 22.5) / 45.0) as usize % 8];
        // лента часов: столбик температуры
        let y = q.y + 144.0;
        if self.tabs2(q.x, y, ["По часам", "На неделю"], self.u.week as usize) == Some(1 - self.u.week as usize) {
            self.u.week = !self.u.week;
        }
        let b = r(q.x, y + 42.0, q.w, 150.0);
        self.c.cut(b, 12.0, HULL, 1.0);
        let items: Vec<(String, i64, bool, f64, Option<f64>, i64)> = if self.u.week {
            w.days.iter().map(|d| (d.name.clone(), d.code, true, d.max, Some(d.min), d.rain)).collect()
        } else {
            w.hours.iter().take(12).map(|h| (h.h.clone(), h.code, h.day, h.t, None, h.rain)).collect()
        };
        let cw = b.w / items.len().max(1) as f32;
        let (lo, hi) = items.iter().fold((99.0f64, -99.0f64), |a, i| (a.0.min(i.3), a.1.max(i.3)));
        let py = |t: f64| b.y + 108.0 - ((t - lo) / (hi - lo).max(1.0)) as f32 * 22.0;
        for (i, (h, code, day, t, min, rain)) in items.iter().enumerate() {
            let x = b.x + cw * (i as f32 + 0.5);
            self.c.text_c(x, b.y + 24.0, F::Text, 16.0, if i == 0 { BONE } else { FOG }, h);
            self.c.icon(wmo(*code, *day).0, x - 11.0, b.y + 32.0, 22.0, BONE, 1.0);
            if let Some(n) = items.get(i + 1) {
                self.c.line(x + 15.0, py(*t) - 5.0, x + cw - 15.0, py(n.3) - 5.0, SEAM, 1.0, 1.5);
            }
            self.c.text_c(x, py(*t), F::Bold, 18.0, BONE, &deg(*t));
            if let Some(m) = min {
                self.c.text_c(x, py(*t) + 19.0, F::Text, 16.0, FOG, &deg(*m));
            }
            if *rain >= 10 {
                self.c.text_c(x, b.b() - 9.0, F::Text, 15.0, FOG, &format!("{rain}%"));
            }
        }
        // показания
        let y = b.b() + 14.0;
        let gw = (q.w - 16.0) / 3.0;
        let uv = if w.uv < 3.0 { "низкий" } else if w.uv < 6.0 { "средний" } else if w.uv < 8.0 { "высокий" } else { "очень высокий" };
        let facts = [("wind", format!("{:.1} м/с", w.wind), format!("Ветер {dir}")), ("drop", format!("{:.0}%", w.hum), "Влажность".into()), ("gauge", format!("{:.0} мм", w.press * 0.750062), "Давление".into()), ("umb", format!("{:.1} мм", w.rain), "Осадки за сутки".into()), ("sun", format!("УФ {:.0}", w.uv), format!("Сегодня {uv}")), ("home", format!("{} – {}", w.rise, w.set), "Световой день".into())];
        let gh = (q.b() - y - 8.0) / 2.0;
        for (i, (ic, a, t)) in facts.iter().enumerate() {
            let k = r(q.x + (i % 3) as f32 * (gw + 8.0), y + (i / 3) as f32 * (gh + 8.0), gw, gh);
            self.c.cut(k, 10.0, HULL, 1.0);
            self.c.icon(if i == 5 { "w_sun" } else { ic }, k.x + 14.0, k.y + gh / 2.0 - 12.0, 24.0, FOG, 1.0);
            self.c.text(k.x + 50.0, k.y + gh / 2.0 - 1.0, F::Bold, 19.0, BONE, a);
            self.c.text(k.x + 50.0, k.y + gh / 2.0 + 18.0, F::Text, 15.0, FOG, t);
        }
    }
    fn tabs2(&mut self, x: f32, y: f32, t: [&str; 2], on: usize) -> Option<usize> {
        let (mut x, mut o) = (x, None);
        for (i, s) in t.iter().enumerate() {
            let w = self.c.tw(F::Bold, 18.0, s);
            let q = r(x - 6.0, y, w + 12.0, 34.0);
            let h = self.hot(q);
            self.c.text(x, y + 21.0, F::Bold, 18.0, if i == on || h { BONE } else { FOG }, s);
            if i == on {
                self.c.fill(&skew(r(x, y + 29.0, w, 4.0), 4.0), BONE, 1.0);
            }
            if self.hit(q) {
                o = Some(i);
            }
            x += w + 26.0;
        }
        o
    }

    fn graph(&mut self, q: R, v: &[f32], c: Rgb) {
        if v.len() < 2 {
            return;
        }
        let n = 60.0;
        let x0 = q.right() - (v.len() - 1) as f32 * q.w / (n - 1.0);
        let mut p: Vec<(f32, f32)> = v.iter().enumerate().map(|(i, v)| (x0 + i as f32 * q.w / (n - 1.0), q.b() - 1.0 - (q.h - 2.0) * v / 100.0)).collect();
        self.c.stroke(&poly(&p, false), c, 1.0, 1.6);
        p.push((q.right(), q.b()));
        p.push((x0, q.b()));
        self.c.grad(&poly(&p, true), (0.0, q.y), (0.0, q.b()), (c, 0.28), (c, 0.0));
    }
    fn system(&mut self, q: R) {
        let s = self.m.sys.clone();
        let w = (q.w - 14.0) / 2.0;
        let h = 262.0;
        for i in 0..2 {
            let k = r(q.x + i as f32 * (w + 14.0), q.y, w, h);
            self.c.cut(k, 14.0, HULL, 1.0);
            let x = k.x + 18.0;
            let (t, name, load, temp, hist) = if i == 0 {
                ("Процессор", s.cpu_name.clone(), Some(s.cpu), s.temp, &s.hist)
            } else {
                ("Видеокарта", s.gpu.as_ref().map_or("Показаний нет".into(), |g| g.name.clone()), s.gpu.as_ref().map(|g| g.load), s.gpu.as_ref().and_then(|g| g.temp), &s.ghist)
            };
            self.head(x, k.y + 33.0, t);
            let n = self.c.fit(F::Text, 15.0, &name, w - 36.0);
            self.c.text(x, k.y + 54.0, F::Text, 15.0, FOG, &n);
            if let Some(l) = load {
                let d = self.c.text(x, k.y + 108.0, F::Head, 58.0, BONE, &format!("{}", l.round()));
                self.c.text(x + d + 4.0, k.y + 108.0, F::Head, 26.0, FOG, "%");
            }
            if let Some(t) = temp {
                self.c.text_r(k.right() - 18.0, k.y + 108.0, F::Head, 58.0, heat(t), &format!("{}°", t.round()));
            } else if i == 0 {
                let b = r(k.right() - 158.0, k.y + 74.0, 140.0, 34.0);
                if self.btn(b, "", if self.m.cfg.sensor { "Жду датчик" } else { "Включить °C" }, false) {
                    self.act(Act::Sensor);
                }
            }
            let hist = hist.clone();
            self.graph(r(k.x + 18.0, k.y + 124.0, w - 36.0, 62.0), &hist, BONE);
            self.hr(k.x + 18.0, k.y + 186.0, w - 36.0);
            if i == 0 {
                let n = s.cores.len().max(1) as f32;
                let cw = (w - 36.0 + 4.0) / n;
                for (j, v) in s.cores.iter().enumerate() {
                    let b = r(x + j as f32 * cw, k.y + 202.0, cw - 4.0, 42.0);
                    self.c.rect(b, LIFT, 1.0);
                    let vh = (b.h * v / 100.0).max(1.0);
                    self.c.rect(r(b.x, b.b() - vh, b.w, vh), if *v > 85.0 { RED } else { BONE }, 1.0);
                }
            } else if let Some(g) = &s.gpu {
                let col = (w - 36.0) / 3.0;
                for (j, (a, b)) in [(format!("{:.1} / {:.0} ГБ", g.used, g.total), "Память"), (g.power.clone().unwrap_or("нет данных".into()), "Потребление"), (g.fan.clone().unwrap_or("нет данных".into()), "Вентилятор")].iter().enumerate() {
                    self.c.text(x + j as f32 * col, k.y + 218.0, F::Bold, 18.0, BONE, a);
                    self.c.text(x + j as f32 * col, k.y + 238.0, F::Text, 15.0, FOG, b);
                }
            }
        }
        let y = q.y + h + 16.0;
        self.head(q.x, y + 20.0, "Память");
        self.c.text(q.x, y + 48.0, F::Bold, 20.0, BONE, &format!("{:.1} из {:.0} ГБ", s.ram.0, s.ram.1));
        let f = (s.ram.0 / s.ram.1.max(0.1)) as f32;
        self.meter(r(q.x, y + 60.0, 200.0, 8.0), f, if f > 0.9 { RED } else { BONE });
        let d = s.up / 86400;
        self.c.text(q.x, y + 98.0, F::Text, 16.0, FOG, &format!("Включён {}{} ч {} мин", if d > 0 { format!("{d} д ") } else { String::new() }, s.up / 3600 % 24, s.up / 60 % 60));
        if self.btn(r(q.x, q.b() - 36.0, 200.0, 36.0), "", "Диспетчер задач", false) {
            self.act(Act::Url("taskmgr".into()));
        }
        let x = q.x + 236.0;
        self.head(x, y + 20.0, "Кто грузит");
        let cw = (q.right() - x - 30.0) / 2.0;
        for (i, (n, c, mb)) in s.procs.iter().take(10).enumerate() {
            let (kx, ky) = (x + (i / 5) as f32 * (cw + 30.0), y + 48.0 + (i % 5) as f32 * 29.0);
            let t = self.c.fit(F::Text, 17.0, n, cw - 118.0);
            self.c.text(kx, ky, F::Text, 17.0, BONE, &t);
            self.c.text_r(kx + cw - 66.0, ky, F::Bold, 17.0, if *c > 40.0 { RED } else { BONE }, &format!("{c:.0}%"));
            self.c.text_r(kx + cw, ky, F::Text, 15.0, FOG, &if *mb >= 1024.0 { format!("{:.1} ГБ", mb / 1024.0) } else { format!("{mb:.0} МБ") });
            if i % 5 < 4 {
                self.hr(kx, ky + 9.0, cw);
            }
        }
    }

    fn vpn(&mut self, q: R) {
        let now = self.m.now;
        if !self.m.gate_load && (now - self.m.gate_at > 1200.0) {
            self.act(Act::VpnList);
        }
        let on = self.m.vpn.is_some();
        let busy = self.m.vpn_busy.clone();
        let lw = 316.0;
        // слева состояние и одна большая кнопка
        let k = r(q.x, q.y, lw, 206.0);
        self.c.cut(k, 15.0, if on { [16, 44, 31] } else { HULL }, 1.0);
        if on {
            self.c.cut_line(k, 15.0, OK, 1.0);
        }
        self.c.icon("shield", k.x + 20.0, k.y + 20.0, 34.0, if on { OK } else { DIM }, 1.0);
        self.c.text(k.x + 68.0, k.y + 38.0, F::Head, 27.0, BONE, if on { "VPN включён" } else { "VPN выключен" });
        let via = match (&self.m.gate, on) {
            (Some(g), _) => format!("VPN Gate, {}", country(&g.0)),
            (None, true) if self.m.warp && !self.m.exit.is_empty() => "Cloudflare WARP".into(),
            (None, true) => self.m.vpn.clone().unwrap_or_default(),
            _ => "Интернет идёт напрямую".into(),
        };
        let via = self.c.fit(F::Text, 17.0, &via, lw - 88.0);
        self.c.text(k.x + 68.0, k.y + 61.0, F::Text, 17.0, FOG, &via);
        let (t, c) = if !self.m.vpn_err.is_empty() {
            (self.m.vpn_err.clone(), RED)
        } else if on && self.m.leak {
            ("Часть сайтов видит настоящую страну: у провайдера есть IPv6, он идёт мимо".into(), GOLD)
        } else if on && !self.m.exit.is_empty() {
            (format!("Сайты видят страну: {}", country(&self.m.exit)), BONE)
        } else {
            (String::new(), FOG)
        };
        for (i, l) in self.c.wrap(F::Text, 16.0, &t, lw - 40.0).iter().take(2).enumerate() {
            self.c.text(k.x + 20.0, k.y + 94.0 + i as f32 * 21.0, F::Text, 16.0, c, &l.1);
        }
        let b = r(k.x + 20.0, k.b() - 66.0, lw - 40.0, 46.0);
        if !busy.is_empty() {
            if self.btn(b, "", &format!("{busy}. Отменить"), false) {
                self.act(Act::VpnOff);
            }
        } else if self.btn(b, "", if on { "Выключить" } else { "Включить WARP" }, !on) {
            self.act(if on { Act::VpnOff } else { Act::VpnOn("warp".into()) });
        }
        let mut y = k.b() + 26.0;
        for t in [
            "WARP: быстрый, бесплатный, без аккаунта и лимита. Страну обычно не меняет.",
            if self.m.warp { "Работает через программу Cloudflare WARP, она уже стоит." } else { "В первый раз сам поставит программу Cloudflare, Windows спросит разрешение. Включая WARP, ты принимаешь условия Cloudflare." },
            "В играх VPN лучше выключать: растёт пинг.",
        ] {
            for l in self.c.wrap(F::Text, 16.0, t, lw) {
                self.c.text(q.x, y, F::Text, 16.0, FOG, &l.1);
                y += 21.0;
            }
            y += 8.0;
        }
        // справа страны
        let x = q.x + lw + 24.0;
        let w = q.right() - x;
        self.head(x, q.y + 20.0, "Другая страна");
        let load = self.m.gate_load;
        if self.btn(r(x + w - 104.0, q.y - 2.0, 104.0, 29.0), "", if load { "Ищу" } else { "Обновить" }, false) && !load {
            self.act(Act::VpnList);
        }
        let note = self.c.wrap(F::Text, 15.0, "Серверы VPN Gate держат добровольцы, и они ведут логи. Для паролей, банка и личного не подходит. Скорость разная.", w);
        let nh = note.len() as f32 * 19.0;
        for (i, l) in note.iter().enumerate() {
            self.c.text(x, q.b() - nh + 14.0 + i as f32 * 19.0, F::Text, 15.0, GOLD, &l.1);
        }
        let l = r(x, q.y + 38.0, w - 6.0, q.h - 38.0 - nh - 12.0);
        let v = self.m.countries.clone();
        if v.is_empty() {
            let t = if load { "Загружаю список" } else if self.m.gate_err.is_empty() { "" } else { &self.m.gate_err.clone() };
            for (i, s) in self.c.wrap(F::Text, 17.0, t, w).iter().enumerate() {
                self.c.text(x, l.y + 22.0 + i as f32 * 22.0, F::Text, 17.0, FOG, &s.1);
            }
            return;
        }
        let s = self.scroll("vpn", l, v.len() as f32 * 40.0);
        let vis = l.has(self.mp());
        for (i, (cc, n, k)) in v.iter().enumerate() {
            let z = r(l.x, l.y + i as f32 * 40.0 - s, l.w, 36.0);
            if z.b() < l.y || z.y > l.b() {
                continue;
            }
            let cur = self.m.gate.as_ref().is_some_and(|g| g.0 == *cc);
            let h = vis && self.hot(z);
            self.c.cut(z, 8.0, if cur { [16, 44, 31] } else if h { LIFT } else { HULL }, 1.0);
            let t = self.c.fit(F::Bold, 17.0, n, z.w - 110.0);
            self.c.text(z.x + 14.0, z.y + 24.0, F::Bold, 17.0, if cur { OK } else { BONE }, &t);
            let p = match (k % 10, k % 100) { (_, 11..=14) => "серверов", (1, _) => "сервер", (2..=4, _) => "сервера", _ => "серверов" };
            self.c.text_r(z.right() - 14.0, z.y + 24.0, F::Text, 15.0, FOG, &format!("{k} {p}"));
            if vis && self.hit(z) && busy.is_empty() && !cur {
                self.act(Act::VpnOn(cc.clone()));
            }
        }
        self.c.clip(None);
    }

    fn settings(&mut self, q: R) {
        self.head(q.x, q.y + 25.0, "Настройки");
        // плашки автора всегда на виду, список крутится над ними
        let w = (q.w - 40.0) / 6.0;
        for (i, (ic, t, u)) in LINKS.iter().enumerate() {
            let k = r(q.x + i as f32 * (w + 8.0), q.b() - 38.0, w, 38.0);
            if self.btn(k, ic, t, *ic == "heart") {
                self.act(Act::Url(u.to_string()));
            }
        }
        let l = r(q.x, q.y + 40.0, q.w, q.h - 90.0);
        let cfg = self.m.cfg.clone();
        let ai = cfg.ai_i();
        let plan = ai == AI_GPT && self.m.gpt.is_some();
        let size = rec_size(self.m.screen.0, self.m.screen.1, cfg.res);
        let upd = match &self.m.upd {
            Upd::Checking => "Проверяю".to_string(),
            Upd::Fresh => "Стоит последняя версия".into(),
            Upd::Ready(v) => format!("Вышла версия {v}"),
            Upd::Loading => "Скачиваю".into(),
            Upd::Fail(e) => e.clone(),
            Upd::None if REPO.is_none() => "Эта сборка ещё не привязана к GitHub".into(),
            Upd::None => "Берутся с GitHub".into(),
        };
        let names = cfg.keys.map(combo);
        let wait = (self.u.focus == Some(BIND)).then_some(self.u.bind);
        let mut rows: Vec<(&str, String, Result<bool, &str>)> = vec![
            ("Не показывать на стриме и записи", "Остров виден только тебе: OBS, Discord и скриншоты его не захватят".into(), Ok(cfg.hide_cap)),
            ("Прятать в полноэкранных играх", "Пока игра на весь экран, остров не рисуется и не отвлекает".into(), Ok(cfg.hide_full)),
            ("Открывать наведением", "Иначе по клику или клавишами".into(), Ok(cfg.hover)),
            ("Запускать вместе с Windows", "Появится сразу после входа".into(), Ok(self.m.autostart)),
            ("Запоминать скопированное", "До 60 записей, только в памяти. Закреплённые сохраняются".into(), Ok(cfg.clips)),
            ("Тексты песен", "Название трека уходит на сайт lrclib.net".into(), Ok(cfg.lyrics)),
            ("Температура процессора", "Поставит бесплатный драйвер PawnIO, один раз спросит права администратора".into(), Ok(cfg.sensor)),
            ("Разрешения Claude Code", "Запросы команд всплывут на острове с кнопками".into(), Ok(self.m.claude)),
            ("Размер", format!("Сейчас {}%", (cfg.scale * 100.0).round()), Err("size")),
            ("Монитор", format!("Остров на мониторе {} из {}", cfg.monitor.min(self.m.monitors.max(1) - 1) + 1, self.m.monitors.max(1)), Err("Сменить")),
            ("ИИ для чата", if plan { format!("ChatGPT по подписке, {}", self.m.gpt.as_deref().unwrap_or("")) } else { format!("{}, {}", AIS[ai].name, if self.m.has_ai[ai] { "ключ сохранён в зашифрованном виде" } else { "ключа нет, чат и правка текста выключены" }) }, Err(if plan { "Выйти" } else if self.m.has_ai[ai] { "Удалить ключ" } else { "Настроить" })),
            ("Ключ DeepL", if self.m.has_deepl { "Сохранён в зашифрованном виде, переводит DeepL".into() } else { "Не задан, переводит MyMemory".into() }, Err(if self.m.has_deepl { "Удалить" } else { "Добавить" })),
            ("Обновления", upd, Err(if matches!(self.m.upd, Upd::Ready(_)) { "Обновить" } else { "Проверить" })),
            ("Микрофон в записи экрана", "Звук компьютера пишется всегда, твой голос добавится к нему".into(), Ok(cfg.mic)),
            ("Мгновенный повтор", format!("Держит в запасе последние минуты главного монитора. Сохранить: {}", combo(cfg.keys[6])), Ok(cfg.replay > 0)),
            ("Длина повтора", format!("Займёт на диске до {} МБ и сотрётся само", (bitrate(size, cfg.fps, cfg.qual) as u64 + 192_000) * (cfg.keep as u64 + 15) / 8 / 1_000_000), Err(match cfg.keep { 30 => "30 секунд", 60 => "1 минута", 300 => "5 минут", _ => "3 минуты" })),
            ("Кадры в записи", if cfg.fps > 60 { "120 имеет смысл на мониторе от 120 Гц, файл тяжелее".into() } else { "60 для игр, 30 для уроков и рабочего стола".into() }, Err(match cfg.fps { 30 => "30 к/с", 120 => "120 к/с", _ => "60 к/с" })),
            ("Размер записи", format!("Кадр {}×{}", size.0, size.1), Err(match cfg.res { 1080 => "1080p", 720 => "720p", _ => "Как экран" })),
            ("Качество записи", format!("Около {} МБ за минуту", (bitrate(size, cfg.fps, cfg.qual) as u64 + 192_000) * 60 / 8 / 1_000_000), Err(["Обычное", "Высокое", "Максимум"][cfg.qual.min(2) as usize])),
            ("VPN", "WARP и другие страны, всё на отдельной вкладке".into(), Err("Открыть")),
            ("Клавиши", "Нажми на сочетание справа и набери своё. Esc отмена, Backspace убрать".into(), Err(if cfg.keys == KEYS0 { "" } else { "Сбросить" })),
        ];
        for (i, (t, d)) in KEYS.iter().enumerate() {
            let d = if wait == Some(i) && !self.u.bind_msg.is_empty() { self.u.bind_msg.clone() } else if self.m.key_bad[i] && wait.is_none() { "Занято другой программой, выбери другое".into() } else { d.to_string() };
            rows.push((t, d, Err(if wait == Some(i) { "Набери сочетание" } else { &names[i] })));
        }
        let mic = if cfg.mic_dev.is_empty() { "Как в Windows".to_string() } else { cfg.mic_name.clone() };
        rows.push(("Микрофон", "Для перевода и записи экрана".into(), Err(&mic)));
        rows.push(("Подтягивать тихий голос", "Если говоришь негромко, усилит запись перед распознаванием".into(), Ok(cfg.boost)));
        rows.push(("Кнопки и разделы", "Что показывать на главной и слева".into(), Err("Настроить")));
        let ask = "Выключено: пока идёт игра, скрытие снимается само. Читы прячутся так же";
        rows.push(("Скрывать от записи в играх", if cfg.game_cap { "Включено: античит может принять остров за чит".into() } else { ask.into() }, Ok(cfg.game_cap)));
        rows.push(("Чат с ИИ в играх", if cfg.game_ai { "Включено: некоторые игры не советуют держать ИИ рядом".into() } else { "Выключено: пока идёт игра, чат и правка текста закрыты".into() }, Ok(cfg.game_ai)));
        rows.push(("LEVIATHAN Island", format!("Версия {VERSION}"), Err("Выйти")));
        let rh = 60.0;
        let s = self.scroll("set", l, rows.len() as f32 * rh);
        let vis = l.has(self.mp());
        // игровые переключатели показываем сразу под их обычными соседями
        let n = rows.len();
        for (at, i) in [0, n - 3, 1, n - 2].into_iter().chain(2..n - 3).chain([n - 1]).enumerate() {
            let (t, d, c) = &rows[i];
            let k = r(l.x, l.y + at as f32 * rh - s, l.w - 8.0, rh);
            if k.b() < l.y || k.y > l.b() {
                continue;
            }
            self.c.text(k.x, k.y + 26.0, F::Bold, 19.0, BONE, t);
            let key = (21..28).contains(&i);
            let bw = if key || i == 28 { 180.0 } else if i == 10 { 140.0 } else { 116.0 };
            let bad = key && (wait == Some(i - 21) && !self.u.bind_msg.is_empty() || self.m.key_bad[i - 21] && wait.is_none());
            let dt = self.c.fit(F::Text, 16.0, d, k.w - bw - 24.0);
            self.c.text(k.x, k.y + 46.0, F::Text, 16.0, if bad { RED } else { FOG }, &dt);
            self.hr(k.x, k.b() - 1.0, k.w);
            let click = match c {
                Ok(on) => {
                    let b = r(k.right() - 54.0, k.y + 17.0, 54.0, 26.0);
                    self.switch(b, *on);
                    self.hit(k)
                }
                Err("") => false,
                Err("size") => {
                    let (a, b) = (self.btn(r(k.right() - 92.0, k.y + 13.0, 42.0, 34.0), "", "−", false), self.btn(r(k.right() - 42.0, k.y + 13.0, 42.0, 34.0), "", "+", false));
                    if vis && (a || b) {
                        self.m.cfg.scale = (cfg.scale + if a { -0.1 } else { 0.1 }).clamp(0.8, 2.0);
                        self.act(Act::Save);
                        self.act(Act::Moved);
                    }
                    false
                }
                Err(b) => self.btn(r(k.right() - bw, k.y + 13.0, bw, 34.0), "", b, i == 12 && *b == "Обновить" || key && wait == Some(i - 21)),
            };
            if !(click && vis) {
                continue;
            }
            let g = &mut self.m.cfg;
            let a = match i {
                0 => { g.hide_cap = !g.hide_cap; Act::Moved }
                1 => { g.hide_full = !g.hide_full; Act::Moved }
                2 => { g.hover = !g.hover; Act::Save }
                3 => Act::Autostart,
                4 => { g.clips = !g.clips; if !g.clips { self.m.clips.clear() } Act::Save }
                5 => { g.lyrics = !g.lyrics; Act::Save }
                6 => Act::Sensor,
                7 => Act::Claude,
                9 => { g.monitor = (g.monitor + 1) % self.m.monitors.max(1); Act::Moved }
                10 if plan => Act::GptOut,
                10 if self.m.has_ai[ai] => Act::Key(ai, String::new()),
                10 => { self.u.tab = 5; Act::Save }
                11 if self.m.has_deepl => Act::Key(DL, String::new()),
                11 => { self.m.trans.clear(); self.u.tab = 4; Act::Save }
                12 => Act::Upd,
                13 => { g.mic = !g.mic; Act::Save }
                14 => { g.replay = if g.replay > 0 { 0 } else { g.keep }; Act::Replay(g.replay) }
                15 => {
                    g.keep = match g.keep { 30 => 60, 60 => 180, 180 => 300, _ => 30 };
                    if g.replay > 0 { g.replay = g.keep; Act::Replay(g.replay) } else { Act::Save }
                }
                16 => { g.fps = match g.fps { 30 => 60, 60 => 120, _ => 30 }; Act::RecCfg }
                17 => { g.res = match g.res { 0 => 1080, 1080 => 720, _ => 0 }; Act::RecCfg }
                18 => { g.qual = (g.qual + 1) % 3; Act::RecCfg }
                19 => { self.u.tab = 8; Act::Save }
                20 => { g.keys = KEYS0; Act::Keys }
                21..=27 => {
                    self.u.focus = Some(BIND);
                    self.u.bind = i - 21;
                    self.u.bind_msg.clear();
                    continue;
                }
                28 => {
                    // по кругу: как в Windows, потом все найденные
                    let ids = &self.m.mics;
                    let at = ids.iter().position(|x| x.0 == g.mic_dev);
                    let n = match at { None if g.mic_dev.is_empty() => 0, None => ids.len(), Some(i) => i + 1 };
                    (g.mic_dev, g.mic_name) = ids.get(n).cloned().unwrap_or_default();
                    Act::Mic
                }
                29 => { g.boost = !g.boost; Act::Save }
                31 => { g.game_cap = !g.game_cap; Act::Moved }
                32 => { g.game_ai = !g.game_ai; Act::Save }
                30 => { self.u.tab = 0; self.u.edit = true; Act::Save }
                _ => Act::Quit,
            };
            self.act(a);
            self.act(Act::Save);
        }
        self.c.clip(None);
    }
}

pub fn heat(t: f32) -> Rgb {
    if t >= 85.0 { RED } else if t >= 72.0 { GOLD } else { OK }
}
fn hex(s: &str) -> Option<Rgb> {
    let s = s.trim().strip_prefix('#').filter(|s| s.len() == 6 && s.is_ascii())?;
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}
