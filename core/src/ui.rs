//! The whole home screen: state, input and drawing. No Android types here, so it can run in a terminal.

use std::collections::{HashMap, HashSet, VecDeque};

use ratatui::buffer::Buffer;
use ratatui::layout::Position;
use ratatui::style::{Color, Modifier, Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::model::*;
use crate::theme::*;

pub const SYS: usize = 0;
pub const APPS: usize = 1;
pub const NOTIF: usize = 2;
pub const USE: usize = 3;
const PANES: [&str; 4] = ["sistem", "uygulama", "bildirim", "kullanım"];

pub const FOLDERS: [&str; 8] = ["sık", "hepsi", "sosyal", "medya", "oyun", "araç", "sistem", "gizli"];
const F_FREQ: usize = 0;
const F_ALL: usize = 1;
const F_HIDDEN: usize = 7;

const UNDO_MS: i64 = 5000;
const ANIM_MS: i64 = 150;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Enter,
    Esc,
    Up,
    Down,
    Left,
    Right,
    Tab,
    Ch(char),
}

impl Key {
    pub fn parse(s: &str) -> Option<Key> {
        Some(match s {
            "Enter" => Key::Enter,
            "Esc" => Key::Esc,
            "Up" => Key::Up,
            "Down" => Key::Down,
            "Left" => Key::Left,
            "Right" => Key::Right,
            "Tab" => Key::Tab,
            _ => Key::Ch(s.chars().next()?),
        })
    }
}

#[derive(Clone, PartialEq)]
enum Do {
    Open(String),
    Shortcut(String, String),
    MoveMenu(String),
    Move(String, usize),
    Hide(String),
    AppInfo(String),
    Uninstall(String),
    Settings(&'static str),
    Press(char),
    ClearNotifs,
}

#[derive(Clone)]
struct Item {
    name: String,
    hint: String,
    act: Do,
    lit: Vec<usize>,
}

fn item(name: impl Into<String>, hint: impl Into<String>, act: Do) -> Item {
    Item { name: name.into(), hint: hint.into(), act, lit: vec![] }
}

enum Modal {
    Find { q: String, cur: usize },
    List { title: String, items: Vec<Item>, cur: usize, app: Option<String> },
    Reply { key: String, app: String, text: String, q: String },
}

#[derive(Clone, Copy)]
enum Target {
    Pane(usize),
    Row(usize, usize),
    Folder(usize),
    Press(Key),
    ModalRow(usize),
    ModalBody,
    Outside,
    Recent(usize),
    Grant(&'static str),
}

#[derive(Clone, Copy)]
struct Rect4 {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Rect4 {
    fn has(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

pub struct Ui {
    cols: i32,
    rows: i32,
    /// Rows hidden behind the on-screen keyboard.
    ime: i32,
    pub now: i64,
    apps: Vec<App>,
    notifs: Vec<Notif>,
    usage: Vec<Usage>,
    sys: Sys,
    perms: Perms,
    net: VecDeque<f32>,
    icons: HashMap<String, Vec<u32>>,
    asked_icons: HashSet<String>,

    launches: HashMap<String, (f32, i64)>,
    folder: HashMap<String, usize>,
    hidden: HashSet<String>,
    theme: usize,
    grid: bool,

    foc: usize,
    fol: usize,
    cur: [usize; 4],
    off: [usize; 4],
    vis: [usize; 4],
    by_last: bool,
    modal: Option<Modal>,
    recents: Option<usize>,
    gone: HashMap<String, i64>,
    msg: Option<(String, i64)>,
    deleting: Vec<(Notif, i64)>,
    hits: Vec<(Rect4, Target)>,
    out: Vec<String>,
    from: [i32; 4],
    to: [i32; 4],
    anim: i64,
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            cols: 44, rows: 33, ime: 0, now: 0,
            apps: vec![], notifs: vec![], usage: vec![], sys: Sys::default(), perms: Perms::default(),
            net: VecDeque::new(), icons: HashMap::new(), asked_icons: HashSet::new(),
            launches: HashMap::new(), folder: HashMap::new(), hidden: HashSet::new(), theme: 0, grid: false,
            foc: APPS, fol: 0, cur: [0; 4], off: [0; 4], vis: [1; 4], by_last: false,
            modal: None, recents: None, gone: HashMap::new(), msg: None, deleting: vec![],
            hits: vec![], out: vec![], from: [0; 4], to: [0; 4], anim: 0,
        }
    }
}

// ------------------------------------------------------------------ data in

impl Ui {
    pub fn set_apps(&mut self, blob: &str) {
        self.apps = records(blob)
            .filter(|r| r.len() >= 4)
            .map(|r| App {
                id: r[0].into(),
                name: clean(r[1]),
                fold: fold(r[1]),
                cat: r[2].parse().unwrap_or(-1),
                sys: r[3] == "1",
            })
            .collect();
        self.apps.sort_by(|a, b| a.fold.cmp(&b.fold));
        let live: HashSet<&str> = self.apps.iter().map(|a| a.id.as_str()).collect();
        self.icons.retain(|k, _| live.contains(k.as_str()));
        self.asked_icons.retain(|k| live.contains(k.as_str()));
        if !self.folders().contains(&self.fol) {
            self.fol = F_FREQ;
        }
    }

    pub fn set_notifs(&mut self, blob: &str) {
        let waiting: HashSet<&str> = self.deleting.iter().map(|d| d.0.key.as_str()).collect();
        self.notifs = records(blob)
            .filter(|r| r.len() >= 6 && !waiting.contains(r[0]))
            .map(|r| Notif {
                key: r[0].into(), pkg: r[1].into(), app: clean(r[2]), text: clean(r[3]), time: r[4].into(), reply: r[5] == "1",
            })
            .collect();
    }

    pub fn set_usage(&mut self, blob: &str) {
        self.usage = records(blob)
            .filter(|r| r.len() >= 3)
            .filter_map(|r| {
                let a = self.apps.iter().find(|a| a.pkg() == r[0])?;
                Some(Usage { id: a.id.clone(), name: a.name.clone(), ms: r[1].parse().ok()?, last: r[2].parse().ok()? })
            })
            .collect();
        self.sort_usage();
    }

    fn sort_usage(&mut self) {
        let l = self.by_last;
        self.usage.sort_by_key(|u| std::cmp::Reverse(if l { u.last } else { u.ms }));
    }

    pub fn set_sys(&mut self, s: Sys) {
        self.sys = s;
    }

    /// Bytes per second since the last sample.
    pub fn push_net(&mut self, rate: i64) {
        // 1 KB/s is one dot, about 10 MB/s is full height
        let v = ((rate.max(1) as f32 / 256.0).log10() / 4.6).clamp(0.0, 1.0);
        self.net.push_back(v);
        while self.net.len() > 64 {
            self.net.pop_front();
        }
    }

    pub fn set_perms(&mut self, p: Perms) {
        self.perms = p;
        if let Some(Modal::List { app: None, title, items, .. }) = &mut self.modal {
            if title == "izinler" {
                *items = perm_items(p);
            }
        }
    }

    pub fn set_icon(&mut self, id: &str, px: Vec<u32>) {
        if px.len() == 32 * 32 {
            self.icons.insert(id.into(), px);
        }
    }

