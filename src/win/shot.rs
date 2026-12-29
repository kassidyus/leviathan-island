//! Снимки, выделение области, текст с экрана, QR, пипетка, запись и GIF.
use super::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static STOP: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);

/// Кусок экрана в памяти (BGRX, сверху вниз).
pub struct Grab {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Grab {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Option<Grab> {
        unsafe {
            let s = GetDC(None);
            let dc = CreateCompatibleDC(Some(s));
            ReleaseDC(None, s);
            let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let old = SelectObject(dc, bmp.into());
            Some(Grab { dc, bmp, old, bits: bits as _, x, y, w, h })
        }
    }
    pub fn take(&self) {
        unsafe {
            let s = GetDC(None);
            let _ = BitBlt(self.dc, 0, 0, self.w, self.h, Some(s), self.x, self.y, SRCCOPY | CAPTUREBLT);
            ReleaseDC(None, s);
            let _ = GdiFlush();
        }
    }
    pub fn data(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize) }
    }
    fn img(&self, q: RECT) -> image::RgbImage {
        let d = self.data();
        image::RgbImage::from_fn((q.right - q.left) as u32, (q.bottom - q.top) as u32, |x, y| {
            let i = (((y as i32 + q.top) * self.w + x as i32 + q.left) * 4) as usize;
            image::Rgb([d[i + 2], d[i + 1], d[i]])
        })
    }
}
impl Drop for Grab {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
fn screen() -> (i32, i32, i32, i32) {
    unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) }
}
pub fn under_cursor() -> RECT {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut i);
        i.rcMonitor
    }
}

pub fn primary() -> RECT {
    unsafe { RECT { left: 0, top: 0, right: GetSystemMetrics(SM_CXSCREEN), bottom: GetSystemMetrics(SM_CYSCREEN) } }
}

