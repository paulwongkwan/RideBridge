import { useEffect, useRef } from "react";
import { X } from "lucide-react";
import { Badge } from "../components/ui";
import type { Snapshot } from "../lib/types";
import { hex, statusLabel, truncatePacket } from "../lib/utils";

export default function Diagnostics({
  open,
  snapshot,
  onClose,
}: {
  open: boolean;
  snapshot: Snapshot;
  onClose: () => void;
}) {
  const logRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (logRef.current) {
      logRef.current.scrollTop = logRef.current.scrollHeight;
    }
  }, [snapshot.log.length, open]);

  if (!open) return null;

  return (
    <>
      <div className="fixed inset-0 z-30 bg-black/40 backdrop-blur-[2px]" onClick={onClose} />
      <aside className="fixed inset-y-0 right-0 z-40 flex w-[min(480px,92vw)] flex-col border-l border-[#223047] bg-[#0c1119] shadow-2xl">
        <div className="flex items-center justify-between border-b border-[#1e2937] px-5 py-4">
          <div>
            <h2 className="text-sm font-semibold text-white">Diagnostics</h2>
            <p className="text-[11px] text-slate-500">Live BLE state and packet log</p>
          </div>
          <button
            onClick={onClose}
            className="rounded-lg p-1.5 text-slate-500 hover:bg-white/5 hover:text-slate-200"
            aria-label="Close diagnostics"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-4 overflow-y-auto px-5 py-4 text-xs">
          <section className="rounded-xl border border-[#223047] bg-black/20 p-3">
            <div className="mb-2 flex items-center justify-between">
              <span className="text-[10px] uppercase tracking-[0.18em] text-slate-500">Trainer</span>
              <Badge tone={snapshot.trainerStatus === "connected" ? "lime" : "neutral"}>
                {statusLabel(snapshot.trainerStatus)}
              </Badge>
            </div>
            <Row label="Name" value={snapshot.trainerName ?? "—"} />
            <Row
              label="Protocol"
              value={snapshot.trainerProtocol ? snapshot.trainerProtocol.toUpperCase() : "—"}
            />
            <Row label="Control" value={snapshot.trainerControl || "—"} />
            <Row label="Resistance" value={snapshot.resistanceLevel?.toString() ?? "—"} />
            <Row label="Caps" value={capsText(snapshot)} />
            <div className="mt-2 break-all font-mono text-[10px] text-slate-500">
              rx {truncatePacket(snapshot.lastTrainerPacket, 140)}
            </div>
          </section>

          {snapshot.rides.map((ride, index) => (
            <section
              key={index}
              className="rounded-xl border border-[#223047] bg-black/20 p-3"
            >
              <div className="mb-2 flex items-center justify-between">
                <span className="text-[10px] uppercase tracking-[0.18em] text-slate-500">
                  Ride {index === 0 ? "left" : "right"}
                </span>
                <Badge tone={ride.status === "connected" ? "lime" : "neutral"}>
                  {statusLabel(ride.status)}
                </Badge>
              </div>
              <Row label="Name" value={ride.name ?? "—"} />
              <Row label="Mask" value={`0x${hex(ride.buttons)}`} mono />
              <Row label="Raw map" value={`0x${hex(ride.rawMap, 8)}`} mono />
              <Row label="Pressed" value={ride.pressed.join(", ") || "—"} mono />
              <Row label="Levers" value={ride.levers.join(" / ")} mono />
              <div className="mt-2 break-all font-mono text-[10px] text-slate-500">
                rx {truncatePacket(ride.lastPacket, 140)}
              </div>
            </section>
          ))}

          <section className="rounded-xl border border-[#223047] bg-black/20 p-3">
            <div className="mb-2 text-[10px] uppercase tracking-[0.18em] text-slate-500">
              Merged input
            </div>
            <Row label="Mask" value={`0x${hex(snapshot.pressedMask)}`} mono />
            <Row label="Buttons" value={snapshot.pressedButtons.join(", ") || "—"} mono />
            <Row label="Levers" value={snapshot.levers.join(" / ")} mono />
            <Row label="Brake" value={`${Math.round(snapshot.brakePressure * 100)}%`} />
            <Row label="Gear" value={`${snapshot.gearLabel} · ${snapshot.sentRatio}`} />
            <Row label="Style" value={snapshot.shiftStyle} />
            <Row label="Action" value={snapshot.uiAction ?? "—"} />
          </section>

          <section>
            <div className="mb-2 text-[10px] uppercase tracking-[0.18em] text-slate-500">
              Log ({snapshot.log.length})
            </div>
            <div
              ref={logRef}
              className="max-h-[320px] space-y-1 overflow-y-auto rounded-xl border border-[#1e2937] bg-black/40 p-3 font-mono text-[10px] leading-relaxed text-slate-400"
            >
              {snapshot.log.length === 0 ? (
                <div className="text-slate-600">No messages yet.</div>
              ) : (
                snapshot.log.map((line, index) => (
                  <div key={`${index}-${line}`} className="break-words">
                    {line}
                  </div>
                ))
              )}
            </div>
          </section>
        </div>
      </aside>
    </>
  );
}

function Row({
  label,
  value,
  mono,
}: {
  label: string;
  value: string;
  mono?: boolean;
}) {
  return (
    <div className="flex items-start justify-between gap-3 py-0.5">
      <span className="text-slate-500">{label}</span>
      <span className={`max-w-[70%] break-words text-right text-slate-300 ${mono ? "font-mono text-[10px]" : ""}`}>
        {value}
      </span>
    </div>
  );
}

function capsText(snapshot: Snapshot): string {
  const caps = snapshot.trainerCaps;
  const parts = [
    caps.zwift && "zwift",
    caps.ftms && "ftms",
    caps.controlPoint && "control",
    caps.resistance && "resistance",
    caps.simulation && "simulation",
  ].filter(Boolean);
  return parts.length ? parts.join(", ") : "—";
}
