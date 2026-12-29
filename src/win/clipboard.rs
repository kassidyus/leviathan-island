//! Буфер обмена.
use super::*;
use crate::model::Clip;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
const TEXT: u32 = 13;
const DIB: u32 = 8;

struct Open;
impl Open {
    fn new() -> Option<Open> {
        (0..12).find_map(|i| unsafe {
            if i > 0 { std::thread::sleep(Duration::from_millis(12)) }
            OpenClipboard(None).ok().map(|_| Open)
        })
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe { let _ = CloseClipboard(); }
    }
}
unsafe fn bytes(f: u32, max: usize) -> Option<Vec<u8>> {
    let g = HGLOBAL(GetClipboardData(f).ok()?.0);
    let n = GlobalSize(g);
    if n == 0 || n > max {
        return None;
    }
    let p = GlobalLock(g) as *const u8;
    if p.is_null() {
        return None;
    }
    let v = std::slice::from_raw_parts(p, n).to_vec();
    let _ = GlobalUnlock(g);
    Some(v)
}
fn put(items: &[(u32, &[u8])]) -> bool {
    let Some(_o) = Open::new() else { return false };
    unsafe {
        let _ = EmptyClipboard();
        items.iter().all(|(f, b)| {
            let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return false };
            let p = GlobalLock(g) as *mut u8;
            std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
            let _ = GlobalUnlock(g);
            SetClipboardData(*f, Some(HANDLE(g.0))).is_ok()
        })
    }
}
pub fn set_text(s: &str) -> bool {
    let b: Vec<u8> = s.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()).collect();
    put(&[(TEXT, &b)])
}
pub fn set_dib(b: &[u8]) -> bool {
    put(&[(DIB, b)])
}
pub fn set_image(im: &image::RgbImage) {
    let (w, h) = im.dimensions();
    let st = (w as usize * 3).div_ceil(4) * 4;
    let mut b = vec![0u8; 40 + st * h as usize];
    b[0] = 40;
    b[4..8].copy_from_slice(&w.to_le_bytes());
    b[8..12].copy_from_slice(&h.to_le_bytes());
    b[12] = 1;
    b[14] = 24;
    b[20..24].copy_from_slice(&((st * h as usize) as u32).to_le_bytes());
    for (y, row) in im.rows().enumerate() {
        let o = 40 + (h as usize - 1 - y) * st;
        for (x, p) in row.enumerate() {
            b[o + x * 3..o + x * 3 + 3].copy_from_slice(&[p.0[2], p.0[1], p.0[0]]);
        }
    }
    set_dib(&b);
}
pub fn text() -> Option<String> {
    let _o = Open::new()?;
    let b = unsafe { bytes(TEXT, 8 << 20)? };
    let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&v))
}
/// Новая запись истории. Менеджеры паролей помечают свои копии, их пропускаем.
pub fn read() -> Option<Clip> {
    unsafe {
        let f = |n: &str| RegisterClipboardFormatW(windows::core::PCWSTR(w(n).as_ptr()));
        if ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"].iter().any(|n| IsClipboardFormatAvailable(f(n)).is_ok()) {
            return None;
        }
        let hist = f("CanIncludeInClipboardHistory");
        if IsClipboardFormatAvailable(hist).is_ok() {
            let _o = Open::new()?;
            if bytes(hist, 64).is_some_and(|b| b.first() == Some(&0)) {
                return None;
            }
        }
        if IsClipboardFormatAvailable(TEXT).is_ok() {
            let t = text().filter(|t| !t.trim().is_empty() && t.len() < 400_000)?;
            return Some(Clip { text: t, img: None, dib: None, at: unix() });
        }
        if IsClipboardFormatAvailable(DIB).is_ok() {
            let b = { let _o = Open::new()?; bytes(DIB, 64 << 20)? };
            let d = image::codecs::bmp::BmpDecoder::new_without_file_header(std::io::Cursor::new(&b)).ok()?;
            let im = image::DynamicImage::from_decoder(d).ok()?;
            let name = format!("Картинка {}×{}", im.width(), im.height());
            return Some(Clip { text: name, img: pixmap(&im, 560).map(Arc::new), dib: Some(Arc::new(b)), at: unix() });
        }
    }
    None
}
