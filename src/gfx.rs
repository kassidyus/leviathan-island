//! Отрисовка: холст, шрифты, иконки. Без браузера и видеокарты, только пиксели.
use ab_glyph::{Font, FontArc, FontVec, GlyphId, PxScale, ScaleFont};
use std::collections::HashMap;
use tiny_skia::*;

pub type Rgb = [u8; 3];
pub const DEEP: Rgb = [5, 5, 7];
pub const HULL: Rgb = [17, 18, 20];
pub const LIFT: Rgb = [27, 28, 31];
pub const SEAM: Rgb = [43, 44, 48];
pub const BONE: Rgb = [244, 242, 237];
pub const FOG: Rgb = [163, 164, 169];
pub const DIM: Rgb = [112, 113, 119];
pub const OK: Rgb = [69, 224, 143];
pub const RED: Rgb = [255, 86, 75];
pub const GOLD: Rgb = [255, 191, 63];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn r(x: f32, y: f32, w: f32, h: f32) -> R {
    R { x, y, w, h }
}
impl R {
    pub fn has(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
    pub fn inset(&self, d: f32) -> R {
        r(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }
    pub fn b(&self) -> f32 {
        self.y + self.h
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum F {
    Text,
    Bold,
    Head,
}

pub struct Fonts {
    main: [FontArc; 3],
    fall: Vec<FontArc>,
    cache: HashMap<(u8, u32, u32), Glyph>,
}
#[derive(Clone)]
struct Glyph {
    x: i32,
    y: i32,
    w: usize,
    h: usize,
    a: Vec<u8>,
}

impl Fonts {
    pub fn new() -> Self {
        let f = |b: &'static [u8]| FontArc::try_from_slice(b).unwrap();
        let main = [f(include_bytes!("../assets/sc6.ttf")), f(include_bytes!("../assets/sc7.ttf")), f(include_bytes!("../assets/sx8.ttf"))];
        // запасные шрифты Windows: стрелки, иероглифы и прочее в названиях треков
        let win = std::env::var("WINDIR").unwrap_or("C:\\Windows".into()) + "\\Fonts\\";
        let mut fall = vec![];
        for (p, i) in [("segoeui.ttf", 0), ("seguisym.ttf", 0), ("msyh.ttc", 0), ("YuGothM.ttc", 0), ("malgun.ttf", 0)]
            .map(|(n, i)| (win.clone() + n, i))
            .into_iter()
            .chain([("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".to_string(), 0)])
        {
            if let Some(f) = std::fs::read(p).ok().and_then(|b| FontVec::try_from_vec_and_index(b, i).ok()) {
                fall.push(FontArc::new(f));
            }
        }
        Fonts { main, fall, cache: HashMap::new() }
    }
    fn pick(&self, f: F, c: char) -> (u8, GlyphId) {
        let g = self.main[f as usize].glyph_id(c);
        if g.0 != 0 {
            return (f as u8, g);
        }
        for (i, x) in self.fall.iter().enumerate() {
            let g = x.glyph_id(c);
            if g.0 != 0 {
                return (3 + i as u8, g);
            }
        }
        (f as u8, self.main[f as usize].glyph_id(if c.is_control() { ' ' } else { '•' }))
    }
    fn font(&self, i: u8) -> &FontArc {
        if i < 3 {
            &self.main[i as usize]
        } else {
            &self.fall[i as usize - 3]
        }
    }
    fn scale(&self, i: u8, px: f32) -> PxScale {
        let f = self.font(i);
        // px — кегль, а не высота строки
        let k = f.height_unscaled() / f.units_per_em().unwrap_or(1000.0);
        PxScale::from(px * k * if i >= 3 { 0.86 } else { 1.0 })
    }
    fn adv(&self, f: F, c: char, px: f32) -> f32 {
        let (i, g) = self.pick(f, c);
        self.font(i).as_scaled(self.scale(i, px)).h_advance(g)
    }
    pub fn width(&self, f: F, px: f32, s: &str) -> f32 {
        s.chars().map(|c| self.adv(f, c, px)).sum()
    }
    fn glyph(&mut self, i: u8, g: GlyphId, px: f32) -> &Glyph {
        let k = (i, g.0 as u32, (px * 8.0).round() as u32);
        if self.cache.len() > 4000 {
            self.cache.clear();
        }
        if !self.cache.contains_key(&k) {
            let sc = self.scale(i, px);
            let gl = g.with_scale_and_position(sc, ab_glyph::point(0.0, 0.0));
            let v = match self.font(i).outline_glyph(gl) {
                Some(o) => {
                    let b = o.px_bounds();
                    let (w, h) = (b.width().ceil() as usize, b.height().ceil() as usize);
                    let mut a = vec![0u8; w * h];
                    o.draw(|x, y, c| {
                        let j = y as usize * w + x as usize;
                        if j < a.len() {
                            a[j] = (c.min(1.0).powf(0.88) * 255.0) as u8
                        }
                    });
                    Glyph { x: b.min.x as i32, y: b.min.y as i32, w, h, a }
                }
                None => Glyph { x: 0, y: 0, w: 0, h: 0, a: vec![] },
            };
            self.cache.insert(k, v);
        }
        &self.cache[&k]
    }
}

pub struct Canvas<'a> {
    pub pm: Pixmap,
    pub s: f32,
    pub ox: f32,
    pub oy: f32,
    pub alpha: f32,
    pub fonts: &'a mut Fonts,
    clip: Option<(R, Mask)>,
}

fn paint(c: Rgb, a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, a.clamp(0.0, 1.0)).unwrap());
    p.anti_alias = true;
    p
}
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0.0, 1.0)) as u8)
}

