<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Beacon Uptime logo">

<h1>Beacon Uptime</h1>

An uptime monitor for sites, TCP ports and DNS names: one message when something goes down, one when it comes back.

[Website](https://beacon-uptime.nafru.com/en/) | [Download](https://github.com/0furkancolak/beacon-uptime/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

English | [Türkçe](README.tr.md) | [Deutsch](README.de.md)

[![Latest release](https://img.shields.io/github/v/release/0furkancolak/beacon-uptime)](https://github.com/0furkancolak/beacon-uptime/releases/latest)
[![CI status](https://github.com/0furkancolak/beacon-uptime/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/beacon-uptime/actions/workflows/ci.yml)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)

</div>

![The live screen of Beacon Uptime in a terminal: one site is down and three are up, with response times, uptime percentages, recent outages and sent messages](docs/ekran.png)

## Why

Your site goes down at night, and a customer tells you in the morning. Monitoring services solve this, but they want an account, limit their free plans and cannot reach the database inside your own network. A small script of your own floods you with messages at every hiccup.

Beacon Uptime runs on your own computer or server, as one program with one TOML file. It stays quiet until the number of failures in a row that you chose. Then it writes once when the site goes down and once when it is back.

## Features

- **Checks HTTP(S) sites, TCP ports and DNS names.** For HTTP it can look at the status, a text, a JSON field, headers and redirects.
- **Messages go where you want them:** Telegram, ntfy, Slack or Discord compatible webhooks, or any address that accepts JSON.
- **No message storm.** Outages at the same time are joined in one message, and planned maintenance sends none.
- **It warns early** about slow responses and certificates that are about to expire.
- **It remembers.** Outages, uptime percentages and unsent messages survive a restart.
- **Several views:** a table, a live terminal screen, JSON, or an HTML status page without scripts.
- **No account and no database.** Secrets come from environment variables and are not written to the settings file.

## Install

**macOS and Linux**, with [Homebrew](https://brew.sh). The Mac package runs on Apple Silicon and Intel:

```sh
brew install 0furkancolak/tap/beacon-uptime
```

**Windows**, with [Scoop](https://scoop.sh):

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install beacon-uptime
```

**Installers and archives** are on the [page of the latest release](https://github.com/0furkancolak/beacon-uptime/releases/latest):

| System | File |
| --- | --- |
| Windows (x86_64) | `-setup.exe` or `.zip` |
| Debian and Ubuntu (x86_64) | `.deb` |
| Other Linux systems (x86_64, glibc 2.35 or newer) | `.tar.gz` |
| macOS (Apple Silicon and Intel) | `.zip` |

The Mac package is signed and approved by Apple. The Windows files are not signed, so Windows warns when you open a copy that you downloaded by hand. `SHA256SUMS` on the same page lets you check a download.

**From source**, with Rust 1.89 or newer and a C compiler:

```sh
git clone https://github.com/0furkancolak/beacon-uptime
cd beacon-uptime
cargo install --locked --path .
```

## Quick start

Write a `sites.toml`:

```toml
[[site]]
name = "home"
url = "https://example.com/"

[[site]]
name = "database"
type = "tcp"
address = "db.example.com:5432"
```

Check every site once. This needs no account and sends nothing:

```sh
beacon-uptime --once sites.toml              # prints a table and exits
```

Without other settings, messages go to Telegram. You get the token of a bot from BotFather:

```sh
export TELEGRAM_BOT_TOKEN="..."
export TELEGRAM_CHAT_ID="..."
beacon-uptime check sites.toml               # validates settings and variables
beacon-uptime test-notify sites.toml         # sends a test message
beacon-uptime sites.toml                     # watches and notifies
beacon-uptime --tui sites.toml               # the same with a live screen
beacon-uptime history sites.toml             # past outages and uptime
```

Other channels are set with `[[channel]]` in `sites.toml`. In Windows PowerShell, variables are written as `$env:TELEGRAM_BOT_TOKEN = "..."`.

## Limits

- **The real Telegram, ntfy, Slack and Discord services have not been tried yet.** All of them were tested with a local fake server. `test-notify` shows whether your channel works.
- Nothing is checked while the computer sleeps or the program is not running. It needs a machine that stays on, and it installs no background service itself.
- A message can arrive twice if the connection breaks after the channel accepted it. A repeat is preferred to a loss.
- The URL of a site is part of the message. A secret in the URL goes to the channel.
- Without `connectivity_hosts`, a failure of your own network looks like an outage of the sites.
- Times are in UTC, and `utc_offset` does not follow daylight saving time.
- HTTPS uses built-in root certificates, not those of the system. `ca_file` is there for private authorities.
- The launchd service on macOS was not fully tried. On Windows only the automatic tests ran, nobody has used it by hand. The Intel half of the Mac package was tried only with Rosetta.

The [full list](docs/usage.md#limits) has more details.

## Documentation

- [Usage reference](docs/usage.md): all commands and settings, exit codes, launchd, how it works and how it was tested
- [sites.example.toml](sites.example.toml): an example of every setting, with comments in Turkish
- [CHANGELOG.md](CHANGELOG.md): what changed in each version

## Contributing

Found a bug or missing something? Open an [issue](https://github.com/0furkancolak/beacon-uptime/issues). For a pull request, run the tests first:

```sh
cargo test
```

Please do not report a security problem in a public issue. [SECURITY.md](SECURITY.md) describes the private way. For anything else, there is the [Nafru contact page](https://nafru.com/en/contact).

## Support

Beacon Uptime is free, and every feature stays free whether or not you support it. If it is useful to you, you can support the work through [GitHub Sponsors](https://github.com/sponsors/nafrucom).

## Licence

[Apache-2.0](LICENSE). The licences of the libraries inside the program are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

Beacon Uptime is not affiliated with Telegram, ntfy, Slack or Discord.