    pub fn set_shortcuts(&mut self, id: &str, blob: &str) {
        if let Some(Modal::List { items, app: Some(a), .. }) = &mut self.modal {
            if a == id && !items.iter().any(|i| matches!(i.act, Do::Shortcut(..))) {
                let s: Vec<Item> = records(blob)
                    .filter(|r| r.len() >= 2)
                    .take(5)
                    .map(|r| item(clean(r[1]), "kısayol", Do::Shortcut(id.into(), r[0].into())))
                    .collect();
                items.splice(1..1, s);
            }
        }
    }

    pub fn set_ime(&mut self, rows: i32) {
        self.ime = rows.max(0);
    }

    pub fn load(&mut self, blob: &str) {
        for r in records(blob) {
            match r.as_slice() {
                ["t", n] => self.theme = THEMES.iter().position(|t| t.name == *n).unwrap_or(0),
                ["g", v] => self.grid = *v == "1",
                ["l", id, n, last] => {
                    if let (Ok(n), Ok(last)) = (n.parse(), last.parse()) {
                        self.launches.insert(id.to_string(), (n, last));
                    }
                }
                ["f", id, n] => {
                    if let Some(n) = n.parse().ok().filter(|n| (2..F_HIDDEN).contains(n)) {
                        self.folder.insert(id.to_string(), n);
                    }
                }
                ["h", id] => {
                    self.hidden.insert(id.to_string());
                }
                _ => {}
            }
        }
    }

    fn save(&mut self) {
        let mut v = vec![format!("t{FS}{}", self.theme().name), format!("g{FS}{}", self.grid as u8)];
        v.extend(self.launches.iter().map(|(k, (n, l))| format!("l{FS}{k}{FS}{n:.2}{FS}{l}")));
        v.extend(self.folder.iter().map(|(k, n)| format!("f{FS}{k}{FS}{n}")));
        v.extend(self.hidden.iter().map(|k| format!("h{FS}{k}")));
        // the state has its own separators, so it travels last and Kotlin splits off only the first field
        self.out.push(format!("save{FS}{}", v.join(&RS.to_string())));
    }

    /// Actions for Kotlin since the last call.
    pub fn take_actions(&mut self) -> Vec<String> {
        std::mem::take(&mut self.out)
    }

    pub fn theme(&self) -> &'static Theme {
        &THEMES[self.theme]
    }

    fn act(&mut self, parts: &[&str]) {
        self.out.push(parts.join(&FS.to_string()));
    }

    fn say(&mut self, s: impl Into<String>) {
        self.msg = Some((s.into(), self.now + 2600));
    }

    /// Finishes deletions whose undo time has passed.
    pub fn tick(&mut self, now: i64) {
        self.now = now;
        let (done, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.deleting).into_iter().partition(|d| d.1 <= now);
        self.deleting = keep;
        for (n, _) in done {
            self.act(&["dismiss", &n.key]);
        }
        if self.msg.as_ref().is_some_and(|m| m.1 <= now) {
            self.msg = None;
        }
    }

    /// Called when the home screen goes away: nothing may stay half deleted.
    pub fn flush(&mut self) {
        for (n, _) in std::mem::take(&mut self.deleting) {
            self.act(&["dismiss", &n.key]);
        }
    }

    /// Milliseconds until something changes on its own, or -1.
    pub fn next_wake(&self) -> i64 {
        self.deleting.iter().map(|d| d.1).chain(self.msg.iter().map(|m| m.1)).min().map_or(-1, |t| (t - self.now).max(1))
    }
}

fn clean(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ------------------------------------------------------------------ queries

impl Ui {
    fn folder_of(&self, a: &App) -> usize {
        if let Some(f) = self.folder.get(&a.id) {
            return *f;
        }
        let p = a.pkg();
        let any = |l: &[&str]| l.iter().any(|x| p.contains(x));
        // most apps leave the category empty, so a few well known names help
        match a.cat {
            0 => 4,
            1..=3 => 3,
            4 => 2,
            _ if any(&["whatsapp", "telegram", "instagram", "twitter", "facebook", "discord", "signal", "tiktok", "musically", "reddit", "mastodon", "snapchat", "threads"]) => 2,
            _ if any(&["youtube", "newpipe", "spotify", "music", "vlc", "gallery", "camera", "netflix", "twitch", "player", "photos"]) => 3,
            _ if a.sys => 6,
            _ => 5,
        }
    }

    fn folders(&self) -> Vec<usize> {
        (0..FOLDERS.len())
            .filter(|&f| f <= F_ALL || if f == F_HIDDEN { self.apps.iter().any(|a| self.hidden.contains(&a.id)) } else { self.in_folder(f).next().is_some() })
            .collect()
    }

    fn in_folder(&self, f: usize) -> impl Iterator<Item = &App> {
        self.apps.iter().filter(move |a| {
            let h = self.hidden.contains(&a.id);
            if f == F_HIDDEN { h } else { !h && (f == F_ALL || self.folder_of(a) == f) }
        })
    }

    fn score(&self, id: &str) -> f32 {
        let own = self.launches.get(id).map_or(0.0, |(n, last)| {
            let days = (self.now - last).max(0) as f32 / 86_400_000.0;
            2.0 * n * 0.5f32.powf(days / 7.0)
        });
        // before PaneCrab knows your habits, today's screen time is the best hint
        own + self.usage.iter().find(|u| u.id == id).map_or(0.0, |u| (u.ms as f32 / 3_600_000.0).min(1.5))
    }

    fn shown(&self) -> Vec<&App> {
        if self.fol != F_FREQ {
            return self.in_folder(self.fol).collect();
        }
        let mut v: Vec<(f32, &App)> = self.in_folder(F_ALL).map(|a| (self.score(&a.id), a)).collect();
        // stable sort: ties stay alphabetical
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.into_iter().take(12).map(|x| x.1).collect()
    }

    fn len(&self, p: usize) -> usize {
        match p {
            APPS => self.shown().len(),
            NOTIF => self.notifs.len(),
            USE => self.usage.len(),
            _ => 0,
        }
    }

    fn current_app(&self) -> Option<String> {
        match self.foc {
            APPS => self.shown().get(self.cur[APPS]).map(|a| a.id.clone()),
            USE => self.usage.get(self.cur[USE]).map(|u| u.id.clone()),
            _ => None,
        }
    }

    fn app(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.id == id)
    }

    fn last_used(&self, id: &str) -> i64 {
        let own = self.launches.get(id).map_or(0, |l| l.1);
        own.max(self.usage.iter().find(|u| u.id == id).map_or(0, |u| u.last))
    }

    fn meta(&self, a: &App) -> String {
        let n = self.notifs.iter().filter(|n| n.pkg == a.pkg()).count();
        if n > 0 {
            return format!("{n} bildirim");
        }
        match self.last_used(&a.id) {
            0 => FOLDERS[self.folder_of(a)].into(),
            t => ago(self.now, t),
        }
    }

    fn recent_list(&self) -> Vec<(i64, &App)> {
        let mut v: Vec<(i64, &App)> = self
            .apps
            .iter()
            .map(|a| (self.last_used(&a.id), a))
            .filter(|(t, a)| *t > 0 && self.gone.get(&a.id).is_none_or(|g| t > g))
            .collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        v.truncate(12);
        v
    }

    fn found(&self, q: &str) -> Vec<Item> {
        let f = fold(q);
        let cmds = [
            ("son uygulamalar", Do::Press('o')),
            ("tema değiştir", Do::Press('t')),
            ("düzen değiştir", Do::Press('g')),
            ("izinler", Do::Press('p')),
            ("internet paneli", Do::Press('w')),
            ("bildirimleri temizle", Do::ClearNotifs),
            ("sistem ayarları", Do::Settings("system")),
        ];
        let mut v: Vec<(f32, Item)> = self
            .apps
            .iter()
            .filter_map(|a| {
                let (s, lit) = fuzzy(&f, &a.fold)?;
                let hint = if self.hidden.contains(&a.id) { "gizli" } else { FOLDERS[self.folder_of(a)] };
                Some((s + self.score(&a.id).min(5.0) * 0.5, Item { name: a.name.clone(), hint: hint.into(), act: Do::Open(a.id.clone()), lit }))
            })
            .chain(cmds.into_iter().filter_map(|(n, d)| {
                let (s, lit) = fuzzy(&f, &fold(n))?;
                Some((s - 1.5, Item { name: n.into(), hint: "komut".into(), act: d, lit }))
            }))
            .collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.into_iter().take(30).map(|x| x.1).collect()
    }
}

fn perm_items(p: Perms) -> Vec<Item> {
    let s = |b| if b { "✓ açık" } else { "× kapalı, dokun ve aç" };
    vec![
        item("varsayılan launcher", s(p.home), Do::Settings("home")),
        item("bildirim erişimi", s(p.notif), Do::Settings("notif")),
        item("kullanım erişimi", s(p.usage), Do::Settings("usage")),
        item("kısıtlanmış ayarlar", "anahtar griyse: sağ üst menü, izin ver", Do::Settings("self")),
    ]
}

// ------------------------------------------------------------------ input

impl Ui {
    pub fn resize(&mut self, cols: i32, rows: i32) {
        (self.cols, self.rows) = (cols.clamp(20, 400), rows.clamp(12, 400));
        self.to = self.layout();
        self.from = self.to;
        self.anim = 0;
    }

