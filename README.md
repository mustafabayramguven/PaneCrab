# PaneCrab

Android için TUI ana ekran. btop ve lazygit düzeni, ama başparmak için. Root gerekmez.

- **Dört panel:** `1` sistem, `2` uygulama, `3` bildirim, `4` kullanım. Odaklanan panel büyür.
- **Dokunma:** ilk dokunuş seçer, ikincisi açar. Uzun basınca uygulama menüsü gelir.
- **Alt satır:** seçili şeye göre değişen tuşlar. Fiziksel klavyede aynı harfler çalışır.
- **Kaydırma:** uygulamalarda yana kaydırınca klasör değişir, bildirimde silinir (5 saniye içinde `u` geri alır).
- **Arama (`/`):** Türkçe harf ayırmaz, `sikayet` yazınca `Şikâyet` bulunur.
- **Temalar:** siyah (`#000000`), kabuk, kâğıt, deniz.

## Root'suz neler olmuyor

| İstek | Android neden izin vermiyor | PaneCrab ne yapıyor |
|---|---|---|
| Sistemin recents ekranının yerine geçmek | Recents'i yalnızca ROM'un seçtiği uygulama çizebilir | Kendi "son" ekranı var (`o`), sistemin hareketi eski ekranı açar |
| Diğer uygulamaların ekran görüntüsü | Sistem izni ister | Seçili uygulamanın simgesi yarım bloklarla çizilir |
| Süreç listesi, durdurma, dondurma | Uygulamalar birbirinin sürecini göremez | Bugünkü ekran süresi; durdurmak için uygulama bilgisi açılır |
| Wifi'yi doğrudan kapatma | Android 10'dan beri kapalı | Sistemin internet paneli açılır |

## İzinler

`1` paneline dokun, sonra `p`.

- **Varsayılan launcher:** uygulama kısayolları da bununla gelir.
- **Bildirim erişimi:** bildirim paneli.
- **Kullanım erişimi:** ekran süresi ve son uygulamalar.

Anahtar griyse Android, dosyadan kurulan uygulamayı kısıtlamıştır: Uygulama bilgisi → ⋮ → Kısıtlanmış ayarlara izin ver.

İnternet izni yok. Hiçbir veri telefondan çıkmaz.

## Yapı

```
core/      Rust + ratatui: durum, arama, düzen, çizim (JNI ile)
android/   Kotlin kabuk: hücreleri çizen tek View, uygulama listesi, bildirimler, kullanım
```

Kotlin olayları Rust'a verir, Rust hücreleri ve yapılacak işleri (`open`, `dismiss`, `settings`…) geri döner. AndroidX yok, Compose yok.

Launcher öndeyken sistem paneli 2 saniyede bir yenilenir. Başka uygulama açıkken hiçbir şey çalışmaz.

## Bilgisayarda deneme

Aynı ekran, örnek veriyle, kendi terminalinde:

```sh
cd core
cargo run --example desk
cargo test
```

## Derleme

GitHub Actions `main`'e her push'ta APK üretir ve Releases'a koyar (`v0.1.<build no>`).

İmza: secret yoksa her build farklı bir debug anahtarıyla imzalanır, yani yeni sürümden önce eskisini kaldırman gerekir. Üst üste kurulsun istersen:

```sh
keytool -genkeypair -keystore pane.jks -alias pane -keyalg RSA -keysize 4096 -validity 10000
base64 -w0 pane.jks   # → PANE_KEYSTORE_B64 secret'ı
```

ve `PANE_KS_PASS` secret'ına şifreyi koy.

Yazı tipi: [Iosevka](https://github.com/be5invis/Iosevka), SIL OFL 1.1 (`assets/iosevka-LICENSE.txt`).
