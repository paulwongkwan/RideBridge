//! Generic FTMS trainer link: telemetry plus control-point procedures.

use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use btleplug::api::{CharPropFlags, Characteristic, Peripheral as _, WriteType};
use btleplug::platform::Peripheral;
use futures::StreamExt;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;

use crate::ble::TrainerCaps;
use crate::protocol::ftms as proto;
use crate::protocol::wire::hex;
use crate::session::{Event, TrainerEvent};

#[derive(Debug, Clone, Copy)]
enum FtmsCommand {
    Resistance(u16),
    Simulation(f32),
    RequestControl,
}

pub struct FtmsLink {
    peripheral: Peripheral,
    command_tx: Option<mpsc::UnboundedSender<FtmsCommand>>,
    notify_task: JoinHandle<()>,
    command_task: Option<JoinHandle<()>>,
}

impl FtmsLink {
    pub async fn connect(
        peripheral: Peripheral,
        tx: &tokio::sync::mpsc::UnboundedSender<Event>,
    ) -> Result<(Self, TrainerCaps)> {
        peripheral
            .connect()
            .await
            .context("could not connect to the FTMS trainer")?;
        peripheral
            .discover_services()
            .await
            .context("could not discover FTMS services")?;

        let chars: Vec<Characteristic> = peripheral.characteristics().into_iter().collect();
        let control = chars
            .iter()
            .find(|characteristic| characteristic.uuid == proto::CHAR_CONTROL_POINT)
            .filter(|characteristic| {
                characteristic
                    .properties
                    .intersects(CharPropFlags::WRITE | CharPropFlags::WRITE_WITHOUT_RESPONSE)
            })
            .cloned();
        let has_control = control.is_some();
        let data = chars
            .iter()
            .find(|characteristic| characteristic.uuid == proto::CHAR_INDOOR_BIKE)
            .cloned()
            .ok_or_else(|| anyhow!("Indoor Bike Data characteristic not found"))?;

        let features = read_char(&peripheral, proto::CHAR_FEATURE)
            .await
            .and_then(|value| proto::parse_features(&value));
        let resistance_range = read_char(&peripheral, proto::CHAR_RESISTANCE_RANGE)
            .await
            .and_then(|value| proto::parse_range(&value));
        let inclination_range = read_char(&peripheral, proto::CHAR_INCLINATION_RANGE)
            .await
            .and_then(|value| proto::parse_range(&value));

        let caps = TrainerCaps {
            zwift: false,
            ftms: true,
            control_point: has_control,
            resistance: has_control
                && (features.map(|f| f.resistance()).unwrap_or(false)
                    || resistance_range.is_some()),
            simulation: has_control
                && (features.map(|f| f.simulation()).unwrap_or(false)
                    || inclination_range.is_some()),
            resistance_range: resistance_range
                .map(|range| [range.min, range.max, i32::from(range.increment)]),
            inclination_range: inclination_range
                .map(|range| [range.min, range.max, i32::from(range.increment)]),
        };

        peripheral
            .subscribe(&data)
            .await
            .context("could not subscribe to Indoor Bike Data")?;
        if let Some(control) = control.as_ref() {
            if control
                .properties
                .intersects(CharPropFlags::INDICATE | CharPropFlags::NOTIFY)
            {
                if let Err(error) = peripheral.subscribe(control).await {
                    let _ = tx.send(Event::Trainer(TrainerEvent::Log(format!(
                        "could not subscribe to FTMS control responses: {error}"
                    ))));
                }
            }
        }

        let mut notifications = peripheral
            .notifications()
            .await
            .context("could not open the FTMS notification stream")?;

        let (ack_tx, _) = broadcast::channel::<proto::Ack>(16);
        let ack_tx_notify = ack_tx.clone();
        let event_tx = tx.clone();
        let control_uuid = control.as_ref().map(|characteristic| characteristic.uuid);
        let notify_task = tokio::spawn(async move {
            while let Some(notification) = notifications.next().await {
                if notification.uuid == data.uuid {
                    if let Some(parsed) = proto::parse_indoor_bike_data(&notification.value) {
                        let _ = event_tx.send(Event::Trainer(TrainerEvent::Riding {
                            data: parsed,
                            raw: hex(&notification.value),
                        }));
                    }
                } else if Some(notification.uuid) == control_uuid {
                    if let Some(ack) = proto::parse_ack(&notification.value) {
                        let _ = ack_tx_notify.send(ack);
                        let _ = event_tx.send(Event::Trainer(TrainerEvent::ControlAck {
                            request: ack.request,
                            result: ack.result,
                            message: ack.text().to_string(),
                        }));
                    } else {
                        let _ = event_tx.send(Event::Trainer(TrainerEvent::Log(format!(
                            "FTMS control response: {}",
                            hex(&notification.value)
                        ))));
                    }
                }
            }
            let _ = event_tx.send(Event::Trainer(TrainerEvent::Disconnected(
                "FTMS link closed".to_string(),
            )));
        });

        let (command_tx, command_task) = match control.clone() {
            Some(control_for_task) => {
                let write_type = if control_for_task.properties.contains(CharPropFlags::WRITE) {
                    WriteType::WithResponse
                } else {
                    WriteType::WithoutResponse
                };
                let (command_tx, mut command_rx) = mpsc::unbounded_channel::<FtmsCommand>();
                let peripheral_for_task = peripheral.clone();
                let event_for_task = tx.clone();
                let task = tokio::spawn(async move {
                    while let Some(first) = command_rx.recv().await {
                        let mut command = first;
                        // Latest target wins when the rider shifts faster than the
                        // trainer acknowledges. Never coalesce away the initial
                        // Request Control: it must be the first procedure sent.
                        if !matches!(command, FtmsCommand::RequestControl) {
                            while let Ok(next) = command_rx.try_recv() {
                                command = next;
                            }
                        }
                        let (bytes, request) = match command {
                            FtmsCommand::Resistance(raw) => {
                                (proto::set_resistance(raw), proto::OP_SET_RESISTANCE)
                            }
                            FtmsCommand::Simulation(grade) => (
                                proto::set_simulation(grade, 0.004, 0.51),
                                proto::OP_SET_SIMULATION,
                            ),
                            FtmsCommand::RequestControl => {
                                (proto::request_control(), proto::OP_REQUEST_CONTROL)
                            }
                        };
                        let mut acks = ack_tx.subscribe();
                        let write = peripheral_for_task
                            .write(&control_for_task, &bytes, write_type)
                            .await;
                        match write {
                            Ok(()) => {
                                match tokio::time::timeout(Duration::from_secs(2), acks.recv())
                                    .await
                                {
                                    Ok(Ok(ack)) => {
                                        if request == proto::OP_REQUEST_CONTROL {
                                            let _ = event_for_task.send(Event::Trainer(
                                                TrainerEvent::Log(format!(
                                                    "FTMS control {}: {}",
                                                    if ack.success() {
                                                        "granted"
                                                    } else {
                                                        "refused"
                                                    },
                                                    ack.text()
                                                )),
                                            ));
                                        }
                                    }
                                    _ => {
                                        tracing::debug!(
                                            "FTMS control point did not acknowledge opcode {request:#04x}"
                                        );
                                    }
                                }
                            }
                            Err(error) => {
                                let _ = event_for_task.send(Event::Trainer(TrainerEvent::Log(
                                    format!("FTMS write failed: {error}"),
                                )));
                            }
                        }
                    }
                });
                let _ = command_tx.send(FtmsCommand::RequestControl);
                (Some(command_tx), Some(task))
            }
            None => {
                let _ = tx.send(Event::Trainer(TrainerEvent::Log(
                    "FTMS control point unavailable — telemetry only; shifting is disabled"
                        .to_string(),
                )));
                (None, None)
            }
        };

        let _ = tx.send(Event::Trainer(TrainerEvent::Connected));

        Ok((
            Self {
                peripheral,
                command_tx,
                notify_task,
                command_task,
            },
            caps,
        ))
    }

    pub fn set_resistance(&self, raw: u16) {
        if let Some(command_tx) = self.command_tx.as_ref() {
            let _ = command_tx.send(FtmsCommand::Resistance(raw));
        }
    }

    pub fn set_simulation(&self, grade_pct: f32) {
        if let Some(command_tx) = self.command_tx.as_ref() {
            let _ = command_tx.send(FtmsCommand::Simulation(grade_pct));
        }
    }

    pub async fn is_connected(&self) -> bool {
        self.peripheral.is_connected().await.unwrap_or(false)
    }

    pub async fn close(self) {
        self.notify_task.abort();
        if let Some(task) = self.command_task {
            task.abort();
        }
        let _ = self.peripheral.disconnect().await;
    }
}

async fn read_char(peripheral: &Peripheral, uuid: uuid::Uuid) -> Option<Vec<u8>> {
    let characteristic = peripheral
        .characteristics()
        .into_iter()
        .find(|characteristic| characteristic.uuid == uuid)?;
    peripheral.read(&characteristic).await.ok()
}
