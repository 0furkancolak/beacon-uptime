<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Beacon Uptime Logo">

<h1>Beacon Uptime</h1>

Ein Uptime-Monitor für Websites, TCP-Ports und DNS-Namen: eine Nachricht beim Ausfall, eine bei der Rückkehr.

[Website](https://beacon-uptime.nafru.com/en/) | [Download](https://github.com/0furkancolak/beacon-uptime/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

[English](README.md) | [Türkçe](README.tr.md) | Deutsch

[![Aktuelle Version](https://img.shields.io/github/v/release/0furkancolak/beacon-uptime)](https://github.com/0furkancolak/beacon-uptime/releases/latest)
[![CI-Status](https://github.com/0furkancolak/beacon-uptime/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/beacon-uptime/actions/workflows/ci.yml)
[![Lizenz: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

![Die Live-Ansicht von Beacon Uptime im Terminal: Eine Website ist ausgefallen, drei sind erreichbar, dazu Antwortzeiten, Verfügbarkeit, letzte Ausfälle und gesendete Nachrichten](docs/ekran.png)

## Warum

Ihre Website fällt nachts aus, und am Morgen meldet sich eine Kundin oder ein Kunde. Überwachungsdienste lösen das, verlangen aber ein Konto, begrenzen ihre kostenlosen Tarife und erreichen die Datenbank in Ihrem eigenen Netz nicht. Ein selbst geschriebenes Skript überschüttet Sie dagegen bei jedem Aussetzer mit Nachrichten.

Beacon Uptime läuft auf Ihrem eigenen Rechner oder Server, als ein Programm mit einer TOML-Datei. Es bleibt still, bis die von Ihnen gewählte Zahl von Fehlern in Folge erreicht ist. Dann schreibt es einmal beim Ausfall und einmal, wenn die Website wieder da ist.

## Funktionen

- **Prüft HTTP(S)-Websites, TCP-Ports und DNS-Namen.** Bei HTTP kann es Statuscode, Text, ein JSON-Feld, Header und Weiterleitungen berücksichtigen.
- **Nachrichten kommen dorthin, wo Sie sie lesen:** Telegram, ntfy, Webhooks im Format von Slack oder Discord oder jede Adresse, die JSON annimmt.
- **Keine Nachrichtenflut.** Gleichzeitige Ausfälle werden zu einer Nachricht zusammengefasst, geplante Wartung löst keine aus.
- **Es warnt früh** bei langsamen Antworten und bei Zertifikaten, die bald ablaufen.
- **Es vergisst nichts.** Ausfälle, Verfügbarkeit und nicht gesendete Nachrichten überstehen einen Neustart.
- **Mehrere Ansichten:** Tabelle, Live-Ansicht im Terminal, JSON oder eine HTML-Statusseite ohne Skripte.
- **Kein Konto, keine Datenbank.** Geheime Werte kommen aus Umgebungsvariablen und stehen nicht in der Konfiguration.

## Installation

**macOS und Linux** mit [Homebrew](https://brew.sh). Das Mac-Paket läuft auf Apple Silicon und Intel:

```sh
brew install 0furkancolak/tap/beacon-uptime
```

**Windows** mit [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install beacon-uptime
```

**Installationsprogramme und Archive** stehen auf der [Seite der aktuellen Version](https://github.com/0furkancolak/beacon-uptime/releases/latest):

| System | Datei |
| --- | --- |
| Windows (x86_64) | `-setup.exe` oder `.zip` |
| Debian und Ubuntu (x86_64) | `.deb` |
| Andere Linux-Systeme (x86_64, glibc 2.35 oder neuer) | `.tar.gz` |
| macOS (Apple Silicon und Intel) | `.zip` |

Das Mac-Paket ist signiert und von Apple freigegeben. Die Windows-Dateien sind nicht signiert, deshalb warnt Windows beim Öffnen einer von Hand heruntergeladenen Datei. Mit `SHA256SUMS` auf derselben Seite können Sie einen Download prüfen.

**Aus dem Quellcode** mit Rust 1.89 oder neuer und einem C-Compiler:

```sh
git clone https://github.com/0furkancolak/beacon-uptime
cd beacon-uptime
cargo install --locked --path .
```

## Schnellstart

Schreiben Sie eine `sites.toml`:

```toml
[[site]]
name = "home"
url = "https://example.com/"

[[site]]
name = "database"
type = "tcp"
address = "db.example.com:5432"
```

Prüfen Sie jede Website einmal. Das braucht kein Konto und sendet nichts:

```sh
beacon-uptime --once sites.toml              # gibt eine Tabelle aus und endet
```

Ohne weitere Einstellungen gehen Nachrichten an Telegram. Das Token eines Bots erhalten Sie von BotFather:

```sh
export TELEGRAM_BOT_TOKEN="..."
export TELEGRAM_CHAT_ID="..."
beacon-uptime check sites.toml               # prüft Einstellungen und Variablen
beacon-uptime test-notify sites.toml         # sendet eine Testnachricht
beacon-uptime sites.toml                     # überwacht und benachrichtigt
beacon-uptime --tui sites.toml               # dasselbe mit Live-Ansicht
beacon-uptime history sites.toml             # frühere Ausfälle und Verfügbarkeit
```

Andere Kanäle legen Sie mit `[[channel]]` in `sites.toml` fest. In der Windows PowerShell schreiben Sie Variablen als `$env:TELEGRAM_BOT_TOKEN = "..."`.

## Grenzen

- **Mit den echten Diensten Telegram, ntfy, Slack und Discord wurde es noch nicht getestet.** Alle wurden mit einem lokalen Testserver geprüft. Ob Ihr Kanal funktioniert, zeigt `test-notify`.
- Während der Rechner schläft oder das Programm nicht läuft, wird nichts geprüft. Es braucht einen dauerhaft eingeschalteten Rechner und richtet selbst keinen Hintergrunddienst ein.
- Bricht die Verbindung ab, nachdem der Kanal eine Nachricht angenommen hat, kann sie zweimal ankommen. Eine Wiederholung ist besser als ein Verlust.
- Die URL der Website steht in der Nachricht. Ein geheimer Wert in der URL geht also an den Kanal.
- Ohne `connectivity_hosts` sieht ein Ausfall Ihres eigenen Netzes wie ein Ausfall der Websites aus.
- Zeiten sind in UTC, und `utc_offset` berücksichtigt keine Sommerzeit.
- Für HTTPS gelten eingebaute Stammzertifikate, nicht die des Systems. Für private Zertifizierungsstellen gibt es `ca_file`.
- Der launchd-Dienst unter macOS wurde nicht vollständig getestet. Unter Windows liefen nur die automatischen Tests, von Hand hat es dort niemand benutzt. Die Intel-Hälfte des Mac-Pakets lief nur unter Rosetta.

Die [vollständige Liste](docs/usage.md#limits) (auf Englisch) nennt weitere Einzelheiten.

## Dokumentation

- [Referenz](docs/usage.md) (auf Englisch): alle Befehle und Einstellungen, Exit-Codes, launchd, Funktionsweise und Tests
- [sites.example.toml](sites.example.toml): ein Beispiel für jede Einstellung, mit türkischen Kommentaren
- [CHANGELOG.md](CHANGELOG.md): Änderungen in jeder Version

## Mitarbeit

Sie haben einen Fehler gefunden oder vermissen etwas? Eröffnen Sie ein [Issue](https://github.com/0furkancolak/beacon-uptime/issues). Führen Sie vor einem Pull Request die Tests aus:

```sh
cargo test
```

Melden Sie Sicherheitslücken bitte nicht in einem öffentlichen Issue. Der vertrauliche Weg steht in [SECURITY.md](SECURITY.md). Für alles andere gibt es die [Kontaktseite von Nafru](https://nafru.com/de/kontakt).

## Unterstützung

Beacon Uptime ist kostenlos, und alle Funktionen bleiben es, ob Sie das Projekt unterstützen oder nicht. Wenn es Ihnen nützt, können Sie die Arbeit über [GitHub Sponsors](https://github.com/sponsors/nafrucom) unterstützen.

## Lizenz

[Apache-2.0](LICENSE). Die Lizenzen der enthaltenen Bibliotheken stehen in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Beacon Uptime steht in keiner Verbindung zu Telegram, ntfy, Slack oder Discord.
