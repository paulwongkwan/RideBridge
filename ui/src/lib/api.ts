import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Config, Snapshot, UiCommand } from "./types";

export function getSnapshot(): Promise<Snapshot> {
  return invoke<Snapshot>("get_snapshot");
}

export function sendCommand(command: UiCommand): Promise<void> {
  return invoke<void>("send_command", { command });
}

export function subscribeSnapshots(onSnapshot: (snapshot: Snapshot) => void): Promise<UnlistenFn> {
  return listen<Snapshot>("snapshot", (event) => onSnapshot(event.payload));
}

export function getConfigPath(): Promise<string> {
  return invoke<string>("get_config_path");
}

export async function updateConfig(config: Config): Promise<void> {
  await sendCommand({ type: "updateConfig", config });
}
