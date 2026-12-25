<img src="assets/logo/logo.svg" width="128" height="128" alt="A lighthouse sending out light">

# beacon-uptime

[Türkçe](README.md) (complete documentation)

beacon-uptime polls web sites, TCP ports and DNS names from your terminal. After N failures in a row it sends one "down" message, and one "up" message when the site answers again. Messages go to Telegram, ntfy, a Slack or Discord compatible webhook, or any URL that accepts JSON. There is no server, account or database.

## Install

**From a package:** the [Releases](https://github.com/0furkancolak/beacon-uptime/releases) page has packages for macOS (Apple Silicon) and Linux (x86_64). If nothing has been released yet, build from source. Unpack the archive and copy `beacon-uptime` to a folder in your `PATH`. If the package is not notarized, macOS blocks the first start; you can allow it under System Settings → Privacy & Security.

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
beacon-uptime launchd sites.toml         # print a macOS service definition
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
- It was tested on Linux and on macOS 27.3 (Apple M4) with local test servers. The macOS package, launchd, the real keychain, real name servers, the behaviour after sleep and the real notification services have not been tested yet.

## License

[MIT](LICENSE). The licences of the libraries are in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Please report security problems as described in [SECURITY.md](SECURITY.md).

beacon-uptime is not affiliated with Telegram, ntfy, Slack or Discord.
