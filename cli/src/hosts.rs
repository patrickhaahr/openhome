use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use clap::{Args, Subcommand};
use reqwest::{StatusCode, blocking::Client};
use serde_json::Value;

#[derive(Debug, Args)]
pub struct Hosts {
    #[arg(value_parser = ["nika", "zaza"])]
    host: String,
    #[command(subcommand)]
    operation: Operation,
}

#[derive(Debug, Subcommand)]
enum Operation {
    #[command(about = "Read power and operation status")]
    Status,
    #[command(about = "Send Wake-on-LAN (Nika may need a local disk passphrase)")]
    Wake(Wait),
    #[command(about = "Power off the host")]
    Shutdown(Confirmed),
    #[command(about = "Restart the host (Nika may need a local disk passphrase)")]
    Reboot(Confirmed),
}

#[derive(Debug, Args)]
struct Confirmed {
    #[arg(long, required = true, help = "Confirm this disruptive action")]
    confirm: bool,
    #[command(flatten)]
    wait: Wait,
}

#[derive(Debug, Args)]
struct Wait {
    #[arg(
        long = "wait",
        value_name = "SECONDS",
        num_args = 0..=1,
        default_missing_value = "180",
        value_parser = clap::value_parser!(u64).range(1..=180),
        help = "Wait for completion after dispatch (1 to 180 seconds, default 180)"
    )]
    seconds: Option<u64>,
}

impl Hosts {
    pub fn execute(&self, client: &Client, base: &str, key: &str) -> Result<Value> {
        let path = format!("{base}/api/hosts/{}", self.host);
        let status_url = format!("{path}/status");
        let (action, wait) = match &self.operation {
            Operation::Status => {
                let (code, reply) = super::send(client.get(status_url), key)?;
                ensure!(
                    code == StatusCode::OK && reply["host"] == self.host,
                    "unexpected host status response"
                );
                return Ok(reply);
            }
            Operation::Wake(wait) => ("wake", wait),
            Operation::Shutdown(opts) => ("shutdown", &opts.wait),
            Operation::Reboot(opts) => ("reboot", &opts.wait),
        };
        let (code, reply) = super::send(client.post(format!("{path}/{action}")), key)?;
        ensure!(
            code == StatusCode::ACCEPTED
                && reply["host"] == self.host
                && reply["action"] == action
                && reply["phase"] == "pending",
            "unexpected dispatch response"
        );
        let operation_id = reply["operation_id"]
            .as_str()
            .filter(|id| !id.trim().is_empty())
            .context("missing operation ID in dispatch response")?;
        let Some(seconds) = wait.seconds else {
            return Ok(reply);
        };
        let deadline = Instant::now() + Duration::from_secs(seconds);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            ensure!(!remaining.is_zero(), "timed out waiting for {action}");
            let request = client
                .get(&status_url)
                .timeout(remaining.min(Duration::from_secs(10)));
            let (code, reply) = super::send(request, key)?;
            ensure!(
                code == StatusCode::OK
                    && reply["host"] == self.host
                    && reply["action"] == action
                    && reply["operation_id"] == operation_id,
                "unexpected operation while waiting for {action}"
            );
            match reply["phase"].as_str() {
                Some("completed") => return Ok(reply),
                Some("pending") => {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    std::thread::sleep(remaining.min(Duration::from_secs(2)));
                }
                Some("timed_out") => bail!("{action} timed out"),
                Some("failed") => bail!("{action} failed"),
                _ => bail!("unexpected operation phase"),
            }
        }
    }
}
