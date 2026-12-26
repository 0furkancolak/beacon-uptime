# Beacon Uptime: usage reference

[Back to the README](../README.md) | [Türkçe](usage.tr.md)

## Packages and source

Installation with Homebrew, Scoop or an installer is described in the [README](../README.md#install).

**From an archive:** the packages on the [Releases](https://github.com/0furkancolak/beacon-uptime/releases) page are for macOS (Apple Silicon and Intel), Linux (x86_64) and Windows (x86_64). Unpack the archive and put the program into a folder in your `PATH`:

```sh
tar -xzf beacon-uptime-*.tar.gz        # on macOS: unzip beacon-uptime-*.zip
cd beacon-uptime-*/
mkdir -p ~/.local/bin && cp beacon-uptime ~/.local/bin/
```

The download can be compared with `SHA256SUMS` on the same page. The Mac package is signed and approved by Apple. The Windows package is not signed, so Windows warns when a copy downloaded by hand is opened.

**From source:** you need Rust 1.89 or newer and a C compiler. On macOS the C compiler comes with the Xcode Command Line Tools. In the folder of the repository:

```sh
cargo install --path . --locked
```

This command installs the program to `~/.cargo/bin`. To build only, use `cargo build --release`. The program is then `target/release/beacon-uptime`.

## Running

Copy the example settings, which are in the package and in the repository:

```sh
cp sites.example.toml sites.toml
```

After you have edited the sites in `sites.toml`, you can check them once without any Telegram settings:

```sh
beacon-uptime --once sites.toml
beacon-uptime --once --json sites.toml
```

For continuous monitoring, the details of the bot are read from environment variables. You get the token from BotFather:

```sh
export TELEGRAM_BOT_TOKEN="..."
export TELEGRAM_CHAT_ID="..."
beacon-uptime sites.toml
```

In Windows PowerShell, variables are written as `$env:TELEGRAM_BOT_TOKEN = "..."`.

Shortened output of a trial with local fake servers:

```
2026-12-24 23:24:16 UTC  watching 2 site(s), press Ctrl+C to stop
2026-12-24 23:24:20 UTC  notification failed: DOWN shop: Telegram answered HTTP 502; retrying in 1s
2026-12-24 23:24:20 UTC
SITE  STATUS  FAILURES  TIME  CHECKED  UP 24H   AVG 24H  DETAIL
shop  DOWN    2         2 ms  0s ago   60.00%   2 ms     HTTP 500, expected 200
blog  UP      0         2 ms  4s ago   100.00%  2 ms     ok

2026-12-24 23:24:21 UTC  notification sent: DOWN shop
```

Ctrl+C stops the program. It also saves its state and stops when the terminal window it writes to is closed. To keep it running without the window, use `nohup` or send both outputs to a file. `UP 24H` is the percentage of successful checks in the last 24 hours, `AVG 24H` is the average response time of successful checks.

### Commands

| Command | What it does |
| --- | --- |
| `beacon-uptime sites.toml` | Watches continuously, prints the table and sends notifications |
| `beacon-uptime --tui sites.toml` | Shows the same on a live screen: state, response time line, recent outages, messages. `q` closes it, the arrow keys scroll |
| `beacon-uptime --once [--json] [--html FILE] sites.toml` | Checks every site once and sends no notification |
| `beacon-uptime check sites.toml` | Validates the settings and the required environment variables without using the network |
| `beacon-uptime history [--json] sites.toml [SITE]` | Shows stored outages with duration and reason, and the percentages of 24 hours, 7 and 30 days |
| `beacon-uptime test-notify sites.toml [CHANNEL]` | Sends a test message to all channels or to the named one |
| `beacon-uptime launchd sites.toml` | Prints a macOS service definition (plist) and installs nothing. Not available on Windows |

A view of the live screen (with local fake servers, shortened):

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

After a change to the settings file, the running program can read it again. If the new settings are wrong, the old ones stay in use and the reason is printed. A change to a channel, `state_file` or `save_state` needs a restart:

```sh
kill -HUP "$(pgrep -x beacon-uptime)"
```

Windows does not have this signal. There, the program looks at the settings file every second and reads it again on its own when it has changed.

### Settings file

[sites.example.toml](../sites.example.toml) has an example of every field, with comments in Turkish. Unknown fields are errors.

**General**

| Field | Default | Description |
| --- | --- | --- |
| `failure_threshold` | 3 | Number of failures in a row that count as down, 1 to 100 |
| `slow_threshold` | 3 | Number of checks in a row for slowness, 1 to 100 |
| `reminder_secs` | 0 | Interval of reminders about a lasting outage, at most 30 days, 0 turns them off |
| `grouping_secs` | 3 | How long a notification waits to be joined with similar ones, 0 to 600 |
| `connectivity_hosts` | none | At most 5 `"host:port"` entries. If none can be connected to, failures are not counted against the sites |
| `utc_offset` | `"+00:00"` | Offset from UTC for maintenance and summary times, `"+03:00"` for Türkiye |
| `table_interval_secs` | 60 | 1 to 86400 |
| `certificate_warning_days` | 14 | 0 to 365, 0 turns it off |
| `save_state` | `true` | `false` does not write the state to disk |
| `state_file` | `sites.state.json` for `sites.toml` | A relative path starts at the folder of the settings file |
| `html_file` | none | Status page that is updated while watching |
| `html_show_addresses` | `false` | `true` also writes the addresses of the sites to the page |
| `telegram.base_url` | `https://api.telegram.org` | `http://` only for this machine |

**`[[site]]`** (at most 200)

| Field | Default | Description |
| --- | --- | --- |
| `name` | required | Unique, at most 60 characters |
| `type` | `"http"` | `"http"`, `"tcp"` or `"dns"` |
| `group` | none | Written before the name (`web/shop`), also used for maintenance |
| `interval_secs`, `timeout_secs` | 60, 10 | 1 to 86400, 1 to 300 |
| `channels` | all | Names of the channels of this site, `[]` sends no notification |
| `slow_ms` | none | A response that takes longer counts as slow |
| `address` | required for tcp | `"host:port"`, successful if a connection can be made |
| `host`, `expected_ip` | `host` required for dns | Successful if the name resolves (and the expected address is there, if given) |
| `url` | required for http | Cannot contain a user name and password |
| `method` | `"GET"` | Also HEAD, POST, PUT, PATCH, DELETE, OPTIONS |
| `headers` | none | `{ Accept = "application/json" }` |
| `secret_headers` | none | `{ Authorization = "API_AUTH" }`: the value is read from the named environment variable |
| `body`, `body_env` | none | Body for POST, PUT and PATCH. `body_env` is the name of an environment variable |
| `follow_redirects` | `false` | Follows at most 5 redirects, cannot be combined with `secret_headers` or `body_env` |
| `expected_status` | 200 | 200 to 599 |
| `expected_text` | none | Searched in the first 1 MiB of the response |
| `json_field`, `json_equals` | none | A path such as `"checks.0.state"` and the expected text, number or true/false value |
| `ca_file` | none | PEM file used for this site instead of the built-in root certificates |

**`[[channel]]`** (at most 20)

Without any channel, there is one channel named `telegram` that uses `TELEGRAM_BOT_TOKEN` and `TELEGRAM_CHAT_ID`. As soon as channels are written, only those are used. Secrets do not go into the settings file but into environment variables. The file contains only the name of the variable.

| Field | Description |
| --- | --- |
| `name`, `type` | Required. Types: `"telegram"`, `"webhook"`, `"ntfy"`, `"slack"`, `"discord"` |
| `url_env` | Required except for Telegram: name of the variable that holds the address. The address has to be `https://`, for this machine it can be `http://` |
| `token_env` | Telegram token, or the `Authorization: Bearer` value for the others |
| `chat_id_env` | Telegram only |

A generic webhook receives this JSON: `{"event": "down", "sites": ["shop"], "summary": "DOWN shop", "text": "..."}`. Values of `event`: `down`, `up`, `reminder`, `slow`, `normal_speed`, `certificate`, `summary`, `test`.

**`[[maintenance]]`** and **`[summary]`**

A maintenance period has either `start` and `end` (`"2026-12-25 02:00"`) or `daily_start` and `daily_end` (`"02:00"`). The second form can have `days = ["sunday"]`. Without `sites` and `groups` it covers all sites. A summary has `every = "day"` or `"week"`, `at = "09:00"`, for a weekly one `weekday = "monday"`, and optionally `channels`.

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | At least one site failed its check with `--once`, or at least one message could not be sent with `test-notify` |
| 2 | Wrong usage, settings error or runtime error |

### Running in the background on macOS (launchd)

**This section was not fully tried:** it was not run with launchd and the real keychain. On macOS 27.3 (Apple M4) the generated file was confirmed to be a valid plist, and the command in it was run by hand with a fake `security` program. Create the service definition like this:

```sh
beacon-uptime launchd sites.toml > ~/Library/LaunchAgents/local.beacon-uptime.plist
```

The command uses the full paths of the program and of the settings file, so run it after both are in their final place. Secrets are not written to the plist, they are read from the keychain when the service starts. The entry needed for each variable is printed to stderr, for example (the command asks for the value):

```sh
security add-generic-password -s beacon-uptime -a TELEGRAM_BOT_TOKEN -w
security add-generic-password -s beacon-uptime -a TELEGRAM_CHAT_ID -w
```

To start and stop it:

```sh
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.beacon-uptime.plist
launchctl bootout gui/$(id -u)/local.beacon-uptime
```

The logs are written to `beacon-uptime.table.log` and `beacon-uptime.events.log` next to the settings file, and they do not shrink on their own. A larger `table_interval_secs` slows the growth of the first one.

## How it works

- **Checks:** every site has its own thread, so a slow site does not delay the others. For HTTP sites a request is sent and the status code is checked, for TCP a connection is made, for DNS the name is resolved with the resolver of the system. With `expected_text`, the first 1 MiB of the body is read and searched, and upper and lower case matter. The timeout covers the whole request from the DNS query to the last byte.
- **Decision:** a site starts as `PENDING`. Failures below the threshold make it `FAILING`, at the threshold it becomes `DOWN`. A single successful check makes the site `UP` and resets the counter. Notifications are made only when a site enters and leaves `DOWN`. With `reminder_secs`, a lasting outage is repeated at that interval.
- **Maintenance:** checks go on during maintenance and the result is shown as `MAINTENANCE`, but it does not count towards failures or percentages and makes no notification. An outage that lasts after the maintenance is reported with the usual threshold.
- **Slowness:** when successful responses exceed `slow_ms` `slow_threshold` times in a row, one "slow" notification is sent, and one "back to normal" after the same number of fast responses. A slow site does not count as down.
- **Network failure:** when a check fails and `connectivity_hosts` is set, a TCP connection to those addresses is tried. If none opens, the result is shown as `OFFLINE` and not counted against the site.
- **Joining:** every notification waits for `grouping_secs`. Three or more notifications of the same kind within this time become one message, which lists at most 20 site names.
- **Channels:** every channel has its own queue and thread, so a broken channel does not delay the others. Mentions (`@everyone`) are turned off in Discord messages, and special characters are escaped for Slack.
- **Notifications:** the message about an outage contains the time of the first failure, the one about the recovery contains the time of the recovery and the duration. Messages are sent from the queue in order. A failed delivery is tried again at intervals that grow from 1 second to 60 seconds, until it is accepted. If the channel asks for a wait with a `Retry-After` header or a `retry_after` field, that time is respected (at most 24 hours). For permanent errors such as a wrong token or chat id, stderr says what to correct and the program waits 30 minutes. After you correct it and restart the program, the waiting messages are sent at once. Checks go on in the meantime.
- **State file:** current outages, the last 100 outages per site, unsent notifications, the statistics of 24 hours and 30 days, certificates already warned about and the time of the last summary are kept as JSON. The file of an old version can still be read. Changes to outages and notifications are written at once, statistics within 60 seconds and when the program is stopped with Ctrl+C or `SIGTERM` (on Windows with Ctrl+C, Ctrl+Break, or by closing the window or the session). New content first goes to a temporary file, which then replaces the old one in one step. A broken file is set aside with the ending `.corrupt`, and the program goes on with an empty state. If the file cannot be written, there is a warning and the checks go on. A `.lock` file keeps two programs from using the same state. The token, chat id and channel addresses are not written to the file.
- **Certificates:** for HTTPS sites, the end date of the certificate is read over a separate connection after a successful check, at most once an hour. One warning is sent per certificate. A renewed certificate is watched again.
- **Single check:** `--once` reads the state file to show statistics, does not change the file and sends no notification.
- **Summary:** the daily or weekly message lists at most 20 sites, starting with the lowest percentage, with the number and total duration of outages. None is sent on the first run. For summaries missed while the program was off, one message is sent at the start.
- **Status page:** a single HTML file without scripts and outside resources, replaced in one step with every table. The program opens no server. You can open the file in a browser or copy it wherever you like. Addresses are not written by default.
- **Table:** it is printed when the state of a site changes and every `table_interval_secs`. Changes close together (0.2 seconds) are joined in one table. The first results are shown together at the start. A slow site delays the first table by at most 2 seconds and is shown as `PENDING` until its result arrives. Tables and messages use UTC. The table goes to stdout, other messages go to stderr. Both are written in separate threads, so a full pipe or a terminal paused with Ctrl+S does not hold up checks and notifications. Extra output that piles up during that time is dropped. If stdout is closed, the program ends with code 2.
- **Privacy:** the texts of HTTP errors are fixed, messages of the library that may contain the URL are not used. An error in the settings file is reported with its line and the field name if it is known, but never with the value or an unknown key from the file. Values read from environment variables are not written to any output. If a JSON field differs from what was expected, the received value is not shown.

The code under `src/` is divided by topic: `probe` checks, `health` and `slowness` decide, `monitored_site` joins what is known about a site, `dispatcher`, `notifier` and `channel` send messages, `state` writes to disk, `watch` and `once` bring these together, and `table`, `tui` and `status_page` show the result.

## Tests

```sh
cargo test --locked
```

`tests/e2e/macos.rs` runs only on macOS. The tests use only fake servers and free ports on `127.0.0.1` and connect to no real notification service.

## Limits

- Only reported outages survive a restart. The counter of failures below the threshold is reset. The same applies when the settings are read again. After a sudden stop, the statistics of the last 60 seconds can be lost. A site with a changed name or URL counts as a new site.
- The duration of an outage includes the time during which the program was off. If the site recovered in that time, the recovery time is the first check at which the program saw it.
- The 24-hour statistics are kept in slices of 15 minutes, so the window varies between 23 hours 45 minutes and 24 hours. The percentages of 7 and 30 days are calculated with UTC days including today, and they accumulate from the version that introduced them. The percentage counts checks, not time.
- **A message cannot be guaranteed to arrive exactly once in every case.** The program makes one notification for every outage and recovery. But if it is interrupted between the delivery and its record, or if the channel accepts a message and its answer does not arrive within 60 seconds or gets lost, nobody can know whether the message arrived, and another attempt can send the same message again. The Telegram API offers no key to prevent this. A joined message also counts as one notification. The program prefers a possible repeat to a lost notification.
- `utc_offset` is fixed and does not follow daylight saving time. Messages and tables show UTC.
- Without `connectivity_hosts`, a network failure cannot be told apart from a site outage. With it, failures of local sites on this computer are not counted either while there is no network.
- A message that entered the queue before a maintenance period can be sent during it.
- The DNS check uses the resolver of the operating system. A certain name server cannot be chosen, record types such as MX or TXT are not checked, and the result can come from a cache.
- When redirects are followed, values in `headers` can also be sent to the new address. For secrets, use `secret_headers` or `body_env`.
- The response time line on the live screen shows checks since the program started and is not written to disk. When it is closed with Ctrl+C or `q`, the exit code is 0.
- Channels cannot be changed while the program is running, because a delivery in progress could then be made twice.
- When 1000 messages are waiting in the queue, newer ones are dropped, and stderr says so.
- Without `expected_text` the body is not read, so a truncated body is not noticed. Text is searched as UTF-8, other encodings are not converted. A JSON field is also searched only within the first 1 MiB, and a longer response counts as invalid JSON.
- HTTPS uses the Mozilla root certificates built into the program. Private certificates added only to the operating system are not accepted. For such sites, use `ca_file`.
- The date of a certificate is read over a direct connection, without a proxy. Where no direct access exists, this warning does not work, and the reason is printed to stderr once an hour.
- The environment variables `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and `NO_PROXY` are applied. With a proxy, the result is the state as seen through it.
- The URL of the site is added to the notification text. If the URL contains a secret parameter, it goes to the channel.
- On macOS the limit of open files is raised to 10,240 at the start (the default of the system is 256). On other systems it is left as it is.
- Nothing is checked while the computer sleeps. The background service does not install itself.
- **Tried:** the program was built on Linux and on macOS 27.3 (Apple M4) and run with local fake servers. On macOS, HTTP, HTTPS, TCP and DNS checks, notifications and retries, restarts, signals, 200 sites with a limit of 256 open files, and the table and live screen in a virtual terminal were tried.
- **Windows:** the tests run on a Windows Server 2022 machine of GitHub, and nobody has used it by hand. The tests stop the program with Ctrl+Break. Ctrl+C, closing the window and the live screen were not tried there. There is no background service definition (the `launchd` command), the program works as long as it stays open. Windows tries a closed port again for about two seconds, so with a shorter `timeout_secs` the result is "timed out" instead of "connection refused".
- **Not tried:** the Intel half of the Mac package was tried with Rosetta, not on a real Intel Mac. The launchd service, the real keychain and the behaviour after the computer wakes up were not tried. The DNS check was tried on macOS only with names that the computer answers itself. No message was sent to the real Telegram, ntfy, Slack or Discord, all were tried with a local fake server. HTTPS was tried only with certificates made by the tests and a local server, not with a real HTTPS site on the internet or a real name server. A complete loss of the network was imitated with a local address that cannot be reached.
