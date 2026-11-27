//! Session actor: owns the drivetrain, brake state and BLE links.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use btleplug::api::Peripheral as _;
use serde::Serialize;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender};

use crate::ble::ftms::FtmsLink;
use crate::ble::ride::RideLink;
use crate::ble::trainer::TrainerLink;
use crate::ble::{self, RideSide, ScanEntry, TrainerCaps};
use crate::brake::{self, BrakeState};
use crate::config::{ButtonAction, Config, ShiftStyle, TrainerMode};
use crate::gear::{self, Drivetrain, RangeSpec, ShiftCommand};
use crate::protocol::ride::{RideButton, RideInput};
use crate::protocol::trainer as trainer_proto;
use crate::ride_input::{self, ButtonTracker, ChordAction, MergedInput, ShiftGuard, SramChord};

const BRAKE_INTERVAL: Duration = Duration::from_millis(80);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(25);
const RETRY_DELAY: Duration = Duration::from_secs(6);
const MAX_RETRIES: u32 = 3;
const REPEAT_DELAY: Duration = Duration::from_millis(250);
const REPEAT_INTERVAL: Duration = Duration::from_millis(120);
const WATCH_POLL: Duration = Duration::from_millis(1200);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkStatus {
    #[default]
    Disconnected,
    Connecting,
    Connected,
}

