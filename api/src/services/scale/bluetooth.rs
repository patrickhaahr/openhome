#[path = "protocol.rs"]
mod protocol;

use anyhow::{Context, Result, bail, ensure};
use bluer::{
    Device, Uuid,
    gatt::{
        WriteOp,
        remote::{Characteristic, CharacteristicWriteRequest},
    },
};
use futures_util::StreamExt;
use protocol::{Action, Transfer};
use std::time::Duration;
use tokio::time::{sleep, timeout};

const SERVICE: Uuid = Uuid::from_u128(0x0000ffe0_0000_1000_8000_00805f9b34fb);
const CHANNEL: Uuid = Uuid::from_u128(0x0000ffe1_0000_1000_8000_00805f9b34fb);

pub(super) async fn sync(scale: &super::Scale, db: &sqlx::SqlitePool) -> Result<u64> {
    let address = scale.address;
    timeout(Duration::from_secs(120), async {
        let session = bluer::Session::new().await?;
        let adapter = session.default_adapter().await?;
        let device = adapter.device(address)?;
        ensure!(device.is_paired().await?, "Scale is not paired");
        let _connection = if device.is_connected().await? {
            None
        } else {
            let discovery = adapter.discover_devices_with_changes().await?;
            tokio::pin!(discovery);
            timeout(Duration::from_secs(15), async {
                while let Some(event) = discovery.next().await {
                    if matches!(event, bluer::AdapterEvent::DeviceAdded(found) if found == address)
                        && device.rssi().await?.is_some()
                    {
                        return Ok(());
                    }
                }
                bail!("Scale discovery stopped")
            })
            .await
            .context("Scale is asleep")??;
            let connection = Connection(device.clone());
            timeout(Duration::from_secs(15), device.connect()).await??;
            Some(connection)
        };
        let channel = find_channel(&device).await?;
        history(&channel, scale, db).await
    })
    .await
    .context("Scale read timed out")?
}

struct Connection(Device);

impl Drop for Connection {
    fn drop(&mut self) {
        let device = self.0.clone();
        tokio::spawn(async move {
            let _ = timeout(Duration::from_secs(3), device.disconnect()).await;
        });
    }
}

async fn find_channel(device: &Device) -> Result<Characteristic> {
    for service in device.services().await? {
        if service.uuid().await? == SERVICE {
            for characteristic in service.characteristics().await? {
                if characteristic.uuid().await? == CHANNEL {
                    return Ok(characteristic);
                }
            }
        }
    }
    bail!("Missing scale channel")
}

async fn send(channel: &Characteristic, packet: &[u8]) -> Result<()> {
    let request = CharacteristicWriteRequest {
        op_type: WriteOp::Request,
        ..Default::default()
    };
    channel.write_ext(packet, &request).await?;
    Ok(())
}

async fn history(
    channel: &Characteristic,
    scale: &super::Scale,
    db: &sqlx::SqlitePool,
) -> Result<u64> {
    let user_id = scale.user_id;
    let notifications = channel.notify().await?;
    tokio::pin!(notifications);
    let mut transfer = Transfer::Hello;
    send(channel, &[0xe6, 1]).await?;
    loop {
        let frame = timeout(Duration::from_secs(5), notifications.next())
            .await
            .context("Scale stopped responding")?
            .context("Scale disconnected")?;
        match transfer.receive(&frame, user_id)? {
            Action::Wait => (),
            Action::ListProfiles => send(channel, &[0xe7, 0x33]).await?,
            Action::RequestHistory => {
                send(channel, &[0xe7, 0xf1, 0x34, 1, 1]).await?;
                sleep(Duration::from_millis(400)).await;
                let mut packet = [0; 10];
                packet[..2].copy_from_slice(&[0xe7, 0x41]);
                packet[2..].copy_from_slice(&user_id);
                send(channel, &packet).await?;
            }
            Action::Acknowledge(packet) => send(channel, &packet).await?,
            Action::Complete(records) => {
                let changed =
                    super::import(db, &records, scale.range.clone(), chrono::Utc::now()).await?;
                if !scale.clear_after_import || records.len() != 30 {
                    return Ok(changed);
                }
                let total = u8::try_from(records.len() * 2)?;
                send(channel, &[0xe7, 0xf1, 0x42, total, total]).await?;
                let mut packet = [0; 10];
                packet[..2].copy_from_slice(&[0xe7, 0x43]);
                packet[2..].copy_from_slice(&user_id);
                send(channel, &packet).await?;
                return timeout(Duration::from_secs(5), async {
                    while let Some(reply) = notifications.next().await {
                        if let [0xe7, 0xf0, 0x43, status, ..] = reply.as_slice() {
                            ensure!(*status == 0, "Scale refused to clear saved readings");
                            return Ok(changed);
                        }
                    }
                    bail!("Scale disconnected before confirming clearance")
                })
                .await
                .context("Scale clearance unconfirmed")?;
            }
        }
    }
}
