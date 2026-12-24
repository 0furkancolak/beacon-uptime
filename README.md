# beacon-uptime

Siteleri düzenli aralıklarla yoklar, durumlarını terminalde tablo olarak gösterir. Bir site art arda N kez başarısız olunca Telegram'a bir kez "düştü", yeniden yanıt verince bir kez "düzeldi" bildirimi gönderir.

## Çalıştırma

Güncel kararlı Rust (1.97 ile denendi) ve bir C derleyicisi gerekir. macOS'ta C derleyicisi Xcode Command Line Tools ile gelir. Program şöyle derlenebilir:

```sh
cargo build --release
cp sites.example.toml sites.toml
```

`sites.toml` içindeki siteleri düzenledikten sonra, Telegram ayarı olmadan tek seferlik kontrol yapabilirsiniz:

```sh
./target/release/beacon-uptime --once sites.toml
```

Sürekli izleme için bot bilgileri ortam değişkenlerinden okunur. Token'ı BotFather'dan alabilirsiniz:

```sh
export TELEGRAM_BOT_TOKEN="..."
export TELEGRAM_CHAT_ID="..."
./target/release/beacon-uptime sites.toml
```

Yerel sahte sunucularla yapılan bir denemeden kısaltılmış çıktı:

```
2026-12-24 22:24:36 UTC  watching 2 site(s), press Ctrl+C to stop
2026-12-24 22:24:39 UTC
SITE  STATUS   FAILURES  TIME  CHECKED  DETAIL
shop  FAILING  2         1 ms  1s ago   HTTP 500, expected 200
blog  DOWN     3         1 ms  0s ago   HTTP 500, expected 200

2026-12-24 22:24:39 UTC  notification failed: DOWN blog: Telegram answered HTTP 502; retrying in 1s
2026-12-24 22:24:40 UTC  notification sent: DOWN blog
```

Program Ctrl+C ile durdurulabilir.

### Ayar dosyası

| Alan | Varsayılan | Sınır |
| --- | --- | --- |
| `failure_threshold` | 3 | 1 ile 100 |
| `table_interval_secs` | 60 | 1 ile 86400 |
| `telegram.base_url` | `https://api.telegram.org` | `http://` yalnızca bu makine için |
| `site.name` | zorunlu | benzersiz, en çok 60 karakter |
| `site.url` | zorunlu | `http://` veya `https://`, kullanıcı adı ve şifre içeremez |
| `site.interval_secs` | 60 | 1 ile 86400 |
| `site.timeout_secs` | 10 | 1 ile 300 |
| `site.expected_status` | 200 | 200 ile 599 |

Dosyada en çok 200 site olabilir. Tanınmayan alanlar hata sayılır.

### Çıkış kodları

| Kod | Anlamı |
| --- | --- |
| 0 | Başarılı |
| 1 | `--once` ile en az bir site kontrolü geçemedi |
| 2 | Hatalı kullanım, ayar veya çalışma hatası |

## Nasıl çalışır

