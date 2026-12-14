use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use clap::{Args, Subcommand};
use reqwest::{StatusCode, blocking::Client};
use serde_json::Value;

#[derive(Debug, Args)]
pub struct Hosts {
    #[arg(value_parser = ["nika", "zaza", "vivi", "lili"])]
    host: String,
    #[command(subcommand)]
    operation: Operation,
}

#[derive(Debug, Subcommand)]
enum Operation {
    #[command(about = "Read power and operation status")]
    Status,
    #[command(about = "Wake Nika or Zaza (Nika may need a local disk passphrase)")]
    Wake(Wait),
    #[command(
        about = "Power off the host. Shutting down Lili stops OpenHome until physical power-on."
    )]
    Shutdown(Confirmed),
    #[command(about = "Restart the host (Nika may need a local disk passphrase)")]
    Reboot(Confirmed),
}

#[derive(Debug, Args)]
struct Confirmed {
    #[arg(
        long,
        required = true,
        help = "Confirm disruption. Vivi hosts Vaultwarden and DNS and may need physical access to power back on."
    )]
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
            Operation::Wake(wait) => {
                ensure!(
                    matches!(self.host.as_str(), "nika" | "zaza"),
                    "Wake-on-LAN is unavailable for Vivi and Lili"
                );
                ("wake", wait)
            }
            Operation::Shutdown(opts) => {
                ensure!(
                    self.host != "lili" || opts.wait.seconds.is_none(),
                    "Lili runs OpenHome and cannot confirm its own shutdown. Omit --wait."
                );
                ("shutdown", &opts.wait)
            }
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
            let (code, reply) = match super::send(request, key) {
                Err(error)
                    if self.host == "lili" && action == "reboot" && temporary_outage(&error) =>
                {
                    wait_for_poll(deadline);
                    continue;
                }
                result => result?,
            };
            ensure!(
                code == StatusCode::OK
                    && reply["host"] == self.host
                    && reply["action"] == action
                    && reply["operation_id"] == operation_id,
                "unexpected operation while waiting for {action}"
            );
            match reply["phase"].as_str() {
                Some("completed") => return Ok(reply),
                Some("pending") => wait_for_poll(deadline),
                Some("timed_out") => bail!("{action} timed out"),
                Some("failed") => bail!("{action} failed"),
                _ => bail!("unexpected operation phase"),
            }
        }
    }
}

fn wait_for_poll(deadline: Instant) {
    let remaining = deadline.saturating_duration_since(Instant::now());
    std::thread::sleep(remaining.min(Duration::from_secs(2)));
}

fn temporary_outage(error: &anyhow::Error) -> bool {
    error.downcast_ref::<reqwest::Error>().is_some_and(|e| {
        e.is_connect()
            || e.is_timeout()
            || e.is_request()
            || e.status().is_some_and(|s| s.is_server_error())
    })
}