impl<'a> Canvas<'a> {
    pub fn new(w: u32, h: u32, s: f32, fonts: &'a mut Fonts) -> Self {
        Canvas { pm: Pixmap::new(w.max(1), h.max(1)).unwrap(), s, ox: 0.0, oy: 0.0, alpha: 1.0, fonts, clip: None }
    }
    fn tr(&self) -> Transform {
        Transform::from_scale(self.s, self.s).pre_translate(self.ox, self.oy)
    }
    pub fn fill(&mut self, p: &Path, c: Rgb, a: f32) {
        let t = self.tr();
        self.pm.fill_path(p, &paint(c, a * self.alpha), FillRule::Winding, t, self.clip.as_ref().map(|c| &c.1));
    }
    pub fn stroke(&mut self, p: &Path, c: Rgb, a: f32, w: f32) {
        let st = Stroke { width: w, line_cap: LineCap::Square, line_join: LineJoin::Miter, ..Default::default() };
        let t = self.tr();
        self.pm.stroke_path(p, &paint(c, a * self.alpha), &st, t, self.clip.as_ref().map(|c| &c.1));
    }
    pub fn grad(&mut self, p: &Path, from: (f32, f32), to: (f32, f32), a: (Rgb, f32), b: (Rgb, f32)) {
        let k = |c: (Rgb, f32)| Color::from_rgba8(c.0[0], c.0[1], c.0[2], (c.1 * self.alpha * 255.0) as u8);
        let Some(sh) = LinearGradient::new(Point::from_xy(from.0, from.1), Point::from_xy(to.0, to.1), vec![GradientStop::new(0.0, k(a)), GradientStop::new(1.0, k(b))], SpreadMode::Pad, Transform::identity()) else { return };
        let pt = Paint { shader: sh, anti_alias: true, ..Default::default() };
        let t = self.tr();
        self.pm.fill_path(p, &pt, FillRule::Winding, t, self.clip.as_ref().map(|c| &c.1));
    }
    pub fn rect(&mut self, q: R, c: Rgb, a: f32) {
        if let Some(p) = Rect::from_xywh(q.x, q.y, q.w.max(0.01), q.h.max(0.01)) {
            self.fill(&PathBuilder::from_rect(p), c, a);
        }
    }
    /// Фирменная форма LEVIATHAN: срезаны левый верхний и правый нижний углы.
    pub fn cut(&mut self, q: R, k: f32, c: Rgb, a: f32) {
        self.fill(&cut_path(q, k), c, a);
    }
    pub fn cut_line(&mut self, q: R, k: f32, c: Rgb, a: f32) {
        self.stroke(&cut_path(q.inset(0.5), k), c, a, 1.0);
    }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32, w: f32) {
        self.stroke(&poly(&[(x0, y0), (x1, y1)], false), c, a, w);
    }
    pub fn clip(&mut self, q: Option<R>) {
        self.clip = q.and_then(|q| {
            let mut m = Mask::new(self.pm.width(), self.pm.height())?;
            m.fill_path(&PathBuilder::from_rect(Rect::from_xywh(q.x, q.y, q.w.max(0.1), q.h.max(0.1))?), FillRule::Winding, false, self.tr());
            Some((r((q.x + self.ox) * self.s, (q.y + self.oy) * self.s, q.w * self.s, q.h * self.s), m))
        });
    }
    pub fn tw(&self, f: F, px: f32, s: &str) -> f32 {
        self.fonts.width(f, px, s)
    }
    /// Текст: y — базовая линия.
    pub fn text(&mut self, x: f32, y: f32, f: F, px: f32, c: Rgb, s: &str) -> f32 {
        self.text_a(x, y, f, px, c, 1.0, s)
    }
    pub fn text_a(&mut self, x: f32, y: f32, f: F, px: f32, c: Rgb, a: f32, s: &str) -> f32 {
        let (mut gx, gy) = ((x + self.ox) * self.s, ((y + self.oy) * self.s).round() as i32);
        let (pw, ph) = (self.pm.width() as i32, self.pm.height() as i32);
        let (mut x0, mut y0, mut x1, mut y1) = (0, 0, pw, ph);
        if let Some((q, _)) = &self.clip {
            x0 = x0.max(q.x as i32);
            y0 = y0.max(q.y as i32);
            x1 = x1.min(q.right() as i32);
            y1 = y1.min(q.b() as i32);
        }
        let al = (a * self.alpha * 256.0) as u32;
        let ppx = px * self.s;
        for ch in s.chars() {
            let (i, g) = self.fonts.pick(f, ch);
            let ad = self.fonts.font(i).as_scaled(self.fonts.scale(i, ppx)).h_advance(g);
            let gl = self.fonts.glyph(i, g, ppx);
            let (bx, by) = (gx.round() as i32 + gl.x, gy + gl.y);
            let data = self.pm.data_mut();
            for yy in by.max(y0)..(by + gl.h as i32).min(y1) {
                for xx in bx.max(x0)..(bx + gl.w as i32).min(x1) {
                    let v = gl.a[(yy - by) as usize * gl.w + (xx - bx) as usize] as u32 * al >> 8;
                    if v > 0 {
                        let o = ((yy * pw + xx) * 4) as usize;
                        for k in 0..3 {
                            data[o + k] = ((c[k] as u32 * v + data[o + k] as u32 * (255 - v)) / 255) as u8;
                        }
                        data[o + 3] = (v + data[o + 3] as u32 * (255 - v) / 255) as u8;
                    }
                }
            }
            gx += ad;
        }
        gx / self.s - self.ox - x
    }
    pub fn text_r(&mut self, x: f32, y: f32, f: F, px: f32, c: Rgb, s: &str) {
        let w = self.tw(f, px, s);
        self.text(x - w, y, f, px, c, s);
    }
    pub fn text_c(&mut self, x: f32, y: f32, f: F, px: f32, c: Rgb, s: &str) {
        let w = self.tw(f, px, s);
        self.text(x - w / 2.0, y, f, px, c, s);
    }
    /// Обрезает строку по ширине с многоточием.
    pub fn fit(&self, f: F, px: f32, s: &str, w: f32) -> String {
        let one: String = s.chars().take(400).map(|c| if c.is_control() { ' ' } else { c }).collect();
        if self.tw(f, px, &one) <= w {
            return one;
        }
        let (mut n, mut o) = (self.tw(f, px, "…"), String::new());
        for c in one.chars() {
            n += self.fonts.adv(f, c, px);
            if n > w {
                break;
            }
            o.push(c);
        }
        o.trim_end().to_string() + "…"
    }
    /// Перенос по словам. Возвращает (начало строки в байтах, строка).
    pub fn wrap(&self, f: F, px: f32, s: &str, w: f32) -> Vec<(usize, String)> {
        let (mut out, mut at) = (vec![], 0);
        for par in s.split('\n') {
            let (mut st, mut lw, mut sp) = (0, 0.0, None);
            for (i, c) in par.char_indices() {
                let a = self.fonts.adv(f, c, px);
                if lw + a > w && i > st {
                    let e = sp.filter(|&e| e > st).unwrap_or(i);
                    out.push((at + st, par[st..e].to_string()));
                    st = e;
                    lw = self.tw(f, px, &par[st..i]);
                    sp = None;
                }
                lw += a;
                if c == ' ' {
                    sp = Some(i + 1);
                }
            }
            out.push((at + st, par[st..].to_string()));
            at += par.len() + 1;
        }
        out
    }
    pub fn image(&mut self, q: R, im: &Pixmap, k: f32) {
        // заполнить прямоугольник без искажения, лишнее отрезать
        let z = (q.w / im.width() as f32).max(q.h / im.height() as f32);
        let t = Transform::from_translate(q.x - (im.width() as f32 * z - q.w) / 2.0, q.y - (im.height() as f32 * z - q.h) / 2.0).pre_scale(z, z);
        let sh = Pattern::new(im.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, self.alpha, t);
        let p = Paint { shader: sh, anti_alias: true, ..Default::default() };
        let t = self.tr();
        self.pm.fill_path(&cut_path(q, k), &p, FillRule::Winding, t, self.clip.as_ref().map(|c| &c.1));
    }
    pub fn icon(&mut self, n: &str, x: f32, y: f32, z: f32, c: Rgb, a: f32) {
        let (mut l, mut f) = (PathBuilder::new(), PathBuilder::new());
        for part in icon(n).split(';') {
            let (b, d) = part.strip_prefix('#').map_or((&mut l, part), |d| (&mut f, d));
            svg(b, d, x, y, z / 24.0);
        }
        if let Some(p) = l.finish() {
            self.stroke(&p, c, a, (1.7 * z / 24.0).max(1.15));
        }
        if let Some(p) = f.finish() {
            self.fill(&p, c, a);
        }
    }
    /// Змей LEVIATHAN. depth — толщина серого объёма.
    pub fn beast(&mut self, x: f32, y: f32, w: f32, depth: i32, eye: f32) {
        let k = w / 540.0;
        let at = |d: &str, dx: f32| {
            let mut b = PathBuilder::new();
            svg(&mut b, d, x + dx * k, y + dx * k, k);
            b.finish().unwrap()
        };
        for i in (1..=depth).rev() {
            let t = i as f32 / depth as f32;
            self.fill(&at(BODY, i as f32 * 1.0), mix([92, 94, 101], [28, 29, 33], t), 1.0);
        }
        self.grad(&at(BODY, 0.0), (x, y), (x + w * 0.3, y + w), ([255, 255, 255], 1.0), ([198, 199, 205], 1.0));
        self.fill(&at(SHADE, 0.0), [120, 122, 130], 0.5);
        if depth > 0 {
            for g in GILL {
                self.fill(&at(g, 0.0), [58, 60, 66], 1.0);
            }
        }
        self.fill(&at(EYE, 0.0), mix([18, 18, 21], RED, eye), 1.0);
    }
    /// Мелкий змей для пилюли и трея.
    pub fn beast_tiny(&mut self, x: f32, y: f32, w: f32, open: f32) {
        let k = w / 540.0;
        let mut b = PathBuilder::new();
        svg(&mut b, TINY, x, y, k);
        self.fill(&b.finish().unwrap(), BONE, 1.0);
        let mut b = PathBuilder::new();
        let m = |v: f32| 100.0 + (v - 100.0) * open;
        svg(&mut b, &format!("M206 {}L300 108L236 {}Z", m(74.0), m(132.0)), x, y, k);
        if let Some(p) = b.finish() {
            self.fill(&p, DEEP, 1.0);
        }
    }
    /// Оставить только то, что внутри контура.
    pub fn keep(&mut self, p: &Path) {
        let mut m = Mask::new(self.pm.width(), self.pm.height()).unwrap();
        m.fill_path(p, FillRule::Winding, true, self.tr());
        self.pm.apply_mask(&m);
    }
}

