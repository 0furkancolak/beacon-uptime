# beacon-uptime

Siteleri yoklar, Telegram'a haber verir.

## Requirements

- Poll sites from a TOML file (URL, interval, expected status, timeout) and print a status table.
- Mark a site down only after N consecutive failures; notify exactly once on down and once on recovery.
- A failed notification is retried and does not stop the checks.
- The Telegram bot token and chat id come from environment variables and are never logged, including inside error URLs.
- Send no real Telegram message: test against a local mock server through a configurable base URL.
- Keep the state on disk (atomic writes, documented default place, can be turned off): after a restart an outage is not notified twice, a recovery in between is notified and unsent notifications are not lost. A damaged file does not stop the program, and the token is never written.
- Optionally require a text in the response body, reading only a bounded part of it.
- Tell in each notification when the event happened and how long the outage lasted. Obey Telegram's `retry_after`; after a permanent error such as a wrong token wait long and say clearly what to fix.
- Warn once when an HTTPS certificate expires within N days.
- Show the uptime percentage and average response time of the last 24 hours in the table, and offer `--once --json`.
- Document how to run it in the background with launchd.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
