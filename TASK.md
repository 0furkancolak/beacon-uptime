# beacon-uptime

Siteleri yoklar, Telegram'a haber verir.

## Requirements

- Poll sites from a TOML file (URL, interval, expected status, timeout) and print a status table.
- Mark a site down only after N consecutive failures; notify exactly once on down and once on recovery.
- A failed notification is retried and does not stop the checks.
- The Telegram bot token and chat id come from environment variables and are never logged, including inside error URLs.
- Send no real Telegram message: test against a local mock server through a configurable base URL.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
