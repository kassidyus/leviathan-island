//! Запись экрана и повтор последних секунд.
//! Картинку берёт видеокарта (Desktop Duplication), сжимает её же кодировщик. Если так нельзя, снимаем обычным способом, до 30 кадров.
use super::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize};
use std::thread::JoinHandle;
use windows::core::{Interface, Result as Win, HSTRING};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Media::MediaFoundation::*;

static WANT: AtomicBool = AtomicBool::new(false);
static SAVE: AtomicBool = AtomicBool::new(false);
static REPLAY: AtomicU32 = AtomicU32::new(0);
static ALIVE: AtomicBool = AtomicBool::new(false);
/// Растёт, когда в настройках сменили качество: повтор надо начать заново.
static GEN: AtomicU32 = AtomicU32::new(0);
static PENDING: AtomicUsize = AtomicUsize::new(0);
/// Повтор хранится кусками по столько секунд.
const PIECE: i64 = 15;
const SEC: i64 = 10_000_000;

pub fn start(sh: Shared) {
    if !WANT.swap(true, Ordering::SeqCst) {
        kick(sh);
    }
}
pub fn stop() {
    WANT.store(false, Ordering::SeqCst);
}
pub fn replay(sh: Shared, secs: u32) {
    REPLAY.store(secs, Ordering::SeqCst);
    if secs > 0 {
        kick(sh);
    }
}
pub fn changed() {
    GEN.fetch_add(1, Ordering::SeqCst);
}
pub fn save(sh: Shared) {
    if REPLAY.load(Ordering::SeqCst) == 0 {
        return sh.with(|m| m.toast("rec", "Повтор выключен, включи его на главной", None));
    }
    SAVE.store(true, Ordering::SeqCst);
}
/// Перед выходом дописываем файлы, иначе запись пропадёт.
pub fn shutdown() {
    stop();
    REPLAY.store(0, Ordering::SeqCst);
    let t = Instant::now();
    while (ALIVE.load(Ordering::SeqCst) || PENDING.load(Ordering::SeqCst) > 0) && t.elapsed().as_secs() < 10 {
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn kick(sh: Shared) {
    if ALIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        mta();
        if let Err(e) = engine(&sh) {
            log(&format!("Запись экрана: {e}"));
            WANT.store(false, Ordering::SeqCst);
            REPLAY.store(0, Ordering::SeqCst);
            sh.with(|m| { m.rec = None; m.toast("x", "Запись экрана не запустилась", Some(false)); });
        }
        ALIVE.store(false, Ordering::SeqCst);
        // попросили снова, пока закрывались
        if WANT.load(Ordering::SeqCst) || REPLAY.load(Ordering::SeqCst) > 0 {
            kick(sh);
        }
    });
}
fn mta() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
    }
}

