# beacon-uptime

Siteleri düzenli aralıklarla yoklar, durumlarını terminalde tablo olarak gösterir. Bir site art arda N kez başarısız olunca Telegram'a bir kez "düştü", yeniden yanıt verince bir kez "düzeldi" bildirimi gönderir. HTTPS sertifikasının süresi dolmaya yakınsa bir kez uyarır. Yeniden başlatıldığında kaldığı yerden devam eder.

## Çalıştırma

Rust 1.89 veya üstü (yalnızca 1.97 ile denendi) ve bir C derleyicisi gerekir. macOS'ta C derleyicisi Xcode Command Line Tools ile gelir. Program şöyle derlenebilir:

```sh
cargo build --release
cp sites.example.toml sites.toml
```

`sites.toml` içindeki siteleri düzenledikten sonra, Telegram ayarı olmadan tek seferlik kontrol yapabilirsiniz:

```sh
./target/release/beacon-uptime --once sites.toml
./target/release/beacon-uptime --once --json sites.toml
```

Sürekli izleme için bot bilgileri ortam değişkenlerinden okunur. Token'ı BotFather'dan alabilirsiniz:

```sh
export TELEGRAM_BOT_TOKEN="..."
export TELEGRAM_CHAT_ID="..."
./target/release/beacon-uptime sites.toml
```

Yerel sahte sunucularla yapılan bir denemeden kısaltılmış çıktı:

```
2026-12-24 23:24:16 UTC  watching 2 site(s), press Ctrl+C to stop
2026-12-24 23:24:20 UTC  notification failed: DOWN shop: Telegram answered HTTP 502; retrying in 1s
2026-12-24 23:24:20 UTC
SITE  STATUS  FAILURES  TIME  CHECKED  UP 24H   AVG 24H  DETAIL
shop  DOWN    2         2 ms  0s ago   60.00%   2 ms     HTTP 500, expected 200
blog  UP      0         2 ms  4s ago   100.00%  2 ms     ok

2026-12-24 23:24:21 UTC  notification sent: DOWN shop
```

Program Ctrl+C ile durdurulabilir. `UP 24H` son 24 saatte başarılı olan kontrollerin yüzdesidir, `AVG 24H` başarılı kontrollerin ortalama yanıt süresidir.

### Ayar dosyası

| Alan | Varsayılan | Sınır |
| --- | --- | --- |
| `failure_threshold` | 3 | 1 ile 100 |
| `table_interval_secs` | 60 | 1 ile 86400 |
| `certificate_warning_days` | 14 | 0 ile 365, 0 kapatır |
| `save_state` | `true` | `false` durumu diske yazmaz |
| `state_file` | ayar dosyasının yanında, `sites.toml` için `sites.state.json` | göreli yol ayar dosyasının dizinine göredir |
| `telegram.base_url` | `https://api.telegram.org` | `http://` yalnızca bu makine için |
| `site.name` | zorunlu | benzersiz, en çok 60 karakter |
| `site.url` | zorunlu | `http://` veya `https://`, kullanıcı adı ve şifre içeremez |
| `site.interval_secs` | 60 | 1 ile 86400 |
| `site.timeout_secs` | 10 | 1 ile 300 |
| `site.expected_status` | 200 | 200 ile 599 |
| `site.expected_text` | yok | 1 ile 1000 bayt, yanıtın ilk 1 MiB'ında aranır |
| `site.ca_file` | yok | bu site için gömülü kök sertifikalar yerine kullanılacak PEM dosyası |

Dosyada en çok 200 site olabilir. Tanınmayan alanlar hata sayılır.

### Çıkış kodları

| Kod | Anlamı |
| --- | --- |
| 0 | Başarılı |
| 1 | `--once` ile en az bir site kontrolü geçemedi |
| 2 | Hatalı kullanım, ayar veya çalışma hatası |

### macOS'ta arka planda çalıştırma (launchd)

**Bu bölüm denenmedi:** Geliştirme Linux'ta yapıldığı için launchd ile çalıştırılmadı. Token'ı düz metin bir dosyaya yazmamak için anahtar zincirine ekleyebilirsiniz; komut değeri sorar:

```sh
security add-generic-password -a "$USER" -s beacon-uptime-token -w
security add-generic-password -a "$USER" -s beacon-uptime-chat -w
```

