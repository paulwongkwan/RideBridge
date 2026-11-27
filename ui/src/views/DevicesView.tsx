import { Bluetooth, Check, Link2, Plug, Radio, RefreshCw, Unplug, Wifi } from "lucide-react";
import { Badge, Button, Card, SectionTitle } from "../components/ui";
import type { RideButton, RideSide, Snapshot, UiCommand } from "../lib/types";
import { buttonLabel, statusDot, statusLabel, truncatePacket } from "../lib/utils";

export default function DevicesView({
  snapshot,
  send,
}: {
  snapshot: Snapshot;
  send: (command: UiCommand) => void;
}) {
  const caps = snapshot.trainerCaps;
  const trainerConnected = snapshot.trainerStatus === "connected";
  const savedTrainerId = snapshot.config.trainerId;
  const pressedAll = new Set(snapshot.pressedButtons);

  return (
    <div className="space-y-4">
      <Card>
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <div className="flex items-center gap-2">
              <span className={`h-2 w-2 rounded-full ${statusDot(snapshot.trainerStatus)}`} />
              <h2 className="text-base font-semibold text-white">
                {snapshot.trainerName ?? "Smart trainer"}
              </h2>
              {snapshot.trainerProtocol ? (
                <Badge tone={snapshot.trainerProtocol === "zwift" ? "lime" : "cyan"}>
                  {snapshot.trainerProtocol === "zwift" ? "Zwift native" : "FTMS"}
                </Badge>
              ) : null}
              <Badge tone={trainerConnected ? "lime" : "neutral"}>
                {statusLabel(snapshot.trainerStatus)}
              </Badge>
            </div>
            <p className="mt-1 text-xs text-slate-400">
              {snapshot.trainerControl || "Scan below to connect a Zwift or FTMS trainer."}
            </p>
          </div>

          {trainerConnected ? (
            <Button size="sm" variant="danger" onClick={() => send({ type: "disconnectTrainer" })}>
              <Unplug className="h-3.5 w-3.5" /> Disconnect
            </Button>
          ) : savedTrainerId ? (
            <Button
              size="sm"
              variant="primary"
              onClick={() => send({ type: "connectTrainer", id: savedTrainerId })}
            >
              <Link2 className="h-3.5 w-3.5" /> Connect
            </Button>
          ) : null}
        </div>

        {snapshot.trainerError ? (
          <p className="mt-3 rounded-lg border border-rose-400/20 bg-rose-400/5 px-3 py-2 text-[11px] text-rose-200">
            {snapshot.trainerError}
          </p>
        ) : null}

        {caps.zwift || caps.ftms ? (
          <div className="mt-3 flex flex-wrap gap-1.5">
            {caps.zwift ? <Cap label="Native ratio" /> : null}
            {caps.ftms ? <Cap label="FTMS" /> : null}
            {caps.controlPoint ? <Cap label="Control point" /> : null}
            {caps.resistance ? <Cap label="Resistance" /> : null}
            {caps.simulation ? <Cap label="Simulation" /> : null}
          </div>
        ) : null}
      </Card>

      <div className="grid gap-4 md:grid-cols-2">
        <RideHalfCard snapshot={snapshot} side="left" pressed={pressedAll} send={send} />
        <RideHalfCard snapshot={snapshot} side="right" pressed={pressedAll} send={send} />
      </div>

      <Card>
        <SectionTitle
          title="Nearby devices"
          hint="Wake the trainer and both Ride halves, then scan."
          right={
            <Button size="sm" onClick={() => send({ type: "scan" })} disabled={snapshot.scanning}>
              {snapshot.scanning ? (
                <RefreshCw className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Bluetooth className="h-3.5 w-3.5" />
              )}
              {snapshot.scanning ? "Scanning…" : "Scan"}
            </Button>
          }
        />

        {snapshot.devices.filter((device) => device.half || device.trainer).length === 0 ? (
          <p className="rounded-xl border border-dashed border-[#263346] px-4 py-6 text-center text-xs text-slate-500">
            No trainer or Ride halves found yet. Wake them and press Scan.
          </p>
        ) : (
          <div className="space-y-2">
            {snapshot.devices
              .filter((device) => device.half || device.trainer)
              .slice(0, 16)
              .map((device) => (
                <div
                  key={device.id}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#223047] bg-black/20 px-3 py-2"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-2 text-sm text-slate-200">
                      {device.trainer ? (
                        <Radio className="h-3.5 w-3.5 text-cyan-300" />
                      ) : (
                        <Wifi className="h-3.5 w-3.5 text-lime-300" />
                      )}
                      <span className="truncate">{device.name || "Unnamed device"}</span>
                      {device.connected ? <Badge tone="amber">held</Badge> : null}
                    </div>
                    <div className="mt-0.5 flex items-center gap-2 text-[11px] text-slate-500">
                      <span className="font-mono">{device.id.slice(-8)}</span>
                      <span>{device.rssi ? `${device.rssi} dBm` : "—"}</span>
                      <span>
                        {device.half
                          ? `Ride ${device.half === "left" ? "L" : "R"}`
                          : device.trainer
                            ? `Trainer${device.zwift ? " · Zwift" : ""}${device.ftms ? " · FTMS" : ""}`
                            : "Other"}
                      </span>
                    </div>
                  </div>

                  <div className="flex shrink-0 items-center gap-1.5">
                    {device.trainer ? (
                      <Button
                        size="sm"
                        variant="primary"
                        onClick={() => send({ type: "connectTrainer", id: device.id })}
                      >
                        <Plug className="h-3.5 w-3.5" /> Trainer
                      </Button>
                    ) : null}
                    <Button
                      size="sm"
                      onClick={() => send({ type: "connectRide", side: "left", id: device.id })}
                    >
                      Ride L
                    </Button>
                    <Button
                      size="sm"
                      onClick={() => send({ type: "connectRide", side: "right", id: device.id })}
                    >
                      Ride R
                    </Button>
                  </div>
                </div>
              ))}
          </div>
        )}
      </Card>
    </div>
  );
}

