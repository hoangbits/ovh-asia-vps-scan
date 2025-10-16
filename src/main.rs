use std::time::{Duration, SystemTime};

use anyhow::{anyhow, Context, Result};
use clap::Parser;
use html_escape::encode_text;
use humantime::format_duration;
use reqwest::Client;
use serde::Deserialize;
use teloxide::{
    prelude::{Bot, Requester},
    types::{ChatId, ParseMode},
};
use tokio::{
    select,
    signal,
    time::{self, MissedTickBehavior},
};

#[derive(Parser, Debug)]
#[command(
    name = "ovh-alert",
    author,
    version,
    about = "Polls OVH availability and sends Telegram alerts when stock appears."
)]
struct Args {
    /// OVH availability endpoint URL (e.g. https://eu.api.ovh.com/1.0/...).
    #[arg(long, env = "OVH_API_URL")]
    api_url: String,

    /// Datacenter code to monitor (default: ap-southeast-sgp).
    #[arg(long, env = "DATACENTER_CODE", default_value = "ap-southeast-sgp")]
    datacenter_code: String,

    /// Target status that triggers an alert (default: available).
    #[arg(long, env = "TARGET_STATUS", default_value = "available")]
    target_status: String,

    /// Polling interval (humantime format, e.g. 30m, 1h).
    #[arg(
        long,
        env = "CHECK_INTERVAL",
        default_value = "30m",
        value_parser = humantime::parse_duration
    )]
    interval: Duration,

    /// Telegram bot token (keep secret).
    #[arg(long, env = "TELEGRAM_BOT_TOKEN", hide_env_values = true)]
    telegram_bot_token: String,

    /// Telegram chat ID to send alerts to.
    #[arg(long, env = "TELEGRAM_CHAT_ID")]
    telegram_chat_id: i64,
}

#[derive(Debug, Deserialize)]
struct AvailabilityResponse {
    datacenters: Vec<Datacenter>,
}

#[derive(Debug, Deserialize)]
struct Datacenter {
    code: String,
    status: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    run(args).await
}

async fn run(args: Args) -> Result<()> {
    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .context("failed to build HTTP client")?;

    let bot = Bot::new(args.telegram_bot_token.clone());
    let chat_id = ChatId(args.telegram_chat_id);

    println!(
        "Monitoring '{}' for status '{}' every {}",
        args.datacenter_code,
        args.target_status,
        format_duration(args.interval)
    );

    let mut ticker = time::interval(args.interval);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);

    let mut previous_status: Option<String> = None;

    loop {
        select! {
            _ = ticker.tick() => {
                match fetch_status(&client, &args.api_url, &args.datacenter_code).await {
                    Ok(current_status) => {
                        println!("{} => {}", args.datacenter_code, current_status);

                        if let Some(prev) = &previous_status {
                            if current_status == args.target_status && prev != &args.target_status {
                                if let Err(err) = send_alert(&bot, chat_id, &args.datacenter_code, &current_status).await {
                                    eprintln!("failed to send alert: {err}");
                                } else {
                                    println!("Alert sent for {} now {}", args.datacenter_code, current_status);
                                }
                            }
                        }

                        previous_status = Some(current_status);
                    }
                    Err(err) => {
                        eprintln!("error fetching status: {err}");
                    }
                }
            }
            _ = signal::ctrl_c() => {
                println!("Shutdown requested, exiting.");
                break;
            }
        }
    }

    Ok(())
}

async fn fetch_status(client: &Client, url: &str, code: &str) -> Result<String> {
    let response = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("request to {url} failed"))?;

    if !response.status().is_success() {
        return Err(anyhow!("HTTP {} returned from {url}", response.status()));
    }

    let availability = response
        .json::<AvailabilityResponse>()
        .await
        .context("failed to parse availability response")?;

    availability
        .datacenters
        .into_iter()
        .find(|dc| dc.code == code)
        .map(|dc| dc.status)
        .ok_or_else(|| anyhow!("datacenter code {code} not present in response"))
}

async fn send_alert(bot: &Bot, chat_id: ChatId, code: &str, status: &str) -> Result<()> {
    let timestamp = humantime::format_rfc3339_seconds(SystemTime::now());
    let message = format!(
        "<b>OVH Alert</b>\nDatacenter <code>{}</code> is now <b>{}</b>.\nTimestamp: <code>{}</code>",
        encode_text(code),
        encode_text(status),
        encode_text(&timestamp.to_string()),
    );

    bot.send_message(chat_id, message)
        .parse_mode(ParseMode::Html)
        .await
        .context("telegram send_message failed")?;

    Ok(())
}
