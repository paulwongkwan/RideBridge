//! Tauri shell: exposes the session actor to the React front end.

use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use shifter_core::ble::RideSide;
use shifter_core::config::Config;
use shifter_core::session::{self, Command, Overrides, SessionHandle, Snapshot};
use tauri::{Emitter, Manager, State};

struct AppState {
    session: SessionHandle,
    runtime: Arc<tokio::runtime::Runtime>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum UiCommand {
    Scan,
    AutoConnect,
    ConnectTrainer { id: String },
    ConnectRide { side: RideSide, id: String },
    DisconnectTrainer,
    DisconnectRide { side: RideSide },
    Shift { delta: i32 },
    ShiftFront { delta: i32 },
    ShiftRear { delta: i32 },
    SelectRange { name: String },
    SetCustom { rings: Vec<u32>, cogs: Vec<u32> },
    UpdateConfig { config: Config },
    SetAutoConnect { enabled: bool },
    LearnBrake,
    RequestGearInfo,
    TestResistance { raw: u16 },
}

impl From<UiCommand> for Command {
    fn from(command: UiCommand) -> Self {
        match command {
            UiCommand::Scan => Command::Scan,
            UiCommand::AutoConnect => Command::AutoConnect,
            UiCommand::ConnectTrainer { id } => Command::ConnectTrainer(id),
            UiCommand::ConnectRide { side, id } => Command::ConnectRide { side, id },
            UiCommand::DisconnectTrainer => Command::DisconnectTrainer,
            UiCommand::DisconnectRide { side } => Command::DisconnectRide { side },
            UiCommand::Shift { delta } => Command::Shift(delta),
            UiCommand::ShiftFront { delta } => Command::ShiftFront(delta),
            UiCommand::ShiftRear { delta } => Command::ShiftRear(delta),
            UiCommand::SelectRange { name } => Command::SelectRange(name),
            UiCommand::SetCustom { rings, cogs } => Command::SetCustom { rings, cogs },
            UiCommand::UpdateConfig { config } => Command::UpdateConfig(Box::new(config)),
            UiCommand::SetAutoConnect { enabled } => Command::SetAutoConnect(enabled),
            UiCommand::LearnBrake => Command::LearnBrake,
            UiCommand::RequestGearInfo => Command::RequestGearInfo,
            UiCommand::TestResistance { raw } => Command::TestResistance(raw),
        }
    }
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> Snapshot {
    state.session.snapshot()
}

#[tauri::command]
fn send_command(state: State<'_, AppState>, command: UiCommand) -> Result<(), String> {
    state.session.send(command.into());
    Ok(())
}

#[tauri::command]
fn get_config_path() -> String {
    Config::path().display().to_string()
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "shifter_core=info,btleplug=warn".into()),
        )
        .with_target(false)
        .init();

    let mut list = false;
    let mut help = false;
    let mut overrides = Overrides::default();

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--list" | "-l" => list = true,
            "--help" | "-h" => help = true,
            "--trainer" => {
                if let Some(value) = args.next() {
                    overrides.trainer = Some(value);
                }
            }
            "--ride" => {
                if let Some(value) = args.next() {
                    overrides.ride_left = Some(value);
                }
            }
            "--ride-right" => {
                if let Some(value) = args.next() {
                    overrides.ride_right = Some(value);
                }
            }
            other => eprintln!("ignoring unknown argument: {other}"),
        }
    }

    if help {
        attach_console();
        console_print(
            "RideBridge\n\n\
             USAGE:\n\
             \x20 ridebridge                     start the application\n\
             \x20 ridebridge --list              scan and list nearby BLE devices\n\
             \x20 ridebridge --trainer <id>      connect to this trainer on start\n\
             \x20 ridebridge --ride <id>         connect to the left Ride half on start\n\
             \x20 ridebridge --ride-right <id>   connect to the right Ride half on start\n\n\
             Both Ride halves are connected automatically and their input is merged.",
        );
        return;
    }

    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            console_print(&format!("could not start the async runtime: {error}"));
            return;
        }
    };

    if list {
        attach_console();
        if let Err(error) = runtime.block_on(shifter_core::ble::print_scan()) {
            console_print(&format!("scan failed: {error}"));
        }
        return;
    }

    let config = Config::load();
    let session = session::spawn(runtime.handle(), config, overrides);
    let session_for_events = session.clone();
    let state = AppState {
        session,
        runtime: Arc::new(runtime),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            send_command,
            get_config_path
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let session = session_for_events;
            let runtime = app.state::<AppState>().runtime.clone();
            runtime.spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_millis(100));
                let mut last_revision = u64::MAX;
                loop {
                    interval.tick().await;
                    let snapshot = session.snapshot();
                    if snapshot.revision != last_revision {
                        last_revision = snapshot.revision;
                        let _ = handle.emit("snapshot", &snapshot);
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running RideBridge");
}

#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

fn console_print(message: &str) {
    #[cfg(windows)]
    {
        use std::io::Write;
        if let Ok(mut console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
            let _ = writeln!(console, "{message}");
            return;
        }
    }
    println!("{message}");
}