function RideHalfCard({
  snapshot,
  side,
  pressed,
  send,
}: {
  snapshot: Snapshot;
  side: RideSide;
  pressed: Set<RideButton>;
  send: (command: UiCommand) => void;
}) {
  const ride = snapshot.rides[side === "left" ? 0 : 1];
  const savedId = side === "left" ? snapshot.config.rideLeftId : snapshot.config.rideRightId;
  const left = side === "left";
  const buttons: RideButton[] = left
    ? ["up", "left", "right", "down", "shiftUpL", "shiftDownL", "powerUpL", "onOffL"]
    : ["shiftUpR", "shiftDownR", "powerUpR", "a", "b", "y", "z", "onOffR"];
  const leverIndex = left ? 0 : 1;
  const leverValue = snapshot.levers[leverIndex];

  return (
    <Card>
      <div className="flex items-start justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <span className={`h-2 w-2 rounded-full ${statusDot(ride.status)}`} />
            <span className="text-sm font-medium text-white">
              {left ? "Ride left" : "Ride right"}
            </span>
            <Badge tone={ride.status === "connected" ? "lime" : "neutral"}>
              {statusLabel(ride.status)}
            </Badge>
          </div>
          <div className="mt-1 font-mono text-[11px] text-slate-500">
            {ride.name ?? "Zwift Ride"} · {truncatePacket(ride.lastPacket, 28)}
          </div>
        </div>

        {ride.status === "connected" ? (
          <Button size="sm" variant="danger" onClick={() => send({ type: "disconnectRide", side })}>
            <Unplug className="h-3.5 w-3.5" /> Disconnect
          </Button>
        ) : (
          <Button
            size="sm"
            variant="primary"
            disabled={!savedId}
            onClick={() => savedId && send({ type: "connectRide", side, id: savedId })}
          >
            <Link2 className="h-3.5 w-3.5" /> Connect
          </Button>
        )}
      </div>

      {ride.error ? (
        <p className="mt-3 rounded-lg border border-rose-400/20 bg-rose-400/5 px-3 py-2 text-[11px] text-rose-200">
          {ride.error}
        </p>
      ) : null}

      <div className="mt-4 grid grid-cols-4 gap-1.5">
        {buttons.map((button) => {
          const active = pressed.has(button);
          return (
            <div
              key={button}
              className={`flex h-9 items-center justify-center rounded-lg border text-[11px] font-medium transition-colors ${
                active
                  ? "border-lime-300/70 bg-lime-300/20 text-lime-100"
                  : "border-[#263346] bg-[#111720] text-slate-500"
              }`}
            >
              {buttonLabel[button]}
            </div>
          );
        })}
      </div>

      <div className="mt-3 flex items-center gap-3">
        <span className="w-10 text-[10px] uppercase tracking-wider text-slate-500">
          {left ? "ZL" : "ZR"} {leverValue}
        </span>
        <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-[#232e3f]">
          <div
            className={`h-full rounded-full ${leverValue < 0 ? "bg-cyan-300" : "bg-[#c8f135]"}`}
            style={{ width: `${Math.min(100, Math.abs(leverValue))}%` }}
          />
        </div>
      </div>
    </Card>
  );
}

function Cap({ label }: { label: string }) {
  return (
    <span className="inline-flex items-center gap-1 rounded-full border border-lime-300/20 bg-lime-300/5 px-2.5 py-0.5 text-[10px] text-lime-200">
      <Check className="h-2.5 w-2.5" />
      {label}
    </span>
  );
}