`~/Library/LaunchAgents/local.beacon-uptime.plist` dosyasının içeriği şöyle olabilir. `KULLANICI` yerine kendi kullanıcı adınız gelir; programın `~/bin`, ayarın `~/beacon-uptime` altında olduğu varsayılmıştır:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>local.beacon-uptime</string>
  <key>ProgramArguments</key>
  <array>
    <string>/bin/sh</string>
    <string>-c</string>
    <string>TELEGRAM_BOT_TOKEN="$(security find-generic-password -s beacon-uptime-token -w)"
TELEGRAM_CHAT_ID="$(security find-generic-password -s beacon-uptime-chat -w)"
export TELEGRAM_BOT_TOKEN TELEGRAM_CHAT_ID
exec "$HOME/bin/beacon-uptime" "$HOME/beacon-uptime/sites.toml"</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>ThrottleInterval</key>
  <integer>60</integer>
  <key>StandardOutPath</key>
  <string>/Users/KULLANICI/beacon-uptime/tablo.log</string>
  <key>StandardErrorPath</key>
  <string>/Users/KULLANICI/beacon-uptime/olaylar.log</string>
</dict>
</plist>
```

Başlatmak ve durdurmak için şu komutlar kullanılabilir:

```sh
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.beacon-uptime.plist
launchctl bootout gui/$(id -u)/local.beacon-uptime
```

Günlük dosyaları kendiliğinden küçülmez. `table_interval_secs` değerini büyütmek `tablo.log` dosyasının büyümesini yavaşlatır.

## Nasıl çalışır

- **Yoklama:** Her sitenin kendi iş parçacığı vardır, bu yüzden yavaş bir site diğerlerini geciktirmez. `GET` isteği gönderilir ve durum koduna bakılır. `expected_text` yazılmışsa gövdenin ilk 1 MiB'ı okunup metin aranır; büyük küçük harf ayrımı yapılır. Zaman aşımı DNS sorgusundan okunan son bayta kadar bütün isteği kapsar.
- **Karar:** Site `PENDING` durumunda başlar. Eşiğin altındaki hatalarda `FAILING`, eşikte `DOWN` olur. Tek başarılı kontrol siteyi `UP` yapar ve sayacı sıfırlar. Bildirim yalnızca `DOWN` durumuna girerken ve bu durumdan çıkarken üretilir.
- **Bildirim:** Düşüş mesajında ilk hatanın saati, düzelme mesajında düzelme saati ve kesinti süresi yazar. Mesajlar ayrı bir iş parçacığındaki kuyruktan sırayla gönderilir. Gönderim başarısız olursa 1 saniyeden başlayıp 60 saniyeye kadar uzayan aralıklarla, kabul edilene dek yeniden denenir. Telegram `retry_after` ile süre isterse o kadar beklenir (en çok 24 saat). Yanlış token veya sohbet kimliği gibi kalıcı hatalarda neyin düzeltileceği stderr'e yazılır ve 30 dakika beklenir; düzeltip programı yeniden başlatınca bekleyen mesajlar hemen gönderilir. Kontroller bu sırada sürer.
- **Durum dosyası:** Süren kesintiler, gönderilmemiş bildirimler, 24 saatlik istatistikler ve uyarılan sertifikalar JSON olarak saklanır. Kesinti ve bildirim değişiklikleri hemen, istatistikler en geç 60 saniyede yazılır. Yeni içerik önce geçici dosyaya yazılıp sonra tek adımda eskisinin yerine geçer. Bozuk dosya `.corrupt` ekiyle kenara alınır ve program boş durumla sürer. Dosya yazılamıyorsa uyarı verilir, kontroller sürer. `.lock` dosyası aynı durumu iki programın birden kullanmasını önler. Token ve sohbet kimliği dosyaya yazılmaz.
- **Sertifika:** HTTPS sitelerinde başarılı bir kontrolden sonra, en çok saatte bir kez, ayrı bir bağlantıyla sertifikanın bitiş tarihi okunur. Her sertifika için tek uyarı gönderilir; yenilenen sertifika yeniden izlenir.
- **Tek kontrol:** `--once` durum dosyasını okuyup istatistikleri gösterir, dosyayı değiştirmez ve bildirim göndermez.
- **Tablo:** Bir sitenin durumu değiştiğinde ve her `table_interval_secs` süresinde yazılır. Yakın zamanlı değişiklikler (0,2 saniye) tek tabloda toplanır. Açılışta ilk sonuçlar birlikte gösterilir; yavaş bir site ilk tabloyu en çok 2 saniye bekletir ve gelene kadar `PENDING` görünür. Tablolar ve iletiler UTC saatiyle yazılır. Tablo stdout'a, diğer iletiler stderr'e gider. İkisi de ayrı iş parçacıklarında yazıldığı için dolu bir boru veya Ctrl+S ile duraklatılmış terminal kontrolleri ve bildirimleri bekletmez; bu sırada biriken fazla çıktı atılır. stdout kapanırsa program 2 koduyla çıkar.
- **Gizlilik:** HTTP hatalarının metinleri sabittir; kütüphanenin URL içerebilen iletileri kullanılmaz. Ayar dosyasındaki bir hatada satır ve biliniyorsa alan adı yazılır, dosyadaki değer veya tanınmayan anahtar yazılmaz. Token ve sohbet kimliği hiçbir çıktıya yazılmaz.

Kod `src/` altında konuya göre ayrılmıştır: `probe` yoklar, `health` karar verir, `notifier` ve `telegram` haber verir, `state` diske yazar, `certificate` sertifikayı okur, `watch` ve `once` bunları birleştirir.

## Testler

```sh
cargo test --locked
```

Testler yalnızca `127.0.0.1` üzerindeki sahte sunucuları ve boş portları kullanır, gerçek Telegram'a bağlanmaz.

## Sınırlar

- Yeniden başlatmada yalnızca bildirilmiş kesintiler korunur; eşiğe ulaşmamış hata sayacı sıfırlanır. Ani durmada son 60 saniyenin istatistikleri kaybolabilir. Adı veya URL'si değiştirilen site yeni site sayılır.
- Kesinti süresi programın kapalı kaldığı zamanı da içerir. Site o arada düzeldiyse düzelme saati, programın bunu gördüğü ilk kontroldür.
- 24 saatlik istatistik 15 dakikalık dilimlerle tutulur, bu yüzden pencere 23 saat 45 dakika ile 24 saat arasında oynar. Yüzde, süreye değil kontrol sayısına göredir.
- **TASK.md'deki "exactly once" isteği her durumda garanti edilemez.** Program her düşüş ve düzelme için tek bildirim üretir. Ancak program tam teslim ile kayıt arasında kesilirse ya da Telegram mesajı kabul ettiği hâlde yanıtı 60 saniyede gelmezse veya yolda kaybolursa, mesajın ulaşıp ulaşmadığı bilinemez; yeniden deneme aynı mesajı ikinci kez gönderebilir. Telegram API'si bunu önleyecek bir anahtar sunmaz. Program burada kaybolan bildirim yerine olası tekrarı tercih eder.
- Kuyrukta 1000 mesaj birikirse yenileri atılır ve bu stderr'e yazılır.
- `expected_text` yoksa gövde okunmaz ve yarıda kesilen gövde fark edilmez. Metin UTF-8 olarak aranır, başka karakter kodlaması çevrilmez. Yönlendirmeler izlenmez, `expected_status = 301` gibi beklenen kod olarak yazılabilir.
- HTTPS için programa gömülü Mozilla kök sertifikaları kullanılır. Yalnızca işletim sistemine eklenmiş özel sertifikalar kabul edilmez; böyle siteler için `ca_file` yazılabilir.
- Sertifika tarihi vekil sunucu kullanılmadan, doğrudan bağlantıyla okunur. Doğrudan erişim yoksa bu uyarı çalışmaz ve nedeni saatte bir stderr'e yazılır.
- `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` ve `NO_PROXY` ortam değişkenleri uygulanır; vekil sunucu varsa sonuç onun üzerinden görülen durumdur.
- Bildirim metnine sitenin URL'si eklenir. URL'de gizli bir parametre varsa Telegram'a gider.
- Bilgisayar uykudayken kontrol yapılmaz. Arka plan hizmeti kendiliğinden kurulmaz.
- **Denenmedi:** Program Linux'ta derlenip çalıştırıldı; macOS'ta (Apple Silicon) ve launchd ile denenmedi. Kodda macOS'a özgü bölüm yoktur. Gerçek Telegram'a mesaj gönderilmedi. HTTPS yalnızca testin ürettiği sertifikalarla ve yerel sunucuyla denendi; geliştirme ortamının ağı kısıtlı olduğundan internetteki gerçek bir HTTPS sitesi denenmedi.
