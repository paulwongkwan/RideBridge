//! Zwift Ride controller link for one half (left or right).

use anyhow::{Context, Result, anyhow};
use btleplug::api::{CharPropFlags, Characteristic, Peripheral as _, WriteType};
use btleplug::platform::Peripheral;
use futures::StreamExt;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;

use crate::ble::RideSide;
use crate::protocol::ride as proto;
use crate::protocol::wire::hex;
use crate::session::{Event, RideEvent};

pub struct RideLink {
    peripheral: Peripheral,
    write_char: Characteristic,
    notify_task: JoinHandle<()>,
}

impl RideLink {
    pub async fn connect(
        peripheral: Peripheral,
        side: RideSide,
        tx: UnboundedSender<Event>,
    ) -> Result<Self> {
        peripheral
            .connect()
            .await
            .context("could not connect to the Ride controller")?;
        peripheral
            .discover_services()
            .await
            .context("could not discover Ride services")?;

        let chars: Vec<Characteristic> = peripheral.characteristics().into_iter().collect();
        let write_char = pick(&chars, proto::CHAR_SYNC_RX, CharWrite::Write)
            .ok_or_else(|| anyhow!("Ride controller command characteristic not found"))?;
        let notify_char = pick(&chars, proto::CHAR_ASYNC, CharWrite::Notify)
            .ok_or_else(|| anyhow!("Ride controller notification characteristic not found"))?;

        peripheral
            .subscribe(&notify_char)
            .await
            .context("could not subscribe to the Ride controller")?;
        if let Some(indicate_char) = pick(&chars, proto::CHAR_SYNC_TX, CharWrite::Indicate) {
            if let Err(error) = peripheral.subscribe(&indicate_char).await {
                tracing::warn!("Ride command-response subscription failed: {error}");
            }
        }

        let mut notifications = peripheral
            .notifications()
            .await
            .context("could not open the Ride notification stream")?;

        let event_tx = tx.clone();
        let notify_task = tokio::spawn(async move {
            while let Some(notification) = notifications.next().await {
                match notification.value.first() {
                    Some(&proto::CMD_KEYPAD) => {
                        if let Some(input) = proto::parse(&notification.value) {
                            let _ = event_tx.send(Event::Ride(
                                side,
                                RideEvent::Input {
                                    input,
                                    raw: hex(&notification.value),
                                },
                            ));
                        }
                    }
                    Some(&0x52) => {
                        let _ = event_tx.send(Event::Ride(
                            side,
                            RideEvent::Log("accepted the RideOn handshake".to_string()),
                        ));
                    }
                    // 0x19 / 0x15 are idle keep-alives from the controller.
                    Some(&0x19) | Some(&0x15) => {}
                    _ => {}
                }
            }
            let _ = event_tx.send(Event::Ride(
                side,
                RideEvent::Disconnected("link closed".to_string()),
            ));
        });

        if let Err(error) = peripheral
            .write(&write_char, proto::handshake(), WriteType::WithoutResponse)
            .await
        {
            tracing::debug!("write-without-response failed ({error}), retrying with response");
            peripheral
                .write(&write_char, proto::handshake(), WriteType::WithResponse)
                .await
                .context("Ride controller did not accept the RideOn handshake")?;
        }

        let _ = tx.send(Event::Ride(side, RideEvent::Connected));
        Ok(Self {
            peripheral,
            write_char,
            notify_task,
        })
    }

    /// The controllers expect a `RideOn` keep-alive every so often.
    pub async fn keepalive(&self) -> Result<()> {
        self.peripheral
            .write(
                &self.write_char,
                proto::handshake(),
                WriteType::WithResponse,
            )
            .await
            .context("Ride keep-alive failed")
    }

    pub async fn is_connected(&self) -> bool {
        self.peripheral.is_connected().await.unwrap_or(false)
    }

    pub async fn close(self) {
        self.notify_task.abort();
        let _ = self.peripheral.disconnect().await;
    }
}

#[derive(Clone, Copy)]
enum CharWrite {
    Notify,
    Indicate,
    Write,
}

fn pick(chars: &[Characteristic], exact: uuid::Uuid, kind: CharWrite) -> Option<Characteristic> {
    if let Some(characteristic) = chars
        .iter()
        .find(|characteristic| characteristic.uuid == exact)
    {
        return Some(characteristic.clone());
    }
    chars
        .iter()
        .find(|characteristic| {
            let vendor_service = characteristic.service_uuid == proto::SERVICE_LEGACY
                || characteristic.service_uuid == proto::SERVICE_FC82;
            if !vendor_service {
                return false;
            }
            match kind {
                CharWrite::Notify => characteristic.properties.contains(CharPropFlags::NOTIFY),
                CharWrite::Indicate => characteristic.properties.contains(CharPropFlags::INDICATE),
                CharWrite::Write => characteristic
                    .properties
                    .intersects(CharPropFlags::WRITE | CharPropFlags::WRITE_WITHOUT_RESPONSE),
            }
        })
        .cloned()
}