impl LinkStatus {
    pub fn text(&self) -> &'static str {
        match self {
            Self::Disconnected => "not connected",
            Self::Connecting => "connecting…",
            Self::Connected => "connected",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TrainerProtocol {
    Zwift,
    Ftms,
}

impl TrainerProtocol {
    pub fn label(self) -> &'static str {
        match self {
            TrainerProtocol::Zwift => "Zwift native",
            TrainerProtocol::Ftms => "FTMS",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RideSnapshot {
    pub status: LinkStatus,
    pub name: Option<String>,
    pub error: Option<String>,
    pub buttons: u32,
    pub raw_map: u32,
    pub pressed: Vec<RideButton>,
    pub levers: [i32; 4],
    pub last_packet: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub revision: u64,
    pub config: Config,
    pub config_rev: u64,
    pub presets: Vec<String>,
    pub adapter_error: Option<String>,
    pub scanning: bool,
    pub devices: Vec<ScanEntry>,
    pub trainer_status: LinkStatus,
    pub trainer_name: Option<String>,
    pub trainer_error: Option<String>,
    pub trainer_protocol: Option<TrainerProtocol>,
    pub trainer_caps: TrainerCaps,
    pub trainer_control: String,
    pub resistance_level: Option<u16>,
    pub rides: [RideSnapshot; 2],
    pub power_w: u32,
    pub cadence_rpm: u32,
    pub speed_mps: f32,
    pub gear_index: usize,
    pub gear_count: usize,
    pub gear_label: String,
    pub gear_front: Option<String>,
    pub gear_cog: Option<String>,
    pub gear_range: String,
    pub is_virtual_gear: bool,
    pub front_gear: Option<usize>,
    pub front_count: Option<usize>,
    pub rear_gear: Option<usize>,
    pub rear_count: Option<usize>,
    pub rings: Vec<u32>,
    pub cogs: Vec<u32>,
    pub ratio: f32,
    pub sent_ratio: u32,
    pub trim: f32,
    pub shift_style: ShiftStyle,
    pub trainer_reported_ratio: Option<u32>,
    pub brake_pressure: f32,
    pub brake_grade: f32,
    pub levers: [i32; 4],
    pub pressed_mask: u32,
    pub pressed_buttons: Vec<RideButton>,
    pub last_trainer_packet: String,
    pub ui_action: Option<ButtonAction>,
    pub ui_action_seq: u64,
    pub log: Vec<String>,
}

impl Snapshot {
    pub fn speed_kmh(&self) -> f32 {
        self.speed_mps * 3.6
    }
}

#[derive(Debug, Clone, Default)]
pub struct Overrides {
    pub trainer: Option<String>,
    pub ride_left: Option<String>,
    pub ride_right: Option<String>,
}

#[derive(Debug)]
pub enum Command {
    Scan,
    AutoConnect,
    ConnectTrainer(String),
    ConnectRide { side: RideSide, id: String },
    DisconnectTrainer,
    DisconnectRide { side: RideSide },
    Shift(i32),
    ShiftFront(i32),
    ShiftRear(i32),
    SelectRange(String),
    SetCustom { rings: Vec<u32>, cogs: Vec<u32> },
    UpdateConfig(Box<Config>),
    SetAutoConnect(bool),
    LearnBrake,
    RequestGearInfo,
    TestResistance(u16),
}

#[derive(Debug)]
pub enum Event {
    Trainer(TrainerEvent),
    Ride(RideSide, RideEvent),
    Devices(Vec<ScanEntry>),
    ScanFailed(String),
}

#[derive(Debug)]
pub enum TrainerEvent {
    Connected,
    Caps(TrainerCaps),
    Disconnected(String),
    Riding {
        data: trainer_proto::RidingData,
        raw: String,
    },
    GearInfo {
        ratio: u32,
        raw: String,
    },
    ControlAck {
        request: u8,
        result: u8,
        message: String,
    },
    Log(String),
}

#[derive(Debug)]
pub enum RideEvent {
    Connected,
    Disconnected(String),
    Input { input: RideInput, raw: String },
    Log(String),
}

#[derive(Clone)]
pub struct SessionHandle {
    state: Arc<Mutex<Snapshot>>,
    command: UnboundedSender<Command>,
}

impl SessionHandle {
    pub fn snapshot(&self) -> Snapshot {
        self.state
            .lock()
            .map(|snapshot| snapshot.clone())
            .unwrap_or_default()
    }

    pub fn send(&self, command: Command) {
        if self.command.send(command).is_err() {
            tracing::warn!("session task is not running");
        }
    }
}

pub fn spawn(
    runtime: &tokio::runtime::Handle,
    config: Config,
    overrides: Overrides,
) -> SessionHandle {
    let mut config = config;
    if let Some(trainer) = overrides.trainer {
        config.trainer_id = Some(trainer);
    }
    if let Some(ride) = overrides.ride_left {
        config.ride_left_id = Some(ride);
    }
    if let Some(ride) = overrides.ride_right {
        config.ride_right_id = Some(ride);
    }

    let ranges = gear::ranges(&config.custom_rings, &config.custom_cogs);
    let selected = ranges
        .iter()
        .find(|range| range.name == config.shift_range)
        .cloned()
        .unwrap_or_else(|| ranges[0].clone());
    config.shift_range = selected.name.clone();
    let drivetrain = Drivetrain::new(selected, config.trim);

    let mut snapshot = Snapshot {
        config: config.clone(),
        presets: ranges.iter().map(|range| range.name.clone()).collect(),
        ..Default::default()
    };
    sync_gear_fields(&mut snapshot, &drivetrain);
    snapshot.trim = drivetrain.trim();
    snapshot.shift_style = config.shift_style;
    snapshot
        .log
        .push("Ready. Auto-connect is watching for both Ride halves and your trainer.".to_string());
    snapshot
        .log
        .push(format!("Config: {}", Config::path().display()));

    let state = Arc::new(Mutex::new(snapshot.clone()));
    let (event_tx, event_rx) = mpsc::unbounded_channel();
    let (command_tx, command_rx) = mpsc::unbounded_channel();

    let session = Session {
        snapshot,
        state: Arc::clone(&state),
        cfg: config,
        cfg_rev: 0,
        revision: 0,
        ui_action_seq: 0,
        ranges,
        drivetrain,
        adapter: None,
        trainer: None,
        rides: [RideSlot::new(), RideSlot::new()],
        tracker: ButtonTracker::new(),
        brake_state: BrakeState::new(),
        guard: ShiftGuard::new(),
        sram_chord: SramChord::default(),
        pending_sram: None,
        held_repeat: None,
        pending_brake: None,
        last_sent_pressure: 0.0,
        last_brake_sent: past(BRAKE_INTERVAL),
        watch: RideWatch::new(),
        want_trainer: false,
        trainer_retries: 0,
        last_trainer_attempt: past(RETRY_DELAY),
        events: event_tx,
    };

    runtime.spawn(session.run(command_rx, event_rx));
    SessionHandle {
        state,
        command: command_tx,
    }
}

fn past(duration: Duration) -> Instant {
    Instant::now()
        .checked_sub(duration)
        .unwrap_or_else(Instant::now)
}

fn sync_gear_fields(snapshot: &mut Snapshot, drivetrain: &Drivetrain) {
    snapshot.gear_index = drivetrain.index();
    snapshot.gear_count = drivetrain.count();
    snapshot.gear_label = drivetrain.label();
    snapshot.gear_front = drivetrain.front_label();
    snapshot.gear_cog = drivetrain.cog_label();
    snapshot.gear_range = drivetrain.range_name().to_string();
    snapshot.is_virtual_gear = drivetrain.is_virtual();
    snapshot.front_gear = drivetrain.front_gear_number();
    snapshot.front_count = drivetrain.front_gear_count();
    snapshot.rear_gear = drivetrain.rear_gear_number();
    snapshot.rear_count = drivetrain.rear_gear_count();
    snapshot.rings = drivetrain.rings().to_vec();
    snapshot.cogs = drivetrain.cogs().to_vec();
    snapshot.ratio = drivetrain.ratio();
    snapshot.sent_ratio = drivetrain.ratio_x10000();
}

struct RideSlot {
    link: Option<RideLink>,
    input: Option<RideInput>,
    id: Option<String>,
    paused: bool,
    in_flight: bool,
    failures: u32,
    next_attempt: Instant,
    last_keepalive: Instant,
}

impl RideSlot {
    fn new() -> Self {
        Self {
            link: None,
            input: None,
            id: None,
            paused: false,
            in_flight: false,
            failures: 0,
            next_attempt: Instant::now(),
            last_keepalive: Instant::now(),
        }
    }
}

struct RideWatch {
    scanning: bool,
    last_poll: Instant,
}

impl RideWatch {
    fn new() -> Self {
        Self {
            scanning: false,
            last_poll: past(WATCH_POLL),
        }
    }
}

enum TrainerBackend {
    Zwift(TrainerLink),
    Ftms { link: FtmsLink, caps: TrainerCaps },
}

impl TrainerBackend {
    fn protocol(&self) -> TrainerProtocol {
        match self {
            TrainerBackend::Zwift(_) => TrainerProtocol::Zwift,
            TrainerBackend::Ftms { .. } => TrainerProtocol::Ftms,
        }
    }

    async fn is_connected(&self) -> bool {
        match self {
            TrainerBackend::Zwift(link) => link.is_connected().await,
            TrainerBackend::Ftms { link, .. } => link.is_connected().await,
        }
    }

    async fn close(self) {
        match self {
            TrainerBackend::Zwift(link) => link.close().await,
            TrainerBackend::Ftms { link, .. } => link.close().await,
        }
    }
}

struct Session {
    snapshot: Snapshot,
    state: Arc<Mutex<Snapshot>>,
    cfg: Config,
    cfg_rev: u64,
    revision: u64,
    ui_action_seq: u64,
    ranges: Vec<RangeSpec>,
    drivetrain: Drivetrain,
    adapter: Option<btleplug::platform::Adapter>,
    trainer: Option<TrainerBackend>,
    rides: [RideSlot; 2],
    tracker: ButtonTracker,
    brake_state: BrakeState,
    guard: ShiftGuard,
    sram_chord: SramChord,
    pending_sram: Option<Instant>,
    held_repeat: Option<(ShiftCommand, Instant)>,
    pending_brake: Option<f32>,
    last_sent_pressure: f32,
    last_brake_sent: Instant,
    watch: RideWatch,
    want_trainer: bool,
    trainer_retries: u32,
    last_trainer_attempt: Instant,
    events: UnboundedSender<Event>,
}

impl Session {
    async fn run(
        mut self,
        mut commands: UnboundedReceiver<Command>,
        mut events: UnboundedReceiver<Event>,
    ) {
        if let Some(id) = self.cfg.trainer_id.clone() {
            self.connect_trainer_by_id(id).await;
        }

        let mut ticker = tokio::time::interval(Duration::from_millis(60));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(command) => self.handle_command(command).await,
                    None => break,
                },
                event = events.recv() => match event {
                    Some(event) => self.handle_event(event).await,
                    None => break,
                },
                _ = ticker.tick() => self.tick().await,
            }
        }

        self.shutdown().await;
    }

    fn log(&mut self, message: impl Into<String>) {
        let message = message.into();
        tracing::info!("{message}");
        self.snapshot.log.push(message);
        if self.snapshot.log.len() > 100 {
            self.snapshot.log.remove(0);
        }
    }

    fn publish(&mut self) {
        self.revision += 1;
        self.snapshot.revision = self.revision;
        self.snapshot.config = self.cfg.clone();
        self.snapshot.config_rev = self.cfg_rev;
        self.snapshot.shift_style = self.cfg.shift_style;
        self.snapshot.trim = self.drivetrain.trim();
        self.snapshot.gear_range = self.drivetrain.range_name().to_string();
        self.snapshot.presets = self.ranges.iter().map(|range| range.name.clone()).collect();
        self.snapshot.ui_action_seq = self.ui_action_seq;
        sync_gear_fields(&mut self.snapshot, &self.drivetrain);
        if let Ok(mut state) = self.state.lock() {
            *state = self.snapshot.clone();
        }
    }

    fn merged(&self) -> MergedInput {
        ride_input::merge(self.rides[0].input, self.rides[1].input)
    }

    fn saved_ride_id(&self, side: RideSide) -> Option<String> {
        side.config_id(&self.cfg)
    }

    fn set_saved_ride_id(&mut self, side: RideSide, id: String) {
        match side {
            RideSide::Left => self.cfg.ride_left_id = Some(id),
            RideSide::Right => self.cfg.ride_right_id = Some(id),
        }
    }

    fn set_saved_ride_name(&mut self, side: RideSide, name: String) {
        match side {
            RideSide::Left => self.cfg.ride_left_name = Some(name),
            RideSide::Right => self.cfg.ride_right_name = Some(name),
        }
    }

    fn any_ride_connected(&self) -> bool {
        self.rides.iter().any(|slot| slot.link.is_some())
    }

    async fn handle_command(&mut self, command: Command) {
        match command {
            Command::Scan => self.start_scan().await,
            Command::AutoConnect => self.auto_connect().await,
            Command::ConnectTrainer(id) => self.connect_trainer_by_id(id).await,
            Command::ConnectRide { side, id } => self.connect_ride_by_id(side, id).await,
            Command::DisconnectTrainer => {
                self.want_trainer = false;
                self.close_trainer().await;
                self.log("Trainer disconnected");
                self.publish();
            }
            Command::DisconnectRide { side } => {
                self.rides[side.index()].paused = true;
                self.rides[side.index()].next_attempt = past(RETRY_DELAY);
                self.close_ride(side).await;
                self.apply_merged_input(Instant::now()).await;
                if !self.any_ride_connected() {
                    self.reset_ride_state();
                }
                self.log(format!("{} disconnected", side.label()));
                self.publish();
            }
            Command::Shift(delta) => {
                self.execute_shift_command(
                    if delta >= 0 {
                        ShiftCommand::Harder
                    } else {
                        ShiftCommand::Easier
                    },
                    Instant::now(),
                )
                .await;
            }
            Command::ShiftFront(delta) => {
                self.execute_shift_command(
                    if delta >= 0 {
                        ShiftCommand::RingHarder
                    } else {
                        ShiftCommand::RingEasier
                    },
                    Instant::now(),
                )
                .await;
            }
            Command::ShiftRear(delta) => {
                self.execute_shift_command(
                    if delta >= 0 {
                        ShiftCommand::CogHarder
                    } else {
                        ShiftCommand::CogEasier
                    },
                    Instant::now(),
                )
                .await;
            }
            Command::SelectRange(name) => self.select_range(&name).await,
            Command::SetCustom { rings, cogs } => {
                self.cfg.custom_rings = rings;
                self.cfg.custom_cogs = cogs;
                self.rebuild_ranges();
                self.pending_brake = Some(self.snapshot.brake_pressure);
                self.cfg.save();
                self.cfg_rev += 1;
                self.publish();
            }
            Command::UpdateConfig(config) => self.update_config(*config).await,
            Command::SetAutoConnect(enabled) => {
                self.cfg.auto_connect_rides = enabled;
                for side in RideSide::ALL {
                    self.rides[side.index()].paused = false;
                    self.rides[side.index()].next_attempt = past(RETRY_DELAY);
                }
                self.cfg.save();
                self.cfg_rev += 1;
                self.log(if enabled {
                    "Auto-connect enabled — looking for both Ride halves"
                } else {
                    "Auto-connect disabled"
                });
                self.publish();
            }
            Command::LearnBrake => self.learn_brake(),
            Command::RequestGearInfo => self.request_gear_info().await,
            Command::TestResistance(raw) => self.test_resistance(raw).await,
        }
    }

    async fn handle_event(&mut self, event: Event) {
        match event {
            Event::Devices(devices) => {
                self.snapshot.scanning = false;
                self.snapshot.devices = devices;
                self.publish();
            }
            Event::ScanFailed(message) => {
                self.snapshot.scanning = false;
                self.snapshot.adapter_error = Some(message.clone());
                self.log(message);
                self.publish();
            }
            Event::Trainer(event) => self.handle_trainer_event(event).await,
            Event::Ride(side, event) => self.handle_ride_event(side, event).await,
        }
    }

    async fn handle_trainer_event(&mut self, event: TrainerEvent) {
        match event {
            TrainerEvent::Connected => {
                self.snapshot.trainer_status = LinkStatus::Connected;
                self.snapshot.trainer_error = None;
                self.trainer_retries = 0;
                let protocol = self.trainer.as_ref().map(|trainer| trainer.protocol());
                self.log(format!(
                    "{} connected — {}",
                    self.snapshot
                        .trainer_name
                        .clone()
                        .unwrap_or_else(|| "Trainer".to_string()),
                    protocol.map(|p| p.label()).unwrap_or("trainer")
                ));
                if protocol == Some(TrainerProtocol::Zwift) {
                    self.write_zwift(&trainer_proto::encode_simulation(0.0))
                        .await;
                }
                self.apply_gear().await;
                self.apply_brake(self.snapshot.brake_pressure).await;
                if protocol == Some(TrainerProtocol::Zwift) {
                    self.request_gear_info().await;
                }
            }
            TrainerEvent::Caps(caps) => {
                self.snapshot.trainer_caps = caps.clone();
                self.snapshot.trainer_control = control_summary(&caps);
            }
            TrainerEvent::Disconnected(reason) => {
                let was_connected = self.snapshot.trainer_status == LinkStatus::Connected;
                self.close_trainer().await;
                if was_connected {
                    self.log(format!("Trainer link closed: {reason}"));
                }
            }
            TrainerEvent::Riding { data, raw } => {
                self.snapshot.power_w = data.power_w;
                self.snapshot.cadence_rpm = data.cadence_rpm;
                self.snapshot.speed_mps = data.speed_mps;
                self.snapshot.last_trainer_packet = raw;
            }
            TrainerEvent::GearInfo { ratio, raw } => {
                self.snapshot.trainer_reported_ratio = Some(ratio);
                self.snapshot.last_trainer_packet = raw;
                self.log(format!(
                    "Trainer reports gear ratio {:.3}",
                    ratio as f32 / 10_000.0
                ));
            }
            TrainerEvent::ControlAck {
                request,
                result,
                message,
            } => {
                self.snapshot.trainer_control = format!("opcode {request:#04x}: {message}");
                if result != crate::protocol::ftms::RESULT_SUCCESS {
                    self.log(format!("FTMS opcode {request:#04x}: {message}"));
                }
            }
            TrainerEvent::Log(message) => self.log(message),
        }
        self.publish();
    }

    async fn handle_ride_event(&mut self, side: RideSide, event: RideEvent) {
        let index = side.index();
        match event {
            RideEvent::Connected => {
                self.snapshot.rides[index].status = LinkStatus::Connected;
                self.snapshot.rides[index].error = None;
                self.rides[index].failures = 0;
                self.log(format!("{} connected", side.label()));
                if self.rides.iter().filter(|slot| slot.link.is_some()).count() == 2 {
                    self.log("both Ride halves linked — tunneled and direct input merged");
                }
            }
            RideEvent::Disconnected(reason) => {
                let was_connected = self.snapshot.rides[index].status == LinkStatus::Connected;
                self.close_ride(side).await;
                if was_connected {
                    self.log(format!("{} link closed: {reason}", side.label()));
                }
                self.apply_merged_input(Instant::now()).await;
                if !self.any_ride_connected() {
                    self.reset_ride_state();
                }
            }
            RideEvent::Input { input, raw } => {
                self.rides[index].input = Some(input);
                self.snapshot.rides[index].buttons = input.pressed;
                self.snapshot.rides[index].raw_map = input.raw_map;
                self.snapshot.rides[index].pressed = input.buttons();
                self.snapshot.rides[index].levers = input.levers;
                self.snapshot.rides[index].last_packet = raw;
                self.apply_merged_input(Instant::now()).await;
            }
            RideEvent::Log(message) => self.log(format!("{}: {message}", side.label())),
        }
        self.publish();
    }

    async fn apply_merged_input(&mut self, now: Instant) {
        let merged = self.merged();
        self.snapshot.pressed_mask = merged.pressed;
        self.snapshot.pressed_buttons = merged.buttons();
        self.snapshot.levers = merged.levers;

        let left = self.rides[0].input;
        let right = self.rides[1].input;
        let edges = self.tracker.update(&merged, left, right);
        for edge in edges {
            if edge.pressed {
                self.handle_button_press(edge.button, now).await;
            }
        }

        if !self
            .snapshot
            .pressed_buttons
            .iter()
            .any(|button| button.is_shift())
        {
            self.held_repeat = None;
        }

        let pressure = self.brake_state.pressure(
            merged.levers,
            self.cfg.invert_left,
            self.cfg.invert_right,
            self.cfg.brake_analog,
        );
        self.apply_brake(pressure).await;
    }

    async fn handle_button_press(&mut self, button: RideButton, now: Instant) {
        if button.is_shift() {
            match self.cfg.shift_style {
                ShiftStyle::Sram => {
                    let left = button.is_left_shift();
                    match self.sram_chord.press(left, now) {
                        ChordAction::ToggleRing => {
                            self.pending_sram = None;
                            self.execute_shift_command(ShiftCommand::ToggleRing, now)
                                .await;
                        }
                        ChordAction::Single(previous_left) => {
                            self.pending_sram = Some(now);
                            let command = if previous_left {
                                ShiftCommand::CogEasier
                            } else {
                                ShiftCommand::CogHarder
                            };
                            self.execute_shift_command(command, now).await;
                        }
                        ChordAction::Pending => {
                            self.pending_sram = Some(now);
                        }
                    }
                }
                style => {
                    if let Some(command) = shift_command(style, button) {
                        self.execute_shift_command(command, now).await;
                    }
                }
            }
            return;
        }

        match self.cfg.action_for(button) {
            ButtonAction::ShiftEasier => {
                self.execute_shift_command(ShiftCommand::Easier, now).await
            }
            ButtonAction::ShiftHarder => {
                self.execute_shift_command(ShiftCommand::Harder, now).await
            }
            ButtonAction::FrontToggle => {
                self.execute_shift_command(ShiftCommand::ToggleRing, now)
                    .await
            }
            ButtonAction::RangeNext => self.cycle_range(true).await,
            ButtonAction::RangePrev => self.cycle_range(false).await,
            ButtonAction::TrimDown => self.adjust_trim(-0.05).await,
            ButtonAction::TrimUp => self.adjust_trim(0.05).await,
            ButtonAction::LearnBrake => self.learn_brake(),
            action @ (ButtonAction::ToggleDiagnostics
            | ButtonAction::OpenSettings
            | ButtonAction::Select
            | ButtonAction::Back
            | ButtonAction::NavigateUp
            | ButtonAction::NavigateDown
            | ButtonAction::NavigateLeft
            | ButtonAction::NavigateRight) => self.emit_ui_action(action),
            ButtonAction::None => {}
        }
    }

    fn emit_ui_action(&mut self, action: ButtonAction) {
        self.ui_action_seq += 1;
        self.snapshot.ui_action = Some(action);
    }

    async fn execute_shift_command(&mut self, command: ShiftCommand, now: Instant) {
        let guard_key = match command {
            ShiftCommand::Easier => 1,
            ShiftCommand::Harder => 2,
            ShiftCommand::RingEasier => 3,
            ShiftCommand::RingHarder => 4,
            ShiftCommand::CogEasier => 5,
            ShiftCommand::CogHarder => 6,
            ShiftCommand::ToggleRing => 7,
        };
        if !self.guard.allow_key(guard_key, now) {
            return;
        }
        if !self.drivetrain.apply(command) {
            return;
        }
        if self.cfg.shift_repeat
            && matches!(
                command,
                ShiftCommand::Easier
                    | ShiftCommand::Harder
                    | ShiftCommand::CogEasier
                    | ShiftCommand::CogHarder
            )
        {
            self.held_repeat = Some((command, now + REPEAT_DELAY));
        }
        self.apply_gear().await;
    }

    async fn cycle_range(&mut self, forward: bool) {
        if self.ranges.is_empty() {
            return;
        }
        let current = self
            .ranges
            .iter()
            .position(|range| range.name == self.drivetrain.range_name())
            .unwrap_or(0);
        let next = if forward {
            (current + 1) % self.ranges.len()
        } else {
            (current + self.ranges.len() - 1) % self.ranges.len()
        };
        let name = self.ranges[next].name.clone();
        self.select_range(&name).await;
    }

    async fn adjust_trim(&mut self, delta: f32) {
        self.cfg.trim = (self.drivetrain.trim() + delta).clamp(0.3, 2.0);
        self.drivetrain.set_trim(self.cfg.trim);
        self.snapshot.trim = self.drivetrain.trim();
        self.cfg.save();
        self.cfg_rev += 1;
        self.apply_gear().await;
    }

    async fn select_range(&mut self, name: &str) {
        let Some(range) = self.ranges.iter().find(|range| range.name == name).cloned() else {
            return;
        };
        self.cfg.shift_range = range.name.clone();
        self.drivetrain.set_range(range);
        self.cfg.save();
        self.cfg_rev += 1;
        self.apply_gear().await;
        self.publish();
    }

    async fn apply_gear(&mut self) {
        sync_gear_fields(&mut self.snapshot, &self.drivetrain);
        let ratio = self.drivetrain.ratio_x10000();
        let pressure = self.snapshot.brake_pressure;
        let result = {
            let Some(backend) = self.trainer.as_ref() else {
                return;
            };
            match backend {
                TrainerBackend::Zwift(link) => {
                    link.write(&trainer_proto::encode_physical(
                        ratio,
                        self.cfg.bike_kg,
                        self.cfg.rider_kg,
                    ))
                    .await
                }
                TrainerBackend::Ftms { link, caps } => {
                    if !caps.control_point {
                        return;
                    }
                    if caps.resistance {
                        let raw = self.resistance_for(caps, pressure);
                        link.set_resistance(raw);
                        self.snapshot.resistance_level = Some(raw);
                    } else if caps.simulation {
                        link.set_simulation(self.gear_grade(caps, pressure));
                    }
                    Ok(())
                }
            }
        };
        if let Err(error) = result {
            self.handle_trainer_error(error).await;
        }
    }

    async fn apply_brake(&mut self, pressure: f32) {
        self.snapshot.brake_pressure = pressure;
        let grade = brake::brake_grade_pct(pressure, self.cfg.brake_strength_pct);
        self.snapshot.brake_grade = grade;

        if (pressure - self.last_sent_pressure).abs() < 0.005 {
            return;
        }
        if self.last_brake_sent.elapsed() < BRAKE_INTERVAL {
            self.pending_brake = Some(pressure);
            return;
        }
        self.send_brake(pressure, grade).await;
        self.last_sent_pressure = pressure;
        self.last_brake_sent = Instant::now();
    }

    async fn send_brake(&mut self, pressure: f32, grade: f32) {
        let result = {
            let Some(backend) = self.trainer.as_ref() else {
                return;
            };
            match backend {
                TrainerBackend::Zwift(link) => {
                    link.write(&trainer_proto::encode_simulation(grade)).await
                }
                TrainerBackend::Ftms { link, caps } => {
                    if !caps.control_point {
                        return;
                    }
                    if caps.resistance {
                        let raw = self.resistance_for(caps, pressure);
                        link.set_resistance(raw);
                        self.snapshot.resistance_level = Some(raw);
                    } else if caps.simulation {
                        link.set_simulation(self.gear_grade(caps, pressure));
                    }
                    Ok(())
                }
            }
        };
        if let Err(error) = result {
            self.handle_trainer_error(error).await;
        }
    }

    fn resistance_for(&self, caps: &TrainerCaps, pressure: f32) -> u16 {
        let range = caps.resistance_range.unwrap_or([0, 200, 1]);
        let span = (range[1] - range[0]).max(1) as f32;
        let percent = gear::ftms_resistance_percent(
            self.drivetrain.ratio(),
            self.drivetrain.ratio_bounds(),
            self.cfg.ftms_base_pct,
            self.cfg.ftms_span_pct,
            pressure,
        );
        let raw = range[0] as f32 + span * percent / 100.0;
        raw.round().clamp(0.0, 255.0) as u16
    }

    fn gear_grade(&self, _caps: &TrainerCaps, pressure: f32) -> f32 {
        let offset = ((self.drivetrain.ratio() - 2.0) * 4.0).clamp(-8.0, 8.0);
        (offset + brake::brake_grade_pct(pressure, self.cfg.brake_strength_pct)).clamp(-25.0, 25.0)
    }

    async fn handle_trainer_error(&mut self, error: anyhow::Error) {
        let message = format!(
            "Trainer write failed: {}",
            ble::friendly_error(&error.to_string())
        );
        self.close_trainer().await;
        self.snapshot.trainer_error = Some(message.clone());
        self.log(message);
    }

    async fn write_zwift(&mut self, bytes: &[u8]) {
        let result = match self.trainer.as_ref() {
            Some(TrainerBackend::Zwift(link)) => Some(link.write(bytes).await),
            _ => None,
        };
        if let Some(Err(error)) = result {
            self.handle_trainer_error(error).await;
        }
    }

    async fn request_gear_info(&mut self) {
        if matches!(
            self.trainer.as_ref().map(|trainer| trainer.protocol()),
            Some(TrainerProtocol::Zwift)
        ) {
            self.write_zwift(&trainer_proto::gear_info_request()).await;
        }
    }

    fn reset_ride_state(&mut self) {
        self.tracker.clear();
        self.guard.clear();
        self.sram_chord.clear();
        self.pending_sram = None;
        self.held_repeat = None;
        self.brake_state.clear();
        self.snapshot.pressed_mask = 0;
        self.snapshot.pressed_buttons.clear();
        self.snapshot.levers = [0; 4];
        for ride in &mut self.snapshot.rides {
            ride.buttons = 0;
            ride.raw_map = 0;
            ride.pressed.clear();
            ride.levers = [0; 4];
        }
    }

    async fn ensure_adapter(&mut self) -> bool {
        if self.adapter.is_some() {
            return true;
        }
        match ble::adapter().await {
            Ok(adapter) => {
                self.adapter = Some(adapter);
                self.snapshot.adapter_error = None;
                true
            }
            Err(error) => {
                let message = ble::friendly_error(&error.to_string());
                self.snapshot.adapter_error = Some(message.clone());
                self.log(message);
                self.publish();
                false
            }
        }
    }

    async fn start_scan(&mut self) {
        if !self.ensure_adapter().await {
            return;
        }
        let Some(adapter) = self.adapter.clone() else {
            return;
        };
        if self.watch.scanning {
            ble::stop_scan(&adapter).await;
            self.watch.scanning = false;
        }
        self.snapshot.scanning = true;
        self.snapshot.adapter_error = None;
        self.publish();

        let events = self.events.clone();
        tokio::spawn(async move {
            match ble::scan(&adapter, Duration::from_secs(4)).await {
                Ok(devices) => {
                    let _ = events.send(Event::Devices(devices));
                }
                Err(error) => {
                    let _ = events.send(Event::ScanFailed(ble::friendly_error(&error.to_string())));
                }
            }
        });
    }

    async fn auto_connect(&mut self) {
        if !self.ensure_adapter().await {
            return;
        }
        let Some(adapter) = self.adapter.clone() else {
            return;
        };

        if self.watch.scanning {
            ble::stop_scan(&adapter).await;
            self.watch.scanning = false;
        }
        self.snapshot.scanning = true;
        self.publish();
        let devices = match ble::scan(&adapter, Duration::from_secs(4)).await {
            Ok(devices) => devices,
            Err(error) => {
                let message = ble::friendly_error(&error.to_string());
                self.snapshot.scanning = false;
                self.snapshot.adapter_error = Some(message.clone());
                self.log(message);
                self.publish();
                return;
            }
        };
        self.snapshot.scanning = false;
        self.snapshot.devices = devices;
        self.publish();

        if self.trainer.is_none() {
            if let Some(id) = self.cfg.trainer_id.clone() {
                self.connect_trainer_by_id(id).await;
            } else if let Ok(Some(peripheral)) = ble::pick_trainer(&adapter, None).await {
                self.open_trainer(peripheral, false).await;
            }
        }

        for side in RideSide::ALL {
            let index = side.index();
            if self.rides[index].link.is_some() {
                continue;
            }
            self.rides[index].paused = false;
            let saved = match side {
                RideSide::Left => self.cfg.ride_left_id.clone(),
                RideSide::Right => self.cfg.ride_right_id.clone(),
            };
            let occupied: Vec<String> = RideSide::ALL
                .into_iter()
                .map(|other| other.index())
                .filter(|other| *other != index)
                .filter_map(|other| self.rides[other].id.clone())
                .collect();
            if let Ok(Some(peripheral)) = ble::pick_ride(&adapter, side, saved.as_deref()).await {
                let id = peripheral.id().to_string();
                if occupied.iter().any(|used| used.eq_ignore_ascii_case(&id)) {
                    continue;
                }
                self.open_ride(side, peripheral, false).await;
            }
        }
        self.watch.last_poll = past(WATCH_POLL);
        self.publish();
    }

    async fn connect_trainer_by_id(&mut self, id: String) {
        self.cfg.trainer_id = Some(id.clone());
        self.cfg.save();
        self.want_trainer = true;
        self.trainer_retries = 0;
        self.last_trainer_attempt = Instant::now();
        self.snapshot.trainer_status = LinkStatus::Connecting;
        self.snapshot.trainer_error = None;
        self.publish();

        if !self.ensure_adapter().await {
            return;
        }
        let Some(adapter) = self.adapter.clone() else {
            return;
        };

        let mut found = ble::find(&adapter, &id).await;
        if found.is_err() {
            let _ = ble::scan(&adapter, Duration::from_secs(3)).await;
            found = ble::find(&adapter, &id).await;
        }

        match found {
            Ok(peripheral) => self.open_trainer(peripheral, true).await,
            Err(error) => {
                self.snapshot.trainer_status = LinkStatus::Disconnected;
                self.snapshot.trainer_error = Some(format!(
                    "Trainer not found — wake it and press Scan. ({})",
                    berror(&error)
                ));
                self.want_trainer = false;
                self.log("Trainer not found");
                self.publish();
            }
        }
    }

    async fn connect_ride_by_id(&mut self, side: RideSide, id: String) {
        self.set_saved_ride_id(side, id.clone());
        self.cfg.save();
        let index = side.index();
        self.rides[index].paused = false;
        self.rides[index].failures = 0;
        self.rides[index].next_attempt = Instant::now();
        self.snapshot.rides[index].status = LinkStatus::Connecting;
        self.snapshot.rides[index].error = None;
        self.publish();

        if !self.ensure_adapter().await {
            return;
        }
        let Some(adapter) = self.adapter.clone() else {
            return;
        };

        let mut found = ble::find(&adapter, &id).await;
        if found.is_err() {
            let _ = ble::scan(&adapter, Duration::from_secs(3)).await;
            found = ble::find(&adapter, &id).await;
        }

        match found {
            Ok(peripheral) => self.open_ride(side, peripheral, true).await,
            Err(error) => {
                self.snapshot.rides[index].status = LinkStatus::Disconnected;
                self.snapshot.rides[index].error = Some(format!(
                    "{} not found — wake it and press Scan. ({})",
                    side.label(),
                    berror(&error)
                ));
                self.rides[index].failures += 1;
                self.rides[index].next_attempt =
                    Instant::now() + backoff(self.rides[index].failures);
                self.log(format!("{} not found", side.label()));
                self.publish();
            }
        }
    }

    async fn open_trainer(&mut self, peripheral: btleplug::platform::Peripheral, user: bool) {
        self.close_trainer().await;
        if let Ok(Some(properties)) = peripheral.properties().await {
            if let Some(name) = properties.local_name {
                self.snapshot.trainer_name = Some(name.clone());
                self.cfg.trainer_name = Some(name);
            }
        }
        self.snapshot.trainer_status = LinkStatus::Connecting;
        self.snapshot.trainer_error = None;
        self.publish();

        let mode = self.cfg.trainer_mode;
        let connected = peripheral.connect().await;
        if let Err(error) = connected {
            self.trainer_failed(
                &peripheral,
                user,
                format!("Trainer: {}", ble::friendly_error(&error.to_string())),
            )
            .await;
            return;
        }
        if let Err(error) = peripheral.discover_services().await {
            self.trainer_failed(
                &peripheral,
                user,
                format!(
                    "Trainer services: {}",
                    ble::friendly_error(&error.to_string())
                ),
            )
            .await;
            return;
        }
        let (has_zwift, has_ftms) = match ble::trainer_services(&peripheral).await {
            Ok(flags) => flags,
            Err(error) => {
                self.trainer_failed(&peripheral, user, format!("Trainer: {}", berror(&error)))
                    .await;
                return;
            }
        };

        let use_ftms = match mode {
            TrainerMode::Auto => !has_zwift && has_ftms,
            TrainerMode::NativeZwift => false,
            TrainerMode::Ftms => true,
        };
        if use_ftms && !has_ftms {
            self.trainer_failed(
                &peripheral,
                user,
                "FTMS service not found on this trainer".to_string(),
            )
            .await;
            return;
        }
        if !use_ftms && !has_zwift {
            self.trainer_failed(
                &peripheral,
                user,
                "Zwift virtual-shifting service not found — update trainer firmware or choose FTMS mode"
                    .to_string(),
            )
            .await;
            return;
        }

        let result = if use_ftms {
            match FtmsLink::connect(peripheral.clone(), &self.events).await {
                Ok((link, caps)) => Ok((
                    TrainerBackend::Ftms {
                        link,
                        caps: caps.clone(),
                    },
                    TrainerProtocol::Ftms,
                    caps,
                )),
                Err(error) => Err(error),
            }
        } else {
            match TrainerLink::connect(peripheral.clone(), self.events.clone()).await {
                Ok(link) => Ok((
                    TrainerBackend::Zwift(link),
                    TrainerProtocol::Zwift,
                    TrainerCaps::native_zwift(),
                )),
                Err(error) => Err(error),
            }
        };

        match result {
            Ok((backend, protocol, caps)) => {
                self.snapshot.trainer_protocol = Some(protocol);
                self.snapshot.trainer_caps = caps.clone();
                self.snapshot.trainer_control = control_summary(&caps);
                self.trainer = Some(backend);
                self.want_trainer = true;
                self.trainer_retries = 0;
                self.snapshot.trainer_error = None;
                self.log(format!("Trainer mode: {}", protocol.label()));
                self.publish();
            }
            Err(error) => {
                let message = format!("Trainer: {}", berror(&error));
                self.trainer_failed(&peripheral, user, message).await;
            }
        }
    }

    async fn trainer_failed(
        &mut self,
        peripheral: &btleplug::platform::Peripheral,
        user: bool,
        message: String,
    ) {
        let _ = peripheral.disconnect().await;
        self.snapshot.trainer_status = LinkStatus::Disconnected;
        self.snapshot.trainer_error = Some(message.clone());
        self.log(message);
        self.want_trainer = !user && self.trainer_retries < MAX_RETRIES;
        self.publish();
    }

    async fn open_ride(
        &mut self,
        side: RideSide,
        peripheral: btleplug::platform::Peripheral,
        user: bool,
    ) {
        let index = side.index();
        let id = peripheral.id().to_string();
        if let Some(other) = RideSide::ALL.into_iter().find(|other| {
            let other = other.index();
            other != index
                && self.rides[other]
                    .id
                    .as_deref()
                    .is_some_and(|used| used.eq_ignore_ascii_case(&id))
        }) {
            let message = format!(
                "{} is already connected as {}",
                peripheral.id(),
                other.label()
            );
            self.snapshot.rides[index].error = Some(message.clone());
            self.log(message);
            self.publish();
            return;
        }
        self.close_ride(side).await;
        self.rides[index].in_flight = true;
        if let Ok(Some(properties)) = peripheral.properties().await {
            if let Some(name) = properties.local_name {
                self.snapshot.rides[index].name = Some(name.clone());
                self.set_saved_ride_name(side, name);
            }
        }
        self.snapshot.rides[index].status = LinkStatus::Connecting;
        self.snapshot.rides[index].error = None;
        self.publish();

        let result =
            crate::ble::ride::RideLink::connect(peripheral.clone(), side, self.events.clone())
                .await;
        self.rides[index].in_flight = false;
        match result {
            Ok(link) => {
                self.rides[index].link = Some(link);
                if self.saved_ride_id(side).as_deref() != Some(id.as_str()) {
                    self.set_saved_ride_id(side, id.clone());
                    self.cfg.save();
                }
                self.rides[index].id = Some(id);
                self.rides[index].failures = 0;
                self.rides[index].next_attempt = Instant::now();
                self.rides[index].last_keepalive = Instant::now();
                self.snapshot.rides[index].status = LinkStatus::Connected;
                self.snapshot.rides[index].error = None;
                self.publish();
            }
            Err(error) => {
                let _ = peripheral.disconnect().await;
                let message = format!("{}: {}", side.label(), berror(&error));
                self.snapshot.rides[index].status = LinkStatus::Disconnected;
                self.snapshot.rides[index].error = Some(message.clone());
                self.rides[index].failures += 1;
                self.rides[index].next_attempt =
                    Instant::now() + backoff(self.rides[index].failures);
                self.log(message);
                if user {
                    self.rides[index].failures = 0;
                }
                self.publish();
            }
        }
    }

    async fn close_trainer(&mut self) {
        if let Some(link) = self.trainer.take() {
            link.close().await;
        }
        self.snapshot.trainer_status = LinkStatus::Disconnected;
        self.snapshot.trainer_protocol = None;
        self.snapshot.trainer_control.clear();
        self.snapshot.resistance_level = None;
        self.last_sent_pressure = 0.0;
    }

    async fn close_ride(&mut self, side: RideSide) {
        let index = side.index();
        if let Some(link) = self.rides[index].link.take() {
            link.close().await;
        }
        self.rides[index].input = None;
        self.rides[index].id = None;
        self.snapshot.rides[index].status = LinkStatus::Disconnected;
        self.snapshot.rides[index].buttons = 0;
        self.snapshot.rides[index].raw_map = 0;
        self.snapshot.rides[index].pressed.clear();
        self.snapshot.rides[index].levers = [0; 4];
    }

    async fn tick(&mut self) {
        let now = Instant::now();

        if let Some((command, next)) = self.held_repeat {
            if now >= next {
                if self.drivetrain.apply(command) {
                    self.apply_gear().await;
                    self.held_repeat = Some((command, now + REPEAT_INTERVAL));
                } else {
                    // A held shift stops cleanly at the end of the cassette
                    // instead of rescheduling forever.
                    self.held_repeat = None;
                }
            }
        }

        if self.pending_sram.is_some() && self.sram_chord.due(now) {
            self.pending_sram = None;
            if let Some(left) = self.sram_chord.take() {
                let command = if left {
                    ShiftCommand::CogEasier
                } else {
                    ShiftCommand::CogHarder
                };
                self.execute_shift_command(command, now).await;
            }
        }

        if let Some(pressure) = self.pending_brake {
            if self.last_brake_sent.elapsed() >= BRAKE_INTERVAL {
                self.pending_brake = None;
                let grade = brake::brake_grade_pct(pressure, self.cfg.brake_strength_pct);
                self.send_brake(pressure, grade).await;
                self.last_sent_pressure = pressure;
                self.last_brake_sent = now;
            }
        }

        let trainer_alive = match self.trainer.as_ref() {
            Some(link) => link.is_connected().await,
            None => true,
        };
        if !trainer_alive {
            self.close_trainer().await;
            self.log("Trainer link lost");
            self.snapshot.trainer_error =
                Some("Trainer link lost — reconnect to keep shifting".to_string());
        }

        for side in RideSide::ALL {
            let index = side.index();
            let alive = match self.rides[index].link.as_ref() {
                Some(link) => link.is_connected().await,
                None => true,
            };
            if !alive {
                self.close_ride(side).await;
                self.log(format!("{} link lost", side.label()));
                self.apply_merged_input(now).await;
                if !self.any_ride_connected() {
                    self.reset_ride_state();
                }
                continue;
            }

            if self.rides[index].link.is_some()
                && now.duration_since(self.rides[index].last_keepalive) >= KEEPALIVE_INTERVAL
            {
                let result = match self.rides[index].link.as_ref() {
                    Some(link) => Some(link.keepalive().await),
                    None => None,
                };
                self.rides[index].last_keepalive = now;
                if let Some(Err(error)) = result {
                    tracing::debug!("ride keep-alive failed: {error}");
                }
            }
        }

        self.ride_watch_tick(now).await;

        if self.want_trainer
            && self.trainer.is_none()
            && self.snapshot.trainer_status != LinkStatus::Connecting
            && self.last_trainer_attempt.elapsed() >= RETRY_DELAY
        {
            if self.trainer_retries >= MAX_RETRIES {
                self.want_trainer = false;
                self.log("Giving up on the trainer — press Connect to retry");
            } else {
                self.trainer_retries += 1;
                self.last_trainer_attempt = now;
                self.log(format!(
                    "Reconnecting to trainer ({}/{MAX_RETRIES})",
                    self.trainer_retries
                ));
                self.reconnect_trainer().await;
            }
        }

        self.publish();
    }

    async fn ride_watch_tick(&mut self, now: Instant) {
        if self.snapshot.scanning {
            return;
        }
        let missing = RideSide::ALL.iter().any(|side| {
            self.rides[side.index()].link.is_none() && !self.rides[side.index()].paused
        });
        if !self.cfg.auto_connect_rides || !missing {
            if self.watch.scanning {
                if let Some(adapter) = self.adapter.clone() {
                    ble::stop_scan(&adapter).await;
                }
                self.watch.scanning = false;
            }
            return;
        }
        if !self.ensure_adapter().await {
            return;
        }
        let Some(adapter) = self.adapter.clone() else {
            return;
        };
        if !self.watch.scanning {
            match ble::start_scan(&adapter).await {
                Ok(()) => self.watch.scanning = true,
                Err(error) => {
                    tracing::debug!("watch scan failed: {error}");
                    return;
                }
            }
        }
        if now.duration_since(self.watch.last_poll) < WATCH_POLL {
            return;
        }
        self.watch.last_poll = now;

        let candidates = match ble::ride_candidates(&adapter).await {
            Ok(candidates) => candidates,
            Err(error) => {
                tracing::debug!("could not list ride candidates: {error}");
                return;
            }
        };

        for side in RideSide::ALL {
            let index = side.index();
            if self.rides[index].link.is_some()
                || self.rides[index].in_flight
                || self.rides[index].paused
                || now < self.rides[index].next_attempt
            {
                continue;
            }
            let saved = self.saved_ride_id(side);
            let occupied: Vec<String> = self
                .rides
                .iter()
                .enumerate()
                .filter(|(slot_index, _)| *slot_index != index)
                .filter_map(|(_, slot)| slot.id.clone())
                .collect();
            let chosen_id = ble::choose_ride_id(
                candidates
                    .iter()
                    .map(|candidate| (candidate.side, candidate.id.as_str())),
                side,
                saved.as_deref(),
                &occupied,
            );
            let chosen = chosen_id
                .and_then(|id| candidates.iter().find(|candidate| candidate.id == id))
                .cloned();

            if let Some(candidate) = chosen {
                if self.rides[index].failures == 0 {
                    self.log(format!(
                        "Auto-connecting {} ({})",
                        side.label(),
                        if candidate.name.is_empty() {
                            candidate.id.clone()
                        } else {
                            candidate.name.clone()
                        }
                    ));
                }
                self.open_ride(side, candidate.peripheral, false).await;
            }
        }
    }

    async fn reconnect_trainer(&mut self) {
        let Some(id) = self.cfg.trainer_id.clone() else {
            self.want_trainer = false;
            return;
        };
        let Some(adapter) = self.adapter.clone() else {
            return;
        };
        if let Ok(peripheral) = ble::find(&adapter, &id).await {
            self.open_trainer(peripheral, false).await;
        }
    }

    fn rebuild_ranges(&mut self) {
        self.ranges = gear::ranges(&self.cfg.custom_rings, &self.cfg.custom_cogs);
        let wanted = self.cfg.shift_range.clone();
        let range = self
            .ranges
            .iter()
            .find(|range| range.name == wanted)
            .cloned()
            .unwrap_or_else(|| self.ranges[0].clone());
        self.cfg.shift_range = range.name.clone();
        self.drivetrain.set_range(range);
    }

    async fn update_config(&mut self, mut config: Config) {
        config.rider_kg = config.rider_kg.clamp(30.0, 160.0);
        config.bike_kg = config.bike_kg.clamp(3.0, 30.0);
        config.brake_strength_pct = config.brake_strength_pct.clamp(0.0, 25.0);
        config.trim = config.trim.clamp(0.3, 2.0);
        config.ftms_base_pct = config.ftms_base_pct.clamp(0.0, 100.0);
        config.ftms_span_pct = config.ftms_span_pct.clamp(0.0, 100.0);
        // Device ids are owned by the connection logic, never by the UI form.
        config.trainer_id = self.cfg.trainer_id.clone();
        config.trainer_name = self.cfg.trainer_name.clone();
        config.ride_left_id = self.cfg.ride_left_id.clone();
        config.ride_left_name = self.cfg.ride_left_name.clone();
        config.ride_right_id = self.cfg.ride_right_id.clone();
        config.ride_right_name = self.cfg.ride_right_name.clone();

        let teeth_changed = config.custom_rings != self.cfg.custom_rings
            || config.custom_cogs != self.cfg.custom_cogs;
        let range_changed = config.shift_range != self.cfg.shift_range;
        let trim_changed = (config.trim - self.drivetrain.trim()).abs() > 0.0001;
        let style_changed = config.shift_style != self.cfg.shift_style;
        let auto_changed = config.auto_connect_rides != self.cfg.auto_connect_rides;

        self.cfg = config;
        self.drivetrain.set_trim(self.cfg.trim);
        if teeth_changed {
            self.rebuild_ranges();
        } else if range_changed {
            if let Some(range) = self
                .ranges
                .iter()
                .find(|range| range.name == self.cfg.shift_range)
                .cloned()
            {
                self.drivetrain.set_range(range);
            }
        }
        if style_changed {
            self.sram_chord.clear();
            self.pending_sram = None;
            self.guard.clear();
        }
        if auto_changed && self.cfg.auto_connect_rides {
            for side in RideSide::ALL {
                self.rides[side.index()].paused = false;
            }
        }
        self.cfg.save();
        if teeth_changed || range_changed || trim_changed {
            self.apply_gear().await;
        }
        self.publish();
    }

    async fn test_resistance(&mut self, raw: u16) {
        let result = match self.trainer.as_ref() {
            Some(TrainerBackend::Ftms { link, caps }) if caps.resistance => {
                let raw = match caps.resistance_range {
                    Some([min, max, _]) => {
                        let lower = min.max(0) as u16;
                        raw.clamp(lower, (max.max(0) as u16).max(lower))
                    }
                    None => raw.min(255),
                };
                link.set_resistance(raw);
                self.snapshot.resistance_level = Some(raw);
                self.log(format!("FTMS test resistance set to {raw}"));
                Ok(())
            }
            Some(TrainerBackend::Ftms { .. }) => Err(anyhow::Error::msg(
                "this trainer does not support target resistance",
            )),
            Some(TrainerBackend::Zwift(_)) => Err(anyhow::Error::msg(
                "native Zwift trainers use gear ratios, not resistance levels",
            )),
            None => Err(anyhow::Error::msg("connect a trainer first")),
        };
        if let Err(error) = result {
            self.log(error.to_string());
        }
        self.publish();
    }

    fn learn_brake(&mut self) {
        let left = brake::invert_from_lever(self.snapshot.levers[0]);
        let right = brake::invert_from_lever(self.snapshot.levers[1]);
        if left.is_none() && right.is_none() {
            self.log("Squeeze a brake lever first, then press Learn again");
        } else {
            if let Some(invert) = left {
                self.cfg.invert_left = invert;
            }
            if let Some(invert) = right {
                self.cfg.invert_right = invert;
            }
            self.cfg.save();
            self.cfg_rev += 1;
            self.log(format!(
                "brake polarity learned: left inverted={}, right inverted={}",
                self.cfg.invert_left, self.cfg.invert_right
            ));
        }
        self.publish();
    }

    async fn shutdown(&mut self) {
        self.send_brake(0.0, 0.0).await;
        self.close_trainer().await;
        for side in RideSide::ALL {
            self.close_ride(side).await;
        }
        if let Some(adapter) = self.adapter.clone() {
            ble::stop_scan(&adapter).await;
        }
        self.cfg.save();
    }
}

fn shift_command(style: ShiftStyle, button: RideButton) -> Option<ShiftCommand> {
    use ShiftStyle::*;
    match style {
        Sequential => match button {
            RideButton::ShiftUpL | RideButton::ShiftDownL => Some(ShiftCommand::Easier),
            RideButton::ShiftUpR | RideButton::ShiftDownR => Some(ShiftCommand::Harder),
            _ => None,
        },
        ShimanoA => match button {
            RideButton::ShiftUpL => Some(ShiftCommand::RingHarder),
            RideButton::ShiftDownL => Some(ShiftCommand::RingEasier),
            RideButton::ShiftUpR => Some(ShiftCommand::CogHarder),
            RideButton::ShiftDownR => Some(ShiftCommand::CogEasier),
            _ => None,
        },
        ShimanoB => match button {
            RideButton::ShiftUpL => Some(ShiftCommand::RingEasier),
            RideButton::ShiftDownL => Some(ShiftCommand::RingHarder),
            RideButton::ShiftUpR => Some(ShiftCommand::CogEasier),
            RideButton::ShiftDownR => Some(ShiftCommand::CogHarder),
            _ => None,
        },
        Sram => None,
    }
}

fn control_summary(caps: &TrainerCaps) -> String {
    let mut parts = Vec::new();
    if caps.zwift {
        parts.push("native virtual shifting".to_string());
    }
    if caps.ftms {
        parts.push("FTMS".to_string());
    }
    if caps.ftms && !caps.control_point {
        parts.push("telemetry only — shifting disabled".to_string());
    }
    if caps.resistance {
        parts.push(match caps.resistance_range {
            Some([min, max, _]) => format!("resistance {min}–{max}"),
            None => "resistance".to_string(),
        });
    }
    if caps.simulation {
        parts.push(match caps.inclination_range {
            Some([min, max, _]) => {
                format!("simulation {}–{}%", min as f32 / 10.0, max as f32 / 10.0)
            }
            None => "simulation".to_string(),
        });
    }
    if parts.is_empty() {
        "read-only telemetry".to_string()
    } else {
        parts.join(" · ")
    }
}

fn backoff(failures: u32) -> Duration {
    match failures {
        0 | 1 => Duration::from_secs(2),
        2 => Duration::from_secs(4),
        3 => Duration::from_secs(8),
        4 => Duration::from_secs(16),
        _ => Duration::from_secs(30),
    }
}

fn berror(error: &anyhow::Error) -> String {
    ble::friendly_error(&error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ride_reconnect_backoff_matches_the_plan() {
        assert_eq!(backoff(0), Duration::from_secs(2));
        assert_eq!(backoff(1), Duration::from_secs(2));
        assert_eq!(backoff(2), Duration::from_secs(4));
        assert_eq!(backoff(3), Duration::from_secs(8));
        assert_eq!(backoff(4), Duration::from_secs(16));
        assert_eq!(backoff(9), Duration::from_secs(30));
    }

    #[test]
    fn shift_style_assignments_match_zwift() {
        use ShiftStyle::*;
        assert_eq!(
            shift_command(Sequential, RideButton::ShiftUpL),
            Some(ShiftCommand::Easier)
        );
        assert_eq!(
            shift_command(Sequential, RideButton::ShiftDownL),
            Some(ShiftCommand::Easier)
        );
        assert_eq!(
            shift_command(Sequential, RideButton::ShiftUpR),
            Some(ShiftCommand::Harder)
        );
        assert_eq!(
            shift_command(Sequential, RideButton::ShiftDownR),
            Some(ShiftCommand::Harder)
        );
        assert_eq!(
            shift_command(ShimanoA, RideButton::ShiftUpL),
            Some(ShiftCommand::RingHarder)
        );
        assert_eq!(
            shift_command(ShimanoA, RideButton::ShiftDownL),
            Some(ShiftCommand::RingEasier)
        );
        assert_eq!(
            shift_command(ShimanoA, RideButton::ShiftUpR),
            Some(ShiftCommand::CogHarder)
        );
        assert_eq!(
            shift_command(ShimanoA, RideButton::ShiftDownR),
            Some(ShiftCommand::CogEasier)
        );
        assert_eq!(
            shift_command(ShimanoB, RideButton::ShiftUpL),
            Some(ShiftCommand::RingEasier)
        );
        assert_eq!(
            shift_command(ShimanoB, RideButton::ShiftDownL),
            Some(ShiftCommand::RingHarder)
        );
        assert_eq!(
            shift_command(ShimanoB, RideButton::ShiftUpR),
            Some(ShiftCommand::CogEasier)
        );
        assert_eq!(
            shift_command(ShimanoB, RideButton::ShiftDownR),
            Some(ShiftCommand::CogHarder)
        );
        for button in [
            RideButton::ShiftUpL,
            RideButton::ShiftDownL,
            RideButton::ShiftUpR,
            RideButton::ShiftDownR,
        ] {
            assert_eq!(shift_command(Sram, button), None);
        }
    }

    #[test]
    fn repeat_is_opt_in_and_never_uses_the_old_500ms_delay() {
        assert_eq!(REPEAT_DELAY, Duration::from_millis(250));
        assert_eq!(REPEAT_INTERVAL, Duration::from_millis(120));
        assert!(!Config::default().shift_repeat);
    }
}