// ---------- выделение ----------
struct Sel {
    g: Grab,
    dim: Grab,
    back: Grab,
    a: Option<POINT>,
    b: POINT,
    pick: bool,
    done: Option<bool>,
}
thread_local!(static SEL: RefCell<Option<Sel>> = const { RefCell::new(None) });
fn norm(s: &Sel) -> RECT {
    let a = s.a.unwrap_or(s.b);
    RECT { left: a.x.min(s.b.x).max(0), top: a.y.min(s.b.y).max(0), right: a.x.max(s.b.x).min(s.g.w), bottom: a.y.max(s.b.y).min(s.g.h) }
}
fn at(s: &Sel) -> [u8; 3] {
    let (x, y) = (s.b.x.clamp(0, s.g.w - 1), s.b.y.clamp(0, s.g.h - 1));
    let i = ((y * s.g.w + x) * 4) as usize;
    let d = s.g.data();
    [d[i + 2], d[i + 1], d[i]]
}
unsafe extern "system" fn sel_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let p = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: (lp.0 >> 16 & 0xFFFF) as i16 as i32 };
    let known = SEL.with(|s| {
        let Ok(mut s) = s.try_borrow_mut() else { return false };
        let Some(s) = s.as_mut() else { return false };
        match m {
            WM_LBUTTONDOWN => {
                s.b = p;
                if s.pick { s.done = Some(true) } else { s.a = Some(p); SetCapture(h); }
            }
            WM_MOUSEMOVE => {
                s.b = p;
                let _ = InvalidateRect(Some(h), None, false);
            }
            WM_LBUTTONUP if s.a.is_some() => {
                s.b = p;
                let _ = ReleaseCapture();
                let q = norm(s);
                if q.right - q.left > 4 && q.bottom - q.top > 4 { s.done = Some(true) } else { s.a = None }
            }
            WM_RBUTTONDOWN => s.done = Some(false),
            WM_KEYDOWN if wp.0 == VK_ESCAPE.0 as usize => s.done = Some(false),
            WM_KILLFOCUS if !cfg!(feature = "frames") => s.done = s.done.or(Some(false)),
            WM_ERASEBKGND => {}
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                let b = s.back.dc;
                let src = if s.pick { s.g.dc } else { s.dim.dc };
                let _ = BitBlt(b, 0, 0, s.g.w, s.g.h, Some(src), 0, 0, SRCCOPY);
                let white = CreateSolidBrush(COLORREF(0xEDF2F4));
                if s.pick {
                    // лупа: 15×15 точек крупно и цвет
                    let (z, n) = (11, 15);
                    let sz = z * n;
                    let x = if s.b.x + 30 + sz > s.g.w { s.b.x - 30 - sz } else { s.b.x + 30 };
                    let y = if s.b.y + 60 + sz > s.g.h { s.b.y - 60 - sz } else { s.b.y + 30 };
                    let _ = StretchBlt(b, x, y, sz, sz, Some(s.g.dc), s.b.x - n / 2, s.b.y - n / 2, n, n, SRCCOPY);
                    let dark = CreateSolidBrush(COLORREF(0x322D2C));
                    FrameRect(b, &RECT { left: x - 2, top: y - 2, right: x + sz + 2, bottom: y + sz + 32 }, dark);
                    let _ = DeleteObject(dark.into());
                    FrameRect(b, &RECT { left: x - 1, top: y - 1, right: x + sz + 1, bottom: y + sz + 1 }, white);
                    let c = z * (n / 2);
                    FrameRect(b, &RECT { left: x + c - 1, top: y + c - 1, right: x + c + z + 1, bottom: y + c + z + 1 }, white);
                    let c = at(s);
                    let cb = CreateSolidBrush(COLORREF(c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16));
                    FillRect(b, &RECT { left: x - 1, top: y + sz + 1, right: x + sz + 1, bottom: y + sz + 31 }, cb);
                    let _ = DeleteObject(cb.into());
                    SetBkMode(b, TRANSPARENT);
                    SetTextColor(b, COLORREF(if c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32 > 1300 { 0x070505 } else { 0xEDF2F4 }));
                    let t: Vec<u16> = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]).encode_utf16().collect();
                    let f = CreateFontW(20, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, windows::core::w!("Bahnschrift"));
                    let o = SelectObject(b, f.into());
                    let _ = TextOutW(b, x + 10, y + sz + 6, &t);
                    SelectObject(b, o);
                    let _ = DeleteObject(f.into());
                } else if s.a.is_some() {
                    let q = norm(s);
                    let _ = BitBlt(b, q.left, q.top, q.right - q.left, q.bottom - q.top, Some(s.g.dc), q.left, q.top, SRCCOPY);
                    FrameRect(b, &RECT { left: q.left - 1, top: q.top - 1, right: q.right + 1, bottom: q.bottom + 1 }, white);
                    SetBkMode(b, OPAQUE);
                    SetBkColor(b, COLORREF(0x070505));
                    SetTextColor(b, COLORREF(0xEDF2F4));
                    let t: Vec<u16> = format!(" {} × {} ", q.right - q.left, q.bottom - q.top).encode_utf16().collect();
                    let _ = TextOutW(b, q.left, if q.top > 26 { q.top - 22 } else { q.top + 6 }, &t);
                }
                let _ = DeleteObject(white.into());
                let _ = BitBlt(dc, 0, 0, s.g.w, s.g.h, Some(b), 0, 0, SRCCOPY);
                let _ = EndPaint(h, &ps);
            }
            _ => return false,
        }
        true
    });
    if known {
        return LRESULT(if m == WM_ERASEBKGND { 1 } else { 0 });
    }
    DefWindowProcW(h, m, wp, lp)
}
/// Застывший экран, на котором мышью выделяют кусок (или берут цвет).
fn select(pick: bool) -> Option<Sel> {
    let (x, y, w, h) = screen();
    let (g, dim, back) = (Grab::new(x, y, w, h)?, Grab::new(x, y, w, h)?, Grab::new(x, y, w, h)?);
    g.take();
    let d = unsafe { std::slice::from_raw_parts_mut(dim.bits, (w * h * 4) as usize) };
    d.iter_mut().zip(g.data()).for_each(|(a, b)| *a = (*b as u32 * 105 >> 8) as u8);
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        SEL.with(|s| *s.borrow_mut() = Some(Sel { g, dim, back, a: None, b: POINT { x: p.x - x, y: p.y - y }, pick, done: None }));
        let hi = GetModuleHandleW(None).ok()?;
        let c = windows::core::w!("LEVIATHAN-Island-Select");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(sel_proc), hInstance: hi.into(), lpszClassName: c, hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(), ..Default::default() });
        let hw = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, c, c, WS_POPUP, x, y, w, h, None, None, Some(hi.into()), None).ok()?;
        let _ = ShowWindow(hw, SW_SHOW);
        let _ = SetForegroundWindow(hw);
        let _ = SetFocus(Some(hw));
        let mut m = MSG::default();
        while SEL.with(|s| s.borrow().as_ref().is_some_and(|s| s.done.is_none())) && GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let s = SEL.with(|s| s.borrow_mut().take());
        #[cfg(feature = "frames")]
        if let Some(s) = &s { let _ = s.back.img(RECT { left: 0, top: 0, right: s.g.w, bottom: s.g.h }).save(if pick { "C:\\P\\pick.png" } else { "C:\\P\\sel.png" }); }
        let _ = DestroyWindow(hw);
        s.filter(|s| s.done == Some(true))
    }
}

