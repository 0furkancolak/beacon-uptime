<img src="assets/logo/logo.svg" width="128" height="128" alt="A lighthouse sending out light">

# beacon-uptime

[Türkçe](README.md) (complete documentation)

beacon-uptime polls web sites, TCP ports and DNS names from your terminal. After N failures in a row it sends one "down" message, and one "up" message when the site answers again. Messages go to Telegram, ntfy, a Slack or Discord compatible webhook, or any URL that accepts JSON. There is no server, account or database.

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

Installers are on [the page of the latest release](https://github.com/0furkancolak/beacon-uptime/releases/latest): `-setup.exe` for Windows, `.deb` for Debian and Ubuntu. The Windows file is not signed, so Windows warns when it is opened.

**From a package:** the [Releases](https://github.com/0furkancolak/beacon-uptime/releases) page has packages for macOS (Apple Silicon and Intel), Linux (x86_64) and Windows (x86_64). Unpack the archive and copy `beacon-uptime` to a folder in your `PATH`. The Mac package is signed and approved by Apple. The Windows package is not signed, so Windows warns when a copy downloaded by hand is opened.

**From source:** you need Rust 1.89 or newer and a C compiler. In a checkout of this repository:

```sh
cargo install --path . --locked
```

## Use

A minimal `sites.toml`:

```toml
[[site]]
name = "home"
url = "https://example.com/"

[[site]]
name = "database"
type = "tcp"
address = "db.example.com:5432"
```

```sh
beacon-uptime --once sites.toml          # check every site once, send nothing

export TELEGRAM_BOT_TOKEN="..."          # secrets come from the environment
export TELEGRAM_CHAT_ID="..."
beacon-uptime check sites.toml           # validate the configuration
beacon-uptime test-notify sites.toml     # send a test message
beacon-uptime sites.toml                 # watch and notify
beacon-uptime --tui sites.toml           # the same with a live screen
beacon-uptime history sites.toml         # past outages and uptime
beacon-uptime launchd sites.toml         # print a macOS service definition (not on Windows)
```

Example output:

```
SITE  STATUS  FAILURES  TIME  CHECKED  UP 24H   AVG 24H  DETAIL
shop  DOWN    2         2 ms  0s ago   60.00%   2 ms     HTTP 500, expected 200
blog  UP      0         2 ms  4s ago   100.00%  2 ms     ok
```

Other channels, maintenance periods, slowness alerts, reminders, summaries and the HTML status page are shown in [sites.example.toml](sites.example.toml). `beacon-uptime --help` lists every option.

## Limits

- A message can arrive twice if the connection breaks after the channel accepted it. The program prefers a repeated message to a lost one.
- It cannot tell a broken network on your computer from an outage unless you set `connectivity_hosts`.
- Nothing is checked while the computer is asleep or the program is not running.
- Times are shown in UTC. `utc_offset` is fixed and does not follow daylight saving time.
- Certificates are verified with built-in root certificates, not those of the system. Use `ca_file` for a private authority.
- Closing the terminal window stops the program. Use `nohup`, or send both outputs to files, to keep it running.
- On Windows the tests run on a Windows Server 2022 machine of GitHub, but nobody has used it by hand. There is no `SIGHUP` there: the program looks at its configuration file every second and reads it again when it changed. There is no `launchd` command and no other background service. The tests stop the program with Ctrl+Break; Ctrl+C, closing the window and the live screen were not tried. Windows tries a closed port again for about two seconds, so with a shorter `timeout_secs` the result is "timed out" instead of "connection refused".
- It was tested on Linux and on macOS 27.3 (Apple M4) with local test servers. The Intel half of the Mac package was tried with Rosetta, not on a real Intel Mac. launchd, the real keychain, real name servers, the behaviour after sleep and the real notification services have not been tested yet.

## License

[Apache-2.0](LICENSE). The licences of the libraries are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Please report security problems as described in [SECURITY.md](SECURITY.md).

beacon-uptime is not affiliated with Telegram, ntfy, Slack or Discord.
