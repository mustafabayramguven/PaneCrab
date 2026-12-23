//! `cargo run --example shot -- 44x33 '3 Down /' ` prints the cells after those keys, for screenshots.
mod demo;
use panecrab_core::{theme::rgb, ui::{Key, Ui}};
use ratatui::{buffer::Buffer, layout::Rect, style::Modifier};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (w, h) = a[0].split_once('x').unwrap();
    let (w, h): (u16, u16) = (w.parse().unwrap(), h.parse().unwrap());
    let mut ui = Ui::default();
    ui.resize(w as i32, h as i32);
    demo::fill(&mut ui);
    let mut b = Buffer::empty(Rect::new(0, 0, w, h));
    ui.draw(&mut b);
    for k in a.get(1).map(|s| s.as_str()).unwrap_or("").split(' ').filter(|s| !s.is_empty()) {
        if let Some(q) = k.strip_prefix("q=") {
            ui.set_query(q);
        } else if let Some(t) = k.strip_prefix("tap=") {
            let (x, y) = t.split_once(',').unwrap();
            ui.tap(x.parse().unwrap(), y.parse().unwrap());
        } else {
            ui.key(Key::parse(k).unwrap());
        }
        ui.tick(demo::NOW + 1000);
        ui.draw(&mut b);
    }
    println!("{w} {h}");
    for c in &b.content {
        println!("{} {:06x} {:06x} {}", c.symbol().chars().next().unwrap_or(' ') as u32, rgb(c.fg) & 0xffffff, rgb(c.bg) & 0xffffff, c.modifier.contains(Modifier::BOLD) as u8);
    }
    eprintln!("{:?}", ui.take_actions());
}
