use super::*;
use ratatui::layout::Rect;

fn rec(rows: &[&[&str]]) -> String {
    rows.iter().map(|r| r.join(&FS.to_string())).collect::<Vec<_>>().join(&RS.to_string())
}

fn ui(cols: i32, rows: i32) -> Ui {
    let mut u = Ui::default();
    u.resize(cols, rows);
    u.tick(1_000_000_000);
    u.set_perms(Perms { home: true, notif: true, usage: true });
    let names: Vec<String> = (0..40).map(|i| format!("p{i}/.M#0{FS}Şikâyet {i}{FS}{}{FS}{}", i % 9 - 1, i % 2)).collect();
    u.set_apps(&names.join(&RS.to_string()));
    u.set_notifs(&rec(&[&["a", "p1", "Bir", "metin", "10:00", "1"], &["b", "p2", "İki", "metin", "10:01", "0"], &["c", "p3", "Üç", "🦀 metin", "10:02", "0"]]));
    u.set_usage(&rec(&[&["p1", "7200000", "999000000"], &["p2", "60000", "999900000"]]));
    u
}

fn draw(u: &mut Ui) -> String {
    let mut b = Buffer::empty(Rect::new(0, 0, u.cols as u16, u.rows as u16));
    u.draw(&mut b);
    b.content.iter().map(|c| c.symbol()).collect()
}

#[test]
fn never_panics_at_any_size_or_key() {
    let keys = [Key::Tab, Key::Down, Key::Enter, Key::Esc, Key::Ch('i'), Key::Down, Key::Down, Key::Enter, Key::Up, Key::Ch('o'), Key::Down,
        Key::Ch('d'), Key::Ch('i'), Key::Esc, Key::Ch('/'), Key::Down, Key::Enter, Key::Ch('g'), Key::Ch('3'), Key::Ch('r'), Key::Esc, Key::Ch('d'),
        Key::Ch('u'), Key::Ch('p'), Key::Down, Key::Enter, Key::Esc, Key::Ch('2'), Key::Right, Key::Ch('f'), Key::Down, Key::Enter, Key::Ch('t'), Key::Left];
    for cols in [20, 31, 44, 60, 200] {
        for rows in [12, 15, 19, 23, 24, 33, 90] {
            let mut u = ui(cols, rows);
            for round in 0..3i64 {
                for (i, k) in keys.iter().enumerate() {
                    u.key(*k);
                    u.set_query("ş");
                    draw(&mut u);
                    let (x, y) = ((i as i32 * 7 + round as i32 * 3) % cols, (i as i32 * 5) % rows);
                    match i % 4 {
                        0 => u.tap(x, y),
                        1 => u.scroll(x, y, 3 - i as i32 % 7),
                        2 => u.swipe(x, y, if i % 3 == 0 { 1 } else { -1 }),
                        _ => u.long_press(x, y),
                    }
                    u.tick(1_000_000_000 + round * 9000 + i as i64 * 37);
                    draw(&mut u);
                }
            }
        }
    }
}

#[test]
fn empty_phone_draws() {
    let mut u = Ui::default();
    for k in ["Enter", "i", "o", "d", "Esc", "3", "Enter", "4", "Enter", "/", "Enter"] {
        u.key(Key::parse(k).unwrap());
        draw(&mut u);
    }
}

#[test]
fn search_ignores_turkish_letters() {
    let mut u = ui(44, 33);
    u.key(Key::Ch('/'));
    u.set_query("sikayet 7");
    assert_eq!(u.modal_items()[0].name, "Şikâyet 7");
    assert_eq!(fold("ISPARTA İğne ığdır"), "isparta igne igdir");
    u.take_actions();
    u.key(Key::Enter);
    let a = u.take_actions();
    assert!(a.contains(&format!("open{FS}p7/.M#0")), "{a:?}");
}

#[test]
fn delete_waits_for_undo() {
    let mut u = ui(44, 33);
    u.key(Key::Ch('3'));
    u.key(Key::Ch('d'));
    assert_eq!(u.notifs.len(), 2);
    assert!(u.take_actions().is_empty());
    // Android still lists it while we wait
    u.set_notifs(&rec(&[&["a", "p1", "Bir", "metin", "10:00", "1"], &["b", "p2", "İki", "metin", "10:01", "0"]]));
    assert_eq!(u.notifs.len(), 1);
    u.key(Key::Ch('u'));
    assert_eq!(u.take_actions(), vec!["notifs"]);
    u.key(Key::Ch('d'));
    let t = u.now + u.next_wake();
    u.tick(t.max(u.now + UNDO_MS));
    assert_eq!(u.take_actions(), vec![format!("dismiss{FS}b")]);
}

#[test]
fn state_survives_restart() {
    let mut u = ui(44, 33);
    u.key(Key::Ch('t'));
    u.run(Do::Move("p3/.M#0".into(), 4));
    u.run(Do::Hide("p5/.M#0".into()));
    u.open("p9/.M#0");
    let saved = u.take_actions().into_iter().rev().find(|a| a.starts_with("save")).unwrap();
    let mut v = ui(44, 33);
    v.load(saved.split_once(FS).unwrap().1);
    assert_eq!(v.theme().name, "kabuk");
    assert_eq!(v.folder["p3/.M#0"], 4);
    assert!(v.hidden.contains("p5/.M#0"));
    assert_eq!(v.shown()[0].id, "p9/.M#0");
    assert!(v.in_folder(F_ALL).all(|a| a.id != "p5/.M#0"));
}

#[test]
fn second_tap_opens() {
    let mut u = ui(44, 33);
    u.key(Key::Ch('3'));
    draw(&mut u);
    let r = u.hits.iter().find(|h| matches!(h.1, Target::Row(NOTIF, 1))).unwrap().0;
    u.tap(r.x + 1, r.y);
    assert!(u.take_actions().is_empty());
    draw(&mut u);
    u.tap(r.x + 1, r.y + 1);
    assert_eq!(u.take_actions(), vec![format!("notif{FS}b")]);
}

#[test]
fn removed_recent_returns_when_used_again() {
    let mut u = ui(44, 33);
    let n = u.recent_list().len();
    u.key(Key::Ch('o'));
    u.key(Key::Ch('d'));
    assert_eq!(u.recent_list().len(), n - 1);
    u.tick(u.now + 1000);
    u.open("p2/.M#0");
    assert_eq!(u.recent_list().len(), n);
}