    /// Back to the start state, as when Home is pressed on the home screen.
    pub fn home(&mut self) {
        self.close_modal();
        self.recents = None;
        self.foc = APPS;
        self.fol = F_FREQ;
        self.cur[APPS] = 0;
        self.off = [0; 4];
        self.relayout();
    }

    /// True when Back had something to close.
    pub fn back(&mut self) -> bool {
        let any = self.modal.is_some() || self.recents.is_some();
        if any {
            self.key(Key::Esc);
        }
        any
    }

    fn close_modal(&mut self) {
        if matches!(self.modal, Some(Modal::Find { .. } | Modal::Reply { .. })) {
            self.act(&["kbd", "0"]);
        }
        self.modal = None;
    }

    pub fn set_query(&mut self, s: &str) {
        match &mut self.modal {
            Some(Modal::Find { q, cur }) => {
                *q = s.into();
                *cur = 0;
            }
            Some(Modal::Reply { q, .. }) => *q = s.into(),
            _ => {}
        }
    }

    fn open(&mut self, id: &str) {
        let e = self.launches.entry(id.into()).or_insert((0.0, 0));
        *e = (e.0 + 1.0, self.now);
        self.recents = None;
        self.act(&["open", id]);
        self.save();
    }

    fn list(&mut self, title: impl Into<String>, items: Vec<Item>, app: Option<String>) {
        self.close_modal();
        self.modal = Some(Modal::List { title: title.into(), items, cur: 0, app });
    }

    fn menu(&mut self, id: &str) {
        let Some(a) = self.app(id) else { return };
        let (name, sys, hid) = (a.name.clone(), a.sys, self.hidden.contains(id));
        let s = || id.to_string();
        let mut v = vec![
            item("aç", self.meta(a), Do::Open(s())),
            item("klasöre taşı", FOLDERS[self.folder_of(a)], Do::MoveMenu(s())),
            item(if hid { "göster" } else { "gizle" }, if hid { "listelere geri gelsin" } else { "aramada görünür" }, Do::Hide(s())),
            item("uygulama bilgisi", "durdurma ve izinler orada", Do::AppInfo(s())),
        ];
        if !sys {
            v.push(item("kaldır", "sistem onay ister", Do::Uninstall(s())));
        }
        self.list(name, v, Some(s()));
        self.act(&["shortcuts", id]);
    }

    fn run(&mut self, d: Do) {
        match d {
            Do::Open(id) => {
                self.close_modal();
                self.open(&id);
            }
            Do::Shortcut(id, s) => {
                self.close_modal();
                self.act(&["shortcut", &id, &s]);
            }
            Do::MoveMenu(id) => {
                let v = (2..F_HIDDEN).map(|f| item(FOLDERS[f], format!("{} uygulama", self.in_folder(f).count()), Do::Move(id.clone(), f))).collect();
                self.list("klasöre taşı", v, None);
            }
            Do::Move(id, f) => {
                self.folder.insert(id, f);
                self.close_modal();
                self.say(format!("{} klasörüne taşındı", FOLDERS[f]));
                self.save();
            }
            Do::Hide(id) => {
                let h = self.hidden.remove(&id);
                if !h {
                    self.hidden.insert(id);
                }
                self.close_modal();
                self.say(if h { "yeniden görünür" } else { "gizlendi, aramada bulunur" });
                if !self.folders().contains(&self.fol) {
                    self.fol = F_FREQ;
                }
                self.save();
            }
            Do::AppInfo(id) => {
                self.close_modal();
                self.act(&["info", &id]);
            }
            Do::Uninstall(id) => {
                self.close_modal();
                self.act(&["uninstall", &id]);
            }
            Do::Settings(s) => {
                // the permission list stays open, so you can work through it
                if s == "system" {
                    self.close_modal();
                }
                self.act(&["settings", s]);
            }
            Do::Press(c) => {
                self.close_modal();
                self.key(Key::Ch(c));
            }
            Do::ClearNotifs => {
                self.close_modal();
                let until = self.now + UNDO_MS;
                let n = self.notifs.len();
                let all: Vec<Notif> = self.notifs.drain(..).collect();
                self.deleting.extend(all.into_iter().map(|n| (n, until)));
                self.foc = NOTIF;
                self.say(format!("{n} bildirim silindi, u geri alır"));
            }
        }
    }

    fn modal_items(&self) -> Vec<Item> {
        match &self.modal {
            Some(Modal::Find { q, .. }) => self.found(q),
            Some(Modal::List { items, .. }) => items.clone(),
            _ => vec![],
        }
    }