// ---------- захват ----------
/// Уменьшение кадра силами видеокарты.
struct Scaler {
    vd: ID3D11VideoDevice,
    vc: ID3D11VideoContext,
    en: ID3D11VideoProcessorEnumerator,
    vp: ID3D11VideoProcessor,
    from: ID3D11VideoProcessorInputView,
}
impl Scaler {
    fn new(dev: &ID3D11Device, ctx: &ID3D11DeviceContext, src: &ID3D11Texture2D, a: (u32, u32), b: (u32, u32), fps: u32) -> Win<Scaler> {
        unsafe {
            let (vd, vc): (ID3D11VideoDevice, ID3D11VideoContext) = (dev.cast()?, ctx.cast()?);
            let r = DXGI_RATIONAL { Numerator: fps, Denominator: 1 };
            let d = D3D11_VIDEO_PROCESSOR_CONTENT_DESC { InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, InputFrameRate: r, InputWidth: a.0, InputHeight: a.1, OutputFrameRate: r, OutputWidth: b.0, OutputHeight: b.1, Usage: D3D11_VIDEO_USAGE_OPTIMAL_QUALITY };
            let en = vd.CreateVideoProcessorEnumerator(&d)?;
            let vp = vd.CreateVideoProcessor(&en, 0)?;
            let iv = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { FourCC: 0, ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() };
            let mut from = None;
            vd.CreateVideoProcessorInputView(src, &en, &iv, Some(&mut from))?;
            // цвета и там и там обычные для монитора, без пересчёта диапазона
            vc.VideoProcessorSetStreamAutoProcessingMode(&vp, 0, false);
            Ok(Scaler { vd, vc, en, vp, from: from.unwrap() })
        }
    }
    fn blit(&self, to: &ID3D11Texture2D, slice: u32) -> Win<()> {
        unsafe {
            let ov = if slice == 0 {
                D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() }
            } else {
                D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2DARRAY, Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2DArray: D3D11_TEX2D_ARRAY_VPOV { MipSlice: 0, FirstArraySlice: slice, ArraySize: 1 } } }
            };
            let mut o = None;
            self.vd.CreateVideoProcessorOutputView(to, &self.en, &ov, Some(&mut o))?;
            let mut st = [D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: std::mem::ManuallyDrop::new(Some(self.from.clone())), ..Default::default() }];
            let r = self.vc.VideoProcessorBlt(&self.vp, &o.unwrap(), 0, &st);
            std::mem::ManuallyDrop::drop(&mut st[0].pInputSurface);
            r
        }
    }
}
struct Gpu {
    to: (u32, u32),
    fps: u32,
    sc: Option<Scaler>,
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    out: IDXGIOutput1,
    dup: Option<IDXGIOutputDuplication>,
    man: IMFDXGIDeviceManager,
    last: ID3D11Texture2D,
    frame: ID3D11Texture2D,
    have: bool,
    retry: Instant,
    q: RECT,
    size: (u32, u32),
}
impl Gpu {
    fn new(q: RECT, res: u32, fps: u32) -> Win<Gpu> {
        unsafe {
            let fac: IDXGIFactory1 = CreateDXGIFactory1()?;
            let (mut i, mut found) = (0, None);
            while let Ok(a) = fac.EnumAdapters1(i) {
                let mut j = 0;
                while let Ok(o) = a.EnumOutputs(j) {
                    let d = o.GetDesc()?;
                    if d.DesktopCoordinates == q && (d.Rotation == DXGI_MODE_ROTATION_IDENTITY || d.Rotation == DXGI_MODE_ROTATION_UNSPECIFIED) {
                        found = Some((a.clone(), o));
                    }
                    j += 1;
                }
                i += 1;
            }
            let (a, o) = found.ok_or_else(|| { log("Монитор не найден среди выходов видеокарты или повёрнут"); windows::core::Error::from(E_FAIL) })?;
            let (mut dev, mut ctx) = (None, None);
            D3D11CreateDevice(&a, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
            let (dev, ctx) = (dev.unwrap(), ctx.unwrap());
            let _ = dev.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
            let (mut tok, mut man) = (0, None);
            MFCreateDXGIDeviceManager(&mut tok, &mut man)?;
            let man = man.unwrap();
            man.ResetDevice(&dev, tok)?;
            let out: IDXGIOutput1 = o.cast()?;
            let dup = out.DuplicateOutput(&dev)?;
            let size = ((q.right - q.left) as u32, (q.bottom - q.top) as u32);
            let tex = |gdi: bool| -> Win<ID3D11Texture2D> {
                let d = D3D11_TEXTURE2D_DESC { Width: size.0, Height: size.1, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, CPUAccessFlags: 0, MiscFlags: if gdi { D3D11_RESOURCE_MISC_GDI_COMPATIBLE.0 as u32 } else { 0 } };
                let mut t = None;
                dev.CreateTexture2D(&d, None, Some(&mut t))?;
                Ok(t.unwrap())
            };
            let (last, frame) = (tex(false)?, tex(true)?);
            let to = rec_size(size.0, size.1, res);
            let sc = if to == (size.0 & !1, size.1 & !1) { None } else { Some(Scaler::new(&dev, &ctx, &frame, size, to, fps)?) };
            Ok(Gpu { to, fps, sc, last, frame, dev, ctx, out, dup: Some(dup), man, have: false, retry: Instant::now(), q, size })
        }
    }
    /// Свежий кадр в self.frame. Экран не менялся — остаётся прошлый.
    fn grab(&mut self) {
        unsafe {
            if self.dup.is_none() && self.retry.elapsed().as_millis() > 300 {
                // игра переключила режим экрана: подключаемся заново
                self.retry = Instant::now();
                self.dup = self.out.DuplicateOutput(&self.dev).ok();
            }
            if let Some(d) = &self.dup {
                let (mut i, mut r) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
                match d.AcquireNextFrame(if self.have { 0 } else { 100 }, &mut i, &mut r) {
                    Ok(_) => {
                        if i.LastPresentTime != 0 || !self.have {
                            if let Some(t) = r.and_then(|r| r.cast::<ID3D11Texture2D>().ok()) {
                                let mut ds = D3D11_TEXTURE2D_DESC::default();
                                t.GetDesc(&mut ds);
                                if (ds.Width, ds.Height) == self.size && ds.Format == DXGI_FORMAT_B8G8R8A8_UNORM {
                                    self.ctx.CopyResource(&self.last, &t);
                                    self.have = true;
                                }
                            }
                        }
                        let _ = d.ReleaseFrame();
                    }
                    Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {}
                    Err(_) => {
                        self.dup = None;
                        self.retry = Instant::now();
                    }
                }
            }
            self.ctx.CopyResource(&self.frame, &self.last);
            // курсор Windows отдаёт отдельно от картинки, дорисовываем
            if let Ok(s) = self.frame.cast::<IDXGISurface1>() {
                if let Ok(dc) = s.GetDC(false) {
                    cursor(dc, self.q.left, self.q.top);
                    let _ = s.ReleaseDC(None);
                }
            }
        }
    }
}
fn cursor(dc: HDC, x: i32, y: i32) {
    unsafe {
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut c).is_err() || c.flags != CURSOR_SHOWING {
            return;
        }
        let mut i = ICONINFO::default();
        if GetIconInfo(HICON(c.hCursor.0), &mut i).is_ok() {
            let _ = DrawIconEx(dc, c.ptScreenPos.x - x - i.xHotspot as i32, c.ptScreenPos.y - y - i.yHotspot as i32, HICON(c.hCursor.0), 0, 0, 0, None, DI_NORMAL);
            let _ = DeleteObject(i.hbmMask.into());
            let _ = DeleteObject(i.hbmColor.into());
        }
    }
}
enum Cap {
    Gpu(Gpu),
    /// экран, уменьшенная копия, кадров в секунду
    Plain(shot::Grab, Option<shot::Grab>, u32),
}
impl Cap {
    fn fps(&self) -> u32 {
        match self { Cap::Gpu(g) => g.fps, Cap::Plain(_, _, f) => *f }
    }
    fn size(&self) -> (u32, u32) {
        match self {
            Cap::Gpu(g) => g.to,
            Cap::Plain(g, s, _) => { let g = s.as_ref().unwrap_or(g); (g.w as u32 & !1, g.h as u32 & !1) }
        }
    }
    fn man(&self) -> Option<IMFDXGIDeviceManager> {
        if let Cap::Gpu(g) = self { Some(g.man.clone()) } else { None }
    }
    fn grab(&mut self) {
        match self {
            Cap::Gpu(g) => g.grab(),
            Cap::Plain(g, s, _) => {
                g.take();
                cursor(g.dc, g.x, g.y);
                unsafe {
                    if let Some(s) = s {
                        SetStretchBltMode(s.dc, HALFTONE);
                        let _ = StretchBlt(s.dc, 0, 0, s.w, s.h, Some(g.dc), 0, 0, g.w, g.h, SRCCOPY);
                    }
                    let _ = GdiFlush();
                }
            }
        }
    }
}