- **Yoklama:** Her sitenin kendi iş parçacığı vardır, bu yüzden yavaş bir site diğerlerini geciktirmez. `GET` isteği gönderilir ve yalnızca durum koduna bakılır. Zaman aşımı DNS sorgusundan yanıt başlıklarına kadar bütün isteği kapsar.
- **Karar:** Site `PENDING` durumunda başlar. Eşiğin altındaki hatalarda `FAILING`, eşikte `DOWN` olur. Tek başarılı kontrol siteyi `UP` yapar ve sayacı sıfırlar. Bildirim yalnızca `DOWN` durumuna girerken ve bu durumdan çıkarken üretilir.
- **Bildirim:** Mesajlar ayrı bir iş parçacığındaki kuyruktan sırayla gönderilir. Gönderim başarısız olursa 1 saniyeden başlayıp 60 saniyeye kadar uzayan aralıklarla, kabul edilene dek yeniden denenir. Kontroller bu sırada sürer.
- **Tablo:** Bir sitenin durumu değiştiğinde ve her `table_interval_secs` süresinde yazılır. Yakın zamanlı değişiklikler (0,2 saniye) tek tabloda toplanır. Açılışta ilk sonuçlar birlikte gösterilir; yavaş bir site ilk tabloyu en çok 2 saniye bekletir ve gelene kadar `PENDING` görünür. Tablolar ve iletiler UTC saatiyle yazılır. Tablo stdout'a, diğer iletiler stderr'e gider. İkisi de ayrı iş parçacıklarında yazıldığı için dolu bir boru veya Ctrl+S ile duraklatılmış terminal kontrolleri ve bildirimleri bekletmez; bu sırada biriken fazla çıktı atılır. stdout kapanırsa program 2 koduyla çıkar.
- **Gizlilik:** HTTP hatalarının metinleri sabittir; kütüphanenin URL içerebilen iletileri kullanılmaz. Ayar dosyasındaki bir hatada satır ve biliniyorsa alan adı yazılır, dosyadaki değer veya tanınmayan anahtar yazılmaz. Token ve sohbet kimliği hiçbir çıktıya yazılmaz.

Kod `src/` altında konuya göre ayrılmıştır: `probe` yoklar, `health` karar verir, `notifier` ve `telegram` haber verir, `watch` bunları birleştirir.

## Testler

```sh
cargo test --locked
```

Testler yalnızca `127.0.0.1` üzerindeki sahte sunucuları ve boş portları kullanır, gerçek Telegram'a bağlanmaz.

## Sınırlar

- Durum diske yazılmaz. Program yeniden başlarsa sayaçlar sıfırlanır: hâlâ kapalı olan site için yeniden "düştü" bildirimi gider, program kapalıyken düzelen site için "düzeldi" bildirimi gitmez. Ctrl+C sırasında kuyrukta bekleyen bildirimler kaybolur.
- **TASK.md'deki "exactly once" isteği her durumda garanti edilemez.** Program her düşüş ve düzelme için tek bildirim üretir. Ancak Telegram mesajı kabul ettiği hâlde yanıtı 60 saniyede gelmezse veya yolda kaybolursa, mesajın ulaşıp ulaşmadığı bilinemez; yeniden deneme aynı mesajı ikinci kez gönderebilir. Telegram API'si bunu önleyecek bir anahtar sunmaz. Program burada kaybolan bildirim yerine olası tekrarı tercih eder.
- Yanlış token gibi kalıcı hatalar da sürekli yeniden denenir ve stderr'e yazılır. Kuyrukta 1000 mesaj birikirse yenileri atılır ve bu da yazılır. Telegram'ın `retry_after` değeri okunmaz.
- Geciken Telegram bildiriminde olayın saati yazmaz; saat yalnızca program çıktısındadır.
- Yanıt gövdesi okunmaz; içerik denetlenmez, gövdesi yarıda kesilen yanıt fark edilmez. Yönlendirmeler izlenmez, `expected_status = 301` gibi beklenen kod olarak yazılabilir.
- HTTPS için programa gömülü Mozilla kök sertifikaları kullanılır. Yalnızca işletim sistemine eklenmiş özel sertifikalar kabul edilmez.
- `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` ve `NO_PROXY` ortam değişkenleri uygulanır; vekil sunucu varsa sonuç onun üzerinden görülen durumdur.
- Bildirim metnine sitenin URL'si eklenir. URL'de gizli bir parametre varsa Telegram'a gider.
- Bilgisayar uykudayken kontrol yapılmaz. Arka plan hizmeti (launchd) kurulumu yoktur.
- **Denenmedi:** Program Linux'ta derlenip çalıştırıldı; macOS'ta (Apple Silicon) denenmedi. Kodda macOS'a özgü bölüm yoktur. Gerçek Telegram'a mesaj gönderilmedi. Geliştirme ortamının ağı kısıtlı olduğundan geçerli sertifikalı bir HTTPS sitesinin başarılı kontrolü de denenmedi; geçersiz sertifikanın reddedildiği görüldü.
