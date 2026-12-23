//! JNI surface for `dev.panecrab.Core`. Every call comes from the Android main thread.

pub mod model;
pub mod theme;
pub mod ui;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{LazyLock, Mutex};

use jni::objects::{JClass, JIntArray, JString};
use jni::sys::{jboolean, jfloat, jint, jlong, jstring, JNI_FALSE};
use jni::JNIEnv;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

use model::{Perms, Sys};
use theme::rgb;
use ui::{Key, Ui};

struct State {
    ui: Ui,
    buf: Buffer,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { ui: Ui::default(), buf: Buffer::empty(Rect::new(0, 0, 44, 33)) }));

/// A panic must not take the home screen down: close whatever was open and carry on.
fn with<R>(fallback: R, f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = STATE.lock().unwrap_or_else(|p| p.into_inner());
    match catch_unwind(AssertUnwindSafe(|| f(&mut s))) {
        Ok(r) => r,
        Err(_) => {
            let _ = catch_unwind(AssertUnwindSafe(|| s.ui.home()));
            fallback
        }
    }
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(|s| s.into()).unwrap_or_default()
}

fn on(b: jboolean) -> bool {
    b != JNI_FALSE
}

macro_rules! export {
    ($name:ident, |$s:ident $(, $a:ident : $t:ty)*| $body:expr) => {
        #[no_mangle]
        pub extern "system" fn $name(_env: JNIEnv, _c: JClass $(, $a: $t)*) {
            with((), |$s| $body)
        }
    };
}

macro_rules! export_text {
    ($name:ident, |$s:ident, $a:ident| $body:expr) => {
        #[no_mangle]
        pub extern "system" fn $name(mut env: JNIEnv, _c: JClass, a: JString) {
            let $a = text(&mut env, &a);
            with((), |$s| $body)
        }
    };
}

export_text!(Java_dev_panecrab_Core_load, |s, a| s.ui.load(&a));
export_text!(Java_dev_panecrab_Core_apps, |s, a| s.ui.set_apps(&a));
export_text!(Java_dev_panecrab_Core_notifs, |s, a| s.ui.set_notifs(&a));
export_text!(Java_dev_panecrab_Core_usage, |s, a| s.ui.set_usage(&a));
export_text!(Java_dev_panecrab_Core_query, |s, a| s.ui.set_query(&a));
export_text!(Java_dev_panecrab_Core_key, |s, a| if let Some(k) = Key::parse(&a) {
    s.ui.key(k)
});

export!(Java_dev_panecrab_Core_net, |s, rate: jlong| s.ui.push_net(rate));
export!(Java_dev_panecrab_Core_perms, |s, home: jboolean, notif: jboolean, usage: jboolean| s.ui.set_perms(Perms { home: on(home), notif: on(notif), usage: on(usage) }));
export!(Java_dev_panecrab_Core_ime, |s, rows: jint| s.ui.set_ime(rows));
export!(Java_dev_panecrab_Core_tap, |s, x: jint, y: jint| s.ui.tap(x, y));
export!(Java_dev_panecrab_Core_longPress, |s, x: jint, y: jint| s.ui.long_press(x, y));
export!(Java_dev_panecrab_Core_scroll, |s, x: jint, y: jint, n: jint| s.ui.scroll(x, y, n));
export!(Java_dev_panecrab_Core_swipe, |s, x: jint, y: jint, d: jint| s.ui.swipe(x, y, d));
export!(Java_dev_panecrab_Core_home, |s| s.ui.home());
export!(Java_dev_panecrab_Core_flush, |s| s.ui.flush());
export!(Java_dev_panecrab_Core_tick, |s, now: jlong| s.ui.tick(now));

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_dev_panecrab_Core_sys(
    mut env: JNIEnv, _c: JClass, time: JString, date: JString, alarm: JString, net: JString,
    battery: jint, charging: jboolean, ram_used: jfloat, ram_total: jfloat,
) {
    let sys = Sys {
        time: text(&mut env, &time),
        date: text(&mut env, &date),
        alarm: text(&mut env, &alarm),
        net: text(&mut env, &net),
        battery,
        charging: on(charging),
        ram_used,
        ram_total,
    };
    with((), |s| s.ui.set_sys(sys));
}