// ---------- файл ----------
struct Out {
    wr: IMFSinkWriter,
    v: u32,
    a: Option<u32>,
    alloc: Option<IMFVideoSampleAllocatorEx>,
    base: i64,
    size: (u32, u32),
    fps: u32,
    path: PathBuf,
}
/// Все объекты живут в общем многопоточном режиме COM, их можно передавать между потоками.
struct Pass<T>(T);
unsafe impl<T> Send for Pass<T> {}
impl<T> Pass<T> {
    fn get(self) -> T {
        self.0
    }
}
fn pack(a: u32, b: u32) -> u64 {
    (a as u64) << 32 | b as u64
}
fn at(frames: usize) -> i64 {
    (frames as u128 * SEC as u128 / loopback::RATE as u128) as i64
}
impl Out {
    fn new(path: &Path, man: Option<&IMFDXGIDeviceManager>, size: (u32, u32), fps: u32, rate: u32, sound: bool) -> Win<Out> {
        unsafe {
            let mut at = None;
            MFCreateAttributes(&mut at, 4)?;
            let at = at.unwrap();
            at.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            at.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            if let Some(m) = man {
                at.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, m)?;
            }
            let wr = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, &at)?;
            let vt = |sub: &windows::core::GUID| -> Win<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, pack(size.0, size.1))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, pack(fps, 1))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pack(1, 1))?;
                Ok(t)
            };
            let o = vt(&MFVideoFormat_H264)?;
            o.SetUINT32(&MF_MT_AVG_BITRATE, rate)?;
            o.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            let v = wr.AddStream(&o)?;
            let i = vt(if man.is_some() { &MFVideoFormat_ARGB32 } else { &MFVideoFormat_RGB32 })?;
            if man.is_none() {
                i.SetUINT32(&MF_MT_DEFAULT_STRIDE, size.0 * 4)?;
            }
            wr.SetInputMediaType(v, &i, None)?;
            let alloc = match man {
                None => None,
                Some(m) => {
                    let mut p = std::ptr::null_mut();
                    MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut p)?;
                    let al = IMFVideoSampleAllocatorEx::from_raw(p);
                    al.SetDirectXManager(m)?;
                    let mut x = None;
                    MFCreateAttributes(&mut x, 2)?;
                    let x = x.unwrap();
                    x.SetUINT32(&MF_SA_D3D11_BINDFLAGS, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32)?;
                    x.SetUINT32(&MF_SA_D3D11_USAGE, D3D11_USAGE_DEFAULT.0 as u32)?;
                    al.InitializeSampleAllocatorEx(4, 16, &x, &i)?;
                    Some(al)
                }
            };
            let a = if sound {
                let snd = |aac: bool| -> Win<IMFMediaType> {
                    let t = MFCreateMediaType()?;
                    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                    t.SetGUID(&MF_MT_SUBTYPE, if aac { &MFAudioFormat_AAC } else { &MFAudioFormat_PCM })?;
                    t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, loopback::RATE as u32)?;
                    t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                    t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, if aac { 24000 } else { loopback::RATE as u32 * 4 })?;
                    if !aac {
                        t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                        t.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
                    }
                    Ok(t)
                };
                let a = wr.AddStream(&snd(true)?)?;
                wr.SetInputMediaType(a, &snd(false)?, None)?;
                Some(a)
            } else {
                None
            };
            wr.BeginWriting()?;
            Ok(Out { wr, v, a, alloc, base: 0, size, fps, path: path.into() })
        }
    }
    fn video(&self, cap: &Cap, t: i64) -> Win<()> {
        unsafe {
            let sm = match (cap, &self.alloc) {
                (Cap::Gpu(g), Some(al)) => {
                    // кодировщик не успевает — пропускаем кадр, игра важнее
                    let Ok(sm) = al.AllocateSample() else { return Ok(()) };
                    let b = sm.GetBufferByIndex(0)?;
                    let d: IMFDXGIBuffer = b.cast()?;
                    let mut p = std::ptr::null_mut();
                    d.GetResource(&ID3D11Texture2D::IID, &mut p)?;
                    let tex = ID3D11Texture2D::from_raw(p);
                    let bx = D3D11_BOX { left: 0, top: 0, front: 0, right: self.size.0, bottom: self.size.1, back: 1 };
                    match &g.sc {
                        Some(sc) => sc.blit(&tex, d.GetSubresourceIndex()?)?,
                        None => g.ctx.CopySubresourceRegion(&tex, d.GetSubresourceIndex()?, 0, 0, 0, &g.frame, 0, Some(&bx)),
                    }
                    b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
                    sm
                }
                (Cap::Plain(g, s, _), None) => {
                    let g = s.as_ref().unwrap_or(g);
                    let (row, st) = (self.size.0 as usize * 4, g.w as usize * 4);
                    let mut v = Vec::with_capacity(row * self.size.1 as usize);
                    g.data().chunks_exact(st).take(self.size.1 as usize).for_each(|r| v.extend_from_slice(&r[..row]));
                    sample(&v)?
                }
                _ => return Err(E_UNEXPECTED.into()),
            };
            sm.SetSampleTime(t - self.base)?;
            sm.SetSampleDuration(SEC / self.fps as i64)?;
            self.wr.WriteSample(self.v, &sm)
        }
    }
    fn audio(&self, pcm: &[i16], from: usize, to: usize) -> Win<()> {
        let Some(a) = self.a else { return Ok(()) };
        unsafe {
            let sm = sample(std::slice::from_raw_parts(pcm.as_ptr() as *const u8, pcm.len() * 2))?;
            sm.SetSampleTime(at(from) - self.base)?;
            sm.SetSampleDuration(at(to) - at(from))?;
            self.wr.WriteSample(a, &sm)
        }
    }
    /// Дописать файл. Делается в стороне: это может занять секунду.
    fn finish(self) -> JoinHandle<bool> {
        PENDING.fetch_add(1, Ordering::SeqCst);
        let p = Pass(self);
        std::thread::spawn(move || {
            mta();
            let o = p.get();
            let r = unsafe { o.wr.Finalize() };
            if let Err(e) = &r {
                log(&format!("Файл записи не дописан: {e}"));
            }
            let path = o.path.clone();
            drop(o);
            PENDING.fetch_sub(1, Ordering::SeqCst);
            r.is_ok() && std::fs::metadata(&path).is_ok_and(|m| m.len() > 5000)
        })
    }
}
fn sample(b: &[u8]) -> Win<IMFSample> {
    unsafe {
        let m = MFCreateMemoryBuffer(b.len() as u32)?;
        let mut d = std::ptr::null_mut();
        m.Lock(&mut d, None, None)?;
        std::ptr::copy_nonoverlapping(b.as_ptr(), d, b.len());
        m.Unlock()?;
        m.SetCurrentLength(b.len() as u32)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&m)?;
        Ok(s)
    }
}