    fn modal_key(&mut self, k: Key) {
        let items = self.modal_items();
        let max = items.len().saturating_sub(1);
        match (&mut self.modal, k) {
            (_, Key::Esc) => self.close_modal(),
            (Some(Modal::Reply { key, q, .. }), Key::Enter) => {
                let (key, q) = (key.clone(), q.trim().to_string());
                self.close_modal();
                if !q.is_empty() {
                    self.act(&["reply", &key, &q]);
                    self.say("yanıt gönderildi");
                }
            }
            (Some(Modal::Find { cur, .. } | Modal::List { cur, .. }), k) => match k {
                Key::Down => *cur = (*cur + 1).min(max),
                Key::Up => *cur = cur.saturating_sub(1),
                Key::Enter => {
                    if let Some(i) = items.get(*cur) {
                        let d = i.act.clone();
                        self.run(d);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn recents_key(&mut self, k: Key) {
        let ids: Vec<String> = self.recent_list().iter().map(|r| r.1.id.clone()).collect();
        let max = ids.len().saturating_sub(1);
        let cur = self.recents.unwrap_or(0).min(max);
        self.recents = Some(cur);
        match k {
            Key::Esc | Key::Ch('o') => self.recents = None,
            Key::Down | Key::Ch('j') => self.recents = Some((cur + 1).min(max)),
            Key::Up | Key::Ch('k') => self.recents = Some(cur.saturating_sub(1)),
            Key::Ch('t') => self.next_theme(),
            _ => {
                let Some(id) = ids.get(cur).cloned() else { return };
                match k {
                    Key::Enter => self.open(&id),
                    Key::Ch('i') => self.menu(&id),
                    Key::Ch('d') => {
                        self.gone.insert(id, self.now);
                        self.say("listeden çıkarıldı");
                    }
                    _ => {}
                }
            }
        }
    }

    fn next_theme(&mut self) {
        self.theme = (self.theme + 1) % THEMES.len();
        self.say(format!("tema: {}", self.theme().name));
        self.save();
    }

    pub fn key(&mut self, k: Key) {
        if self.modal.is_some() {
            return self.modal_key(k);
        }
        if self.recents.is_some() && k != Key::Ch('/') {
            return self.recents_key(k);
        }
        let f = self.foc;
        let max = self.len(f).saturating_sub(1);
        match k {
            Key::Tab => self.foc = self.foc % 3 + 1,
            Key::Ch(c @ '1'..='4') => self.foc = c as usize - '1' as usize,
            Key::Down | Key::Ch('j') => self.cur[f] = (self.cur[f] + 1).min(max),
            Key::Up | Key::Ch('k') => self.cur[f] = self.cur[f].min(max).saturating_sub(1),
            Key::Left | Key::Ch('h') if f == APPS => self.step_folder(-1),
            Key::Right | Key::Ch('l') if f == APPS => self.step_folder(1),
            Key::Ch('/') => {
                self.modal = Some(Modal::Find { q: String::new(), cur: 0 });
                self.act(&["kbd", "1"]);
            }
            Key::Ch('o') => self.recents = Some(0),
            Key::Ch('t') => self.next_theme(),
            Key::Ch('g') => {
                self.grid = !self.grid;
                self.say(if self.grid { "düzen: ızgara" } else { "düzen: akordeon" });
                self.save();
            }
            Key::Ch('w') => self.act(&["settings", "wifi"]),
            Key::Ch('p') => self.list("izinler", perm_items(self.perms), None),
            Key::Ch('u') => {
                if self.deleting.is_empty() {
                    self.say("geri alınacak bir şey yok");
                } else {
                    self.deleting.clear();
                    self.act(&["notifs"]);
                    self.say("geri alındı");
                }
            }
            Key::Ch('s') if f == USE => {
                self.by_last = !self.by_last;
                self.sort_usage();
                self.say(if self.by_last { "sıralama: son kullanım" } else { "sıralama: süre" });
            }
            _ if f == NOTIF => {
                let Some(n) = self.notifs.get(self.cur[NOTIF]).cloned() else { return self.relayout() };
                match k {
                    Key::Enter => self.act(&["notif", &n.key]),
                    Key::Ch('d') => self.dismiss(self.cur[NOTIF]),
                    Key::Ch('r') if n.reply => {
                        self.modal = Some(Modal::Reply { key: n.key, app: n.app, text: n.text, q: String::new() });
                        self.act(&["kbd", "1"]);
                    }
                    Key::Ch('r') => self.say("bu bildirim yanıt kabul etmiyor"),
                    _ => {}
                }
            }
            _ => {
                if let Some(id) = self.current_app() {
                    match k {
                        Key::Enter => self.open(&id),
                        Key::Ch('i') => self.menu(&id),
                        Key::Ch('f') => self.run(Do::MoveMenu(id)),
                        _ => {}
                    }
                }
            }
        }
        self.relayout();
    }

    fn dismiss(&mut self, i: usize) {
        if i < self.notifs.len() {
            let n = self.notifs.remove(i);
            self.deleting.push((n, self.now + UNDO_MS));
            self.say("silindi, u geri alır");
        }
    }

    fn step_folder(&mut self, d: i32) {
        let f = self.folders();
        let i = f.iter().position(|x| *x == self.fol).unwrap_or(0) as i32;
        self.set_folder(f[(i + d).rem_euclid(f.len() as i32) as usize]);
    }

    fn set_folder(&mut self, f: usize) {
        self.fol = f;
        (self.cur[APPS], self.off[APPS]) = (0, 0);
    }

    fn hit(&self, x: i32, y: i32) -> Option<Target> {
        self.hits.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1)
    }

    pub fn tap(&mut self, x: i32, y: i32) {
        match self.hit(x, y) {
            Some(Target::Row(p, i)) => {
                if self.foc == p && self.cur[p] == i {
                    self.key(Key::Enter);
                } else {
                    (self.foc, self.cur[p]) = (p, i);
                }
            }
            Some(Target::Pane(p)) => self.foc = p,
            Some(Target::Folder(f)) => {
                self.foc = APPS;
                self.set_folder(f);
            }
            Some(Target::Press(k)) => self.key(k),
            Some(Target::ModalRow(i)) => {
                if let Some(Modal::Find { cur, .. } | Modal::List { cur, .. }) = &mut self.modal {
                    *cur = i;
                }
                self.key(Key::Enter);
            }
            Some(Target::ModalBody) => {
                if matches!(self.modal, Some(Modal::Find { .. } | Modal::Reply { .. })) {
                    self.act(&["kbd", "1"]);
                }
            }
            Some(Target::Outside) => self.close_modal(),
            Some(Target::Recent(i)) => {
                if self.recents == Some(i) {
                    self.key(Key::Enter);
                } else {
                    self.recents = Some(i);
                }
            }
            Some(Target::Grant(s)) => self.act(&["settings", s]),
            None => {}
        }
        self.relayout();
    }

    pub fn long_press(&mut self, x: i32, y: i32) {
        match self.hit(x, y) {
            Some(Target::Row(p, i)) if p != NOTIF => {
                (self.foc, self.cur[p]) = (p, i);
                if let Some(id) = self.current_app() {
                    self.menu(&id);
                }
            }
            Some(Target::Recent(i)) => {
                self.recents = Some(i);
                self.key(Key::Ch('i'));
            }
            _ => {}
        }
        self.relayout();
    }

    /// Scroll what is under the finger by `n` items; positive shows later items.
    pub fn scroll(&mut self, x: i32, y: i32, n: i32) {
        let step = |v: usize, max: usize| (v as i32 + n).clamp(0, max as i32) as usize;
        if self.modal.is_some() {
            let max = self.modal_items().len().saturating_sub(1);
            if let Some(Modal::Find { cur, .. } | Modal::List { cur, .. }) = &mut self.modal {
                *cur = step(*cur, max);
            }
            return;
        }
        if let Some(c) = self.recents {
            self.recents = Some(step(c, self.recent_list().len().saturating_sub(1)));
            return;
        }
        let Some(p) = self.hits.iter().find_map(|h| match h.1 {
            Target::Pane(p) if h.0.has(x, y) => Some(p),
            _ => None,
        }) else { return };
        let (len, vis) = (self.len(p), self.vis[p].max(1));
        self.off[p] = step(self.off[p], len.saturating_sub(vis));
        self.cur[p] = self.cur[p].clamp(self.off[p], self.off[p] + vis - 1).min(len.saturating_sub(1));
        self.foc = p;
        self.relayout();
    }

    /// Sideways swipe: `d` is -1 to the left, 1 to the right.
    pub fn swipe(&mut self, x: i32, y: i32, d: i32) {
        if self.modal.is_some() {
            return;
        }
        match self.hit(x, y) {
            Some(Target::Recent(i)) => {
                self.recents = Some(i);
                self.key(Key::Ch('d'));
            }
            Some(Target::Row(NOTIF, i)) => {
                self.foc = NOTIF;
                self.dismiss(i);
            }
            Some(Target::Row(APPS, _) | Target::Folder(_) | Target::Pane(APPS)) => {
                self.foc = APPS;
                self.step_folder(-d);
            }
            _ => {}
        }
        self.relayout();
    }
}

// ------------------------------------------------------------------ layout and drawing

struct Pen<'a> {
    b: &'a mut Buffer,
    t: &'static Theme,
}

impl Pen<'_> {
    fn cell(&mut self, x: i32, y: i32, ch: char, fg: Color, bg: Option<Color>, bold: bool) {
        if x < 0 || y < 0 {
            return;
        }
        if let Some(c) = self.b.cell_mut(Position::new(x as u16, y as u16)) {
            c.set_char(ch);
            let mut s = Style::new().fg(fg);
            if let Some(b) = bg {
                s = s.bg(b);
            }
            c.set_style(if bold { s.add_modifier(Modifier::BOLD) } else { s.remove_modifier(Modifier::BOLD) });
        }
    }

    /// Writes at most `max` columns, ending in … when cut. Returns the columns used.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, x: i32, y: i32, s: &str, fg: Color, bg: Option<Color>, bold: bool, max: i32) -> i32 {
        if max <= 0 {
            return 0;
        }
        let cut = s.width() as i32 > max;
        let room = if cut { max - 1 } else { max };
        let mut n = 0;
        for ch in s.chars() {
            let w = ch.width().unwrap_or(0) as i32;
            if w == 0 {
                continue;
            }
            if n + w > room {
                break;
            }
            self.cell(x + n, y, ch, fg, bg, bold);
            if w == 2 {
                self.cell(x + n + 1, y, ' ', fg, bg, bold);
            }
            n += w;
        }
        if cut {
            self.cell(x + n, y, '…', fg, bg, bold);
            n += 1;
        }
        n
    }

    fn fill(&mut self, r: Rect4, bg: Color) {
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + r.w {
                self.cell(x, y, ' ', self.t.fg, Some(bg), false);
            }
        }
    }

