import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";
import type { ButtonAction, LinkStatus, RideButton, ShiftStyle } from "./types";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

export function statusLabel(status: LinkStatus): string {
  if (status === "connected") return "Connected";
  if (status === "connecting") return "Connecting";
  return "Not connected";
}

export function statusColor(status: LinkStatus): string {
  if (status === "connected") return "text-lime-300";
  if (status === "connecting") return "text-amber-300";
  return "text-slate-500";
}

export function statusDot(status: LinkStatus): string {
  if (status === "connected") return "bg-lime-300 shadow-[0_0_8px_rgba(200,241,53,0.65)]";
  if (status === "connecting") return "bg-amber-300 animate-pulse";
  return "bg-slate-600";
}

export const buttonLabel: Record<RideButton, string> = {
  left: "←",
  up: "↑",
  right: "→",
  down: "↓",
  a: "A",
  b: "B",
  y: "Y",
  z: "Z",
  shiftUpL: "LS1",
  shiftDownL: "LS2",
  powerUpL: "LB",
  onOffL: "Power L",
  shiftUpR: "RS1",
  shiftDownR: "RS2",
  powerUpR: "RB",
  onOffR: "Power R",
};

export const buttonName: Record<RideButton, string> = {
  left: "D-pad left",
  up: "D-pad up",
  right: "D-pad right",
  down: "D-pad down",
  a: "A button",
  b: "B button",
  y: "Y button",
  z: "Z button",
  shiftUpL: "Left shift up",
  shiftDownL: "Left shift down",
  powerUpL: "Left drop / LB",
  onOffL: "Left power",
  shiftUpR: "Right shift up",
  shiftDownR: "Right shift down",
  powerUpR: "Right drop / RB",
  onOffR: "Right power",
};

export const actionLabel: Record<ButtonAction, string> = {
  none: "No action",
  shiftEasier: "Shift easier",
  shiftHarder: "Shift harder",
  frontToggle: "Toggle chainring",
  rangeNext: "Next gear range",
  rangePrev: "Previous gear range",
  trimDown: "Trim down",
  trimUp: "Trim up",
  learnBrake: "Learn brake polarity",
  toggleDiagnostics: "Toggle diagnostics",
  openSettings: "Open settings",
  select: "Select",
  back: "Back",
  navigateUp: "Navigate up",
  navigateDown: "Navigate down",
  navigateLeft: "Navigate left",
  navigateRight: "Navigate right",
};

export const shiftStyleLabel: Record<ShiftStyle, string> = {
  sequential: "Sequential",
  shimanoA: "Shimano A",
  shimanoB: "Shimano B",
  sram: "SRAM",
};

export function hex(value: number, width = 4): string {
  return value.toString(16).padStart(width, "0");
}

export function truncatePacket(packet: string, max = 90): string {
  if (!packet) return "—";
  return packet.length <= max ? packet : `…${packet.slice(-max)}`;
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function parseTeeth(text: string): number[] {
  return text
    .split(/[,\s;/]+/)
    .map((part) => Number.parseInt(part, 10))
    .filter((value) => Number.isFinite(value) && value >= 1 && value <= 99);
}

export function teethText(teeth: number[]): string {
  return teeth.join(", ");
}
