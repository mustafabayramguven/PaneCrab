use ratatui::style::Color;

#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub light: bool,
    pub bg: Color,
    pub raised: Color,
    pub fg: Color,
    pub dim: Color,
    pub line: Color,
    pub accent: Color,
    pub yellow: Color,
    pub green: Color,
    pub cyan: Color,
    pub magenta: Color,
}

const fn c(v: u32) -> Color {
    Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const THEMES: [Theme; 4] = [
    Theme { name: "siyah", light: false, bg: c(0x000000), raised: c(0x1c1c1c), fg: c(0xf4f0ee), dim: c(0x9a9290), line: c(0x4a4443),
        accent: c(0xff7a5c), yellow: c(0xedc274), green: c(0xa9c98a), cyan: c(0x86c9c0), magenta: c(0xd9a0c4) },
    Theme { name: "kabuk", light: false, bg: c(0x241317), raised: c(0x3a2127), fg: c(0xf3e0d6), dim: c(0xb08f88), line: c(0x74514f),
        accent: c(0xff7a5c), yellow: c(0xedc274), green: c(0xa9c98a), cyan: c(0x86c9c0), magenta: c(0xd9a0c4) },
    Theme { name: "kâğıt", light: true, bg: c(0xf7efe2), raised: c(0xe6d9c5), fg: c(0x2c1a17), dim: c(0x755c52), line: c(0xb39c8a),
        accent: c(0xb8391d), yellow: c(0x855800), green: c(0x4c6b22), cyan: c(0x1c6a66), magenta: c(0x8c3a72) },
    Theme { name: "deniz", light: false, bg: c(0x0f2b2e), raised: c(0x1d4447), fg: c(0xdff0e8), dim: c(0x8db0ab), line: c(0x3f6a6b),
        accent: c(0xff9478), yellow: c(0xf0d08a), green: c(0xa6d8a0), cyan: c(0x8fdcd6), magenta: c(0xd8b4e0) },
];

pub fn rgb(c: Color) -> u32 {
    match c {
        Color::Rgb(r, g, b) => 0xff00_0000 | (r as u32) << 16 | (g as u32) << 8 | b as u32,
        _ => 0,
    }
}

/// `t` = 0 gives `a`, 1 gives `b`.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let (a, b) = (rgb(a), rgb(b));
    let m = |s: u32| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        (x + (y - x) * t) as u8
    };
    Color::Rgb(m(16), m(8), m(0))
}
