//! The same home screen in your own terminal, with made-up data: `cargo run --example desk`. Ctrl+C quits.
mod demo;
use panecrab_core::ui::{Key, Ui};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyModifiers};
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let mut term = ratatui::init();
    let mut ui = Ui::default();
    let start = std::time::Instant::now();
    demo::fill(&mut ui);
    let mut q = String::new();
    let mut typing = false;
    let mut size = (0, 0);
    loop {
        ui.tick(demo::NOW + start.elapsed().as_millis() as i64);
        term.draw(|f| {
            let a = f.area();
            if (a.width, a.height) != size {
                size = (a.width, a.height);
                ui.resize(a.width as i32, a.height as i32);
            }
            ui.draw(f.buffer_mut());
        })?;
        for a in ui.take_actions() {
            match a.as_str() {
                "kbd\u{1f}1" => (typing, q) = (true, String::new()),
                "kbd\u{1f}0" => typing = false,
                _ => {}
            }
        }
        if !event::poll(Duration::from_millis(40))? {
            continue;
        }
        let Event::Key(k) = event::read()? else { continue };
        let key = match k.code {
            KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
            KeyCode::Char(c) if typing => {
                q.push(c);
                ui.set_query(&q);
                continue;
            }
            KeyCode::Backspace if typing => {
                q.pop();
                ui.set_query(&q);
                continue;
            }
            KeyCode::Char(c) => Key::Ch(c),
            KeyCode::Enter => Key::Enter,
            KeyCode::Esc => Key::Esc,
            KeyCode::Up => Key::Up,
            KeyCode::Down => Key::Down,
            KeyCode::Left => Key::Left,
            KeyCode::Right => Key::Right,
            KeyCode::Tab => Key::Tab,
            _ => continue,
        };
        ui.key(key);
    }
    ratatui::restore();
    Ok(())
}
