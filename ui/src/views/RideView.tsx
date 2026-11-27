import type { ReactNode } from "react";
import { Activity, ArrowDown, ArrowLeftRight, ArrowUp, Gauge, Mountain, Zap } from "lucide-react";
import { Badge, Button, Card, Meter, Segmented } from "../components/ui";
import type { Config, LinkStatus, ShiftStyle, Snapshot, UiCommand } from "../lib/types";
import { cn, shiftStyleLabel, statusDot } from "../lib/utils";

const STYLE_OPTIONS: { value: ShiftStyle; label: string }[] = [
  { value: "sequential", label: "Sequential" },
  { value: "shimanoA", label: "Shimano A" },
  { value: "shimanoB", label: "Shimano B" },
  { value: "sram", label: "SRAM" },
];

export default function RideView({
  snapshot,
  send,
  update,
  openDevices,
}: {
  snapshot: Snapshot;
  send: (command: UiCommand) => void;
  update: (patch: Partial<Config>) => void;
  openDevices: () => void;
}) {
  const allLinked =
    snapshot.trainerStatus === "connected" &&
    snapshot.rides[0].status === "connected" &&
    snapshot.rides[1].status === "connected";

  const hasCassette = !snapshot.isVirtualGear && snapshot.rearGear != null;
  const hasMultiRing = hasCassette && (snapshot.frontCount ?? 0) > 1;
  const singleRingCassette = hasCassette && !hasMultiRing;
  const ringsAsc = [...snapshot.rings].sort((a, b) => a - b);
  const cogsDesc = [...snapshot.cogs].sort((a, b) => b - a);
  const maxCog = cogsDesc[0] ?? 1;

  return (
    <div className="space-y-4">
      <Card className="px-4 py-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-3 text-xs">
            <button
              onClick={openDevices}
              className="flex items-center gap-2 rounded-lg px-1.5 py-1 hover:bg-white/[0.04]"
            >
              <span className={cn("h-2 w-2 rounded-full", statusDot(snapshot.trainerStatus))} />
              <span className="font-medium text-slate-200">
                {snapshot.trainerName ?? "Trainer"}
              </span>
              {snapshot.trainerProtocol ? (
                <Badge tone={snapshot.trainerProtocol === "zwift" ? "lime" : "cyan"}>
                  {snapshot.trainerProtocol === "zwift" ? "Zwift" : "FTMS"}
                </Badge>
              ) : null}
            </button>

            <ArrowLeftRight className="h-3.5 w-3.5 text-slate-600" />

            <button
              onClick={openDevices}
              className="flex items-center gap-3 rounded-lg px-1.5 py-1 hover:bg-white/[0.04]"
            >
              <HalfStatus label="Ride L" status={snapshot.rides[0].status} />
              <HalfStatus label="Ride R" status={snapshot.rides[1].status} />
            </button>
          </div>

          {!allLinked ? (
            <div className="flex items-center gap-2">
              <Button size="sm" variant="primary" onClick={() => send({ type: "autoConnect" })}>
                Auto-connect
              </Button>
              <Button size="sm" onClick={openDevices}>
                Devices
              </Button>
            </div>
          ) : (
            <span className="text-[11px] text-slate-500">
              {snapshot.trainerControl || "Bridge active"}
            </span>
          )}
        </div>

        {snapshot.trainerError ? (
          <p className="mt-2 rounded-lg border border-rose-400/20 bg-rose-400/5 px-3 py-1.5 text-[11px] text-rose-200">
            {snapshot.trainerError}
          </p>
        ) : null}
      </Card>

      <Card className="relative overflow-hidden">
        <div className="pointer-events-none absolute -right-24 -top-24 h-64 w-64 rounded-full bg-lime-300/10 blur-3xl" />

        <div className="flex flex-wrap items-start justify-between gap-6">
          <div>
            <div className="flex items-center gap-2">
              <span className="text-[11px] font-semibold uppercase tracking-[0.18em] text-slate-400">
                {hasMultiRing
                  ? "Front × Rear"
                  : singleRingCassette
                    ? `1×${snapshot.rearCount} Cassette`
                    : "Virtual gear"}
              </span>
              <Badge tone="lime">{shiftStyleLabel[snapshot.shiftStyle]}</Badge>
            </div>

            {hasMultiRing ? (
              <>
                <div className="mt-3 flex items-end gap-3">
                  <span className="tabular text-[76px] font-semibold leading-[0.85] text-[#c8f135]">
                    {snapshot.frontGear}-{snapshot.rearGear}
                  </span>
                  <span className="mb-2 text-xs text-slate-500">
                    Front {snapshot.frontGear}/{snapshot.frontCount} · Rear {snapshot.rearGear}/
                    {snapshot.rearCount}
                  </span>
                </div>
                <div className="mt-3 flex flex-wrap items-center gap-2 text-sm text-slate-400">
                  <span className="font-medium text-slate-200">{snapshot.gearLabel}</span>
                  <span>·</span>
                  <span>ratio {snapshot.ratio.toFixed(2)}</span>
                  {snapshot.gearFront ? <Badge>Front (L) {snapshot.gearFront}</Badge> : null}
                  {snapshot.gearCog ? <Badge>Rear (R) {snapshot.gearCog}</Badge> : null}
                </div>
              </>
            ) : singleRingCassette ? (
              <>
                <div className="mt-3 flex items-end gap-3">
                  <span className="tabular text-[76px] font-semibold leading-[0.85] text-[#c8f135]">
                    {String(snapshot.rearGear).padStart(2, "0")}
                  </span>
                  <span className="mb-2 text-lg text-slate-500">/ {snapshot.rearCount}</span>
                </div>
                <div className="mt-3 flex flex-wrap items-center gap-2 text-sm text-slate-400">
                  <span className="font-medium text-slate-200">{snapshot.gearLabel}</span>
                  <span>·</span>
                  <span>ratio {snapshot.ratio.toFixed(2)}</span>
                  {snapshot.gearFront ? <Badge>Front {snapshot.gearFront}</Badge> : null}
                  {snapshot.gearCog ? <Badge>Rear {snapshot.gearCog}</Badge> : null}
                </div>
              </>
            ) : (
              <>
                <div className="mt-3 flex items-end gap-3">
                  <span className="tabular text-[76px] font-semibold leading-[0.85] text-[#c8f135]">
                    {String(snapshot.gearIndex + 1).padStart(2, "0")}
                  </span>
                  <span className="mb-2 text-lg text-slate-500">/ {snapshot.gearCount}</span>
                </div>
                <div className="mt-3 flex flex-wrap items-center gap-2 text-sm text-slate-400">
                  <span className="font-medium text-slate-200">{snapshot.gearLabel}</span>
                  <span>·</span>
                  <span>ratio {snapshot.ratio.toFixed(2)}</span>
                </div>
              </>
            )}
          </div>

          {hasMultiRing && snapshot.shiftStyle !== "sequential" ? (
            <div className="flex flex-wrap items-center gap-3">
              <div className="rounded-2xl border border-[#223047] bg-black/20 p-2.5">
                <div className="mb-1.5 text-center text-[10px] font-semibold uppercase tracking-[0.14em] text-slate-500">
                  Front (Left)
                </div>
                <div className="flex items-center gap-1.5">
                  <button
                    aria-label="Front easier"
                    onClick={() => send({ type: "shiftFront", delta: -1 })}
                    className="flex h-11 w-11 items-center justify-center rounded-xl border border-[#2a3546] bg-[#151c26] text-base font-semibold text-slate-200 transition-colors hover:border-lime-300/40 hover:bg-[#1a2330]"
                  >
                    −
                  </button>
                  <button
                    aria-label="Front harder"
                    onClick={() => send({ type: "shiftFront", delta: 1 })}
                    className="flex h-11 w-11 items-center justify-center rounded-xl border border-lime-300/30 bg-lime-300/10 text-base font-semibold text-lime-200 transition-colors hover:bg-lime-300/20"
                  >
                    +
                  </button>
                </div>
              </div>
              <div className="rounded-2xl border border-[#223047] bg-black/20 p-2.5">
                <div className="mb-1.5 text-center text-[10px] font-semibold uppercase tracking-[0.14em] text-slate-500">
                  Rear (Right)
                </div>
                <div className="flex items-center gap-1.5">
                  <button
                    aria-label="Rear easier"
                    onClick={() => send({ type: "shiftRear", delta: -1 })}
                    className="flex h-11 w-11 items-center justify-center rounded-xl border border-[#2a3546] bg-[#151c26] text-base font-semibold text-slate-200 transition-colors hover:border-lime-300/40 hover:bg-[#1a2330]"
                  >
                    −
                  </button>
                  <button
                    aria-label="Rear harder"
                    onClick={() => send({ type: "shiftRear", delta: 1 })}
                    className="flex h-11 w-11 items-center justify-center rounded-xl border border-lime-300/30 bg-lime-300/10 text-base font-semibold text-lime-200 transition-colors hover:bg-lime-300/20"
                  >
                    +
                  </button>
                </div>
              </div>
            </div>
          ) : (
            <div className="flex items-center gap-2.5">
              <button
                aria-label="Easier gear"
                onClick={() =>
                  send(singleRingCassette ? { type: "shiftRear", delta: -1 } : { type: "shift", delta: -1 })
                }
                className="group flex h-16 w-20 flex-col items-center justify-center gap-1 rounded-2xl border border-[#2a3546] bg-[#151c26] text-slate-200 transition-colors hover:border-lime-300/40 hover:bg-[#1a2330]"
              >
                <ArrowDown className="h-4 w-4 text-slate-400 group-hover:text-lime-200" />
                <span className="text-xs font-medium">Easier</span>
              </button>
              <button
                aria-label="Harder gear"
                onClick={() =>
                  send(singleRingCassette ? { type: "shiftRear", delta: 1 } : { type: "shift", delta: 1 })
                }
                className="group flex h-16 w-20 flex-col items-center justify-center gap-1 rounded-2xl border border-lime-300/30 bg-lime-300/10 text-slate-100 transition-colors hover:bg-lime-300/20"
              >
                <ArrowUp className="h-4 w-4 text-lime-200" />
                <span className="text-xs font-medium">Harder</span>
              </button>
            </div>
          )}
        </div>

        {hasCassette ? (
          <div className="mt-5 flex flex-wrap items-center justify-between gap-4 rounded-2xl border border-[#223047] bg-black/20 px-4 py-3">
            <div className="flex items-center gap-2">
              <span className="text-[10px] font-semibold uppercase tracking-[0.14em] text-slate-500">
                Crank (L)
              </span>
              <div className="flex items-center gap-1.5">
                {ringsAsc.map((teeth, idx) => {
                  const active = idx + 1 === snapshot.frontGear;
                  return (
                    <span
                      key={`${idx}-${teeth}`}
                      className={`rounded-lg border px-2 py-1 font-mono text-xs ${
                        active
                          ? "border-[#c8f135]/60 bg-[#c8f135]/15 font-semibold text-[#c8f135]"
                          : "border-[#223047] bg-[#0d131b] text-slate-500"
                      }`}
                    >
                      {teeth}T
                    </span>
                  );
                })}
              </div>
            </div>

            <div className="flex items-end gap-2">
              <span className="mb-1 text-[10px] font-semibold uppercase tracking-[0.14em] text-slate-500">
                Cassette (R)
              </span>
              <div className="flex items-end gap-1">
                {cogsDesc.map((teeth, idx) => {
                  const active = idx + 1 === snapshot.rearGear;
                  const height = Math.max(10, Math.round((teeth / maxCog) * 28));
                  return (
                    <div key={`${idx}-${teeth}`} className="flex flex-col items-center gap-1">
                      <div
                        className={`w-2 rounded-sm transition-colors ${
                          active ? "bg-[#c8f135]" : "bg-[#263346]"
                        }`}
                        style={{ height }}
                        title={`${teeth}T`}
                      />
                      <span
                        className={`font-mono text-[9px] ${
                          active ? "font-semibold text-[#c8f135]" : "text-slate-600"
                        }`}
                      >
                        {teeth}
                      </span>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        ) : null}

        <div className="mt-5 flex flex-wrap items-center justify-between gap-3 border-t border-[#1e2937] pt-4">
          <select
            aria-label="Gear range"
            value={snapshot.gearRange}
            onChange={(event) => update({ shiftRange: event.target.value })}
            className="h-9 min-w-[230px] rounded-xl border border-[#2a3546] bg-[#0d131b] px-3 text-xs text-slate-200 outline-none"
          >
            {snapshot.presets.map((preset) => (
              <option key={preset} value={preset}>
                {preset}
              </option>
            ))}
          </select>

          <Segmented
            value={snapshot.shiftStyle}
            options={STYLE_OPTIONS}
            onChange={(value) => update({ shiftStyle: value })}
          />
        </div>
      </Card>

      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Metric icon={<Zap />} label="Power" value={snapshot.powerW} unit="W" />
        <Metric icon={<Activity />} label="Cadence" value={snapshot.cadenceRpm} unit="rpm" />
        <Metric
          icon={<Gauge />}
          label="Speed"
          value={(snapshot.speedMps * 3.6).toFixed(1)}
          unit="km/h"
        />
        <Card className="p-4">
          <div className="flex items-center justify-between text-[11px] uppercase tracking-[0.16em] text-slate-500">
            <span className="flex items-center gap-1.5">
              <Mountain className="h-3.5 w-3.5" /> Brake
            </span>
            <span>{snapshot.config.brakeAnalog ? "Analog" : "Digital"}</span>
          </div>
          <div className="mt-2 flex items-baseline justify-between gap-2">
            <span className="tabular text-3xl font-semibold text-white">
              {Math.round(snapshot.brakePressure * 100)}%
            </span>
            <span className="text-xs text-slate-500">{snapshot.brakeGrade.toFixed(1)}% grade</span>
          </div>
          <div className="mt-2.5">
            <Meter value={snapshot.brakePressure} tone="rose" height="h-1.5" />
          </div>
          <div className="mt-2 flex justify-between font-mono text-[10px] text-slate-500">
            <span>ZL {snapshot.levers[0]}</span>
            <span>ZR {snapshot.levers[1]}</span>
          </div>
        </Card>
      </div>
    </div>
  );
}

function HalfStatus({ label, status }: { label: string; status: LinkStatus }) {
  return (
    <span className="inline-flex items-center gap-1.5">
      <span className={cn("h-2 w-2 rounded-full", statusDot(status))} />
      <span className="text-slate-300">{label}</span>
    </span>
  );
}

function Metric({
  icon,
  label,
  value,
  unit,
}: {
  icon: ReactNode;
  label: string;
  value: number | string;
  unit: string;
}) {
  return (
    <Card className="p-4">
      <div className="flex items-center gap-2 text-[11px] uppercase tracking-[0.16em] text-slate-500">
        <span className="[&>svg]:h-3.5 [&>svg]:w-3.5">{icon}</span>
        {label}
      </div>
      <div className="mt-2 flex items-baseline gap-1.5">
        <span className="tabular text-3xl font-semibold text-white">{value}</span>
        <span className="text-xs text-slate-500">{unit}</span>
      </div>
    </Card>
  );
}
