//! Made-up apps and notifications for trying the screen without a phone.
use panecrab_core::model::*;
use panecrab_core::ui::Ui;

pub const NOW: i64 = 1_800_000_000_000;

fn rec(rows: &[&[&str]]) -> String {
    rows.iter().map(|r| r.join(&FS.to_string())).collect::<Vec<_>>().join(&RS.to_string())
}

pub fn fill(ui: &mut Ui) {
    ui.tick(NOW);
    ui.set_perms(Perms { home: true, notif: true, usage: true });
    ui.set_apps(&rec(&[
        &["com.whatsapp/.Main#0", "WhatsApp", "4", "0"],
        &["org.telegram.messenger/.Main#0", "Telegram", "-1", "0"],
        &["com.instagram.android/.Main#0", "Instagram", "4", "0"],
        &["org.schabi.newpipe/.Main#0", "NewPipe", "2", "0"],
        &["com.spotify.music/.Main#0", "Spotify", "1", "0"],
        &["org.mozilla.firefox/.App#0", "Firefox", "7", "0"],
        &["com.termux/.Main#0", "Termux", "-1", "0"],
        &["org.fossify.gallery/.Main#0", "Galeri", "3", "0"],
        &["org.fossify.notes/.Main#0", "Notlar", "7", "0"],
        &["com.supercell.clash/.Main#0", "Clash Royale", "0", "0"],
        &["org.mapsme/.Main#0", "Haritalar ve Çevrimdışı Yol Tarifi Uygulaması", "6", "0"],
        &["com.emoji/.Main#0", "日本語 🦀 Test", "-1", "0"],
        &["foundation.e.camera/.Main#0", "Kamera", "-1", "1"],
        &["com.android.settings/.Settings#0", "Ayarlar", "-1", "1"],
        &["com.android.dialer/.Main#0", "Telefon", "-1", "1"],
        &["com.android.deskclock/.Main#0", "Saat", "-1", "1"],
        &["com.android.calculator2/.Calc#0", "Hesap Makinesi", "-1", "1"],
    ]));
    ui.set_notifs(&rec(&[
        &["k1", "com.whatsapp", "WhatsApp", "Ece: fotoğrafları attım, bak", "22:37", "1"],
        &["k2", "com.whatsapp", "WhatsApp", "Emre: maç kaçta başlıyor? Bu akşam gelmeyi düşünüyorum, sen de gelecek misin?", "22:03", "1"],
        &["k3", "com.github", "GitHub", "CI: build #42 geçti", "21:05", "0"],
        &["k4", "com.spotify.music", "Spotify", "Haftalık keşif listen hazır", "19:50", "0"],
    ]));
    let ago = |m: i64| (NOW - m * 60_000).to_string();
    ui.set_usage(&rec(&[
        &["com.instagram.android", "5400000", &ago(41)],
        &["com.whatsapp", "2900000", &ago(12)],
        &["org.schabi.newpipe", "2100000", &ago(95)],
        &["org.mozilla.firefox", "1500000", &ago(4)],
        &["com.termux", "300000", &ago(180)],
    ]));
    for i in 0..64 {
        let x = i as f32;
        ui.push_net((3000.0 * (1.0 + (x * 0.7).sin() * (x * 0.23).cos()).powi(4)) as i64);
    }
    ui.set_sys(Sys {
        time: "22:41".into(), date: "çarşamba 23 ara".into(), alarm: "07:15".into(), battery: 71, charging: false,
        ram_used: 3.1, ram_total: 5.6, net: "wifi".into(),
    });
    let px = (0..1024).map(|i| {
        let (x, y) = ((i % 32) as f32 - 15.5, (i / 32) as f32 - 15.5);
        let r = (x * x + y * y).sqrt();
        if r > 15.5 { 0 } else if r < 7.0 { 0xffff_d84a } else if x > y { 0xffff_7139 } else { 0xff59_2acb }
    }).collect();
    ui.set_icon("org.mozilla.firefox/.App#0", px);
    ui.take_actions();
}