    fn bar(&mut self, x: i32, y: i32, w: i32, v: f32, fg: Color, track: Color) {
        let e = (v.clamp(0.0, 1.0) * w as f32).round() as i32;
        for i in 0..w {
            self.cell(x + i, y, '━', if i < e.max((v > 0.0) as i32) { fg } else { track }, None, false);
        }
    }

    /// A frame with its title and note set into the top line.
    fn frame(&mut self, r: Rect4, num: Option<usize>, title: &str, note: &str, on: bool) {
        let t = self.t;
        let f = if on { t.accent } else { t.line };
        let (x1, y1) = (r.x + r.w - 1, r.y + r.h - 1);
        for x in r.x + 1..x1 {
            self.cell(x, r.y, '─', f, None, on);
            self.cell(x, y1, '─', f, None, on);
        }
        for y in r.y + 1..y1 {
            self.cell(r.x, y, '│', f, None, on);
            self.cell(x1, y, '│', f, None, on);
        }
        for (x, y, c) in [(r.x, r.y, '╭'), (x1, r.y, '╮'), (r.x, y1, '╰'), (x1, y1, '╯')] {
            self.cell(x, y, c, f, None, on);
        }
        let mut x = r.x + 2;
        self.cell(x, r.y, ' ', f, None, false);
        x += 1;
        if let Some(n) = num {
            x += self.text(x, r.y, &format!("{n} "), t.yellow, None, false, 3);
        }
        let nw = note.width() as i32;
        let room = x1 - x - 3 - if note.is_empty() { 0 } else { nw + 3 };
        x += self.text(x, r.y, title, if on { t.fg } else { t.dim }, None, on, room.max(4).min(x1 - x - 2));
        self.cell(x, r.y, ' ', f, None, false);
        if !note.is_empty() && x + nw + 4 < x1 {
            self.text(x1 - nw - 3, r.y, &format!(" {note} "), t.dim, None, false, nw + 2);
        }
    }
}

/// Digits as 4×6 pixels, one hex digit per row.
const DIGITS: [u32; 10] = [0xf9999f, 0x262227, 0xf1f88f, 0xf1711f, 0x99f111, 0xf8f11f, 0xf8f99f, 0xf12244, 0xf9f99f, 0xf9f11f];

impl Ui {
    fn body_rows(&self) -> i32 {
        self.rows - 3
    }

    /// Heights of the four panes. In grid mode the last two sit side by side.
    fn layout(&self) -> [i32; 4] {
        let s = if self.rows >= 24 { 6 } else { 0 };
        let r = self.body_rows() - s;
        if self.grid {
            let b = ((r as f32 * 0.42).round() as i32).max(4).min(r - 4);
            return [s, r - b, b, b];
        }
        let m = if r >= 20 { [0, 6, 6, 4] } else if r >= 13 { [0, 4, 4, 4] } else { [0, 0, 0, 0] };
        let mut h = [s, 0, 0, 0];
        let f = self.foc.max(1);
        for i in (1..4).filter(|i| *i != f) {
            h[i] = m[i];
        }
        h[f] = r - h[1] - h[2] - h[3];
        h
    }

    fn relayout(&mut self) {
        let to = self.layout();
        if to != self.to {
            self.from = self.heights();
            self.to = to;
            self.anim = self.now;
        }
    }

    fn moving(&self) -> bool {
        self.anim != 0 && (0..ANIM_MS).contains(&(self.now - self.anim))
    }

    fn heights(&self) -> [i32; 4] {
        if !self.moving() || self.from.iter().sum::<i32>() == 0 {
            return self.to;
        }
        let k = (self.now - self.anim) as f32 / ANIM_MS as f32;
        let e = 1.0 - (1.0 - k).powi(3);
        let mut h = [0; 4];
        for i in 0..4 {
            h[i] = (self.from[i] as f32 + (self.to[i] - self.from[i]) as f32 * e).round() as i32;
        }
        if !self.grid {
            h[3] = self.body_rows() - h[0] - h[1] - h[2];
        }
        h
    }

    /// Draws everything. Returns true while a pane is still growing.
    pub fn draw(&mut self, b: &mut Buffer) -> bool {
        let t = self.theme();
        let full = Rect4 { x: 0, y: 0, w: self.cols, h: self.rows };
        self.hits.clear();
        let mut p = Pen { b, t };
        p.fill(full, t.bg);
        if self.recents.is_some() {
            self.draw_recents(&mut p);
        } else {
            let h = self.heights();
            let w = self.cols;
            let mut y = 0;
            for i in 0..2 {
                self.draw_pane(&mut p, i, Rect4 { x: 0, y, w, h: h[i] });
                y += h[i];
            }
            if self.grid {
                self.draw_pane(&mut p, NOTIF, Rect4 { x: 0, y, w: w / 2, h: h[2] });
                self.draw_pane(&mut p, USE, Rect4 { x: w / 2, y, w: w - w / 2, h: h[3] });
            } else {
                self.draw_pane(&mut p, NOTIF, Rect4 { x: 0, y, w, h: h[2] });
                self.draw_pane(&mut p, USE, Rect4 { x: 0, y: y + h[2], w, h: h[3] });
            }
        }
        if self.modal.is_some() {
            for c in p.b.content.iter_mut() {
                c.fg = t.line;
                if c.bg != t.bg {
                    c.bg = t.raised;
                }
            }
            self.hits.clear();
            self.hits.push((full, Target::Outside));
            self.draw_modal(&mut p);
        }
        self.draw_footer(&mut p);
        self.moving()
    }

