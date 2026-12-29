//! Плеер: любой, который Windows видит в своей панели громкости.
use super::*;
use crate::model::*;
use std::sync::mpsc::Receiver;
use windows::Media::Control::*;
use windows::Storage::Streams::DataReader;

fn cover(p: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Arc<tiny_skia::Pixmap>> {
    let s = p.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let n = s.Size().ok()?.min(12 << 20) as u32;
    let r = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    r.LoadAsync(n).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    r.ReadBytes(&mut b).ok()?;
    pixmap(&image::load_from_memory(&b).ok()?, 420).map(Arc::new)
}
pub fn run(sh: Shared, rx: Receiver<Act>) {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
    }
    let man = loop {
        match GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|a| a.join()) {
            Ok(m) => break m,
            Err(e) => {
                log(&format!("Плеер пока недоступен: {e}"));
                std::thread::sleep(Duration::from_secs(60));
            }
        }
    };
    let mut last = (String::new(), String::new());
    let mut art = None;
    let mut tries = 0;
    loop {
        let act = rx.recv_timeout(Duration::from_millis(if sh.hidden() { 3000 } else { 700 })).ok();
        let Ok(s) = man.GetCurrentSession() else {
            if last.0.len() > 0 {
                last = Default::default();
                sh.with(|m| { m.media = None; m.lyrics.clear(); });
            }
            continue;
        };
        match act {
            Some(Act::Play) => { let _ = s.TryTogglePlayPauseAsync().and_then(|a| a.join()); }
            Some(Act::Next) => { let _ = s.TrySkipNextAsync().and_then(|a| a.join()); }
            Some(Act::Prev) => { let _ = s.TrySkipPreviousAsync().and_then(|a| a.join()); }
            Some(Act::Seek(p)) => {
                let mut p = p;
                while let Ok(Act::Seek(q)) = rx.try_recv() { p = q }
                let _ = s.TryChangePlaybackPositionAsync((p * 1e7) as i64).and_then(|a| a.join());
                std::thread::sleep(Duration::from_millis(250));
            }
            _ => {}
        }
        let r = (|| {
            let p = s.TryGetMediaPropertiesAsync()?.join()?;
            let t = s.GetTimelineProperties()?;
            let play = s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
            let sec = |x: windows::Foundation::TimeSpan| x.Duration as f64 / 1e7;
            let (st, dur) = (sec(t.StartTime()?), sec(t.EndTime()?));
            let mut pos = sec(t.Position()?) - st;
            let upd = t.LastUpdatedTime()?.UniversalTime as f64 / 1e7 - 11644473600.0;
            let age = unix() - upd;
            if play && age > 0.0 && age < 86400.0 {
                pos += age;
            }
            windows::core::Result::Ok((p, play, pos, dur - st))
        })();
        let Ok((p, playing, pos, dur)) = r else { continue };
        let (title, artist) = (p.Title().map(|s| s.to_string()).unwrap_or_default(), p.Artist().map(|s| s.to_string()).unwrap_or_default());
        if title.is_empty() {
            continue;
        }
        let key = (title.clone(), artist.clone());
        let new = key != last;
        if new {
            art = None;
            tries = 0;
        }
        // обложка у многих плееров приходит на секунду позже названия
        if art.is_none() && tries < 5 {
            tries += 1;
            art = cover(&p);
        }
        let app = s.SourceAppUserModelId().map(|s| app_name(&s.to_string())).unwrap_or_default();
        let lyr = sh.with(|m| {
            m.media = Some(Media { title: title.clone(), artist: artist.clone(), app, playing, pos, at: unix(), dur, cover: art.clone() });
            if new {
                m.lyrics.clear();
                m.lyr_state = if m.cfg.lyrics { "" } else { "Поиск слов выключен в настройках" };
            }
            new && m.cfg.lyrics
        });
        last = key.clone();
        if lyr {
            let sh = sh.clone();
            std::thread::spawn(move || {
                let l = net::lyrics(&title, &artist, dur);
                sh.with(|m| {
                    if m.media.as_ref().is_some_and(|x| (x.title.clone(), x.artist.clone()) == key) {
                        m.lyr_state = "Слов для этого трека не нашлось";
                        m.lyrics = l;
                    }
                });
            });
        }
    }
}
fn app_name(s: &str) -> String {
    let s = s.split('!').next().unwrap_or(s).split('_').next().unwrap_or(s);
    let s = s.trim_end_matches(".exe").rsplit(['\\', '.']).next().unwrap_or(s);
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
