# OVH Alert

Rust utility that polls an OVH availability endpoint and sends a Telegram message when a given datacenter flips to a target status (defaults to `available`). Uses [`teloxide`](https://github.com/teloxide/teloxide) for Telegram integration.

## Prerequisites
- Rust 1.88+ (`rustup self update` if needed).
- Telegram bot credentials (token + chat ID).
- An OVH API endpoint that exposes datacenter availability JSON.

## Creating a Telegram bot
1. Open Telegram and chat with [@BotFather](https://t.me/BotFather).
2. Send `/newbot`, pick a name and username, then copy the HTTP API token.
3. Start a conversation with your bot (or add it to a private group) so it can send you messages.
4. Determine the chat ID:
   - Easiest: forward any message from the chat to [@getidsbot](https://t.me/getidsbot) and note the `chat_id`, **or**
   - Run `curl "https://api.telegram.org/bot<YOUR_TOKEN>/getUpdates"` and use the `chat.id` value from the JSON.

Store the sensitive values securely; the app expects them as environment variables.

## Configuration
Environment variable | CLI flag | Default | Purpose
-------------------- | -------- | ------- | -------
`OVH_API_URL` | `--api-url` | _required_ | OVH JSON availability endpoint
`DATACENTER_CODE` | `--datacenter-code` | `ap-southeast-sgp` | Datacenter code to track
`TARGET_STATUS` | `--target-status` | `available` | Status that triggers an alert
`CHECK_INTERVAL` | `--interval` | `30m` | Polling cadence (humantime syntax e.g. `45m`, `2h`)
`TELEGRAM_BOT_TOKEN` | `--telegram-bot-token` | _required_ | Telegram bot token from BotFather
`TELEGRAM_CHAT_ID` | `--telegram-chat-id` | _required_ | Numeric chat ID to receive the alert

CLI flags override environment variables when both are set.

## Running
```bash
cd /Users/le/repos/ovh-alert
export OVH_API_URL="https://api.ovh.com/..."
export TELEGRAM_BOT_TOKEN="123456:ABC..."
export TELEGRAM_CHAT_ID="123456789"
# Optional overrides:
# export DATACENTER_CODE="eu-west-gra"
# export TARGET_STATUS="available"
# export CHECK_INTERVAL="15m"

cargo run --release
# or provide flags:
# cargo run --release -- --api-url "$OVH_API_URL" --interval 15m
```

The app logs each poll to stdout. When it observes a transition from a non-target status to the desired one, it sends a formatted Telegram message and logs `Alert sent ...`.

## Scheduling
- **Systemd timer**: wrap `cargo run --release` in a small script and call it from a `systemd` service/timer unit.
- **Cron**: use `*/30 * * * * /usr/local/bin/ovh-alert` after building a release binary (`cargo build --release`).

Ensure the environment variables are sourced in whichever scheduler you choose (e.g. via an `.env` file sourced inside the script).

## Extending
- Track multiple datacenters by loading a list from a config file and iterating over them.
- Add retries/backoff around the HTTP request if transient OVH errors appear.
- Hook into other notifiers (email, Slack, etc.) by extending `send_alert`.