    fn draw_pane(&mut self, p: &mut Pen, i: usize, r: Rect4) {
        if r.h < 3 || r.w < 8 {
            return;
        }
        let t = p.t;
        let on = self.foc == i;
        self.hits.push((r, Target::Pane(i)));
        let n = self.len(i);
        let note = match i {
            SYS => if self.perms.home { String::new() } else { "varsayılan değil".into() },
            APPS if n > 0 => format!("{}/{n}", self.cur[APPS].min(n - 1) + 1),
            NOTIF if self.perms.notif => n.to_string(),
            USE if self.perms.usage => if self.by_last { "son" } else { "bugün" }.into(),
            _ => String::new(),
        };
        p.frame(r, Some(i + 1), PANES[i], &note, on);
        let q = Rect4 { x: r.x + 1, y: r.y + 1, w: r.w - 2, h: r.h - 2 };
        match i {
            SYS => self.draw_sys(p, q),
            APPS => self.draw_apps(p, q),
            NOTIF if !self.perms.notif => self.draw_grant(p, q, "Bildirim erişimi kapalı.", "notif"),
            USE if !self.perms.usage => self.draw_grant(p, q, "Kullanım erişimi kapalı.", "usage"),
            NOTIF => {
                let v = self.notifs.clone();
                self.draw_list(p, NOTIF, q, &v, "Sessiz. Bildirim yok.", |p, n, x, y, w, sel| {
                    let tw = n.time.width() as i32;
                    p.text(x, y, &n.app, sel.unwrap_or(t.cyan), None, true, w - tw - 1);
                    p.text(x + w - tw, y, &n.time, sel.unwrap_or(t.dim), None, false, tw);
                    p.text(x, y + 1, &n.text, sel.unwrap_or(t.fg), None, false, w);
                });
            }
            _ => {
                let v = self.usage.clone();
                let max = v.iter().map(|u| u.ms).max().unwrap_or(1).max(1);
                let (now, last) = (self.now, self.by_last);
                self.draw_list(p, USE, q, &v, "Bugün kayıt yok.", |p, u, x, y, w, sel| {
                    let d = if last { ago(now, u.last) } else { duration(u.ms) };
                    let dw = d.width() as i32;
                    let hot = u.ms > 3_600_000;
                    let c = if hot { t.accent } else { t.green };
                    p.text(x, y, &u.name, sel.unwrap_or(t.fg), None, true, w - dw - 1);
                    p.text(x + w - dw, y, &d, sel.unwrap_or(if last { t.dim } else { c }), None, false, dw);
                    let track = if sel.is_some() { mix(t.accent, t.bg, 0.3) } else { mix(t.bg, c, 0.25) };
                    p.bar(x, y + 1, w, u.ms as f32 / max as f32, sel.unwrap_or(c), track);
                });
            }
        }
    }

    fn draw_grant(&mut self, p: &mut Pen, q: Rect4, s: &str, which: &'static str) {
        p.text(q.x + 1, q.y, s, p.t.dim, None, false, q.w - 2);
        p.text(q.x + 1, q.y + 1, "Dokun, izni aç.", p.t.yellow, None, false, q.w - 2);
        self.hits.push((Rect4 { h: q.h.min(3), ..q }, Target::Grant(which)));
    }

    /// Two-row items with a cursor and a thumb on the frame. `sel` is the text colour of the chosen row.
    fn draw_list<T>(&mut self, p: &mut Pen, i: usize, q: Rect4, v: &[T], empty: &str, f: impl Fn(&mut Pen, &T, i32, i32, i32, Option<Color>)) {
        let vis = (q.h / 2).max(1) as usize;
        self.vis[i] = vis;
        let len = v.len();
        self.cur[i] = self.cur[i].min(len.saturating_sub(1));
        let (cur, mut off) = (self.cur[i], self.off[i].min(len.saturating_sub(vis)));
        if cur < off {
            off = cur;
        } else if cur >= off + vis {
            off = cur + 1 - vis;
        }
        self.off[i] = off;
        if len == 0 {
            p.text(q.x + 1, q.y, empty, p.t.dim, None, false, q.w - 2);
            return;
        }
        if q.h < 2 {
            return;
        }
        let t = p.t;
        for (k, o) in v.iter().enumerate().skip(off).take(vis) {
            let r = Rect4 { x: q.x, y: q.y + (k - off) as i32 * 2, w: q.w, h: 2 };
            let sel = (self.foc == i && k == cur).then_some(t.bg);
            if sel.is_some() {
                p.fill(r, t.accent);
            }
            f(p, o, r.x + 1, r.y, r.w - 2, sel);
            self.hits.push((r, Target::Row(i, k)));
        }
        if len > vis {
            let h = q.h as f32;
            let size = (h * vis as f32 / len as f32).round().max(1.0) as i32;
            let top = ((h - size as f32) * off as f32 / (len - vis) as f32).round() as i32;
            for y in top..(top + size).min(q.h) {
                p.cell(q.x + q.w, q.y + y, '┃', t.accent, None, true);
            }
        }
    }

    fn draw_apps(&mut self, p: &mut Pen, q: Rect4) {
        let t = p.t;
        let lw = 9;
        let colors = [t.yellow, t.fg, t.magenta, t.accent, t.yellow, t.cyan, t.green, t.dim];
        let fs = self.folders();
        let n = (q.h / 2).max(1) as usize;
        let at = fs.iter().position(|f| *f == self.fol).unwrap_or(0);
        let off = (at + 1).saturating_sub(n);
        for (i, &f) in fs.iter().enumerate().skip(off).take(n) {
            let r = Rect4 { x: q.x, y: q.y + (i - off) as i32 * 2, w: lw, h: 2 };
            let on = f == self.fol;
            if on {
                p.fill(r, t.raised);
            }
            p.text(r.x + 1, r.y, FOLDERS[f], if on { colors[f] } else { t.dim }, None, on, lw - 1);
            let count = if f == F_FREQ { self.apps.len().min(12) } else { self.in_folder(f).count() };
            p.text(r.x + 1, r.y + 1, &count.to_string(), t.dim, None, false, lw - 1);
            self.hits.push((r, Target::Folder(f)));
        }
        for y in 0..q.h {
            p.cell(q.x + lw, q.y + y, '│', t.line, None, false);
        }
        let v: Vec<(String, String, Color)> = self.shown().iter().map(|a| (a.name.clone(), self.meta(a), colors[self.folder_of(a)])).collect();
        let r = Rect4 { x: q.x + lw + 1, y: q.y, w: q.w - lw - 1, h: q.h };
        self.draw_list(p, APPS, r, &v, "boş", |p, a, x, y, w, sel| {
            p.text(x, y, &a.0, sel.unwrap_or(a.2), None, true, w);
            p.text(x, y + 1, &a.1, sel.unwrap_or(t.dim), None, false, w);
        });
    }