pub fn cut_path(q: R, k: f32) -> Path {
    let k = k.min(q.w / 2.0).min(q.h / 2.0).max(0.0);
    poly(&[(q.x + k, q.y), (q.right(), q.y), (q.right(), q.b() - k), (q.right() - k, q.b()), (q.x, q.b()), (q.x, q.y + k)], true)
}
/// Скошенная плашка, как переключатели LEVIATHAN.
pub fn skew(q: R, k: f32) -> Path {
    poly(&[(q.x + k, q.y), (q.right(), q.y), (q.right() - k, q.b()), (q.x, q.b())], true)
}
pub fn poly(p: &[(f32, f32)], close: bool) -> Path {
    let mut b = PathBuilder::new();
    b.move_to(p[0].0, p[0].1);
    p[1..].iter().for_each(|q| b.line_to(q.0, q.1));
    if close {
        b.close();
    }
    b.finish().unwrap_or_else(|| PathBuilder::from_rect(Rect::from_xywh(p[0].0, p[0].1, 0.01, 0.01).unwrap()))
}
/// Силуэт острова: висит на верхнем краю экрана, внизу срезан, сверху «врастает» в край.
pub fn hull(w: f32, h: f32, wing: f32, k: f32) -> Path {
    let k = k.min(h * 0.45);
    poly(&[(0.0, 0.0), (w, 0.0), (w - wing, wing), (w - wing, h - k), (w - wing - k, h), (wing + k * 0.55, h), (wing, h - k * 0.55), (wing, wing)], true)
}

