import { useCallback, useEffect, useRef, useState } from "react";
import { motion } from "framer-motion";
import { AlertTriangle, Bluetooth, Terminal } from "lucide-react";
import { toast } from "sonner";
import { getConfigPath, getSnapshot, sendCommand, subscribeSnapshots } from "./lib/api";
import type { Config, LinkStatus, Snapshot, UiCommand } from "./lib/types";
import { cn, statusDot, statusLabel } from "./lib/utils";
import { Button, Segmented } from "./components/ui";
import RideView from "./views/RideView";
import DevicesView from "./views/DevicesView";
import SetupView from "./views/SetupView";
import Diagnostics from "./views/Diagnostics";

type Tab = "ride" | "devices" | "setup";

const TABS: { value: Tab; label: string }[] = [
  { value: "ride", label: "Ride" },
  { value: "devices", label: "Devices" },
  { value: "setup", label: "Setup" },
];

export default function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [draft, setDraft] = useState<Config | null>(null);
  const [tab, setTab] = useState<Tab>("ride");
  const [diagnostics, setDiagnostics] = useState(false);
  const [configPath, setConfigPath] = useState("");

  const draftRef = useRef<Config | null>(null);
  const pendingRef = useRef<Config | null>(null);
  const saveTimer = useRef<number | undefined>(undefined);
  const configRevRef = useRef(-1);
  const actionSeqRef = useRef(0);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    getSnapshot()
      .then((next) => active && setSnapshot(next))
      .catch((error) => toast.error(`Could not read app state: ${error}`));

    subscribeSnapshots((next) => {
      if (active) setSnapshot(next);
    })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      })
      .catch((error) => toast.error(`Live updates unavailable: ${error}`));

    const poll = window.setInterval(() => {
      getSnapshot()
        .then((next) => active && setSnapshot(next))
        .catch(() => undefined);
    }, 1500);

    getConfigPath()
      .then((path) => active && setConfigPath(path))
      .catch(() => undefined);

    return () => {
      active = false;
      unlisten?.();
      window.clearInterval(poll);
    };
  }, []);

  useEffect(() => {
    if (!snapshot) return;
    if (!draftRef.current || snapshot.configRev !== configRevRef.current) {
      configRevRef.current = snapshot.configRev;
      draftRef.current = snapshot.config;
      setDraft(snapshot.config);
    }
  }, [snapshot?.configRev]);

  useEffect(() => {
    return () => {
      if (saveTimer.current) window.clearTimeout(saveTimer.current);
    };
  }, []);

  const send = useCallback((command: UiCommand) => {
    sendCommand(command).catch((error) => toast.error(String(error)));
  }, []);

  const update = useCallback((patch: Partial<Config>) => {
    setDraft((previous) => {
      if (!previous) return previous;
      const next = { ...previous, ...patch };
      draftRef.current = next;
      pendingRef.current = next;
      return next;
    });

    if (saveTimer.current) window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      const config = pendingRef.current;
      if (!config) return;
      pendingRef.current = null;
      sendCommand({ type: "updateConfig", config }).catch((error) =>
        toast.error(`Could not save settings: ${error}`),
      );
    }, 220);
  }, []);

  useEffect(() => {
    if (!snapshot || snapshot.uiActionSeq === actionSeqRef.current) return;
    actionSeqRef.current = snapshot.uiActionSeq;
    switch (snapshot.uiAction) {
      case "toggleDiagnostics":
        setDiagnostics((value) => !value);
        break;
      case "openSettings":
        setTab("setup");
        break;
      case "select": {
        const active = document.activeElement;
        if (active instanceof HTMLElement && active !== document.body) active.click();
        break;
      }
      case "back":
        if (diagnostics) {
          setDiagnostics(false);
        } else {
          setTab("ride");
        }
        break;
      case "navigateLeft":
      case "navigateUp": {
        const index = TABS.findIndex((entry) => entry.value === tab);
        setTab(TABS[(index - 1 + TABS.length) % TABS.length].value);
        break;
      }
      case "navigateRight":
      case "navigateDown": {
        const index = TABS.findIndex((entry) => entry.value === tab);
        setTab(TABS[(index + 1) % TABS.length].value);
        break;
      }
      default:
        break;
    }
  }, [snapshot?.uiActionSeq, diagnostics, tab]);

  const singleRingCassette = Boolean(
    snapshot && !snapshot.isVirtualGear && (snapshot.frontCount ?? 0) === 1,
  );
  const splitKeyboard = Boolean(
    snapshot &&
      !snapshot.isVirtualGear &&
      (snapshot.frontCount ?? 0) > 1 &&
      snapshot.shiftStyle !== "sequential",
  );

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.closest('[role="slider"]'))
      ) {
        return;
      }
      if (event.key === "ArrowLeft") {
        event.preventDefault();
        if (splitKeyboard) {
          send(
            event.shiftKey
              ? { type: "shiftFront", delta: -1 }
              : { type: "shiftRear", delta: -1 },
          );
        } else if (singleRingCassette) {
          send({ type: "shiftRear", delta: -1 });
        } else {
          send({ type: "shift", delta: -1 });
        }
      } else if (event.key === "ArrowRight") {
        event.preventDefault();
        if (splitKeyboard) {
          send(
            event.shiftKey
              ? { type: "shiftFront", delta: 1 }
              : { type: "shiftRear", delta: 1 },
          );
        } else if (singleRingCassette) {
          send({ type: "shiftRear", delta: 1 });
        } else {
          send({ type: "shift", delta: 1 });
        }
      } else if (event.key === "Escape") {
        setDiagnostics(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [send, splitKeyboard, singleRingCassette]);

  if (!snapshot || !draft) {
    return (
      <div className="flex h-screen flex-col items-center justify-center gap-4 text-slate-400">
        <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-[#c8f135] text-base font-extrabold tracking-tight text-[#0a0e13]">
          RB
        </div>
        <div className="flex items-center gap-2 text-sm">
          <span className="h-2 w-2 animate-pulse rounded-full bg-[#c8f135]" />
          Starting session…
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-screen flex-col overflow-hidden">
      <header className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-[#1a2431] bg-[#0b1017]/80 px-4">
        <div className="flex items-center gap-2.5">
          <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-[#c8f135] text-xs font-extrabold tracking-tight text-[#0a0e13] shadow-[0_0_20px_rgba(200,241,53,0.2)]">
            RB
          </div>
          <span className="hidden text-sm font-semibold tracking-tight text-slate-200 sm:inline">
            RideBridge
          </span>
        </div>

        <Segmented value={tab} options={TABS} onChange={setTab} />

        <div className="flex items-center gap-2">
          <button
            onClick={() => setTab("devices")}
            title="View trainer and Ride connections"
            className="flex h-8 items-center gap-2.5 rounded-full border border-[#223047] bg-[#101722] px-3 text-xs text-slate-300 transition-colors hover:border-[#34465f]"
          >
            <StatusDotItem label="Trainer" status={snapshot.trainerStatus} />
            <span className="h-3 w-px bg-[#223047]" />
            <StatusDotItem label="L" status={snapshot.rides[0].status} />
            <StatusDotItem label="R" status={snapshot.rides[1].status} />
          </button>

          <Button
            size="sm"
            variant={snapshot.config.autoConnectRides ? "primary" : "secondary"}
            onClick={() =>
              send({
                type: "setAutoConnect",
                enabled: !snapshot.config.autoConnectRides,
              })
            }
            title="Keep scanning and connect missing Ride halves automatically"
          >
            <Bluetooth className="h-3.5 w-3.5" />
            <span className="hidden md:inline">Auto</span>
          </Button>

          <Button
            size="sm"
            variant={diagnostics ? "primary" : "secondary"}
            onClick={() => setDiagnostics((value) => !value)}
            title="Toggle console diagnostics"
            aria-label="Console"
          >
            <Terminal className="h-3.5 w-3.5" />
          </Button>
        </div>
      </header>

      <main className="flex-1 overflow-y-auto px-4 py-5">
        <div className="mx-auto max-w-[960px]">
          {snapshot.adapterError ? (
            <div className="mb-4 flex items-start gap-2 rounded-xl border border-amber-300/20 bg-amber-300/5 px-4 py-3 text-xs text-amber-200">
              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
              <span>{snapshot.adapterError}</span>
            </div>
          ) : null}

          <motion.div
            key={tab}
            initial={{ opacity: 0, y: 4 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.14, ease: "easeOut" }}
          >
            {tab === "ride" ? (
              <RideView
                snapshot={snapshot}
                send={send}
                update={update}
                openDevices={() => setTab("devices")}
              />
            ) : null}
            {tab === "devices" ? <DevicesView snapshot={snapshot} send={send} /> : null}
            {tab === "setup" ? (
              <SetupView
                snapshot={snapshot}
                send={send}
                update={update}
                configPath={configPath}
                openDiagnostics={() => setDiagnostics(true)}
              />
            ) : null}
          </motion.div>
        </div>
      </main>

      <Diagnostics open={diagnostics} snapshot={snapshot} onClose={() => setDiagnostics(false)} />
    </div>
  );
}

function StatusDotItem({ label, status }: { label: string; status: LinkStatus }) {
  return (
    <span className="inline-flex items-center gap-1.5" title={`${label}: ${statusLabel(status)}`}>
      <span className={cn("h-2 w-2 rounded-full", statusDot(status))} />
      <span className="text-[11px] font-medium text-slate-300">{label}</span>
    </span>
  );
}