pub fn folder() -> PathBuf {
    let p = unsafe {
        use windows::Win32::UI::Shell::*;
        SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).map(|p| { let s = p.to_string().unwrap_or_default(); windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or(".".into())
    };
    let d = PathBuf::from(p).join("LEVIATHAN Island");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn file(ext: &str) -> PathBuf {
    let t = local_time();
    folder().join(format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}.{ext}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond))
}
fn save(sh: &Shared, im: image::RgbImage) {
    let p = file("png");
    clipboard::set_image(&im);
    match im.save(&p) {
        Ok(_) => sh.with(|m| m.toast("area", "Снимок сохранён и скопирован", Some(true))),
        Err(e) => { log(&format!("Снимок не сохранён: {e}")); sh.with(|m| m.toast("x", "Снимок не сохранился", Some(false))) }
    }
}

pub fn start(kind: &'static str, sh: Shared) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        unsafe { let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED); }
        // дать острову свернуться, чтобы не попал в кадр
        std::thread::sleep(Duration::from_millis(260));
        go(kind, &sh);
        BUSY.store(false, Ordering::SeqCst);
    });
}
fn go(kind: &str, sh: &Shared) {
    #[cfg(feature = "frames")]
    log(&format!("снимок {kind}"));
    if kind == "full" {
        let q = under_cursor();
        if let Some(g) = Grab::new(q.left, q.top, q.right - q.left, q.bottom - q.top) {
            g.take();
            save(sh, g.img(RECT { left: 0, top: 0, right: g.w, bottom: g.h }));
        }
        return;
    }
    let Some(s) = select(kind == "pick") else { return };
    let q = norm(&s);
    match kind {
        "pick" => {
            let c = at(&s);
            let t = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
            clipboard::set_text(&t);
            sh.with(|m| m.toast("pipette", format!("{t} скопирован"), Some(true)));
        }
        "area" => save(sh, s.g.img(q)),
        "qr" => {
            let im = image::imageops::grayscale(&s.g.img(q));
            let t = qr(im);
            sh.with(|m| match &t {
                Some(_) => m.toast("qr", "QR прочитан и скопирован", Some(true)),
                None => m.toast("qr", "QR-код не нашёлся", Some(false)),
            });
            if let Some(t) = t { clipboard::set_text(&t); }
        }
        "ocr" => {
            let r = ocr(&s.g.img(q));
            if let Err(e) = &r { log(&format!("Текст с экрана: {e}")) }
            let t = r.unwrap_or_default();
            if !t.is_empty() { clipboard::set_text(&t); }
            sh.with(|m| if t.is_empty() { m.toast("ocr", "Текст не распознан", Some(false)) } else { m.toast("ocr", "Текст с экрана скопирован", Some(true)) });
        }
        "gif" => {
            let (x, y) = (s.g.x + q.left, s.g.y + q.top);
            drop(s);
            let p = file("gif");
            STOP.store(false, Ordering::SeqCst);
            sh.with(|m| m.rec = Some((m.now, true)));
            let r = gif(&p, x, y, q.right - q.left, q.bottom - q.top);
            sh.with(|m| {
                m.rec = None;
                match &r { Ok(_) => m.toast("gif", "GIF сохранён", Some(true)), Err(_) => m.toast("x", "GIF не получился", Some(false)) }
            });
            if let Err(e) = r { log(&format!("GIF: {e}")) }
        }
        _ => {}
    }
}
pub fn qr(im: image::GrayImage) -> Option<String> {
    let mut im = im;
    // мелкий код увеличиваем, светлый на тёмном переворачиваем
    if im.width().max(im.height()) < 500 {
        im = image::imageops::resize(&im, im.width() * 3, im.height() * 3, image::imageops::FilterType::Triangle);
    }
    for _ in 0..2 {
        let (w, h) = (im.width() as usize, im.height() as usize);
        let mut p = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| im.get_pixel(x as u32, y as u32).0[0]);
        if let Some(t) = p.detect_grids().iter().find_map(|g| g.decode().ok()) {
            return Some(t.1);
        }
        image::imageops::invert(&mut im);
    }
    None
}
fn ocr(im: &image::RgbImage) -> windows::core::Result<String> {
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::*;
    use windows::Media::Ocr::OcrEngine;
    let big = im.width().max(im.height());
    let k = if big < 1200 { 2 } else { 1 };
    let im = image::imageops::resize(im, im.width() * k, im.height() * k, image::imageops::FilterType::CatmullRom);
    let mut b = Vec::with_capacity((im.width() * im.height() * 4) as usize);
    im.pixels().for_each(|p| b.extend([p.0[2], p.0[1], p.0[0], 255]));
    let wr = windows::Storage::Streams::DataWriter::new()?;
    wr.WriteBytes(&b)?;
    let sb = SoftwareBitmap::CreateCopyFromBuffer(&wr.DetachBuffer()?, BitmapPixelFormat::Bgra8, im.width() as i32, im.height() as i32)?;
    let read = |e: OcrEngine| -> windows::core::Result<String> {
        let r = e.RecognizeAsync(&sb)?.join()?;
        Ok(r.Lines()?.into_iter().filter_map(|l| l.Text().ok()).map(|s| s.to_string()).collect::<Vec<_>>().join("\r\n"))
    };
    let lang = |s: &str| Language::CreateLanguage(&HSTRING::from(s)).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)).and_then(read).ok();
    // русский движок путает латиницу, английский не знает кириллицы: берём того, кто уверен
    let ru = lang("ru");
    if let Some(t) = &ru {
        let own = t.chars().filter(|c| "бгджзилпфцчшщъыьэюяБГДЖЗИЛПФЦЧШЩЪЫЬЭЮЯ".contains(*c)).count();
        let all = t.chars().filter(|c| c.is_alphabetic()).count();
        if own * 6 > all {
            return Ok(t.clone());
        }
    }
    if let Some(t) = lang("en-US").filter(|t| !t.is_empty()) {
        return Ok(t);
    }
    match ru { Some(t) if !t.is_empty() => Ok(t), _ => read(OcrEngine::TryCreateFromUserProfileLanguages()?) }
}
fn gif(p: &std::path::Path, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
    use image::codecs::gif::*;
    let g = Grab::new(x, y, w, h).ok_or("нет памяти")?;
    let z = (720.0 / w.max(h) as f32).min(1.0);
    let (tw, th) = (((w as f32 * z) as u32).max(1), ((h as f32 * z) as u32).max(1));
    let mut e = GifEncoder::new_with_speed(std::io::BufWriter::new(std::fs::File::create(p).map_err(|e| e.to_string())?), 25);
    e.set_repeat(Repeat::Infinite).map_err(|e| e.to_string())?;
    let t0 = Instant::now();
    let mut last = Instant::now();
    let mut prev: Option<image::RgbaImage> = None;
    while !STOP.load(Ordering::SeqCst) && t0.elapsed().as_secs() < 30 {
        g.take();
        let im = g.img(RECT { left: 0, top: 0, right: w, bottom: h });
        let im = if z < 1.0 { image::imageops::thumbnail(&im, tw, th) } else { im };
        let im = image::DynamicImage::ImageRgb8(im).into_rgba8();
        let el = last.elapsed();
        if let Some(f) = prev.replace(im) {
            last = Instant::now();
            e.encode_frame(image::Frame::from_parts(f, 0, 0, image::Delay::from_saturating_duration(el))).map_err(|e| e.to_string())?;
        }
        std::thread::sleep(Duration::from_millis(83).saturating_sub(last.elapsed()));
    }
    if let Some(f) = prev {
        e.encode_frame(image::Frame::from_parts(f, 0, 0, image::Delay::from_numer_denom_ms(100, 1))).map_err(|e| e.to_string())?;
    }
    Ok(())
}