const BODY: &str = "M66 14 L166 62 L214 46 L304 80 L380 118 L396 146 L368 158 L356 188 L342 160 L288 153 L276 176 L262 151 L206 158 L246 184 L324 194 L338 178 L348 204 L318 224 L238 222 L202 252 L192 302 L200 360 L226 386 L366 386 L414 348 L428 306 L392 250 L446 282 L520 240 L486 322 L464 398 L394 466 L160 466 L100 406 L88 352 L22 336 L90 300 L94 254 L26 226 L104 204 L110 176 L44 126 L136 126 L146 102 Z";
const EYE: &str = "M212 92 L286 114 L240 124 Z";
const SHADE: &str = "M160 466 L156 428 L378 428 L444 372 L456 312 L446 282 L520 240 L486 322 L464 398 L394 466 Z";
const GILL: [&str; 2] = ["M146 214 L182 196 L176 214 L144 232 Z", "M140 252 L174 236 L170 254 L138 270 Z"];
const TINY: &str = "M60 4 L166 54 L226 40 L388 112 L404 152 L366 172 L214 164 L250 200 L340 212 L322 246 L232 246 L204 276 L204 352 L232 382 L362 382 L410 344 L424 300 L386 244 L446 278 L524 232 L470 402 L398 472 L156 472 L92 408 L84 330 L20 262 L96 244 L104 188 L40 122 L136 122 L146 100 Z";

