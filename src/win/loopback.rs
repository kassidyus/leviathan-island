//! Звук для записи экрана: всё, что играет компьютер, и при желании микрофон.
use super::*;
use std::collections::VecDeque;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

pub const RATE: usize = 48000;
/// Сколько звука копим, прежде чем начать отдавать (60 мс): без этого слышен треск.
const LEAD: usize = RATE * 2 * 60 / 1000;

#[derive(Default)]
struct Src {
    q: VecDeque<i16>,
    on: bool,
}
impl Src {
    fn push(&mut self, d: &[i16]) {
        self.q.extend(d);
        // часы звуковой карты спешат: лишнее выбрасываем, чтобы звук не отстал от картинки
        if self.q.len() > LEAD * 6 {
            let n = self.q.len() - LEAD * 2;
            self.q.drain(..n - n % 2);
        }
    }
    fn add(&mut self, out: &mut [i32]) {
        // тишина в системе не присылает ничего, это не ошибка
        if !self.on && self.q.len() < LEAD.max(out.len()) {
            return;
        }
        self.on = true;
        for o in out.iter_mut() {
            match self.q.pop_front() {
                Some(v) => *o += v as i32,
                None => {
                    self.on = false;
                    break;
                }
            }
        }
    }
}
pub struct Mixer {
    src: Vec<Arc<Mutex<Src>>>,
    stop: Arc<AtomicBool>,
    pub ok: Vec<bool>,
}
impl Mixer {
    pub fn start(mic: bool) -> Mixer {
        let stop = Arc::new(AtomicBool::new(false));
        let (mut src, mut ok) = (vec![], vec![]);
        for loopback in [true, false].into_iter().take(1 + mic as usize) {
            let s = Arc::new(Mutex::new(Src::default()));
            let (s2, st) = (s.clone(), stop.clone());
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                if let Err(e) = capture(loopback, &s2, &st, &tx) {
                    log(&format!("Звук записи ({}): {e}", if loopback { "система" } else { "микрофон" }));
                    let _ = tx.send(false);
                }
            });
            ok.push(rx.recv_timeout(Duration::from_secs(3)).unwrap_or(false));
            src.push(s);
        }
        Mixer { src, stop, ok }
    }
    /// frames — сколько стереокадров нужно. Чего нет, то тишина.
    pub fn take(&self, frames: usize) -> Vec<i16> {
        let mut m = vec![0i32; frames * 2];
        for s in &self.src {
            s.lock().unwrap().add(&mut m);
        }
        m.into_iter().map(|v| v.clamp(-32768, 32767) as i16).collect()
    }
}
impl Drop for Mixer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}
/// Выбранный микрофон; пусто — тот, что в Windows по умолчанию.
pub static MIC: Mutex<String> = Mutex::new(String::new());
pub unsafe fn mic(en: &IMMDeviceEnumerator) -> windows::core::Result<IMMDevice> {
    let id = MIC.lock().unwrap().clone();
    if !id.is_empty() {
        match en.GetDevice(windows::core::PCWSTR(w(&id).as_ptr())) {
            Ok(d) if d.GetState().is_ok_and(|s| s == DEVICE_STATE_ACTIVE) => return Ok(d),
            _ => log("Выбранный микрофон не подключён, беру обычный"),
        }
    }
    en.GetDefaultAudioEndpoint(eCapture, eConsole)
}
/// Микрофон для речи: 16 кГц, моно. f получает звук кусками, false — хватит.
pub fn listen(mut f: impl FnMut(&[i16]) -> bool) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let c: IAudioClient = mic(&en)?.Activate(CLSCTX_ALL, None)?;
        let wf = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 16000, nAvgBytesPerSec: 32000, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 5_000_000, 0, &wf, None)?;
        let r: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        loop {
            std::thread::sleep(Duration::from_millis(10));
            let mut got = vec![];
            while r.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
                r.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
                if fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    got.resize(got.len() + n as usize, 0);
                } else {
                    got.extend_from_slice(std::slice::from_raw_parts(p as *const i16, n as usize));
                }
                r.ReleaseBuffer(n)?;
            }
            if !f(&got) {
                break;
            }
        }
        c.Stop()
    }
}
fn capture(loopback: bool, out: &Mutex<Src>, stop: &AtomicBool, ready: &Sender<bool>) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let d = if loopback { en.GetDefaultAudioEndpoint(eRender, eConsole)? } else { mic(&en)? };
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        let fl = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if loopback { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, fl, 2_000_000, 0, &f, None)?;
        let r: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        let _ = ready.send(true);
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(8));
            while r.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
                r.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
                let len = n as usize * 2;
                if fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                    out.lock().unwrap().push(&vec![0; len]);
                } else {
                    out.lock().unwrap().push(std::slice::from_raw_parts(p as *const i16, len));
                }
                r.ReleaseBuffer(n)?;
            }
        }
        c.Stop()
    }
}

#[cfg(feature = "frames")]
pub fn selftest() {
    // источник шлёт по 10 мс, запись берёт по 33 мс; потом тишина и снова звук
    let m = Mixer { src: vec![Default::default(), Default::default()], stop: Default::default(), ok: vec![] };
    let (mut t, mut got, mut holes, mut loud) = (0usize, 0usize, 0, 0);
    let mut prev = 0i16;
    for ms in 0..6000 {
        if ms % 10 == 0 && !(2000..3000).contains(&ms) {
            m.src[0].lock().unwrap().push(&[1000; 960]);
            m.src[1].lock().unwrap().push(&[500; 960]);
        }
        if ms % 33 == 0 {
            let want = ms * RATE / 1000;
            let b = m.take(want - t);
            t = want;
            for v in b.chunks(2) {
                got += 1;
                if v[0] == 0 && prev != 0 { holes += 1 }
                if v[0] == 1500 { loud += 1 }
                prev = v[0];
            }
        }
    }
    log(&format!("смешивание: кадров {got}, со звуком {loud}, обрывов {holes} (ждём 1)"));
    let mut s = Src::default();
    s.push(&vec![1; RATE * 4]);
    log(&format!("лишнее отброшено: {}", s.q.len() <= LEAD * 6));
}
