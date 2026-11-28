<p align="center">
  <img src="docs/images/banner.png" alt="RideBridge — Bluetooth LE Virtual Shifting & Braking Bridge" width="100%" />
</p>

# RideBridge

A lightweight Windows desktop Bluetooth LE bridge between **Zwift Ride** handlebar controllers and smart bike trainers. RideBridge lets you use virtual shifting, front/rear 2× gearing, braking, and telemetry directly with your trainer — with **no Zwift game client required**.

The core BLE, protocol, drivetrain, and session logic lives in a UI-independent Rust crate (`shifter-core`), wrapped by a **Tauri 2 + React + TypeScript** desktop interface and a small CLI for scanning and device overrides.

---

## Table of contents

- [Screenshots](#screenshots)
- [Features](#features)
- [Requirements & compatibility](#requirements--compatibility)
- [Installation & quick start](#installation--quick-start)
- [Interface & controls](#interface--controls)
- [Gearing & shift styles](#gearing--shift-styles)
- [Zwift Ride protocol & button map](#zwift-ride-protocol--button-map)
- [Trainer protocols & braking](#trainer-protocols--braking)
- [CLI & configuration](#cli--configuration)
- [Architecture](#architecture)
- [Building from source & testing](#building-from-source--testing)
- [Troubleshooting](#troubleshooting)
- [Protocol credits & disclaimer](#protocol-credits--disclaimer)

---

## Screenshots

### Ride — Live drivetrain, telemetry & braking
![RideBridge Ride View](docs/images/ride.png)

### Devices — Trainer, Ride L/R live button pads & BLE scanner
![RideBridge Devices View](docs/images/devices.png)

### Setup — Drivetrain, braking, trainer protocol & button map
![RideBridge Setup View](docs/images/setup.png)

---

## Features

- **Automatic dual-half Zwift Ride pairing.** Left (`0x094A:08`) and right (`0x094A:07`) controller halves connect independently, merge button bitmasks and brake levers before edge detection, and automatically resume scanning if a half drops. Saved device IDs win; replacement halves match by advertised side.
- **Hardware-verified `0xFC82` button decoding.** Contiguous 16-bit mask (`0x0001..=0x8000`) covering the D-pad, `A`/`B`/`Y`/`Z`, both pairs of shift paddles, `LB`/`RB` power-up buttons, and left/right power buttons.
- **Four authentic shift styles:**
  - **Sequential** (1×24 virtual cassette, or ratio-sorted 2× combinations)
  - **Shimano A** (left = front chainrings, right = rear cassette; top = harder, bottom = easier)
  - **Shimano B** (top and bottom inverted on both sides)
  - **SRAM** (left = rear easier, right = rear harder, both sides within 45 ms = toggle chainring)
- **2× Front × Rear & virtual drivetrains.** Displays separate `Front - Rear` gear numbers (e.g., `2-6`, `48T × 17T`) with crank/cassette visual indicators and independent Front (Left) / Rear (Right) shift controls, plus `Mixed Terrain 1x24`, `Flat`, `All-Arounder`, `Climbing`, and `Custom` chainring/cassette teeth.
- **Native Zwift & FTMS trainer support.** Automatically prefers Zwift's native `19ca` virtual-shifting service (`KICKR CORE` firmware 1.3.17+, `Zwift Hub`, `JetBlack Victory`) and falls back to standard Bluetooth **FTMS** (`0x1826`) target resistance or simulation grade on other smart trainers.
- **Hysteretic braking & polarity learning.** Squeezing either `ZL` or `ZR` lever (ignoring steering direction) engages braking at `35%` and releases at `20%`, raising simulated grade (`0–25%`). Supports digital or analog braking and one-click polarity learning.
- **Compact 3-view UI + Console drawer.** Focused `Ride`, `Devices`, and `Setup` views with a slide-over BLE packet and log `Console`.

---

## Requirements & compatibility

- **OS:** Windows 10 / 11 (x64) with Bluetooth Low Energy and Microsoft Edge WebView2 (bootstrapped automatically by the installer if needed).
- **Controllers:** Zwift Ride left (`0x094A:08`) and/or right (`0x094A:07`) handlebar controllers (`0xFC82` or legacy `19ca` service).
- **Trainers:**
  - **Native Zwift virtual shifting:** trainers advertising `00000001-19ca-4651-86e5-fa29dcdd09d1` (e.g. Wahoo KICKR CORE with firmware 1.3.17+, Zwift Hub, JetBlack Victory).
  - **Generic FTMS:** any smart trainer advertising Fitness Machine Service `0x1826` with a writable Control Point (`0x2AD9`). Trainers without a control point connect in telemetry-only mode.

> **Important:** Bluetooth LE peripherals can only be held by one Windows application at a time. Close **Zwift** and **Zwift Companion** (or unpair the trainer/controllers from them) before connecting in RideBridge.

---

## Installation & quick start

### From GitHub Releases

Download the latest Windows x64 build from [GitHub Releases](https://github.com/paulwongkwan/RideBridge/releases):

- `RideBridge_0.1.1_x64-setup.exe` — NSIS installer (recommended)
- `RideBridge_0.1.1_x64_en-US.msi` — Windows MSI installer
- `ridebridge.exe` — standalone portable executable

### First ride

1. **Wake your hardware:** spin the trainer cranks and press a shift button on both Zwift Ride halves.
2. **Launch RideBridge:** it loads saved device IDs (if any) and automatically scans for missing Ride halves when **Auto** is enabled in the top bar.
3. **Pair if needed:** open **Devices**, click **Scan**, and assign **Trainer**, **Ride L**, and **Ride R**.
4. **Pick your drivetrain & style:** on **Ride**, choose your **Gear range** (e.g. `All-Arounder 48/35 10-33`) and **Shift style** (`Sequential`, `Shimano A`, `Shimano B`, or `SRAM`).

---

## Interface & controls

- **Top bar:** switches between **Ride**, **Devices**, and **Setup**; displays live connection dots (`Trainer`, `L`, `R`), **Auto** controller auto-connect toggle, and the **Console** diagnostics toggle.
- **Ride:** live bridge status bar, large `Front-Rear` (or `1×24`) gear readout, visual crank + cassette indicator, Front (L) / Rear (R) shift buttons, range & shift-style selectors, and live **Power (W)**, **Cadence (rpm)**, **Speed (km/h)**, and **Brake (%)** cards.
- **Devices:** trainer connection & capabilities, Ride Left / Ride Right cards with live merged button pads and `ZL` / `ZR` lever meters, plus nearby BLE scanner.
- **Setup:** drivetrain trim (`60–160%`), repeat-while-held toggle, custom chainrings & cassette, brake strength/analog/polarity learning, rider & bike weights, trainer protocol (`Auto` / `Native Zwift` / `FTMS` + FTMS calibration/resistance test when applicable), and non-shifter button remapping.
- **Console:** slide-over diagnostics drawer showing trainer capabilities, raw & decoded per-half controller bitmasks, merged input, last raw BLE packets, and session log.

### Keyboard shortcuts

| Keys | Action |
| --- | --- |
| `←` / `→` | Shift easier / harder (shifts **rear cassette** in 2× Shimano/SRAM modes) |
| `Shift + ←` / `Shift + →` | Shift **front chainring** easier / harder (2× Shimano/SRAM modes) |
| `Esc` | Close the Console drawer |

---

## Gearing & shift styles

### Gear ranges

| Preset | Layout | Ratios / Teeth |
| --- | --- | --- |
| `Road · Shimano 12s Compact 50/34 11-34` | 2×12 | Rings `50, 34` · Cassette `11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30, 34` |
| `Road · Shimano 12s Race 52/36 11-30` | 2×12 | Rings `52, 36` · Cassette `11, 12, 13, 14, 15, 16, 17, 19, 21, 24, 27, 30` |
| `Road · SRAM AXS 12s 46/33 10-36` | 2×12 | Rings `46, 33` · Cassette `10, 11, 12, 13, 15, 17, 19, 21, 24, 28, 32, 36` |
| `Gravel · Shimano GRX 2x12 48/31 11-36` | 2×12 | Rings `48, 31` · Cassette `11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 32, 36` |
| `MTB · Shimano XT 1x12 32T 10-51` | 1×12 | Ring `32` · Cassette `10, 12, 14, 16, 18, 21, 24, 28, 33, 39, 45, 51` |
| `MTB · SRAM Eagle 1x12 32T 10-52` | 1×12 | Ring `32` · Cassette `10, 12, 14, 16, 18, 21, 24, 28, 32, 36, 42, 52` |
| `Mixed Terrain 1x24` | 1×24 virtual | `0.750` – `2.800` (Zwift default) |
| `Flat 53/39 10-28` | 2×11 | Rings `53, 39` · Cassette `10, 11, 12, 13, 14, 15, 17, 19, 21, 24, 28` |
| `All-Arounder 48/35 10-33` | 2×12 | Rings `48, 35` · Cassette `10, 11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 33` |
| `Climbing 43/30 10-36` | 2×13 | Rings `43, 30` · Cassette `10, 11, 12, 13, 14, 15, 17, 19, 21, 24, 28, 33, 36` |
| `Custom` | Custom | User-defined chainrings (largest first) & cassette (smallest first), `1–99T` |

### Shift styles

| Style | Left paddles (`LS1` top / `LS2` bottom) | Right paddles (`RS1` top / `RS2` bottom) |
| --- | --- | --- |
| **Sequential** | `LS1 / LS2`: Easier gear (ratio-sorted) | `RS1 / RS2`: Harder gear (ratio-sorted) |
| **Shimano A** | `LS1`: Chainring harder · `LS2`: Chainring easier | `RS1`: Cassette harder · `RS2`: Cassette easier |
| **Shimano B** | `LS1`: Chainring easier · `LS2`: Chainring harder | `RS1`: Cassette easier · `RS2`: Cassette harder |
| **SRAM** | `LS1 / LS2`: Cassette easier | `RS1 / RS2`: Cassette harder · **Both sides ≤ 45 ms**: Toggle chainring |

One gear change per physical button press by default (optional hold-to-repeat with 250 ms delay / 120 ms interval can be enabled in **Setup**). A 120 ms per-command guard deduplicates tunneled presses arriving from both Ride halves.

---

## Zwift Ride protocol & button map

The Ride controllers advertise Zwift's company ID (`0x094A`, payload byte `0x08` = Left, `0x07` = Right) and emit `0x23` (`RideKeyPadStatus`) notifications containing an active-low 32-bit varint button bitmap (bit `0` = pressed, bit `1` = released) plus zigzag-encoded analog lever values (`-100..=100`).

| Button | Mask | Default action | Remappable |
| --- | --- | --- | --- |
| D-pad Left / Up / Right / Down | `0x0001` `0x0002` `0x0004` `0x0008` | Navigate Left / Up / Right / Down | Yes |
| `A` / `B` / `Y` / `Z` | `0x0010` / `0x0020` / `0x0040` / `0x0080` | Select / Back / None / None | Yes |
| `LS1` / `LS2` (Left shift up / down) | `0x0100` / `0x0200` | Governed by Shift Style | No |
| `LB` / Power Left (`On/Off L`) | `0x0400` / `0x0800` | None | Yes |
| `RS1` / `RS2` (Right shift up / down) | `0x1000` / `0x2000` | Governed by Shift Style | No |
| `RB` / Power Right (`On/Off R`) | `0x4000` / `0x8000` | None | Yes |

- `BTN_KNOWN = 0xFFFF`.
- Left and right controller inputs are merged (`OR` for buttons, maximum absolute deflection per lever) before edge detection.
- Non-shifter buttons can be remapped in **Setup** to: `Shift easier`, `Shift harder`, `Toggle chainring`, `Next/Previous gear range`, `Trim down/up`, `Learn brake polarity`, `Toggle diagnostics`, `Open settings`, `Select`, `Back`, or `Navigate up/down/left/right`.

---

## Trainer protocols & braking

### Native Zwift (`19ca`)

Used automatically when the trainer exposes `00000001-19ca-4651-86e5-fa29dcdd09d1`:

| Message | Purpose |
| --- | --- |
| `RideOn\x01\x02` | Handshake on connect |
| `0x04` `PhysicalParam` (field 5) | Sends `ratio × 10000`, `bike_kg × 100`, `rider_kg × 100` |
| `0x04` `SimulationParam` (field 4) | Sends wind (`0`), brake incline (`grade × 100`), `CWa` (`5100`), `Crr` (`400`) |
| `0x00 0x08 0x88 0x04` | Info request `520` (reads trainer-reported ratio from `0x3C` response) |
| `0x03` notification | Parses power (W), cadence (rpm), speed (m/s × 100) |

### Standard FTMS (`0x1826`)

- Subscribes to **Indoor Bike Data** (`0x2AD2`) and **Control Point** (`0x2AD9`), reads **Feature** (`0x2ACC`), **Inclination Range** (`0x2AD5`), and **Resistance Range** (`0x2AD6`).
- Queues **Request Control** (`0x00`) ahead of target writes and tracks `0x80` control acknowledgements.
- Maps the current drivetrain ratio and brake pressure into the trainer's resistance range:

  `resistance % = base + span × (ratio − easiest) / (hardest − easiest) + 25 × brake_pressure`

  If target resistance (`0x04`) is unsupported, falls back to simulation grade (`0x11`).

### Braking

- Default polarity: `ZL` positive (`invert_left = false`), `ZR` negative (`invert_right = true`); steering deflections in the opposite sign are ignored.
- Hysteresis: engages at `35%` lever travel, releases at `20%`.
- Digital (`0%` or `100%`) by default, or continuous when **Analog brake pressure** is enabled.
- Grade curve: `pressure ^ 1.4 × brake_strength_pct` (clamped `0–25%`).

---

## CLI & configuration

```bash
ridebridge                     # Start desktop app
ridebridge --list              # Scan 6s and print nearby BLE devices, RSSI, Ride side, services
ridebridge --trainer <id>      # Override/save trainer BLE id or name on launch
ridebridge --ride <id>         # Override/save left Ride half id or name
ridebridge --ride-right <id>   # Override/save right Ride half id or name
ridebridge --help              # Print CLI help
```

Settings are stored as camelCase JSON (with snake_case deserialization aliases for older configs) at:

```text
%APPDATA%\RideBridge\config.json
```

If `%APPDATA%\ZwiftVirtualShifter\config.json` exists from an earlier build, it is loaded automatically on startup.

---

## Architecture

```text
RideBridge/
├── crates/shifter-core/   # UI-independent Rust core
│   └── src/
│       ├── ble/           # btleplug discovery, Ride auto-connect, Zwift & FTMS links
│       ├── protocol/      # Wire varint/zigzag helpers, Ride 0x23, Trainer 19ca, FTMS 1826
│       ├── gear.rs        # Ranges, 2x & ratio-sorted Drivetrain, FTMS resistance mapping
│       ├── brake.rs       # Lever polarity, hysteresis, progressive grade curve
│       ├── ride_input.rs  # Half merging, ButtonTracker edges, ShiftGuard, 45 ms SRAM chord
│       ├── config.rs      # Persisted JSON config + legacy migration
│       └── session.rs     # Tokio actor owning links, auto-connect watcher, and Snapshot
├── src-tauri/             # Tauri 2 desktop shell, IPC commands, snapshot emitter, CLI
└── ui/                    # React 19 + TypeScript + Tailwind v4 + Vite frontend
    └── src/
        ├── App.tsx        # Top bar, 3-tab shell, keyboard & controller UI actions
        └── views/         # RideView, DevicesView, SetupView, Diagnostics drawer
```

---

## Building from source & testing

### Prerequisites

- **Rust** 1.88+ (workspace uses Rust edition 2024)
- **Node.js** 20+ and **Bun** 1.2+
- Windows 10/11 SDK + WebView2 runtime

### Commands

```bash
bun install                  # Install frontend & Tauri CLI dependencies
cargo test --workspace       # Run all unit tests (protocol, gearing, input, brake, BLE, session)
bun run build                # TypeScript type-check (tsc --noEmit) + Vite production build
cargo check -p ridebridge    # Verify Tauri Rust crate compiles cleanly
bun tauri dev                # Run app in dev mode with Vite hot reload
bun tauri build              # Build release binary + NSIS & MSI installers under target/release/
```

On Windows PowerShell, if `cargo` or `bun` are not in the default system `PATH`:

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;<path-to-bun>;$env:Path"
.\node_modules\.bin\tauri.exe build
```

---

## Troubleshooting

- **"Windows refused access" / connection fails:** Close Zwift and Zwift Companion (or unpair the trainer/controllers in them) so Windows releases the BLE connection.
- **"Zwift virtual-shifting service not found":** Update your KICKR CORE firmware to `1.3.17+`, or switch **Trainer protocol** to **FTMS** in **Setup**.
- **Only one Ride half connects:** Wake the sleeping half by pressing one of its buttons. With **Auto** enabled in the header, RideBridge polls every ~1.2 s and connects the missing half with exponential backoff (`2s, 4s, 8s, 16s, 30s`).
- **Brake engages on steering instead of braking:** Squeeze either brake lever and click **Learn from squeeze** in **Setup** (or toggle **Invert left / Invert right**).
- **Double shifting:** Check the **Console** drawer for per-half masks and raw packets. Both halves merge before edge detection, and a 120 ms guard suppresses duplicate tunneled events.

---

## Protocol credits & disclaimer

Protocol reverse-engineering notes build upon community documentation by Makinolo, `csanz91/kickr_esp32`, and live BLE packet captures on Zwift Ride (`0xFC82`) hardware. These BLE protocols are unofficial and undocumented by the manufacturers; future firmware updates may alter packet formats or service behavior.