/// Мини-разбор контуров: M L H V Q Z и O cx cy r (окружность).
fn svg(b: &mut PathBuilder, d: &str, x: f32, y: f32, k: f32) {
    let mut t: Vec<String> = vec![String::new()];
    for c in d.chars() {
        if c.is_ascii_alphabetic() {
            t.push(c.to_string());
            t.push(String::new());
        } else if c == ' ' || c == ',' {
            t.push(String::new());
        } else {
            t.last_mut().unwrap().push(c);
        }
    }
    let t: Vec<&str> = t.iter().map(|s| s.as_str()).filter(|s| !s.is_empty()).collect();
    let (mut i, mut cmd, mut cx, mut cy) = (0, 'M', 0.0, 0.0);
    while i < t.len() {
        if let Some(c) = t[i].chars().next().filter(|c| c.is_ascii_alphabetic()) {
            cmd = c;
            i += 1;
            if c == 'Z' {
                b.close();
                continue;
            }
        }
        let n = |j: usize| t.get(i + j).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
        match cmd {
            'M' | 'L' => {
                (cx, cy) = (n(0), n(1));
                if cmd == 'M' {
                    b.move_to(x + cx * k, y + cy * k);
                    cmd = 'L';
                } else {
                    b.line_to(x + cx * k, y + cy * k);
                }
                i += 2;
            }
            'H' | 'V' => {
                if cmd == 'H' {
                    cx = n(0)
                } else {
                    cy = n(0)
                }
                b.line_to(x + cx * k, y + cy * k);
                i += 1;
            }
            'Q' => {
                (cx, cy) = (n(2), n(3));
                b.quad_to(x + n(0) * k, y + n(1) * k, x + cx * k, y + cy * k);
                i += 4;
            }
            'O' => {
                b.push_circle(x + n(0) * k, y + n(1) * k, n(2) * k);
                i += 3;
            }
            _ => i += 1,
        }
    }
}

