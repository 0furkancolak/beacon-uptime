<img src="assets/logo/logo.svg" width="128" height="128" alt="Işık saçan deniz feneri">

# beacon-uptime

[English](README.en.md)

Siteleri, portları ve alan adlarını düzenli aralıklarla yoklar, durumlarını terminalde gösterir. Bir site art arda N kez başarısız olunca bir kez "düştü", yeniden yanıt verince bir kez "düzeldi" bildirimi gönderir. Bildirimler Telegram'a, ntfy'ye, Slack veya Discord uyumlu bir adrese ya da genel bir webhook'a gidebilir. Yeniden başlatıldığında kaldığı yerden devam eder.

## Kurulum

**macOS ve Linux**, [Homebrew](https://brew.sh) ile. Mac paketi Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install 0furkancolak/tap/beacon-uptime
```

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install beacon-uptime
```

Kurulum dosyaları [son sürümün sayfasında](https://github.com/0furkancolak/beacon-uptime/releases/latest): Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`. Windows dosyası imzasız olduğu için ilk açılışta uyarı çıkar.

**Paketten:** [Releases](https://github.com/0furkancolak/beacon-uptime/releases) sayfasındaki paketler macOS (Apple Silicon ve Intel), Linux (x86_64) ve Windows (x86_64) içindir. Paketi açtıktan sonra programı `PATH` içindeki bir klasöre koyabilirsiniz:

```sh
tar -xzf beacon-uptime-*.tar.gz        # macOS'ta: unzip beacon-uptime-*.zip
cd beacon-uptime-*/
mkdir -p ~/.local/bin && cp beacon-uptime ~/.local/bin/
```

İndirilen dosya, aynı sayfadaki `SHA256SUMS` ile karşılaştırılabilir. Mac paketi imzalı ve Apple onaylıdır. Windows paketi imzasızdır, elle indirilirse Windows ilk açılışta uyarır.

**Kaynaktan:** Rust 1.89 veya üstü ve bir C derleyicisi gerekir. macOS'ta C derleyicisi Xcode Command Line Tools ile gelir. Repo klasöründe:

```sh
cargo install --path . --locked
```

Bu komut programı `~/.cargo/bin` altına kurar. Yalnızca derlemek için `cargo build --release` kullanılabilir; program `target/release/beacon-uptime` olur.

## Çalıştırma

Pakette ve repoda bulunan örnek ayar kopyalanabilir:

```sh
cp sites.example.toml sites.toml
```

`sites.toml` içindeki siteleri düzenledikten sonra, Telegram ayarı olmadan tek seferlik kontrol yapabilirsiniz:

```sh
beacon-uptime --once sites.toml
beacon-uptime --once --json sites.toml
```

Sürekli izleme için bot bilgileri ortam değişkenlerinden okunur. Token'ı BotFather'dan alabilirsiniz:

```sh
export TELEGRAM_BOT_TOKEN="..."
export TELEGRAM_CHAT_ID="..."
beacon-uptime sites.toml
```

Windows PowerShell'de değişkenler `$env:TELEGRAM_BOT_TOKEN = "..."` biçiminde yazılır.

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

Program Ctrl+C ile durdurulabilir. Çıktısını yazdığı terminal penceresi kapatılırsa da durumu kaydedip durur; pencereden bağımsız çalışması için `nohup` kullanılabilir veya iki çıktı da dosyaya yönlendirilebilir. `UP 24H` son 24 saatte başarılı olan kontrollerin yüzdesidir, `AVG 24H` başarılı kontrollerin ortalama yanıt süresidir.

### Komutlar

| Komut | Ne yapar |
| --- | --- |
| `beacon-uptime sites.toml` | Sürekli izler, tabloyu yazar ve bildirim gönderir |
| `beacon-uptime --tui sites.toml` | Aynı izlemeyi canlı ekranda gösterir: durum, yanıt süresi çizgisi, son kesintiler, iletiler. `q` kapatır, ok tuşları kaydırır |
| `beacon-uptime --once [--json] [--html DOSYA] sites.toml` | Her siteyi bir kez kontrol eder, bildirim göndermez |
| `beacon-uptime check sites.toml` | Ayarı ve gereken ortam değişkenlerini ağa çıkmadan doğrular |
| `beacon-uptime history [--json] sites.toml [SİTE]` | Kayıtlı kesintileri süre ve nedenle, ayrıca 24 saatlik, 7 ve 30 günlük yüzdeleri gösterir |
| `beacon-uptime test-notify sites.toml [KANAL]` | Bütün kanallara veya adı verilen kanala bir deneme mesajı gönderir |
| `beacon-uptime launchd sites.toml` | macOS hizmet tanımını (plist) ekrana yazar, hiçbir şey kurmaz. Windows'ta kullanılamaz |

Canlı ekrandan bir görüntü (yerel sahte sunucularla, kısaltılmış):

```
┌ beacon-uptime ──────────────────────────────────────────────── 2026-12-25 00:30:22 UTC ┐
│SITE       STATUS   TIME    RESPONSE TIMES   UP 24H   UP 7D    UP 30D   DETAIL          │
│web/shop   UP       3 ms    ▃▅▃▅▅××××××▅▃▅█  60.00%   60.00%   60.00%   ok              │
│db         UP       0 ms    ▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁  100.00%  100.00%  100.00%  ok              │
└────────────────────────────────────────────────────────────────────────────────────────┘
┌ Recent outages ────────────────────────────────────────────────────────────────────────┐
│2026-12-25 00:30:13 UTC         6s  web/shop  HTTP 500, expected 200                    │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

Ayar dosyası değiştirildiğinde program kapatılmadan yeniden okutulabilir. Yeni ayar hatalıysa eskisi kullanılmaya devam eder ve nedeni yazılır. Kanal, `state_file` veya `save_state` değişikliği için yeniden başlatmak gerekir:

```sh
kill -HUP "$(pgrep -x beacon-uptime)"
```

Windows'ta bu sinyal yoktur. Orada program ayar dosyasına saniyede bir bakar ve dosya değişince onu kendiliğinden yeniden okur.

### Ayar dosyası

Bütün alanların örneği [sites.example.toml](sites.example.toml) dosyasındadır. Tanınmayan alanlar hata sayılır.

**Genel**

| Alan | Varsayılan | Açıklama |
| --- | --- | --- |
| `failure_threshold` | 3 | Kaç ardışık hatada düştü sayılacağı, 1 ile 100 |
| `slow_threshold` | 3 | Yavaşlık için ardışık kontrol sayısı, 1 ile 100 |
| `reminder_secs` | 0 | Süren kesintinin tekrar hatırlatılma aralığı, en çok 30 gün, 0 kapatır |
| `grouping_secs` | 3 | Bildirimlerin benzerleriyle birleşmek için beklediği süre, 0 ile 600 |
| `connectivity_hosts` | yok | En çok 5 adet `"host:port"`; hiçbirine bağlanılamıyorsa hatalar siteye yazılmaz |
| `utc_offset` | `"+00:00"` | Bakım ve özet saatlerinin UTC farkı, Türkiye için `"+03:00"` |
| `table_interval_secs` | 60 | 1 ile 86400 |
| `certificate_warning_days` | 14 | 0 ile 365, 0 kapatır |
| `save_state` | `true` | `false` durumu diske yazmaz |
| `state_file` | `sites.toml` için `sites.state.json` | Göreli yol ayar dosyasının dizinine göredir |
| `html_file` | yok | İzleme sürerken güncellenen durum sayfası |
| `html_show_addresses` | `false` | `true` ise sayfaya site adresleri de yazılır |
| `telegram.base_url` | `https://api.telegram.org` | `http://` yalnızca bu makine için |

**`[[site]]`** (en çok 200)

| Alan | Varsayılan | Açıklama |
| --- | --- | --- |
| `name` | zorunlu | Benzersiz, en çok 60 karakter |
| `type` | `"http"` | `"http"`, `"tcp"` veya `"dns"` |
| `group` | yok | Adın önüne yazılır (`web/shop`), bakım için de kullanılır |
| `interval_secs`, `timeout_secs` | 60, 10 | 1 ile 86400, 1 ile 300 |
| `channels` | hepsi | Bu sitenin kanal adları, `[]` bildirim göndermez |
| `slow_ms` | yok | Bundan uzun süren yanıt yavaş sayılır |
| `address` | tcp için zorunlu | `"host:port"`, bağlantı kurulabiliyorsa başarılıdır |
| `host`, `expected_ip` | dns için `host` zorunlu | Ad çözülüyorsa (ve yazıldıysa beklenen adres varsa) başarılıdır |
| `url` | http için zorunlu | Kullanıcı adı ve şifre içeremez |
| `method` | `"GET"` | HEAD, POST, PUT, PATCH, DELETE, OPTIONS da olabilir |
| `headers` | yok | `{ Accept = "application/json" }` |
| `secret_headers` | yok | `{ Authorization = "API_AUTH" }`: değer adı yazılan ortam değişkeninden okunur |
| `body`, `body_env` | yok | POST, PUT ve PATCH gövdesi; `body_env` ortam değişkeni adıdır |
| `follow_redirects` | `false` | En çok 5 yönlendirme izlenir, `secret_headers` veya `body_env` ile birlikte kullanılamaz |
| `expected_status` | 200 | 200 ile 599 |
| `expected_text` | yok | Yanıtın ilk 1 MiB'ında aranır |
| `json_field`, `json_equals` | yok | `"checks.0.state"` gibi bir yol ve beklenen metin, sayı veya doğru/yanlış değeri |
| `ca_file` | yok | Bu site için gömülü kök sertifikalar yerine kullanılacak PEM dosyası |

**`[[channel]]`** (en çok 20)

Hiç kanal yazılmazsa `TELEGRAM_BOT_TOKEN` ve `TELEGRAM_CHAT_ID` ile çalışan `telegram` adlı tek kanal vardır. Kanal yazılırsa yalnızca yazılanlar kullanılır. Gizli değerler ayar dosyasına değil, ortam değişkenine yazılır; dosyada yalnızca değişkenin adı durur.

| Alan | Açıklama |
| --- | --- |
| `name`, `type` | Zorunlu. Türler: `"telegram"`, `"webhook"`, `"ntfy"`, `"slack"`, `"discord"` |
| `url_env` | Telegram dışında zorunlu: adresi tutan değişkenin adı. Adres `https://` olmalıdır, bu makine için `http://` olabilir |
| `token_env` | Telegram token'ı ya da diğerlerinde `Authorization: Bearer` değeri |
| `chat_id_env` | Yalnızca Telegram |

Genel webhook şu JSON'u alır: `{"event": "down", "sites": ["shop"], "summary": "DOWN shop", "text": "..."}`. `event` değerleri: `down`, `up`, `reminder`, `slow`, `normal_speed`, `certificate`, `summary`, `test`.

**`[[maintenance]]`** ve **`[summary]`**

Bakım aralığı ya `start` ve `end` (`"2026-12-25 02:00"`) ya da `daily_start` ve `daily_end` (`"02:00"`) ile yazılır; ikinci biçimde `days = ["sunday"]` eklenebilir. `sites` ve `groups` yazılmazsa bütün siteleri kapsar. Özet için `every = "day"` veya `"week"`, `at = "09:00"`, haftalıkta `weekday = "monday"` ve isteğe bağlı `channels` yazılır.

### Çıkış kodları

| Kod | Anlamı |
| --- | --- |
| 0 | Başarılı |
| 1 | `--once` ile en az bir site kontrolü geçemedi veya `test-notify` ile en az bir mesaj gönderilemedi |
| 2 | Hatalı kullanım, ayar veya çalışma hatası |

### macOS'ta arka planda çalıştırma (launchd)

**Bu bölüm tam denenmedi:** launchd ve gerçek anahtar zinciri ile çalıştırılmadı. macOS 27.3'te (Apple M4) üretilen dosyanın geçerli bir plist olduğu denetlendi ve içindeki komut, sahte bir `security` programıyla elle çalıştırıldı. Hizmet tanımı şöyle üretilebilir:

```sh
beacon-uptime launchd sites.toml > ~/Library/LaunchAgents/local.beacon-uptime.plist
```

Komut, programın ve ayar dosyasının tam yolunu kullanır; ikisini de kalıcı yerlerine koyduktan sonra çalıştırmak gerekir. Gizli değerler plist'e yazılmaz, hizmet başlarken anahtar zincirinden okunur. Gereken her değişken için eklenecek kayıt stderr'e yazılır; örneğin (komut değeri sorar):

```sh
security add-generic-password -s beacon-uptime -a TELEGRAM_BOT_TOKEN -w
security add-generic-password -s beacon-uptime -a TELEGRAM_CHAT_ID -w
```

Başlatmak ve durdurmak için şu komutlar kullanılabilir:

```sh
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.beacon-uptime.plist
launchctl bootout gui/$(id -u)/local.beacon-uptime
```

Günlükler ayar dosyasının yanındaki `beacon-uptime.table.log` ve `beacon-uptime.events.log` dosyalarına yazılır ve kendiliğinden küçülmez. `table_interval_secs` değerini büyütmek ilkinin büyümesini yavaşlatır.

## Nasıl çalışır

- **Yoklama:** Her sitenin kendi iş parçacığı vardır, bu yüzden yavaş bir site diğerlerini geciktirmez. HTTP sitelerinde istek gönderilip durum koduna bakılır, TCP'de bağlantı kurulur, DNS'te ad sistemin çözücüsüyle çözülür. `expected_text` yazılmışsa gövdenin ilk 1 MiB'ı okunup metin aranır; büyük küçük harf ayrımı yapılır. Zaman aşımı DNS sorgusundan okunan son bayta kadar bütün isteği kapsar.
- **Karar:** Site `PENDING` durumunda başlar. Eşiğin altındaki hatalarda `FAILING`, eşikte `DOWN` olur. Tek başarılı kontrol siteyi `UP` yapar ve sayacı sıfırlar. Bildirim yalnızca `DOWN` durumuna girerken ve bu durumdan çıkarken üretilir; `reminder_secs` yazılmışsa süren kesinti o aralıkla hatırlatılır.
- **Bakım:** Bakım sırasında kontroller sürer ve sonuç `MAINTENANCE` olarak gösterilir, ancak hata sayacına ve yüzdelere katılmaz, bildirim üretilmez. Bakım bitince süren kesinti olağan eşikle bildirilir.
- **Yavaşlık:** Başarılı yanıt `slow_ms` değerini art arda `slow_threshold` kez aşarsa bir kez "yavaş", aynı sayıda hızlı yanıttan sonra bir kez "normale döndü" bildirimi gider. Yavaş site düşmüş sayılmaz.
- **Ağ kesintisi:** Bir kontrol başarısız olunca, `connectivity_hosts` yazılmışsa bu adreslere TCP bağlantısı denenir. Hiçbiri açılmazsa sonuç `OFFLINE` olarak gösterilir ve siteye yazılmaz.
- **Birleştirme:** Her bildirim `grouping_secs` kadar bekler. Bu sürede art arda gelen aynı türden 3 veya daha çok bildirim tek mesajda toplanır; en çok 20 site adı yazılır.
- **Kanallar:** Her kanalın kendi kuyruğu ve iş parçacığı vardır, bozuk bir kanal diğerlerini geciktirmez. Discord mesajlarında bahsetme (`@everyone`) kapatılır, Slack için özel karakterler kaçırılır.
- **Bildirim:** Düşüş mesajında ilk hatanın saati, düzelme mesajında düzelme saati ve kesinti süresi yazar. Mesajlar kuyruktan sırayla gönderilir. Gönderim başarısız olursa 1 saniyeden başlayıp 60 saniyeye kadar uzayan aralıklarla, kabul edilene dek yeniden denenir. Kanal `Retry-After` başlığı veya `retry_after` alanıyla süre isterse o kadar beklenir (en çok 24 saat). Yanlış token veya sohbet kimliği gibi kalıcı hatalarda neyin düzeltileceği stderr'e yazılır ve 30 dakika beklenir; düzeltip programı yeniden başlatınca bekleyen mesajlar hemen gönderilir. Kontroller bu sırada sürer.
- **Durum dosyası:** Süren kesintiler, site başına son 100 kesinti, gönderilmemiş bildirimler, 24 saatlik ve 30 günlük istatistikler, uyarılan sertifikalar ve son özetin saati JSON olarak saklanır. Eski sürümün dosyası okunmaya devam eder. Kesinti ve bildirim değişiklikleri hemen, istatistikler en geç 60 saniyede ve program Ctrl+C veya `SIGTERM` ile (Windows'ta Ctrl+C, Ctrl+Break, pencerenin veya oturumun kapanmasıyla) durdurulurken yazılır. Yeni içerik önce geçici dosyaya yazılıp sonra tek adımda eskisinin yerine geçer. Bozuk dosya `.corrupt` ekiyle kenara alınır ve program boş durumla sürer. Dosya yazılamıyorsa uyarı verilir, kontroller sürer. `.lock` dosyası aynı durumu iki programın birden kullanmasını önler. Token, sohbet kimliği ve kanal adresleri dosyaya yazılmaz.
- **Sertifika:** HTTPS sitelerinde başarılı bir kontrolden sonra, en çok saatte bir kez, ayrı bir bağlantıyla sertifikanın bitiş tarihi okunur. Her sertifika için tek uyarı gönderilir; yenilenen sertifika yeniden izlenir.
- **Tek kontrol:** `--once` durum dosyasını okuyup istatistikleri gösterir, dosyayı değiştirmez ve bildirim göndermez.
- **Özet:** Günlük veya haftalık mesaj, yüzdesi en düşük siteden başlayarak en çok 20 siteyi, kesinti sayısını ve toplam süreyi yazar. İlk çalıştırmada gönderilmez; program kapalıyken kaçan özetler için açılışta tek mesaj gider.
- **Durum sayfası:** Betik ve dış kaynak içermeyen tek bir HTML dosyasıdır, her tabloyla birlikte tek adımda yenilenir. Program sunucu açmaz; dosyayı tarayıcıda açabilir veya istediğiniz yere kopyalayabilirsiniz. Adresler varsayılan olarak yazılmaz.
- **Tablo:** Bir sitenin durumu değiştiğinde ve her `table_interval_secs` süresinde yazılır. Yakın zamanlı değişiklikler (0,2 saniye) tek tabloda toplanır. Açılışta ilk sonuçlar birlikte gösterilir; yavaş bir site ilk tabloyu en çok 2 saniye bekletir ve gelene kadar `PENDING` görünür. Tablolar ve iletiler UTC saatiyle yazılır. Tablo stdout'a, diğer iletiler stderr'e gider. İkisi de ayrı iş parçacıklarında yazıldığı için dolu bir boru veya Ctrl+S ile duraklatılmış terminal kontrolleri ve bildirimleri bekletmez; bu sırada biriken fazla çıktı atılır. stdout kapanırsa program 2 koduyla çıkar.
- **Gizlilik:** HTTP hatalarının metinleri sabittir; kütüphanenin URL içerebilen iletileri kullanılmaz. Ayar dosyasındaki bir hatada satır ve biliniyorsa alan adı yazılır, dosyadaki değer veya tanınmayan anahtar yazılmaz. Ortam değişkenlerinden okunan değerler hiçbir çıktıya yazılmaz. JSON alanı beklenenden farklıysa gelen değer gösterilmez.

Kod `src/` altında konuya göre ayrılmıştır: `probe` yoklar, `health` ve `slowness` karar verir, `monitored_site` bir site hakkında bilinenleri birleştirir, `dispatcher`, `notifier` ve `channel` haber verir, `state` diske yazar, `watch` ve `once` bunları bir araya getirir, `table`, `tui` ve `status_page` gösterir.

## Testler

```sh
cargo test --locked
```

`tests/e2e/macos.rs` yalnızca macOS'ta çalışır. Testler yalnızca `127.0.0.1` üzerindeki sahte sunucuları ve boş portları kullanır, gerçek bir bildirim servisine bağlanmaz.

## Sınırlar

- Yeniden başlatmada yalnızca bildirilmiş kesintiler korunur; eşiğe ulaşmamış hata sayacı sıfırlanır. Aynısı ayar yeniden okununca da geçerlidir. Ani durmada son 60 saniyenin istatistikleri kaybolabilir. Adı veya URL'si değiştirilen site yeni site sayılır.
- Kesinti süresi programın kapalı kaldığı zamanı da içerir. Site o arada düzeldiyse düzelme saati, programın bunu gördüğü ilk kontroldür.
- 24 saatlik istatistik 15 dakikalık dilimlerle tutulur, bu yüzden pencere 23 saat 45 dakika ile 24 saat arasında oynar. 7 ve 30 günlük yüzdeler bugünü de içeren UTC günleriyle hesaplanır ve bu özelliğin geldiği sürümden itibaren birikir. Yüzde, süreye değil kontrol sayısına göredir.
- **TASK.md'deki "exactly once" isteği her durumda garanti edilemez.** Program her düşüş ve düzelme için tek bildirim üretir. Ancak program tam teslim ile kayıt arasında kesilirse ya da kanal mesajı kabul ettiği hâlde yanıtı 60 saniyede gelmezse veya yolda kaybolursa, mesajın ulaşıp ulaşmadığı bilinemez; yeniden deneme aynı mesajı ikinci kez gönderebilir. Telegram API'si bunu önleyecek bir anahtar sunmaz. Birleştirilmiş mesaj da tek bildirim sayılır. Program burada kaybolan bildirim yerine olası tekrarı tercih eder.
- `utc_offset` sabittir, yaz saati geçişleri izlenmez. Mesajlar ve tablolar UTC saatini gösterir.
- `connectivity_hosts` yazılmazsa ağ kesintisi ile site kesintisi ayırt edilmez. Yazılırsa ağ yokken bu bilgisayardaki yerel sitelerin hataları da sayılmaz.
- Bakım başlamadan önce kuyruğa girmiş bir mesaj bakım sırasında gönderilebilir.
- DNS kontrolü işletim sisteminin çözücüsünü kullanır; belirli bir ad sunucusu seçilemez, MX veya TXT gibi kayıt türlerine bakılmaz ve sonuç önbellekten gelebilir.
- Yönlendirme izlenirken `headers` içindeki değerler yeni adrese de gönderilebilir; gizli değerler için `secret_headers` veya `body_env` kullanmak gerekir.
- Canlı ekrandaki yanıt süresi çizgisi program açıldığından beri olan kontrolleri gösterir, diske yazılmaz. Ctrl+C ve `q` ile kapanınca çıkış kodu 0'dır.
- Kanallar çalışırken değiştirilemez, çünkü süren bir gönderim iki kez yapılabilirdi.
- Kuyrukta 1000 mesaj birikirse yenileri atılır ve bu stderr'e yazılır.
- `expected_text` yoksa gövde okunmaz ve yarıda kesilen gövde fark edilmez. Metin UTF-8 olarak aranır, başka karakter kodlaması çevrilmez. JSON alanı da yalnızca ilk 1 MiB içinde aranır, daha uzun yanıt geçersiz JSON sayılır.
- HTTPS için programa gömülü Mozilla kök sertifikaları kullanılır. Yalnızca işletim sistemine eklenmiş özel sertifikalar kabul edilmez; böyle siteler için `ca_file` yazılabilir.
- Sertifika tarihi vekil sunucu kullanılmadan, doğrudan bağlantıyla okunur. Doğrudan erişim yoksa bu uyarı çalışmaz ve nedeni saatte bir stderr'e yazılır.
- `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` ve `NO_PROXY` ortam değişkenleri uygulanır; vekil sunucu varsa sonuç onun üzerinden görülen durumdur.
- Bildirim metnine sitenin URL'si eklenir. URL'de gizli bir parametre varsa kanala gider.
- Açık dosya sınırı macOS'ta açılışta 10.240'a yükseltilir (sistemin varsayılanı 256'dır). Diğer sistemlerde olduğu gibi bırakılır.
- Bilgisayar uykudayken kontrol yapılmaz. Arka plan hizmeti kendiliğinden kurulmaz.
- **Denendi:** Program Linux'ta ve macOS 27.3'te (Apple M4) derlenip yerel sahte sunucularla çalıştırıldı. macOS'ta HTTP, HTTPS, TCP ve DNS kontrolleri, bildirim ve yeniden deneme, yeniden başlatma, sinyaller, 256 açık dosya sınırıyla 200 site ve sanal bir terminalde tablo ile canlı ekran denendi.
- **Windows:** Testler GitHub'ın Windows Server 2022 makinesinde koşar, elle kullanılmadı. Testler programı Ctrl+Break ile durdurur; Ctrl+C, pencerenin kapanması ve canlı ekran orada denenmedi. Arka plan hizmeti tanımı (`launchd` komutu) yoktur, program açık kaldığı sürece çalışır. Windows kapalı bir portu yaklaşık iki saniye yeniden denediği için, `timeout_secs` bundan kısaysa sonuç "connection refused" yerine "timed out" olur.
- **Denenmedi:** Mac paketinin Intel tarafı Rosetta ile denendi, gerçek bir Intel Mac'te denenmedi. launchd hizmeti, gerçek anahtar zinciri ve bilgisayar uykudan uyandıktan sonraki davranış denenmedi. DNS kontrolü macOS'ta yalnızca bilgisayarın kendisinin yanıtladığı adlarla denendi. Gerçek Telegram, ntfy, Slack ve Discord'a mesaj gönderilmedi; hepsi yerel sahte sunucuyla denendi. HTTPS yalnızca testin ürettiği sertifikalarla ve yerel sunucuyla denendi; internetteki gerçek bir HTTPS sitesi ve gerçek bir ad sunucusu denenmedi. Ağın tamamen kesilmesi, ulaşılamayan yerel bir adresle taklit edildi.

## Lisans

[Apache-2.0](LICENSE). Kullanılan kütüphanelerin lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır. Güvenlik sorunları için [SECURITY.md](SECURITY.md), değişiklikler için [CHANGELOG.md](CHANGELOG.md) dosyasına bakabilirsiniz.

beacon-uptime; Telegram, ntfy, Slack ve Discord ile bağlantılı değildir.