    fn draw_sys(&mut self, p: &mut Pen, q: Rect4) {
        let t = p.t;
        let s = self.sys.clone();
        let mut x = q.x + 1;
        for ch in s.time.chars() {
            let Some(d) = ch.to_digit(10) else {
                p.cell(x, q.y, '▄', t.accent, None, false);
                p.cell(x, q.y + 1, '▄', t.accent, None, false);
                x += 2;
                continue;
            };
            let on = |r: i32, c: i32| DIGITS[d as usize] >> ((5 - r) * 4 + 3 - c) & 1 == 1;
            for r in 0..3 {
                for c in 0..4 {
                    let g = match (on(r * 2, c), on(r * 2 + 1, c)) {
                        (true, true) => '█',
                        (true, false) => '▀',
                        (false, true) => '▄',
                        _ => continue,
                    };
                    p.cell(x + c, q.y + r, g, t.fg, None, false);
                }
            }
            x += 5;
        }
        p.text(q.x + 1, q.y + 3, &s.date, t.dim, None, false, 21);
        let bx = q.x + 24;
        let bw = q.w - 24 - 11;
        if bw < 2 {
            return;
        }
        let vx = bx + 4 + bw + 1;
        let low = s.battery <= 20 && !s.charging;
        let bc = if low { t.accent } else { t.green };
        let batt = format!("%{}{}", s.battery, if s.charging { "+" } else { "" });
        let ram = if s.ram_total > 0.0 { s.ram_used / s.ram_total } else { 0.0 };
        for (i, (n, v, c, l)) in [("pil", s.battery as f32 / 100.0, bc, batt), ("ram", ram, t.yellow, format!("{:.1}G", s.ram_used))].into_iter().enumerate() {
            let y = q.y + i as i32;
            p.text(bx, y, n, t.dim, None, false, 3);
            p.bar(bx + 4, y, bw, v, c, mix(t.bg, c, 0.25));
            p.text(vx, y, &l, t.fg, None, false, 5);
        }
        p.text(bx, q.y + 2, "ağ", t.dim, None, false, 3);
        let need = bw as usize * 2;
        let level = |i: usize| {
            let miss = need.saturating_sub(self.net.len());
            let from = self.net.len().saturating_sub(need);
            if i < miss { 0 } else { (self.net.get(from + i - miss).copied().unwrap_or(0.0) * 4.0).round() as u32 }
        };
        for i in 0..bw as usize {
            const L: [u32; 5] = [0, 0x40, 0x44, 0x46, 0x47];
            const R: [u32; 5] = [0, 0x80, 0xa0, 0xb0, 0xb8];
            // the lowest dots always show, as a base line
            let bits = L[level(i * 2).clamp(1, 4) as usize] | R[level(i * 2 + 1).clamp(1, 4) as usize];
            p.cell(bx + 4 + i as i32, q.y + 2, char::from_u32(0x2800 + bits).unwrap_or(' '), t.cyan, None, false);
        }
        p.text(vx, q.y + 2, &s.net, if s.net == "yok" { t.accent } else { t.fg }, None, false, 5);
        if s.alarm.is_empty() {
            p.text(bx, q.y + 3, "alarm yok", t.dim, None, false, q.w - 25);
        } else {
            let n = p.text(bx, q.y + 3, "alarm ", t.dim, None, false, 6);
            p.text(bx + n, q.y + 3, &s.alarm, t.cyan, None, false, q.w - 25 - n);
        }
    }

    fn draw_recents(&mut self, p: &mut Pen) {
        let t = p.t;
        let h = self.body_rows();
        let w = self.cols;
        let v: Vec<(i64, App)> = self.recent_list().into_iter().map(|(l, a)| (l, a.clone())).collect();
        if v.is_empty() {
            p.frame(Rect4 { x: 0, y: 0, w, h }, None, "son uygulamalar", "", true);
            p.text(3, 2, "Henüz bir şey açılmadı.", t.dim, None, false, w - 6);
            if !self.perms.usage {
                p.text(3, 3, "Kullanım erişimiyle hepsi görünür.", t.yellow, None, false, w - 6);
                self.hits.push((Rect4 { x: 0, y: 0, w, h }, Target::Grant("usage")));
            }
            return;
        }
        let cur = self.recents.unwrap_or(0).min(v.len() - 1);
        self.recents = Some(cur);
        let n = v.len().min(((h - 10) / 3 + 1).clamp(1, 6) as usize);
        let off = cur.saturating_sub(n / 2).min(v.len() - n);
        let big = h - (n as i32 - 1) * 3;
        let mut y = 0;
        for (k, (last, a)) in v.iter().enumerate().skip(off).take(n) {
            let on = k == cur;
            let r = Rect4 { x: 0, y, w, h: if on { big } else { 3 } };
            p.frame(r, Some(k + 1), &a.name, &ago(self.now, *last), on);
            if on {
                self.draw_card(p, a, Rect4 { x: 1, y: y + 1, w: w - 2, h: big - 2 });
            } else {
                p.text(2, y + 1, &self.meta_card(a), t.dim, None, false, w - 4);
            }
            self.hits.push((r, Target::Recent(k)));
            y += r.h;
        }
    }

    fn meta_card(&self, a: &App) -> String {
        let mut s = FOLDERS[self.folder_of(a)].to_string();
        if let Some(u) = self.usage.iter().find(|u| u.id == a.id) {
            s += &format!(", bugün {}", duration(u.ms));
        }
        let n = self.notifs.iter().filter(|n| n.pkg == a.pkg()).count();
        if n > 0 {
            s += &format!(", {n} bildirim");
        }
        s
    }

