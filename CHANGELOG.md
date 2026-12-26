# Changelog

## 0.2.0

- The licence is Apache-2.0 instead of MIT
- A setup program for Windows and a `.deb` package for Debian and Ubuntu
- The Mac package also runs on Macs with an Intel processor.
- Package for Windows (x86_64). The configuration is read again there when its file changes.
- Installation with Homebrew and Scoop.

## 0.1.0

First version.

- Checks HTTP(S) sites (status, text, JSON field, method, headers, body, redirects), TCP ports and DNS names.
- Notifies once when a site goes down and once when it recovers, through Telegram, ntfy, Slack or Discord compatible webhooks, or a generic JSON webhook.
- Warns about slow answers and expiring certificates. Optionally repeats lasting outages and sends a daily or weekly summary.
- Combines outages that happen together, and ignores failures during maintenance or without a network connection.
- Shows a table, a live screen, JSON, past outages with uptime percentages, or an HTML status page.
- Keeps its state across restarts and reads the configuration again on SIGHUP.
- Prints a launchd service definition for macOS.