/// Иконки в сетке 24. «#» в начале части — заливка, иначе линия.
fn icon(n: &str) -> &'static str {
    match n {
        "home" => "M3 11L12 4L21 11M6 9V20H18V9",
        "clip" => "M7 5H5V21H19V5H17M9 3H15V7H9Z",
        "music" => "M9 18V5L19 3V16;#M4 18L9 15V19L6 21L4 20Z;#M14 16L19 13V17L16 19L14 18Z",
        "note" => "M5 3H15L19 7V21H5ZM9 11H15M9 15H15",
        "ai" => "M4 5H20V16H12L7 20V16H4Z;#M12 7L13.2 9.6L16 10.5L13.2 11.4L12 14L10.8 11.4L8 10.5L10.8 9.6Z",
        "cloud" => "M7 18L4 15L5 11L8 10L10 6L15 6L17 10L20 12L20 16L18 18Z",
        "chip" => "M7 7H17V17H7ZM10 3V7M14 3V7M10 17V21M14 17V21M3 10H7M3 14H7M17 10H21M17 14H21",
        "aim" => "O12 12 7M12 2V8M12 16V22M2 12H8M16 12H22",
        "gear" => "M5 7H19M5 12H19M5 17H19;#M8 4.5H11V9.5H8Z;#M14 9.5H17V14.5H14Z;#M6 14.5H9V19.5H6Z",
        "area" => "M4 9V4H9M15 4H20V9M20 15V20H15M9 20H4V15",
        "screen" => "M3 4H21V16H3ZM8 20H16M12 16V20",
        "ocr" => "M4 8V4H8M16 4H20V8M20 16V20H16M8 20H4V16M8 9H16M12 9V16",
        "qr" => "M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4Z;#M14 14H17V17H14Z;#M17 17H20V20H17Z",
        "pipette" => "M13 7L17 11L8 20H4V16ZM15 5L17 3L21 7L19 9",
        "replay" => "M5 8Q8 4 12 4Q20 5 20 12Q19 20 12 20Q5 19 4 13M5 3V8H10M12 8V12L15 14",
        "rec" => "M3 6H15V18H3ZM15 11L21 7V17L15 13",
        "gif" => "M3 5H21V19H3ZM10 10H7V14H10V12M13 10V14M16 14V10H19M16 12H18",
        "text" => "M5 7V4H19V7M12 4V20M9 20H15",
        "shield" => "M12 3L20 6V12L17 18L12 21L7 18L4 12V6Z",
        "play" => "#M7 4L20 12L7 20Z",
        "pause" => "#M6 4H10V20H6Z;#M14 4H18V20H14Z",
        "next" => "#M5 5L15 12L5 19Z;#M16 5H19V19H16Z",
        "prev" => "#M19 5L9 12L19 19Z;#M5 5H8V19H5Z",
        "vol" => "#M3 9H7L12 5V19L7 15H3Z;M15.5 9L17 12L15.5 15M18 6L21 12L18 18",
        "mute" => "#M3 9H7L12 5V19L7 15H3Z;M15 9L21 15M21 9L15 15",
        "pin" => "M9 3H15L14 10L18 14H6L10 10ZM12 14V21",
        "x" => "M6 6L18 18M18 6L6 18",
        "copy" => "M8 8H20V20H8ZM5 16H4V4H16V5",
        "trash" => "M4 7H20M9 7V4H15V7M6 7L7 21H17L18 7",
        "send" => "#M3 4L21 12L3 20L6 12Z",
        "refresh" => "M19 8Q16 4 12 4Q4 5 4 12Q5 20 12 20Q18 20 20 15M19 3V8H14",
        "wind" => "M3 9H14L17 6L15 4M3 14H18L21 17L19 19M3 19H10",
        "drop" => "M12 3L18 12L17 17L12 21L7 17L6 12Z",
        "gauge" => "M4 18L3 13L6 7L12 4L18 7L21 13L20 18M12 14L16 9",
        "sun" => "O12 12 4M12 2V5M12 19V22M2 12H5M19 12H22M5 5L7 7M17 17L19 19M19 5L17 7M7 17L5 19",
        "umb" => "M3 12L6 6L12 4L18 6L21 12ZM12 12V19L10 21L8 19",
        "file" => "M6 3H14L19 8V21H6ZM14 3V8H19",
        "folder" => "M3 6H10L12 8H21V19H3Z",
        "gpu" => "M3 7H21V17H3ZM3 4V21O9 12 2.6O16 12 2.6",
        "mic" => "M9 5L10.5 3H13.5L15 5V12L13.5 14H10.5L9 12ZM5 11V14L8.5 18H15.5L19 14V11M12 18V21M8 21H16",
        "lang" => "M3 5H13M8 3V5M11 5L9 10L3 15M5 8L8 12L12 14M12 21L16 11H17L21 21M13.5 18H19.5",
        "term" => "M3 4H21V20H3ZM7 9L10 12L7 15M12 15H17",
        "check" => "M4 12L10 18L20 6",
        "chev" => "M6 9L12 15L18 9",
        "bell" => "M6 16V10L9 5H15L18 10V16L20 18H4ZM10 21H14",
        "down" => "M12 4V15M7 11L12 16L17 11M5 20H19",
        "chat" => "M4 5H20V16H12L7 20V16H4Z;#M8 9H10.5V12H8Z;#M13.5 9H16V12H13.5Z",
        "tv" => "M3 5H21V19H3Z;#M10 8.5L15.5 12L10 15.5Z",
        "heart" => "#M12 20L3 11V7L7 4L12 8L17 4L21 7V11Z",
        "skull" => "M5 11L8 4H16L19 11L17 16V20H7V16Z;#M8 10H11V13H8Z;#M13 10H16V13H13Z",
        // погода
        "w_sun" => "#O12 12 5;M12 2V4.5M12 19.5V22M2 12H4.5M19.5 12H22M5 5L6.7 6.7M17.3 17.3L19 19M19 5L17.3 6.7M6.7 17.3L5 19",
        "w_moon" => "#M14 3L9 7L8 13L11 18L17 20L20 18L15 15L13 10Z",
        "w_part" => "#O16 8 4;#M6 20L3 17L4 13L7 12L9 9L13 9L15 13L18 14L19 17L17 20Z",
        "w_cloud" => "#M6 18L3 15L4 11L7 10L9 6L14 6L16 10L20 11L21 15L18 18Z",
        "w_rain" => "#M6 14L3 11L4 8L7 7L9 3L14 3L16 7L20 8L21 11L18 14Z;M8 17L7 21M13 17L12 21M18 17L17 21",
        "w_snow" => "#M6 14L3 11L4 8L7 7L9 3L14 3L16 7L20 8L21 11L18 14Z;#O7 18 1.3;#O12 21 1.3;#O17 18 1.3",
        "w_storm" => "#M6 14L3 11L4 8L7 7L9 3L14 3L16 7L20 8L21 11L18 14Z;#M12 13L8 19H11L10 23L16 17H12.5L14 13Z",
        "w_fog" => "#M6 13L3 10L4 7L7 6L9 3L14 3L16 6L20 7L21 10L18 13Z;M4 17H20M7 21H17",
        _ => "M4 4H20V20H4Z",
    }
}