// ---------- повтор ----------
struct Piece {
    path: PathBuf,
    dur: i64,
    done: JoinHandle<bool>,
}
/// Сколько последних кусков нужно, чтобы набрать want.
pub fn tail(durs: &[i64], want: i64) -> usize {
    let mut s = 0;
    durs.iter().rev().take_while(|d| { let go = s < want; s += **d; go }).count()
}
/// Склейка кусков без пережатия.
fn glue(parts: &[(PathBuf, i64)], to: &Path) -> Win<()> {
    unsafe {
        let mut at = None;
        MFCreateAttributes(&mut at, 1)?;
        let at = at.unwrap();
        at.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
        let wr = MFCreateSinkWriterFromURL(&HSTRING::from(to.as_os_str()), None, &at)?;
        let mut map: Vec<(windows::core::GUID, u32)> = vec![];
        let mut base = 0;
        for (n, (p, dur)) in parts.iter().enumerate() {
            let rd = MFCreateSourceReaderFromURL(&HSTRING::from(p.as_os_str()), None)?;
            let mut kinds = vec![];
            while let Ok(t) = rd.GetNativeMediaType(kinds.len() as u32, 0) {
                let k = t.GetMajorType()?;
                rd.SetStreamSelection(kinds.len() as u32, true)?;
                rd.SetCurrentMediaType(kinds.len() as u32, None, &t)?;
                if n == 0 {
                    let s = wr.AddStream(&t)?;
                    wr.SetInputMediaType(s, &t, None)?;
                    map.push((k, s));
                }
                kinds.push(k);
            }
            if n == 0 {
                wr.BeginWriting()?;
            }
            let mut left = kinds.len();
            while left > 0 {
                let (mut i, mut fl, mut ts, mut sm) = (0u32, 0u32, 0i64, None);
                rd.ReadSample(MF_SOURCE_READER_ANY_STREAM.0 as u32, 0, Some(&mut i), Some(&mut fl), Some(&mut ts), Some(&mut sm))?;
                if fl & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                    return Err(E_FAIL.into());
                }
                if let (Some(sm), Some(k)) = (sm, kinds.get(i as usize)) {
                    if let Some(m) = map.iter().find(|m| m.0 == *k) {
                        sm.SetSampleTime(ts.max(0) + base)?;
                        // порядок сжатия у кадров свой; без сдвига файл выбрасывает «опоздавшие»
                        if let Ok(d) = sm.GetUINT64(&MFSampleExtension_DecodeTimestamp) {
                            sm.SetUINT64(&MFSampleExtension_DecodeTimestamp, (d as i64 + base) as u64)?;
                        }
                        wr.WriteSample(m.1, &sm)?;
                    }
                }
                if fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    left -= 1;
                }
            }
            base += dur;
        }
        wr.Finalize()
    }
}
fn drop_pieces(v: Vec<Piece>) {
    std::thread::spawn(move || {
        for p in v {
            let _ = p.done.join();
            let _ = std::fs::remove_file(p.path);
        }
    });
}