#[no_mangle]
pub extern "system" fn Java_dev_panecrab_Core_shortcuts(mut env: JNIEnv, _c: JClass, id: JString, blob: JString) {
    let (id, blob) = (text(&mut env, &id), text(&mut env, &blob));
    with((), |s| s.ui.set_shortcuts(&id, &blob));
}

#[no_mangle]
pub extern "system" fn Java_dev_panecrab_Core_icon(mut env: JNIEnv, _c: JClass, id: JString, px: JIntArray) {
    let id = text(&mut env, &id);
    let mut v = vec![0i32; env.get_array_length(&px).unwrap_or(0).max(0) as usize];
    if env.get_int_array_region(&px, 0, &mut v).is_ok() {
        with((), |s| s.ui.set_icon(&id, v.into_iter().map(|p| p as u32).collect()));
    }
}

#[no_mangle]
pub extern "system" fn Java_dev_panecrab_Core_back(_env: JNIEnv, _c: JClass) -> jboolean {
    with(false, |s| s.ui.back()) as jboolean
}

#[no_mangle]
pub extern "system" fn Java_dev_panecrab_Core_resize(_env: JNIEnv, _c: JClass, cols: jint, rows: jint) {
    with((), |s| {
        let (w, h) = (cols.clamp(20, 400), rows.clamp(12, 400));
        s.buf = Buffer::empty(Rect::new(0, 0, w as u16, h as u16));
        s.ui.resize(w, h);
    });
}

#[no_mangle]
pub extern "system" fn Java_dev_panecrab_Core_nextWake(_env: JNIEnv, _c: JClass) -> jlong {
    with(-1, |s| s.ui.next_wake())
}

/// Bit 31..8: background colour of the theme, bit 0: light theme.
#[no_mangle]
pub extern "system" fn Java_dev_panecrab_Core_theme(_env: JNIEnv, _c: JClass) -> jlong {
    with(0, |s| {
        let t = s.ui.theme();
        (rgb(t.bg) as i64) << 8 | t.light as i64
    })
}

/// Next action for Kotlin as fields split by U+001F, or null.
#[no_mangle]
pub extern "system" fn Java_dev_panecrab_Core_actions(env: JNIEnv, _c: JClass) -> jstring {
    // U+001D separates whole actions; the saved state inside one uses U+001E itself
    let v = with(vec![], |s| s.ui.take_actions());
    if v.is_empty() {
        return std::ptr::null_mut();
    }
    env.new_string(v.join("\u{1d}")).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// Fills `out` with [code point | bold << 24, foreground, background] per cell. True while animating.
#[no_mangle]
pub extern "system" fn Java_dev_panecrab_Core_draw(env: JNIEnv, _c: JClass, now: jlong, out: JIntArray) -> jboolean {
    let mut cells: Vec<i32> = vec![];
    let moving = with(false, |s| {
        s.ui.tick(now);
        let m = s.ui.draw(&mut s.buf);
        cells.reserve(s.buf.content.len() * 3);
        for c in &s.buf.content {
            let ch = c.symbol().chars().next().unwrap_or(' ') as u32;
            cells.push((ch | (c.modifier.contains(Modifier::BOLD) as u32) << 24) as i32);
            cells.push(rgb(c.fg) as i32);
            cells.push(rgb(c.bg) as i32);
        }
        m
    });
    if env.get_array_length(&out).unwrap_or(0) as usize >= cells.len() {
        let _ = env.set_int_array_region(&out, 0, &cells);
    }
    moving as jboolean
}
