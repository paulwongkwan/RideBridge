export type LinkStatus = "disconnected" | "connecting" | "connected";
export type RideSide = "left" | "right";
export type TrainerProtocol = "zwift" | "ftms";

export type RideButton =
  | "left"
  | "up"
  | "right"
  | "down"
  | "a"
  | "b"
  | "y"
  | "z"
  | "shiftUpL"
  | "shiftDownL"
  | "powerUpL"
  | "onOffL"
  | "shiftUpR"
  | "shiftDownR"
  | "powerUpR"
  | "onOffR";

export type ShiftStyle = "sequential" | "shimanoA" | "shimanoB" | "sram";
export type TrainerMode = "auto" | "nativeZwift" | "ftms";

export type ButtonAction =
  | "none"
  | "shiftEasier"
  | "shiftHarder"
  | "frontToggle"
  | "rangeNext"
  | "rangePrev"
  | "trimDown"
  | "trimUp"
  | "learnBrake"
  | "toggleDiagnostics"
  | "openSettings"
  | "select"
  | "back"
  | "navigateUp"
  | "navigateDown"
  | "navigateLeft"
  | "navigateRight";

export interface ButtonBinding {
  button: RideButton;
  action: ButtonAction;
}

export interface Config {
  trainerId: string | null;
  trainerName: string | null;
  rideLeftId: string | null;
  rideLeftName: string | null;
  rideRightId: string | null;
  rideRightName: string | null;
  shiftRange: string;
  customRings: number[];
  customCogs: number[];
  riderKg: number;
  bikeKg: number;
  brakeStrengthPct: number;
  invertLeft: boolean;
  invertRight: boolean;
  trim: number;
  shiftStyle: ShiftStyle;
  autoConnectRides: boolean;
  shiftRepeat: boolean;
  brakeAnalog: boolean;
  trainerMode: TrainerMode;
  ftmsBasePct: number;
  ftmsSpanPct: number;
  buttonMap: ButtonBinding[];
}

export interface ScanEntry {
  id: string;
  name: string;
  rssi: number | null;
  manufacturer: string;
  services: string[];
  connected: boolean;
  half: RideSide | null;
  trainer: boolean;
  zwift: boolean;
  ftms: boolean;
}

export interface RideSnapshot {
  status: LinkStatus;
  name: string | null;
  error: string | null;
  buttons: number;
  rawMap: number;
  pressed: RideButton[];
  levers: [number, number, number, number];
  lastPacket: string;
}

export interface TrainerCaps {
  zwift: boolean;
  ftms: boolean;
  controlPoint: boolean;
  resistance: boolean;
  simulation: boolean;
  resistanceRange: [number, number, number] | null;
  inclinationRange: [number, number, number] | null;
}

export interface Snapshot {
  revision: number;
  config: Config;
  configRev: number;
  presets: string[];
  adapterError: string | null;
  scanning: boolean;
  devices: ScanEntry[];
  trainerStatus: LinkStatus;
  trainerName: string | null;
  trainerError: string | null;
  trainerProtocol: TrainerProtocol | null;
  trainerCaps: TrainerCaps;
  trainerControl: string;
  resistanceLevel: number | null;
  rides: [RideSnapshot, RideSnapshot];
  powerW: number;
  cadenceRpm: number;
  speedMps: number;
  gearIndex: number;
  gearCount: number;
  gearLabel: string;
  gearFront: string | null;
  gearCog: string | null;
  gearRange: string;
  isVirtualGear: boolean;
  frontGear: number | null;
  frontCount: number | null;
  rearGear: number | null;
  rearCount: number | null;
  rings: number[];
  cogs: number[];
  ratio: number;
  sentRatio: number;
  trim: number;
  shiftStyle: ShiftStyle;
  trainerReportedRatio: number | null;
  brakePressure: number;
  brakeGrade: number;
  levers: [number, number, number, number];
  pressedMask: number;
  pressedButtons: RideButton[];
  lastTrainerPacket: string;
  uiAction: ButtonAction | null;
  uiActionSeq: number;
  log: string[];
}

export type UiCommand =
  | { type: "scan" }
  | { type: "autoConnect" }
  | { type: "connectTrainer"; id: string }
  | { type: "connectRide"; side: RideSide; id: string }
  | { type: "disconnectTrainer" }
  | { type: "disconnectRide"; side: RideSide }
  | { type: "shift"; delta: number }
  | { type: "shiftFront"; delta: number }
  | { type: "shiftRear"; delta: number }
  | { type: "selectRange"; name: string }
  | { type: "setCustom"; rings: number[]; cogs: number[] }
  | { type: "updateConfig"; config: Config }
  | { type: "setAutoConnect"; enabled: boolean }
  | { type: "learnBrake" }
  | { type: "requestGearInfo" }
  | { type: "testResistance"; raw: number };