fn engine(sh: &Shared) -> Win<()> {
    let dir = data_dir().join("replay");
    let _ = std::fs::create_dir_all(&dir);
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if f.file_name().to_string_lossy().starts_with("piece-") {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let gen = GEN.load(Ordering::SeqCst);
    let (fps, res, qual) = sh.with(|m| (m.cfg.fps.clamp(15, 120), m.cfg.res, m.cfg.qual));
    let q = if REPLAY.load(Ordering::SeqCst) > 0 { shot::primary() } else { shot::under_cursor() };
    let plain = || -> Win<Cap> {
        let no = || windows::core::Error::from(E_OUTOFMEMORY);
        let (w, h) = (q.right - q.left, q.bottom - q.top);
        let to = rec_size(w as u32, h as u32, res);
        let small = if (to.1 as i32) < h - 1 { Some(shot::Grab::new(0, 0, to.0 as i32, to.1 as i32).ok_or_else(no)?) } else { None };
        // процессору больше 30 кадров тяжело
        Ok(Cap::Plain(shot::Grab::new(q.left, q.top, w, h).ok_or_else(no)?, small, fps.min(30)))
    };
    let rate = |c: &Cap| bitrate(c.size(), c.fps(), qual);
    let mut cap = match Gpu::new(q, res, fps) {
        Ok(g) => Cap::Gpu(g),
        Err(e) => {
            log(&format!("Захват с видеокарты недоступен: {e}"));
            plain()?
        }
    };
    let mic = sh.with(|m| m.cfg.mic);
    let mix = loopback::Mixer::start(mic);
    if mix.ok.iter().any(|o| !o) {
        sh.with(|m| m.toast("mute", if mix.ok[0] { "Микрофон не пишется" } else { "Звук не пишется" }, Some(false)));
    }
    let mut sound = true;
    let t0 = Instant::now();
    let now = || t0.elapsed().as_nanos() as i64 / 100;
    let (mut heard, mut n, mut num) = (0usize, 0u64, 0u32);
    let mut rec: Option<Out> = None;
    let mut seg: Option<Out> = None;
    let mut next: Option<JoinHandle<Win<Pass<Out>>>> = None;
    let mut old: Vec<Piece> = vec![];
    let mut piece = || { num += 1; dir.join(format!("piece-{num}.mp4")) };
    loop {
        let (want, rep) = (WANT.load(Ordering::SeqCst), REPLAY.load(Ordering::SeqCst));
        // сменили качество: доводим запись до конца и начинаем заново с новым
        if !want && rec.is_none() && (rep == 0 || gen != GEN.load(Ordering::SeqCst)) {
            break;
        }
        // повтор живёт только на видеокарте: обычный захват без конца грузил бы процессор
        if rep > 0 && !matches!(cap, Cap::Gpu(_)) {
            REPLAY.store(0, Ordering::SeqCst);
            sh.with(|m| { m.cfg.replay = 0; m.toast("rec", "Повтору нужна видеокарта, тут не вышло", Some(false)) });
            drop_pieces(std::mem::take(&mut old));
            seg = None;
            continue;
        }
        if want && rec.is_none() {
            // у каждой попытки свой файл: неудавшийся Windows отпускает не сразу
            let first = shot::file("mp4");
            let name = |n: u32| first.with_file_name(format!("{} ({n}).mp4", first.file_stem().unwrap_or_default().to_string_lossy()));
            let mut tried = vec![first.clone()];
            let mut r = Out::new(&first, cap.man().as_ref(), cap.size(), cap.fps(), rate(&cap), sound);
            if let (Err(e), true) = (&r, matches!(cap, Cap::Gpu(_))) {
                log(&format!("Кодировщик видеокарты не взял запись: {e}"));
                if let Some(s) = seg.take() { old.push(Piece { path: s.path.clone(), dur: 0, done: s.finish() }) }
                cap = plain()?;
                tried.push(name(2));
                r = Out::new(&name(2), None, cap.size(), cap.fps(), rate(&cap), sound);
            }
            if let (Err(e), true) = (&r, sound) {
                log(&format!("Запись со звуком не вышла, пробую без него: {e}"));
                sound = false;
                tried.push(name(3));
                r = Out::new(&name(3), cap.man().as_ref(), cap.size(), cap.fps(), rate(&cap), false);
                sh.with(|m| m.toast("mute", "Запись пойдёт без звука", Some(false)));
            }
            let good = r.as_ref().ok().map(|o| o.path.clone());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(2));
                tried.iter().filter(|p| Some(*p) != good.as_ref()).for_each(|p| { let _ = std::fs::remove_file(p); });
            });
            let mut o = r?;
            o.base = at(heard);
            log(&format!("Запись: {}×{}, {} кадров, {}", o.size.0, o.size.1, o.fps, if o.alloc.is_some() { "видеокарта" } else { "обычный захват" }));
            rec = Some(o);
            sh.with(|m| m.rec = Some((m.now, false)));
        }
        if !want {
            if let Some(o) = rec.take() {
                let (h, sh2) = (o.finish(), sh.clone());
                sh.with(|m| m.rec = None);
                PENDING.fetch_add(1, Ordering::SeqCst);
                std::thread::spawn(move || {
                    let ok = h.join().unwrap_or(false);
                    sh2.with(|m| m.toast("rec", if ok { "Запись сохранена" } else { "Запись не сохранилась" }, Some(ok)));
                    PENDING.fetch_sub(1, Ordering::SeqCst);
                });
            }
        }
        // куски повтора: следующий готовим заранее, чтобы на стыке не терялись кадры
        if rep > 0 {
            let make = |p: PathBuf| { let (m, s, f, b) = (Pass(cap.man()), cap.size(), cap.fps(), rate(&cap)); move || { mta(); let m = m; Out::new(&p, m.get().as_ref(), s, f, b, true).map(Pass) } };
            match &seg {
                None => match make(piece())() {
                    Ok(o) => { let mut o = o.get(); o.base = at(heard); seg = Some(o) }
                    Err(e) => {
                        log(&format!("Повтор не запустился: {e}"));
                        REPLAY.store(0, Ordering::SeqCst);
                        sh.with(|m| { m.cfg.replay = 0; m.toast("rec", "Повтор не запустился", Some(false)) });
                        continue;
                    }
                },
                Some(s) => {
                    let age = at(heard) - s.base;
                    let save = SAVE.load(Ordering::SeqCst);
                    if next.is_none() && (age > (PIECE - 4) * SEC || save) {
                        next = Some(std::thread::spawn(make(piece())));
                    }
                    if (age > PIECE * SEC || save) && next.as_ref().is_some_and(|h| h.is_finished()) {
                        match next.take().unwrap().join() {
                            Ok(Ok(o)) => {
                                let mut o = o.get();
                                o.base = at(heard);
                                let s = seg.replace(o).unwrap();
                                old.push(Piece { path: s.path.clone(), dur: age, done: s.finish() });
                                let keep = tail(&old.iter().map(|p| p.dur).collect::<Vec<_>>(), rep as i64 * SEC);
                                let cut = old.len() - keep;
                                drop_pieces(old.drain(..cut).collect());
                                if save {
                                    SAVE.store(false, Ordering::SeqCst);
                                    stitch(std::mem::take(&mut old), sh.clone());
                                }
                            }
                            _ => log("Следующий кусок повтора не создан, пробую ещё раз"),
                        }
                    }
                }
            }
        } else if seg.is_some() || !old.is_empty() {
            if let Some(s) = seg.take() { old.push(Piece { path: s.path.clone(), dur: 0, done: s.finish() }) }
            drop_pieces(std::mem::take(&mut old));
        }
        cap.grab();
        let t = now();
        let need = (t as u128 * loopback::RATE as u128 / SEC as u128) as usize;
        let pcm = if need > heard { mix.take(need - heard) } else { vec![] };
        let mut bad = None;
        for o in [&rec, &seg].into_iter().flatten() {
            let r = o.video(&cap, t).and_then(|_| if pcm.is_empty() { Ok(()) } else { o.audio(&pcm, heard, need) });
            bad = bad.or(r.err());
        }
        heard = need.max(heard);
        if let Some(e) = bad {
            // что успели записать, сохраняем
            if let Some(o) = rec.take() { let _ = o.finish().join(); }
            if let Some(s) = seg.take() { old.push(Piece { path: s.path.clone(), dur: 0, done: s.finish() }) }
            drop_pieces(old);
            return Err(e);
        }
        n += 1;
        let step = 1_000_000_000 / cap.fps() as u64;
        let (due, el) = (Duration::from_nanos(n * step), t0.elapsed());
        if due > el { std::thread::sleep(due - el) } else { n = el.as_nanos() as u64 / step }
    }
    if let Some(o) = rec.take() {
        let ok = o.finish().join().unwrap_or(false);
        sh.with(|m| { m.rec = None; m.toast("rec", if ok { "Запись сохранена" } else { "Запись не сохранилась" }, Some(ok)) });
    }
    if let Some(s) = seg.take() { old.push(Piece { path: s.path.clone(), dur: 0, done: s.finish() }) }
    if let Some(Ok(Ok(o))) = next.map(|h| h.join()) {
        let o = o.get();
        old.push(Piece { path: o.path.clone(), dur: 0, done: o.finish() });
    }
    drop_pieces(old);
    Ok(())
}
fn stitch(v: Vec<Piece>, sh: Shared) {
    PENDING.fetch_add(1, Ordering::SeqCst);
    std::thread::spawn(move || {
        mta();
        let parts: Vec<_> = v.into_iter().map(|p| (p.done.join().unwrap_or(false), p.path, p.dur)).collect();
        let good: Vec<_> = parts.iter().filter(|p| p.0).map(|p| (p.1.clone(), p.2)).collect();
        let to = shot::file("mp4");
        let to = to.with_file_name(format!("Повтор {}", to.file_name().unwrap_or_default().to_string_lossy()));
        let r = if good.is_empty() { Err(E_FAIL.into()) } else { glue(&good, &to) };
        if let Err(e) = &r {
            log(&format!("Повтор не склеился: {e}"));
            // не теряем момент: отдаём последний кусок как есть
            if let Some(p) = good.last() {
                let _ = std::fs::copy(&p.0, &to);
            }
        }
        parts.iter().for_each(|p| { let _ = std::fs::remove_file(&p.1); });
        let ok = std::fs::metadata(&to).is_ok_and(|m| m.len() > 5000);
        let sec = good.iter().map(|p| p.1).sum::<i64>() / SEC;
        sh.with(|m| if ok { m.toast("rec", if r.is_ok() { format!("Повтор сохранён, {}", mmss(sec as f64)) } else { "Сохранён только последний кусок".into() }, Some(true)) } else { m.toast("x", "Повтор не сохранился", Some(false)) });
        PENDING.fetch_sub(1, Ordering::SeqCst);
    });
}

