<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Beacon Uptime logosu">

<h1>Beacon Uptime</h1>

Siteleri, TCP portlarını ve DNS adlarını izler: biri düşünce bir mesaj, geri gelince bir mesaj gönderir.

[Web sitesi](https://beacon-uptime.nafru.com/) | [İndirme](https://github.com/0furkancolak/beacon-uptime/releases/latest) | [Destek](https://github.com/sponsors/nafrucom)

[English](README.md) | Türkçe | [Deutsch](README.de.md)

[![Son sürüm](https://img.shields.io/github/v/release/0furkancolak/beacon-uptime)](https://github.com/0furkancolak/beacon-uptime/releases/latest)
[![CI durumu](https://github.com/0furkancolak/beacon-uptime/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/beacon-uptime/actions/workflows/ci.yml)
[![Lisans: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

![Beacon Uptime'ın terminaldeki canlı ekranı: bir site düşmüş, üç site çalışıyor, yanıt süreleri, yüzdeler, son kesintiler ve gönderilen mesajlar görünüyor](docs/ekran.png)

## Neden

Siteniz gece düşer, sabah bir müşteri yazar. Hazır izleme servisleri bunu çözer ama hesap ister, ücretsiz planları sınırlıdır ve iç ağınızdaki veritabanına ulaşamaz. Kendi yazdığınız küçük bir betik ise her aksamada mesaj yağdırır.

Beacon Uptime kendi bilgisayarınızda veya sunucunuzda, tek program ve tek TOML dosyasıyla çalışır. Belirlediğiniz sayıda hata art arda gelene kadar sessiz kalır. Sonra site düştüğünde bir kez, geri geldiğinde bir kez yazar.

## Özellikler

- **HTTP(S) sitelerini, TCP portlarını ve DNS adlarını yoklar.** HTTP'de durum koduna, metne, JSON alanına, başlıklara ve yönlendirmelere bakabilir.
- **Mesaj istediğiniz yere gider:** Telegram, ntfy, Slack veya Discord uyumlu webhook ya da JSON kabul eden herhangi bir adres.
- **Mesaj yağmuru olmaz.** Aynı anda gelen kesintiler tek mesajda toplanır, planlı bakımda mesaj gitmez.
- **Erken uyarır:** yavaşlayan yanıtları ve süresi dolmak üzere olan sertifikaları bildirir.
- **Unutmaz.** Kesintiler, erişilebilirlik yüzdeleri ve gönderilmemiş mesajlar yeniden başlatınca kaybolmaz.
- **Birkaç görünüm:** tablo, canlı terminal ekranı, JSON veya betik içermeyen HTML durum sayfası.
- **Hesap ve veritabanı istemez.** Gizli değerler ortam değişkenlerinden okunur, ayar dosyasına yazılmaz.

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

**Kurulum dosyaları ve arşivler** [son sürümün sayfasındadır](https://github.com/0furkancolak/beacon-uptime/releases/latest):

| Sistem | Dosya |
| --- | --- |
| Windows (x86_64) | `-setup.exe` |
| Debian ve Ubuntu (x86_64) | `.deb` |
| Diğer Linux sistemleri (x86_64, glibc 2.35 veya yenisi) | `.tar.gz` |

Mac paketi imzalı ve Apple onaylıdır. Windows dosyaları imzasızdır, elle indirilen dosya açılırken Windows uyarır. İndirilen dosyayı aynı sayfadaki `SHA256SUMS` ile karşılaştırabilirsiniz.

**Kaynaktan**, Rust 1.89 veya üstü ve bir C derleyicisi ile:

```sh
git clone https://github.com/0furkancolak/beacon-uptime
cd beacon-uptime
cargo install --locked --path .
```

## Hızlı başlangıç

Kısa bir `sites.toml` yeterlidir:

```toml
[[site]]
name = "home"
url = "https://example.com/"

[[site]]
name = "database"
type = "tcp"
address = "db.example.com:5432"
```

Her siteye bir kez bakabilirsiniz. Bunun için hesap gerekmez ve mesaj gönderilmez:

```sh
beacon-uptime --once sites.toml              # tabloyu yazar ve kapanır
```

Başka bir ayar yoksa mesajlar Telegram'a gider. Bot token'ı BotFather'dan alınır:

```sh
export TELEGRAM_BOT_TOKEN="..."
export TELEGRAM_CHAT_ID="..."
beacon-uptime check sites.toml               # ayarı ve değişkenleri doğrular
beacon-uptime test-notify sites.toml         # deneme mesajı gönderir
beacon-uptime sites.toml                     # izler ve haber verir
beacon-uptime --tui sites.toml               # aynısını canlı ekranla yapar
beacon-uptime history sites.toml             # geçmiş kesintiler ve yüzdeler
```

Diğer kanallar `sites.toml` içinde `[[channel]]` ile yazılır. Windows PowerShell'de değişkenler `$env:TELEGRAM_BOT_TOKEN = "..."` biçimindedir.

## Sınırlar

- **Gerçek Telegram, ntfy, Slack ve Discord servisleriyle henüz denenmedi.** Hepsi yerel bir sahte sunucuyla sınandı. Kanalınızın çalışıp çalışmadığını `test-notify` gösterir.
- Bilgisayar uyurken veya program kapalıyken hiçbir şey yoklanmaz. Hep açık bir makine gerekir, arka plan hizmeti kendiliğinden kurulmaz.
- Kanal mesajı kabul ettikten sonra bağlantı koparsa aynı mesaj iki kez gelebilir. Kaybolmasındansa tekrarı yeğlenir.
- Sitenin URL'si mesajda yer alır. URL'de gizli bir değer varsa kanala gider.
- `connectivity_hosts` yazılmazsa kendi ağınızdaki kesinti, sitelerin kesintisi gibi görünür.
- Saatler UTC'dir, `utc_offset` yaz saatini izlemez.
- HTTPS için sistemin değil, programın içindeki kök sertifikalar kullanılır. Özel sertifika yetkilileri için `ca_file` vardır.
- macOS'taki launchd hizmeti tam denenmedi. Windows'ta yalnızca otomatik testler koştu, elle kullanılmadı. Mac paketinin Intel bölümü yalnızca Rosetta ile açılıp sürümüne bakılarak denendi, gerçek bir Intel Mac'te kullanılmadı.

Ayrıntılar [tam listededir](docs/usage.tr.md#sınırlar).

## Belgeler

- [Kullanım kılavuzu](docs/usage.tr.md): bütün komutlar ve ayarlar, çıkış kodları, launchd, çalışma biçimi ve denemeler
- [sites.example.toml](sites.example.toml): Türkçe açıklamalarıyla her ayarın örneği
- [CHANGELOG.md](CHANGELOG.md): sürümlerdeki değişiklikler

## Katkı

Hataları ve eksik bulduklarınızı [issue](https://github.com/0furkancolak/beacon-uptime/issues) olarak yazabilirsiniz. Pull request göndermeden önce testleri çalıştırabilirsiniz:

```sh
cargo test
```

Güvenlik açıkları herkese açık issue olarak yazılmamalıdır, özel bildirim yolu [SECURITY.md](SECURITY.md) dosyasındadır. Diğer konular için [Nafru iletişim sayfasını](https://nafru.com/tr/iletisim) kullanabilirsiniz.

## Destek

Beacon Uptime ücretsizdir ve destek olsanız da olmasanız da bütün özellikleri ücretsiz kalır. İşinize yarıyorsa çalışmayı [GitHub Sponsors](https://github.com/sponsors/nafrucom) üzerinden destekleyebilirsiniz.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki kitaplıkların lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.

Beacon Uptime, Telegram, ntfy, Slack ve Discord ile bağlantılı değildir.
