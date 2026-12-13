use super::{Action, Probe, Transport};
use std::{
    net::Ipv4Addr,
    process::{Output, Stdio},
};
use tokio::{net::UdpSocket, process::Command};

pub struct Network {
    wake: Option<(Ipv4Addr, [u8; 6])>,
    ssh: String,
    identity: String,
    known: String,
}

fn packet(mac: [u8; 6]) -> [u8; 102] {
    let mut bytes = [255; 102];
    for part in bytes[6..].as_chunks_mut::<6>().0 {
        part.copy_from_slice(&mac);
    }
    bytes
}
fn classify(success: bool, stdout: &[u8], stderr: &[u8]) -> Probe {
    if success {
        return String::from_utf8_lossy(stdout)
            .trim()
            .parse()
            .map_or(Probe::Unknown, Probe::Online);
    }
    let message = String::from_utf8_lossy(stderr);
    if message.starts_with("ssh: connect to host ")
        && (message
            .trim_end()
            .ends_with("port 22: Connection timed out")
            || message.trim_end().ends_with("port 22: No route to host"))
    {
        Probe::Offline
    } else {
        Probe::Unknown
    }
}
impl Network {
    #[must_use]
    pub fn configured(host: &str) -> Option<Self> {
        let get = |key: &str| {
            std::env::var(format!("OPENHOME_{host}_{key}"))
                .ok()
                .filter(|s| !s.trim().is_empty())
        };
        let ssh = get("SSH")?;
        let (user, ip) = ssh.split_once('@')?;
        if user.is_empty()
            || !user
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || user.starts_with('-')
        {
            return None;
        }
        ip.parse::<Ipv4Addr>().ok()?;
        let wake = if matches!(host, "NIKA" | "ZAZA") {
            let mac = get("MAC")?
                .split(':')
                .map(|s| u8::from_str_radix(s, 16))
                .collect::<Result<Vec<_>, _>>()
                .ok()?
                .try_into()
                .ok()?;
            Some((get("BROADCAST")?.parse().ok()?, mac))
        } else {
            None
        };
        Some(Self {
            wake,
            ssh,
            identity: get("IDENTITY")?,
            known: get("KNOWN_HOSTS")?,
        })
    }
    async fn command(&self, command: &str) -> std::io::Result<Output> {
        Command::new("ssh")
            .kill_on_drop(true)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .args([
                "-F",
                "/dev/null",
                "-T",
                "-oBatchMode=yes",
                "-oConnectTimeout=3",
                "-oIdentitiesOnly=yes",
                "-oIdentityAgent=none",
                "-oStrictHostKeyChecking=yes",
                "-oGlobalKnownHostsFile=/dev/null",
            ])
            .arg(format!("-oUserKnownHostsFile={}", self.known))
            .args(["-i", &self.identity, "--", &self.ssh, command])
            .output()
            .await
    }
    async fn wake(broadcast: Ipv4Addr, mac: [u8; 6]) -> std::io::Result<usize> {
        let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await?;
        sock.set_broadcast(true)?;
        sock.send_to(&packet(mac), (broadcast, 9)).await
    }
}
impl Transport for Network {
    async fn probe(&self) -> Probe {
        self.command("status").await.map_or(Probe::Unknown, |out| {
            classify(out.status.success(), &out.stdout, &out.stderr)
        })
    }
    async fn send(&self, action: Action) -> bool {
        let command = match action {
            Action::Wake => {
                return match self.wake {
                    Some((ip, mac)) => matches!(Self::wake(ip, mac).await, Ok(102)),
                    None => false,
                };
            }
            Action::Shutdown => "shutdown",
            Action::Reboot => "reboot",
        };
        self.command(command)
            .await
            .is_ok_and(|out| out.status.success())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn magic_packet() {
        let mac = [1, 2, 3, 4, 5, 6];
        let data = packet(mac);
        assert_eq!(&data[..6], &[255; 6]);
        assert_eq!(data[6..], mac.repeat(16));
    }
    #[test]
    fn only_connect_failure_implies_offline() {
        for message in [
            "Permission denied",
            "ssh: connect to host example port 22: Connection refused",
            "Host key verification failed.",
            "Connection timed out during banner exchange",
        ] {
            assert!(matches!(
                classify(false, b"", message.as_bytes()),
                Probe::Unknown
            ));
        }
        assert!(matches!(
            classify(
                false,
                b"",
                b"ssh: connect to host example port 22: Connection timed out\r\n"
            ),
            Probe::Offline
        ));
        assert!(matches!(classify(true, b"bad data", b""), Probe::Unknown));
    }
}
