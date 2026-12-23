//! What Kotlin tells the core, and small text helpers.

/// Field and record separators of the strings that cross JNI.
pub const FS: char = '\u{1f}';
pub const RS: char = '\u{1e}';

#[derive(Clone, Default)]
pub struct App {
    /// "package/activity#user"
    pub id: String,
    pub name: String,
    pub fold: String,
    pub cat: i32,
    pub sys: bool,
}

impl App {
    pub fn pkg(&self) -> &str {
        pkg_of(&self.id)
    }
}

pub fn pkg_of(id: &str) -> &str {
    id.split('/').next().unwrap_or(id)
}

#[derive(Clone, Default)]
pub struct Notif {
    pub key: String,
    pub pkg: String,
    pub app: String,
    pub text: String,
    pub time: String,
    pub reply: bool,
}

#[derive(Clone, Default)]
pub struct Usage {
    pub id: String,
    pub name: String,
    pub ms: i64,
    pub last: i64,
}

#[derive(Clone, Default)]
pub struct Sys {
    pub time: String,
    pub date: String,
    pub alarm: String,
    pub battery: i32,
    pub charging: bool,
    pub ram_used: f32,
    pub ram_total: f32,
    pub net: String,
}

#[derive(Clone, Copy, Default)]
pub struct Perms {
    pub home: bool,
    pub notif: bool,
    pub usage: bool,
}

pub fn records(s: &str) -> impl Iterator<Item = Vec<&str>> {
    s.split(RS).filter(|r| !r.is_empty()).map(|r| r.split(FS).collect())
}

/// Lower case without Turkish letters, so "sikayet" finds "Şikâyet".
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'İ' | 'I' | 'ı' => 'i'.to_lowercase(),
            c => c.to_lowercase(),
        })
        .map(|c| match c {
            'ş' => 's',
            'ğ' => 'g',
            'ü' | 'û' => 'u',
            'ö' => 'o',
            'ç' => 'c',
            'â' => 'a',
            'î' => 'i',
            c => c,
        })
        .collect()
}

/// Subsequence match. Returns a score and the matched character positions.
pub fn fuzzy(query: &str, folded: &str) -> Option<(f32, Vec<usize>)> {
    let mut q = query.chars().filter(|c| !c.is_whitespace()).peekable();
    let (mut score, mut last, mut hits, mut prev) = (0.0, usize::MAX - 1, vec![], ' ');
    for (i, c) in folded.chars().enumerate() {
        if q.peek() == Some(&c) {
            q.next();
            score += if i == 0 { 6.0 } else if last + 1 == i { 4.0 } else if !prev.is_alphanumeric() { 3.0 } else { 1.0 };
            last = i;
            hits.push(i);
        }
        prev = c;
    }
    q.peek().is_none().then(|| (score - folded.chars().count() as f32 * 0.1, hits))
}

pub fn ago(now: i64, then: i64) -> String {
    let m = (now - then).max(0) / 60_000;
    match m {
        0 => "az önce".into(),
        1..=59 => format!("{m} dk önce"),
        60..=1439 => format!("{} sa önce", m / 60),
        _ => format!("{} gün önce", m / 1440),
    }
}

pub fn duration(ms: i64) -> String {
    let m = ms / 60_000;
    if m >= 60 { format!("{}sa {:02}dk", m / 60, m % 60) } else if m > 0 { format!("{m} dk") } else { "<1 dk".into() }
}
