//! Картинки с выдуманными данными: проверка вида без Windows.
use crate::{gfx::*, model::*, ui::*};
use std::sync::Arc;
pub fn model() -> Model {
    let mut m = Model { now: 1000.0, clock: "21:47".into(), date: "вт, 29".into(), monitors: 3, screen: (2560, 1440), pawn: true, ..Default::default() };
    m.cfg.city = "Осло".into();
    let mut c = tiny_skia::Pixmap::new(300, 300).unwrap();
    c.fill(tiny_skia::Color::from_rgba8(30, 62, 74, 255));
    let mut f = Fonts::new();
    let mut k = Canvas::new(300, 300, 1.0, &mut f);
    k.pm = c;
    k.fill(&poly(&[(0.0, 210.0), (90.0, 120.0), (160.0, 200.0), (220.0, 90.0), (300.0, 190.0), (300.0, 300.0), (0.0, 300.0)], true), [214, 120, 72], 1.0);
    k.fill(&poly(&[(0.0, 250.0), (140.0, 180.0), (300.0, 260.0), (300.0, 300.0), (0.0, 300.0)], true), [240, 214, 170], 1.0);
    let pm = k.pm.clone();
    m.media = Some(Media { title: "Северный ветер".into(), artist: "Маяк 47".into(), app: "Spotify".into(), playing: true, pos: 74.0, at: 1000.0, dur: 213.0, cover: Some(Arc::new(pm.clone())) });
    m.lyrics = ["Строка раз", "Вторая строка этой песни", "Третья строка чуть длиннее остальных строк", "Сейчас поют вот эту", "Дальше будет ещё одна", "", "Припев из двух слов", "И снова куплет", "Почти конец", "Совсем конец"].iter().enumerate().map(|(i, s)| (50.0 + i as f64 * 7.0, s.to_string())).collect();
    m.sound = Sound { vol: 0.42, mute: false, dev: "Sound BlasterX G6".into(), devs: vec![("a".into(), "Sound BlasterX G6".into()), ("b".into(), "Динамики монитора".into())], apps: vec![AppVol { pid: 1, name: "Spotify".into(), vol: 0.6, mute: false }, AppVol { pid: 2, name: "Discord".into(), vol: 0.9, mute: false }, AppVol { pid: 3, name: "game".into(), vol: 0.75, mute: false }, AppVol { pid: 4, name: "chrome".into(), vol: 0.3, mute: true }] };
    m.sys = Sys { cpu_name: "12th Gen Intel Core i5-12400F".into(), cpu: 37.0, cores: vec![44., 21., 62., 18., 91., 30., 25., 40., 12., 33., 28., 41.], temp: Some(61.0), hist: (0..60).map(|i| 34.0 + 14.0 * (i as f32 * 0.4).sin() + 9.0 * (i as f32 * 1.7).sin()).collect(), ghist: (0..60).map(|i| 58.0 + 20.0 * (i as f32 * 0.21).sin() + 5.0 * (i as f32 * 2.1).sin()).collect(), gpu: Some(Gpu { name: "NVIDIA GeForce RTX 5060".into(), load: 64.0, temp: Some(73.0), used: 5.1, total: 8.0, power: Some("118 Вт".into()), fan: Some("46%".into()) }), ram: (17.4, 32.0), procs: [("game", 24., 6200.), ("obs64", 5., 640.), ("chrome", 4., 1890.), ("Discord", 2., 410.), ("Spotify", 1., 290.), ("LEVIATHAN Island", 0., 31.)].iter().map(|p| (p.0.into(), p.1, p.2)).collect(), up: 200000 };
    let codes = [3, 61, 61, 3, 2, 0, 0, 45, 71, 73, 3, 2];
    m.weather = Some(Weather { t: -4.0, feels: -9.0, hum: 86.0, press: 1004.0, wind: 4.3, dir: 225.0, code: 3, day: false, rise: "08:02".into(), set: "15:47".into(), sunpos: 0.3, uv: 0.6, rain: 0.4, hours: (0..12).map(|i| Hour { h: if i == 0 { "Сейчас".into() } else { format!("{:02}", (21 + i) % 24) }, code: codes[i], day: i > 9, t: [-4., -5., -6., -6., -7., -8., -8., -7., -6., -5., -3., -2.][i], rain: [0, 35, 40, 20, 0, 0, 0, 0, 55, 60, 10, 0][i] }).collect(), days: (0..7).map(|i| Day { name: ["Сегодня", "ср", "чт", "пт", "сб", "вс", "пн"][i].into(), code: codes[i * 2 % 12], min: -8.0 + i as f64, max: -2.0 + i as f64, rain: 10 * i as i64 }).collect() });
    for (i, t) in ["cargo build --release", "https://github.com", "Созвон в 21:00, не забыть", "#FF8A3D", "Название следующего видео придумать"].iter().enumerate() {
        m.clips.push(Clip { text: t.to_string(), img: None, dib: None, at: 990.0 - i as f64 * 700.0 });
    }
    m.clips.insert(2, Clip { text: "Картинка 1920×1080".into(), img: Some(Arc::new(pm)), dib: None, at: 700.0 });
    m.cfg.pins.push("#FF8A3D".into());
    m.cfg.notes = vec!["Идеи для роликов\nОбзор настроек звука\nТоп 5 ошибок новичка\n\nПроверить звук перед стримом".into(), "Список покупок".into(), String::new()];
    m.has_ai = [true, false, true, false, false];
    m.cfg.replay = 180;
    m.model = true;
    m.has_deepl = true;
    m.said = Some("Привет! Скинь, пожалуйста, новый адрес, а то я уже стою у подъезда и не понимаю, куда идти.".into());
    m.trans = "Hi! Please send me the new address, I'm already standing at the entrance and don't know where to go.".into();
    m.ai = vec![(true, "Придумай название для ролика про сборку ПК".into()), (false, "Вот три варианта:\n1. Собрал ПК и не взорвал\n2. Компьютер мечты за вечер\n3. Осталась одна лишняя деталь".into())];
    m
}
pub fn shot(u: &mut Ui, m: &mut Model, f: &mut Fonts, s: f32, out: &str) {
    let g = u.goal(m, &|a, b, c| f.width(a, b, c));
    (u.w, u.h) = g;
    u.grow = if u.open { 1.0 } else { 0.0 };
    for i in 0..2 {
        let mut c = Canvas::new((g.0 * s) as u32, (g.1 * s) as u32, s, f);
        draw(&mut c, u, m);
        if i == 1 {
            c.pm.save_png(out).unwrap();
        }
    }
}
pub fn run(dir: &str) {
    let mut f = Fonts::new();
    let mut m = model();
    let mut u = Ui { open: true, ..Default::default() };
    m.countries = [("JP", 58), ("KR", 30), ("US", 3), ("AU", 1), ("NZ", 1), ("RO", 1), ("TH", 1), ("VN", 1)].iter().map(|c| (c.0.to_string(), country(c.0), c.1)).collect();
    m.gate_at = m.now;
    for i in 0..10 {
        u.tab = i;
        for _ in 0..1 { u.scroll.remove("lyr"); }
        shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/tab{i}.png"));
    }
    u.tab = 4;
    m.mics = vec![("a".into(), "USB Microphone".into()), ("b".into(), "HD Webcam".into())];
    m.cfg.mic_dev = "a".into();
    m.cfg.mic_name = "USB Microphone".into();
    u.mics = true;
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/mic1.png"));
    u.mics = false;
    m.voice = Voice::Rec(995.0);
    m.level = 0.12;
    m.loud = Loud::Quiet;
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/mic2.png"));
    m.voice = Voice::Idle;
    m.loud = Loud::Fine;
    m.cfg.mic_dev.clear();
    u.tab = 0;
    u.edit = true;
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/edit1.png"));
    m.cfg.tiles = ["rec", "replay", "down", "area", "gif"].map(String::from).to_vec();
    m.cfg.hide = ["note", "cloud", "ai"].map(String::from).to_vec();
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/edit2.png"));
    u.edit = false;
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/edit3.png"));
    m.cfg.tiles = tiles0();
    m.cfg.hide.clear();
    u.tab = 8;
    m.vpn = Some("x".into());
    m.gate = Some(("JP".into(), "public-vpn-0".into()));
    m.exit = "JP".into();
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/vpn1.png"));
    m.leak = true;
    m.vpn_busy = "Сервер 2 из 8".into();
    m.vpn_err = String::new();
    m.gate = None;
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/vpn2.png"));
    m.vpn_busy.clear();
    m.leak = false;
    m.vpn = None;
    m.vpn_err = "WARP включился, но интернет через него не идёт. Выключил".into();
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/vpn3.png"));
    m.vpn_err.clear();
    m.exit.clear();
    u.tab = 9;
    u.scroll.insert("set", 910.0);
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/set2.png"));
    u.scroll.insert("set", 1320.0);
    m.cfg.keys[1] = 2 << 16 | 0x2C;
    m.cfg.keys[3] = 0;
    m.key_bad[4] = true;
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/keys1.png"));
    u.focus = Some(BIND);
    u.bind = 5;
    u.bind_msg = combo_ok(m.cfg.keys[0], 5, &m.cfg.keys).unwrap_err();
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/keys2.png"));
    u.focus = None;
    m.cfg.keys = KEYS0;
    m.key_bad = [false; 7];
    let t = std::time::Instant::now();
    for _ in 0..50 {
        let mut c = Canvas::new(924, 520, 1.0, &mut f);
        draw(&mut c, &mut u, &mut m);
    }
    println!("panel frame {:.2} ms", t.elapsed().as_secs_f64() * 20.0);
    u.open = false;
    let mut p = |m: &mut Model, n: &str, u: &mut Ui| shot(u, m, &mut f, 2.0, &format!("{dir}/p_{n}.png"));
    p(&mut m, "music", &mut u);
    m.media = None;
    p(&mut m, "idle", &mut u);
    m.voice = Voice::Rec(998.0);
    m.level = 0.1;
    m.loud = Loud::Quiet;
    p(&mut m, "quiet", &mut u);
    m.voice = Voice::Idle;
    m.loud = Loud::Fine;
    m.toast("copy", "Текст с экрана скопирован", Some(true));
    p(&mut m, "toast", &mut u);
    m.rec = Some((960.0, false));
    p(&mut m, "rec", &mut u);
    m.rec = None;
    m.voice = Voice::Rec(998.0);
    m.level = 0.8;
    p(&mut m, "voice", &mut u);
    m.voice = Voice::Idle;
    m.asks.push(Ask { id: 1, tool: "Bash".into(), what: "cargo test --release".into(), dir: "E:\\проекты\\остров".into() });
    p(&mut m, "ask", &mut u);
    m.asks.clear();
    m.media = None;
    m.weather = None;
    m.has_ai = [false; 5];
    m.model = false;
    m.has_deepl = false;
    m.trans.clear();
    m.rec = None;
    u.open = true;
    m.key_msg = std::array::from_fn(|i| if i < DL { "Жду: нажми «Копировать» возле ключа".into() } else { "Ключ не подошёл, скопируй его заново".into() });
    u.tab = 5;
    for a in &AIS {
        m.cfg.ai = a.id.into();
        shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/ai_{}.png", a.id));
    }
    m.game = true;
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/game.png"));
    m.game = false;
    m.cfg.ai = "openai".into();
    m.key_msg[AI_GPT].clear();
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/gpt1.png"));
    m.gpt = Some("ka…@mail.com".into());
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/gpt2.png"));
    m.cfg.gpt_seen = true;
    m.ai_err = "Кончился лимит подписки ChatGPT, проверь его кнопкой «Лимиты»".into();
    shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/gpt3.png"));
    m.ai_err.clear();
    m.gpt = None;
    for i in [0, 4, 5] {
        u.tab = i;
        shot(&mut u, &mut m, &mut f, 1.5, &format!("{dir}/none{i}.png"));
    }
}
/// Значок программы: тот же змей, чёрная плашка, без фиолетового.
pub fn icon(dir: &str) {
    let mut f = Fonts::new();
    for z in [16u32, 20, 24, 32, 40, 48, 64, 128, 256, 512] {
        let mut c = Canvas::new(z, z, z as f32 / 100.0, &mut f);
        let q = r(0.0, 0.0, 100.0, 100.0);
        c.cut(q, 14.0, DEEP, 1.0);
        if z >= 40 {
            c.stroke(&cut_path(q.inset(1.5), 13.5), BONE, 0.85, 3.0);
            c.beast(9.0, 13.0, 80.0, 18, 0.0);
        } else {
            c.beast_tiny(5.0, 11.0, 91.0, 1.0);
        }
        c.pm.save_png(format!("{dir}/i{z}.png")).unwrap();
    }
}
/// Картинки установщика.
pub fn setup(dir: &str) {
    let mut f = Fonts::new();
    let mut c = Canvas::new(164 * 2, 314 * 2, 2.0, &mut f);
    c.rect(r(0.0, 0.0, 164.0, 314.0), DEEP, 1.0);
    c.beast(-18.0, 128.0, 250.0, 20, 0.0);
    c.text(16.0, 48.0, F::Head, 33.0, BONE, "LEVIATHAN");
    c.text(16.0, 70.0, F::Text, 19.0, FOG, "Island");
    c.pm.save_png(format!("{dir}/side.png")).unwrap();
    let mut c = Canvas::new(300, 114, 2.0, &mut f);
    c.rect(r(0.0, 0.0, 150.0, 57.0), DEEP, 1.0);
    c.beast(92.0, 6.0, 48.0, 14, 0.0);
    c.pm.save_png(format!("{dir}/head.png")).unwrap();
}
