//! KICKR link: Zwift trainer service, handshake and notification pump.

use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use btleplug::api::{CharPropFlags, Characteristic, Peripheral as _, WriteType};
use btleplug::platform::Peripheral;
use futures::StreamExt;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;

use crate::protocol::trainer as proto;
use crate::protocol::wire::hex;
use crate::session::{Event, TrainerEvent};

pub struct TrainerLink {
    peripheral: Peripheral,
    write_char: Characteristic,
    notify_task: JoinHandle<()>,
}

impl TrainerLink {
    pub async fn connect(peripheral: Peripheral, tx: UnboundedSender<Event>) -> Result<Self> {
        peripheral
            .connect()
            .await
            .context("could not connect to the KICKR")?;
        peripheral
            .discover_services()
            .await
            .context("could not discover KICKR services")?;

        let chars = peripheral.characteristics();
        let write_char = chars
            .iter()
            .find(|characteristic| characteristic.uuid == proto::CHAR_WRITE)
            .or_else(|| {
                chars.iter().find(|characteristic| {
                    characteristic.service_uuid == proto::SERVICE_UUID
                        && characteristic.properties.intersects(
                            CharPropFlags::WRITE | CharPropFlags::WRITE_WITHOUT_RESPONSE,
                        )
                })
            })
            .cloned()
            .ok_or_else(|| {
                anyhow!("KICKR virtual-shifting service not found — update the trainer firmware to 1.3.17 or newer")
            })?;

        let data_char = chars
            .iter()
            .find(|characteristic| characteristic.uuid == proto::CHAR_DATA)
            .or_else(|| {
                chars.iter().find(|characteristic| {
                    characteristic.service_uuid == proto::SERVICE_UUID
                        && characteristic.properties.contains(CharPropFlags::NOTIFY)
                })
            })
            .cloned()
            .ok_or_else(|| anyhow!("KICKR riding-data characteristic not found"))?;

        peripheral
            .subscribe(&data_char)
            .await
            .context("could not subscribe to KICKR riding data")?;

        if let Some(cmd_char) = chars
            .iter()
            .find(|characteristic| characteristic.uuid == proto::CHAR_INDICATE)
            .cloned()
        {
            if let Err(error) = peripheral.subscribe(&cmd_char).await {
                tracing::warn!("KICKR command-response subscription failed: {error}");
            }
        }

        let mut notifications = peripheral
            .notifications()
            .await
            .context("could not open the KICKR notification stream")?;

        let event_tx = tx.clone();
        let notify_task = tokio::spawn(async move {
            while let Some(notification) = notifications.next().await {
                handle_notification(&notification.uuid, &notification.value, &event_tx);
            }
            let _ = event_tx.send(Event::Trainer(TrainerEvent::Disconnected(
                "link closed".to_string(),
            )));
        });

        peripheral
            .write(&write_char, proto::handshake(), WriteType::WithResponse)
            .await
            .context("KICKR did not accept the RideOn handshake")?;
        tokio::time::sleep(Duration::from_millis(150)).await;

        let _ = tx.send(Event::Trainer(TrainerEvent::Connected));
        Ok(Self {
            peripheral,
            write_char,
            notify_task,
        })
    }

    pub async fn write(&self, data: &[u8]) -> Result<()> {
        self.peripheral
            .write(&self.write_char, data, WriteType::WithResponse)
            .await
            .with_context(|| format!("failed to write {}", hex(data)))
    }

    pub async fn is_connected(&self) -> bool {
        self.peripheral.is_connected().await.unwrap_or(false)
    }

    pub async fn close(self) {
        self.notify_task.abort();
        let _ = self.peripheral.disconnect().await;
    }
}

fn handle_notification(uuid: &uuid::Uuid, value: &[u8], tx: &UnboundedSender<Event>) {
    match value.first() {
        Some(&proto::CMD_RIDING_DATA) => {
            if let Some(data) = proto::parse_riding(value) {
                let _ = tx.send(Event::Trainer(TrainerEvent::Riding {
                    data,
                    raw: hex(value),
                }));
            }
        }
        Some(&proto::CMD_INFO_RESPONSE) => {
            if let Some(ratio) = proto::parse_gear_ratio(value) {
                let _ = tx.send(Event::Trainer(TrainerEvent::GearInfo {
                    ratio,
                    raw: hex(value),
                }));
            } else {
                let _ = tx.send(Event::Trainer(TrainerEvent::Log(format!(
                    "trainer info ({}): {}",
                    uuid,
                    hex(value)
                ))));
            }
        }
        Some(&0x52) => {
            let _ = tx.send(Event::Trainer(TrainerEvent::Log(
                "KICKR accepted the RideOn handshake".to_string(),
            )));
        }
        _ => {
            let _ = tx.send(Event::Trainer(TrainerEvent::Log(format!(
                "trainer notification ({}): {}",
                uuid,
                hex(value)
            ))));
        }
    }
}
