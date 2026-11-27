//! Bluetooth Low Energy discovery, trainer classification and Ride halves.

pub mod ftms;
pub mod ride;
pub mod trainer;

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use btleplug::api::{Central, Manager as _, Peripheral as _, PeripheralProperties, ScanFilter};
use btleplug::platform::{Adapter, Manager, Peripheral};
use serde::{Deserialize, Serialize};

/// Zwift's manufacturer company id, used to tell the two Ride halves apart.
pub const ZWIFT_COMPANY_ID: u16 = 0x094a;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RideSide {
    Left,
    Right,
}

impl RideSide {
    pub const ALL: [RideSide; 2] = [RideSide::Left, RideSide::Right];

    pub fn index(self) -> usize {
        match self {
            RideSide::Left => 0,
            RideSide::Right => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RideSide::Left => "Ride left",
            RideSide::Right => "Ride right",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            RideSide::Left => "L",
            RideSide::Right => "R",
        }
    }

    pub fn from_device_id(id: u8) -> Option<Self> {
        match id {
            8 => Some(RideSide::Left),
            7 => Some(RideSide::Right),
            _ => None,
        }
    }

    pub fn config_id(self, config: &crate::config::Config) -> Option<String> {
        match self {
            RideSide::Left => config.ride_left_id.clone(),
            RideSide::Right => config.ride_right_id.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainerCaps {
    pub zwift: bool,
    pub ftms: bool,
    pub control_point: bool,
    pub resistance: bool,
    pub simulation: bool,
    /// min, max, increment (raw FTMS units).
    pub resistance_range: Option<[i32; 3]>,
    pub inclination_range: Option<[i32; 3]>,
}

impl TrainerCaps {
    pub fn native_zwift() -> Self {
        // The native 19ca service provides direct virtual shifting, not the
        // FTMS control-point procedures. Do not advertise FTMS resistance or
        // simulation controls for this backend.
        Self {
            zwift: true,
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanEntry {
    pub id: String,
    pub name: String,
    pub rssi: Option<i16>,
    pub manufacturer: String,
    pub services: Vec<String>,
    pub connected: bool,
    pub half: Option<RideSide>,
    pub trainer: bool,
    pub zwift: bool,
    pub ftms: bool,
}

impl ScanEntry {
    pub fn short_id(&self) -> String {
        let id = self.id.replace('-', "");
        let tail = id.chars().rev().take(6).collect::<String>();
        tail.chars().rev().collect()
    }

    pub fn kind_label(&self) -> String {
        if let Some(half) = self.half {
            return format!("Ride {}", half.short());
        }
        if self.trainer {
            let mut kinds = Vec::new();
            if self.zwift {
                kinds.push("Zwift");
            }
            if self.ftms {
                kinds.push("FTMS");
            }
            return format!("Trainer · {}", kinds.join(" / "));
        }
        "Other".to_string()
    }
}

#[derive(Clone)]
pub struct RideCandidate {
    pub side: RideSide,
    pub id: String,
    pub name: String,
    pub rssi: Option<i16>,
    pub peripheral: Peripheral,
}

pub async fn adapter() -> Result<Adapter> {
    let manager = Manager::new()
        .await
        .context("Bluetooth manager unavailable")?;
    let adapters = manager
        .adapters()
        .await
        .context("could not list Bluetooth adapters")?;
    adapters
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("no Bluetooth adapter found"))
}

pub async fn start_scan(adapter: &Adapter) -> Result<()> {
    adapter
        .start_scan(ScanFilter::default())
        .await
        .context("could not start a Bluetooth scan")
}

pub async fn stop_scan(adapter: &Adapter) {
    let _ = adapter.stop_scan().await;
}

pub async fn scan(adapter: &Adapter, duration: Duration) -> Result<Vec<ScanEntry>> {
    start_scan(adapter).await?;
    tokio::time::sleep(duration).await;
    stop_scan(adapter).await;
    entries(adapter).await
}

pub async fn entries(adapter: &Adapter) -> Result<Vec<ScanEntry>> {
    let mut out = Vec::new();
    for peripheral in adapter
        .peripherals()
        .await
        .context("could not list peripherals")?
    {
        let properties = peripheral.properties().await.ok().flatten();
        let name = properties
            .as_ref()
            .and_then(|props| props.local_name.clone())
            .unwrap_or_default();
        let rssi = properties.as_ref().and_then(|props| props.rssi);
        let manufacturer = properties
            .as_ref()
            .map(|props| manufacturer_summary(&props.manufacturer_data))
            .unwrap_or_default();
        let services = properties
            .as_ref()
            .map(|props| {
                props
                    .services
                    .iter()
                    .map(|uuid| uuid.to_string())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let connected = peripheral.is_connected().await.unwrap_or(false);
        let half = ride_half(properties.as_ref());
        let (zwift, ftms) = service_flags(&services);

        let interesting =
            !name.is_empty() || manufacturer.contains("094a") || zwift || ftms || half.is_some();
        if !interesting {
            continue;
        }

        out.push(ScanEntry {
            id: peripheral.id().to_string(),
            name,
            rssi,
            manufacturer,
            services,
            connected,
            half,
            trainer: (zwift || ftms) && half.is_none(),
            zwift: zwift && half.is_none(),
            ftms,
        });
    }
    out.sort_by(|a, b| {
        b.trainer
            .cmp(&a.trainer)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| b.rssi.unwrap_or(i16::MIN).cmp(&a.rssi.unwrap_or(i16::MIN)))
    });
    Ok(out)
}

/// Find a peripheral by full id, exact name or name substring.
pub async fn find(adapter: &Adapter, wanted: &str) -> Result<Peripheral> {
    let wanted_lower = wanted.to_lowercase();
    let mut by_name = None;

    for peripheral in adapter.peripherals().await? {
        let id = peripheral.id().to_string();
        if id.eq_ignore_ascii_case(wanted) {
            return Ok(peripheral);
        }
        let name = peripheral
            .properties()
            .await
            .ok()
            .flatten()
            .and_then(|props| props.local_name)
            .unwrap_or_default();
        let name_lower = name.to_lowercase();
        if name_lower == wanted_lower {
            return Ok(peripheral);
        }
        if by_name.is_none() && !wanted_lower.is_empty() && name_lower.contains(&wanted_lower) {
            by_name = Some(peripheral);
        }
    }

    by_name.ok_or_else(|| anyhow!("device \"{wanted}\" not found"))
}

/// Choose a trainer by saved id, advertised protocol, name hints and RSSI.
pub async fn pick_trainer(adapter: &Adapter, saved_id: Option<&str>) -> Result<Option<Peripheral>> {
    let mut best: Option<(i32, i16, Peripheral)> = None;

    for peripheral in adapter.peripherals().await? {
        if let Some(saved) = saved_id {
            if peripheral.id().to_string().eq_ignore_ascii_case(saved) {
                return Ok(Some(peripheral));
            }
        }

        let properties = peripheral.properties().await.ok().flatten();
        let name = properties
            .as_ref()
            .and_then(|props| props.local_name.clone())
            .unwrap_or_default()
            .to_lowercase();
        let services = properties
            .as_ref()
            .map(|props| {
                props
                    .services
                    .iter()
                    .map(|uuid| uuid.to_string())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let (zwift, ftms) = service_flags(&services);
        if !zwift && !ftms {
            continue;
        }
        if ride_half(properties.as_ref()).is_some() {
            continue;
        }

        let mut score = 200;
        if zwift {
            score += 40;
        }
        if ftms {
            score += 25;
        }
        for hint in [
            "kickr",
            "tacx",
            "neo",
            "elite",
            "saris",
            "jetblack",
            "zwift hub",
            "wattbike",
            "direto",
            "suito",
        ] {
            if name.contains(hint) {
                score += 30;
                break;
            }
        }
        if name.contains("bike") {
            score -= 5;
        }
        let rssi = properties
            .as_ref()
            .and_then(|props| props.rssi)
            .unwrap_or(i16::MIN);
        let better = match best.as_ref() {
            Some((current_score, current_rssi, _)) => {
                score > *current_score || (score == *current_score && rssi > *current_rssi)
            }
            None => true,
        };
        if better {
            best = Some((score, rssi, peripheral));
        }
    }

    Ok(best.map(|(_, _, peripheral)| peripheral))
}

/// All advertising Ride halves, strongest signal first.
pub async fn ride_candidates(adapter: &Adapter) -> Result<Vec<RideCandidate>> {
    let mut out = Vec::new();
    for peripheral in adapter.peripherals().await? {
        let properties = peripheral.properties().await.ok().flatten();
        let Some(half) = ride_half(properties.as_ref()) else {
            continue;
        };
        out.push(RideCandidate {
            side: half,
            id: peripheral.id().to_string(),
            name: properties
                .as_ref()
                .and_then(|props| props.local_name.clone())
                .unwrap_or_default(),
            rssi: properties.as_ref().and_then(|props| props.rssi),
            peripheral,
        });
    }
    out.sort_by(|a, b| b.rssi.unwrap_or(i16::MIN).cmp(&a.rssi.unwrap_or(i16::MIN)));
    Ok(out)
}

/// Choose a Ride controller id for one side. A saved id wins even if its
/// advertised half differs (manual overrides survive a restart); otherwise the
/// first side-matched candidate is the replacement fallback. An id already used
/// by the other side is never selected twice.
pub fn choose_ride_id<'a, I>(
    candidates: I,
    side: RideSide,
    saved: Option<&str>,
    occupied: &[String],
) -> Option<&'a str>
where
    I: IntoIterator<Item = (RideSide, &'a str)>,
{
    let available: Vec<(RideSide, &str)> = candidates
        .into_iter()
        .filter(|(_, id)| !occupied.iter().any(|used| used.eq_ignore_ascii_case(id)))
        .collect();

    if let Some(saved) = saved {
        if let Some((_, id)) = available
            .iter()
            .find(|(_, id)| (*id).eq_ignore_ascii_case(saved))
        {
            return Some(*id);
        }
    }
    available
        .into_iter()
        .find(|(candidate_side, _)| *candidate_side == side)
        .map(|(_, id)| id)
}

/// Pick the requested Ride half by its advertised device id, falling back to a
/// name match so a manual scan-and-choose still works.
pub async fn pick_ride(
    adapter: &Adapter,
    side: RideSide,
    saved_id: Option<&str>,
) -> Result<Option<Peripheral>> {
    let mut best: Option<(i32, Peripheral)> = None;

    for peripheral in adapter.peripherals().await? {
        if let Some(saved) = saved_id {
            if peripheral.id().to_string().eq_ignore_ascii_case(saved) {
                return Ok(Some(peripheral));
            }
        }

        let properties = peripheral.properties().await.ok().flatten();
        let name = properties
            .as_ref()
            .and_then(|props| props.local_name.clone())
            .unwrap_or_default()
            .to_lowercase();
        let half = ride_half(properties.as_ref());

        let mut score = 0;
        match half {
            Some(found) if found == side => score += 80,
            Some(_) => score -= 120,
            None => {}
        }
        if name.contains("zwift") {
            score += 25;
        }
        if name.contains("sf2") || name.contains("ride") {
            score += 15;
        }
        if name.contains("click") {
            score -= 80;
        }

        if score > 0
            && best
                .as_ref()
                .map(|(current, _)| score > *current)
                .unwrap_or(true)
        {
            best = Some((score, peripheral));
        }
    }

    Ok(best.map(|(_, peripheral)| peripheral))
}

/// After connecting and discovering services, report the trainer protocols it
/// exposes.
pub async fn trainer_services(peripheral: &Peripheral) -> Result<(bool, bool)> {
    let chars = peripheral.characteristics();
    let zwift = chars
        .iter()
        .any(|characteristic| characteristic.uuid == crate::protocol::trainer::CHAR_WRITE);
    let ftms = chars
        .iter()
        .any(|characteristic| characteristic.service_uuid == crate::protocol::ftms::SERVICE);
    Ok((zwift, ftms))
}

pub async fn print_scan() -> Result<()> {
    let adapter = adapter().await?;
    println!("Scanning for 6 seconds...\n");
    let devices = scan(&adapter, Duration::from_secs(6)).await?;
    if devices.is_empty() {
        println!("No devices found. Are the trainer and the Ride controllers awake?");
        return Ok(());
    }
    println!(
        "{:<26} {:<8} {:>6}  {:<4} {:<20} SERVICES",
        "NAME", "ID", "RSSI", "HALF", "KIND"
    );
    for device in devices {
        println!(
            "{:<26} {:<8} {:>6}  {:<4} {:<20} {}",
            device.name,
            device.short_id(),
            device
                .rssi
                .map(|rssi| rssi.to_string())
                .unwrap_or_else(|| "-".to_string()),
            device.half.map(|half| half.short()).unwrap_or("-"),
            device.kind_label(),
            device.services.join(", ")
        );
    }
    Ok(())
}

pub fn friendly_error(message: &str) -> String {
    let lower = message.to_lowercase();
    if lower.contains("access is denied")
        || lower.contains("denied")
        || lower.contains("0x80070005")
    {
        format!(
            "{message} — Windows refused access. Close Zwift / Zwift Companion (or unpair the device there), then retry."
        )
    } else if lower.contains("not found")
        || lower.contains("unreachable")
        || lower.contains("device not")
    {
        format!("{message} — make sure the device is awake and not held by another app.")
    } else if lower.contains("adapter") || lower.contains("radio") {
        format!("{message} — check that Bluetooth is switched on.")
    } else {
        message.to_string()
    }
}

fn service_flags(services: &[String]) -> (bool, bool) {
    let mut zwift = false;
    let mut ftms = false;
    for service in services {
        let service = service.to_lowercase();
        if service.contains("19ca-4651") {
            zwift = true;
        }
        if service.contains("1826-0000-1000-8000") || service == "1826" {
            ftms = true;
        }
    }
    (zwift, ftms)
}

fn ride_half(properties: Option<&PeripheralProperties>) -> Option<RideSide> {
    let properties = properties?;
    let device_id = properties
        .manufacturer_data
        .get(&ZWIFT_COMPANY_ID)?
        .first()
        .copied()?;
    RideSide::from_device_id(device_id)
}

fn manufacturer_summary(map: &HashMap<u16, Vec<u8>>) -> String {
    let mut parts = Vec::new();
    let mut ids: Vec<&u16> = map.keys().collect();
    ids.sort();
    for id in ids {
        let data = &map[id];
        let payload = data
            .iter()
            .take(4)
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        parts.push(format!("{id:04x}:{payload}"));
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_ride_id_wins_and_other_side_is_never_reused() {
        let candidates = vec![
            (RideSide::Right, "right-strong"),
            (RideSide::Left, "left-new"),
            (RideSide::Left, "left-saved"),
        ];
        assert_eq!(
            choose_ride_id(candidates.clone(), RideSide::Left, Some("left-saved"), &[]),
            Some("left-saved")
        );
        assert_eq!(
            choose_ride_id(
                candidates.clone(),
                RideSide::Left,
                Some("left-saved"),
                &["left-saved".to_string()]
            ),
            Some("left-new")
        );
        assert_eq!(
            choose_ride_id(candidates, RideSide::Right, None, &[]),
            Some("right-strong")
        );
    }

    #[test]
    fn native_caps_advertise_the_native_service_only() {
        let caps = TrainerCaps::native_zwift();
        assert!(caps.zwift);
        assert!(!caps.ftms);
        assert!(!caps.control_point);
        assert!(!caps.resistance);
        assert!(!caps.simulation);
    }

    #[test]
    fn ride_choice_falls_back_to_side_match() {
        let candidates = vec![
            (RideSide::Left, "left-a"),
            (RideSide::Left, "left-b"),
            (RideSide::Right, "right-a"),
        ];
        assert_eq!(
            choose_ride_id(candidates, RideSide::Left, Some("missing"), &[]),
            Some("left-a")
        );
    }

    #[test]
    fn saved_ride_id_wins_even_when_advertised_side_differs() {
        let candidates = vec![(RideSide::Right, "saved"), (RideSide::Left, "fallback")];
        assert_eq!(
            choose_ride_id(candidates.clone(), RideSide::Left, Some("saved"), &[]),
            Some("saved")
        );
        assert_eq!(
            choose_ride_id(
                candidates,
                RideSide::Left,
                Some("saved"),
                &["saved".to_string()]
            ),
            Some("fallback")
        );
    }
}
