# beacon-uptime

Siteleri yoklar, Telegram'a ve seçilen diğer kanallara haber verir.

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
- Document how to run it in the background with launchd, and print the service definition on request without installing it.
- Check TCP ports, DNS names, JSON fields, and HTTP requests with a chosen method, headers and body. Secret values come from environment variables. Redirects are followed only when asked.
- Notify through Telegram, a generic webhook, ntfy, or a webhook compatible with Slack or Discord, chosen per site. Test all of them against local mock servers only. Send a test message only when the user asks for it.
- Offer a live `ratatui` screen with the status, a response time graph and recent outages.
- Keep past outages with duration and reason, and show the uptime of the last 7 and 30 days.
- Send nothing during a maintenance period, but report an outage that lasts longer.
- Notify once when answers are too slow N times in a row, and once when they are normal again.
- Optionally repeat a lasting outage, and send a daily or weekly summary.
- Group sites, combine many simultaneous outages into one message, and do not take a missing network connection for an outage.
- Write a single-file HTML status page that hides addresses unless told otherwise. No server.
- Validate the configuration on request, and read it again on SIGHUP without losing the old one if the new one is broken.
- Configurations and state files of earlier versions keep working.

## Done

Every check in `CLAUDE.md` passes, the program was run and its output seen, the README is complete, and a pull request to `main` is open with its CI green.