#[cfg(feature = "frames")]
pub fn selftest() {
    log(&format!("warp: {} {}", warp::is_on("Status update: Connected"), warp::is_on("Status update: Disconnected. Reason: Manual")));
    log(&format!("размеры: {:?} {:?} {:?} {:?}; {} Мбит", rec_size(2560, 1440, 1080), rec_size(3440, 1440, 720), rec_size(1920, 1080, 1080), rec_size(1366, 768, 0), bitrate((2560, 1440), 60, 1) / 1_000_000));
    let s = |v: &[i64], w: i64| tail(v, w);
    log(&format!("куски повтора: {} {} {} {} (ждём 2 4 1 0)", s(&[15, 15, 15, 15], 30), s(&[15, 15, 15, 7], 40), s(&[3], 60), s(&[], 30)));
}

/// Проверка на живой Windows: запись, повтор и склейка целиком. Печатает журнал, файлы смотрит ffprobe.
#[cfg(feature = "frames")]
pub fn livetest(sh: Shared) {
    mta();
    let wait = |s: u64| std::thread::sleep(Duration::from_secs(s));
    start(sh.clone());
    wait(8);
    stop();
    wait(5);
    log(&format!("живая запись: {:?}", sh.with(|m| m.toast.as_ref().map(|t| t.text.clone()))));
    // повтор на видеокарте, если она тут есть
    replay(sh.clone(), 30);
    wait(50);
    let on = REPLAY.load(Ordering::SeqCst);
    if on > 0 {
        save(sh.clone());
        wait(12);
    }
    log(&format!("живой повтор: включён {on}, {:?}", sh.with(|m| m.toast.as_ref().map(|t| t.text.clone()))));
    shutdown();
    // склейка отдельно, на обычном захвате
    let q = shot::primary();
    let r = (|| -> Win<()> {
        let mut cap = Cap::Plain(shot::Grab::new(0, 0, q.right, q.bottom).unwrap(), None, 30);
        let mut parts = vec![];
        for i in 0..3 {
            let p = shot::folder().join(format!("part{i}.mp4"));
            let o = Out::new(&p, None, cap.size(), 30, 6_000_000, true)?;
            for n in 0..90usize {
                cap.grab();
                o.video(&cap, n as i64 * SEC / 30)?;
                let pcm: Vec<i16> = (0..3200).map(|k| (((n * 1600 + k / 2) as f32 * 0.05).sin() * 6000.0) as i16).collect();
                o.audio(&pcm, n * 1600, (n + 1) * 1600)?;
            }
            if !o.finish().join().unwrap_or(false) { log("кусок не дописан") }
            parts.push((p, 3 * SEC));
        }
        glue(&parts, &shot::folder().join("glued.mp4"))
    })();
    log(&format!("склейка: {r:?}"));
}
