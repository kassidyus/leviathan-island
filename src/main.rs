#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(dead_code)]
mod ai;
mod demo;
mod gfx;
mod model;
mod ui;
#[cfg(windows)]
mod win;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if let Some(i) = a.iter().position(|x| x == "--demo") {
        let d = a.get(i + 1).map_or(".", |s| s);
        demo::icon(d);
        demo::setup(d);
        return demo::run(d);
    }
    #[cfg(windows)]
    win::main(&a);
}