    /// The app's icon in half blocks. Other apps' screens can't be read without root.
    fn draw_card(&mut self, p: &mut Pen, a: &App, q: Rect4) {
        if !self.icons.contains_key(&a.id) && self.asked_icons.insert(a.id.clone()) {
            self.act(&["icon", &a.id]);
        }
        let rows = (q.h - 3).clamp(1, 16);
        // a cell is about 9×24, half a cell 9×12: 4 columns are as wide as 3 half rows are tall
        let cols = (rows * 2 * 4 / 3).min(q.w - 2);
        let rows = (cols * 3 / 8).max(1);
        let (x0, y0) = (q.x + (q.w - cols) / 2, q.y + ((q.h - 2 - rows) / 2).max(0));
        if let Some(px) = self.icons.get(&a.id) {
            let at = |c: i32, r: i32| {
                let (u, v) = ((c * 32 + 16) / cols, (r * 32 + 16) / (rows * 2));
                px[(v.clamp(0, 31) * 32 + u.clamp(0, 31)) as usize]
            };
            let col = |v: u32| (v >> 24 > 110).then(|| Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
            for r in 0..rows {
                for c in 0..cols {
                    match (col(at(c, r * 2)), col(at(c, r * 2 + 1))) {
                        (Some(a), Some(b)) => p.cell(x0 + c, y0 + r, '▀', a, Some(b), false),
                        (Some(a), None) => p.cell(x0 + c, y0 + r, '▀', a, None, false),
                        (None, Some(b)) => p.cell(x0 + c, y0 + r, '▄', b, None, false),
                        _ => {}
                    }
                }
            }
        }
        let s = self.meta_card(a);
        let sw = (s.width() as i32).min(q.w - 2);
        p.text(q.x + (q.w - sw) / 2, q.y + q.h - 1, &s, p.t.fg, None, false, q.w - 2);
    }

    fn draw_modal(&mut self, p: &mut Pen) {
        let t = p.t;
        let (x, w) = (2, self.cols - 4);
        let items = self.modal_items();
        let body_rows = self.body_rows();
        let mut cursor = None;
        let (body, y, cur, h, n);
        match &mut self.modal {
            Some(Modal::Find { q, cur: c }) => {
                *c = (*c).min(items.len().saturating_sub(1));
                let ime = if self.ime > 0 { self.ime } else { self.rows * 2 / 5 };
                n = (((self.rows - ime - 6) / 2).max(1) as usize).min(items.len());
                (body, y, cur, h) = (3, 1, *c, n as i32 * 2 + 4);
                let r = Rect4 { x, y, w, h };
                p.fill(r, t.bg);
                p.frame(r, None, "ara", &if items.is_empty() { "sonuç yok".into() } else { format!("{}/{}", *c + 1, items.len()) }, true);
                p.text(x + 2, y + 1, "/", t.accent, None, true, 1);
                let show: String = tail(q, w - 8);
                let k = p.text(x + 4, y + 1, &show, t.fg, None, true, w - 7);
                if q.is_empty() {
                    p.text(x + 6, y + 1, "uygulama ya da komut", t.dim, None, false, w - 9);
                }
                cursor = Some((x + 4 + k, y + 1));
                for i in 1..w - 1 {
                    p.cell(x + i, y + 2, '─', t.line, None, false);
                }
                self.hits.push((r, Target::ModalBody));
            }
            Some(Modal::List { title, items, cur: c, .. }) => {
                *c = (*c).min(items.len().saturating_sub(1));
                n = (((body_rows - 4) / 2).max(1) as usize).min(items.len());
                h = n as i32 * 2 + 2;
                (body, y, cur) = (1, ((body_rows - h) / 2).max(0), *c);
                let r = Rect4 { x, y, w, h };
                p.fill(r, t.bg);
                p.frame(r, None, title, "", true);
                self.hits.push((r, Target::ModalBody));
            }
            Some(Modal::Reply { app, text, q, .. }) => {
                let lines = wrap(text, (w - 6).max(4) as usize);
                let k = lines.len().min(4) as i32;
                let r = Rect4 { x, y: 1, w, h: k + 6 };
                p.fill(r, t.bg);
                p.frame(r, None, &format!("yanıtla: {app}"), "", true);
                for (i, l) in lines.iter().take(4).enumerate() {
                    p.text(x + 3, 3 + i as i32, l, t.dim, None, false, w - 6);
                }
                p.text(x + 3, 4 + k, "›", t.accent, None, true, 1);
                let c = p.text(x + 5, 4 + k, &tail(q, w - 9), t.fg, None, false, w - 8);
                self.hits.push((r, Target::ModalBody));
                p.cell(x + 5 + c, 4 + k, ' ', t.bg, Some(t.accent), false);
                return;
            }
            None => return,
        }
        let off = (cur + 1).saturating_sub(n);
        for (k, it) in items.iter().enumerate().skip(off).take(n) {
            let r = Rect4 { x: x + 1, y: y + body + (k - off) as i32 * 2, w: w - 2, h: 2 };
            if k == cur {
                p.fill(r, t.raised);
            }
            let mut cx = r.x + 2;
            for (i, ch) in it.name.chars().enumerate() {
                let hot = it.lit.contains(&i);
                let left = r.x + r.w - 1 - cx;
                cx += p.text(cx, r.y, &ch.to_string(), if hot { t.accent } else { t.fg }, None, hot, left);
            }
            p.text(r.x + 2, r.y + 1, &it.hint, t.dim, None, false, r.w - 3);
            self.hits.push((r, Target::ModalRow(k)));
        }
        if let Some((cx, cy)) = cursor {
            p.cell(cx, cy, ' ', t.bg, Some(t.accent), false);
        }
    }

    fn keys(&self) -> Vec<(Key, &'static str, &'static str)> {
        let c = |c: char, s: &'static str, l: &'static str| (Key::Ch(c), s, l);
        let (enter, esc) = ((Key::Enter, "↵", "aç"), (Key::Esc, "esc", "geri"));
        match &self.modal {
            Some(Modal::Find { .. }) => return vec![(Key::Esc, "esc", "kapat"), (Key::Up, "↑", "yukarı"), (Key::Down, "↓", "aşağı"), enter],
            Some(Modal::List { .. }) => return vec![(Key::Esc, "esc", "kapat"), (Key::Up, "↑", "yukarı"), (Key::Down, "↓", "aşağı"), (Key::Enter, "↵", "seç")],
            Some(Modal::Reply { .. }) => return vec![(Key::Esc, "esc", "vazgeç"), (Key::Enter, "↵", "gönder")],
            None => {}
        }
        if self.recents.is_some() {
            return vec![esc, c('i', "i", "menü"), c('d', "d", "çıkar"), c('/', "/", "ara"), enter];
        }
        let find = c('/', "/", "ara");
        match self.foc {
            SYS => vec![c('t', "t", "tema"), c('g', "g", "düzen"), c('w', "w", "ağ"), c('p', "p", "izinler"), find],
            APPS => vec![enter, c('i', "i", "menü"), c('f', "f", "taşı"), c('o', "o", "son"), find],
            NOTIF => vec![enter, c('r', "r", "yanıtla"), c('d', "d", "sil"), c('u', "u", "geri al"), find],
            _ => vec![enter, c('i', "i", "menü"), c('s', "s", "sırala"), c('o', "o", "son"), find],
        }
    }

    fn draw_footer(&mut self, p: &mut Pen) {
        let t = p.t;
        let y = self.body_rows();
        let (mode, mc) = match &self.modal {
            Some(Modal::Find { .. }) => ("ARA", t.yellow),
            Some(Modal::Reply { .. }) => ("YAZ", t.yellow),
            Some(Modal::List { .. }) => ("SEÇ", t.yellow),
            None if self.recents.is_some() => ("SON", t.yellow),
            None => ("NORMAL", t.green),
        };
        p.fill(Rect4 { x: 0, y, w: self.cols, h: 1 }, t.raised);
        let x = p.text(0, y, &format!(" {mode} "), t.bg, Some(mc), true, 12) + 1;
        let path = match (&self.msg, self.recents, self.foc) {
            (Some(m), ..) => m.0.clone(),
            (_, Some(_), _) => format!("{} uygulama", self.recent_list().len()),
            (_, _, APPS) => format!("{}/{}", FOLDERS[self.fol], self.shown().get(self.cur[APPS]).map_or("", |a| &a.name)),
            (_, _, f) => PANES[f].into(),
        };
        p.text(x, y, &path, if self.msg.is_some() { t.yellow } else { t.fg }, None, false, self.cols - x - 1);
        let k = self.keys();
        let n = k.len() as i32;
        for (i, (key, sym, label)) in k.into_iter().enumerate() {
            let i = i as i32;
            let (a, b) = (i * self.cols / n, (i + 1) * self.cols / n);
            p.text(a + (b - a - sym.width() as i32) / 2, y + 1, sym, t.accent, None, true, b - a);
            p.text(a + (b - a - label.width() as i32) / 2, y + 2, label, t.fg, None, false, b - a);
            self.hits.push((Rect4 { x: a, y: y + 1, w: b - a, h: 2 }, Target::Press(key)));
        }
    }
}

/// The last `w` columns of `s`, so the end you are typing stays in view.
fn tail(s: &str, w: i32) -> String {
    let mut n = 0;
    let v: Vec<char> = s
        .chars()
        .rev()
        .take_while(|c| {
            n += c.width().unwrap_or(0) as i32;
            n <= w
        })
        .collect();
    v.into_iter().rev().collect()
}

fn wrap(s: &str, w: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in s.split(' ') {
        let l = out.last_mut().unwrap();
        if !l.is_empty() && l.width() + 1 + word.width() > w {
            out.push(word.into());
        } else {
            if !l.is_empty() {
                l.push(' ');
            }
            l.push_str(word);
        }
    }
    out
}

#[cfg(test)]
mod tests;
