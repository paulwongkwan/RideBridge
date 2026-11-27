import { useState } from "react";
import { ArrowRight, Terminal } from "lucide-react";
import { Button, Card, SectionTitle, Segmented, Slider, Toggle } from "../components/ui";
import type {
  ButtonAction,
  Config,
  RideButton,
  ShiftStyle,
  Snapshot,
  TrainerMode,
  UiCommand,
} from "../lib/types";
import { actionLabel, buttonLabel, buttonName, parseTeeth, teethText } from "../lib/utils";

const STYLE_ROWS: Record<ShiftStyle, [string, string][]> = {
  sequential: [
    ["LS1 / LS2", "Easier gear"],
    ["RS1 / RS2", "Harder gear"],
  ],
  shimanoA: [
    ["LS1", "Chainring harder"],
    ["LS2", "Chainring easier"],
    ["RS1", "Cassette harder"],
    ["RS2", "Cassette easier"],
  ],
  shimanoB: [
    ["LS1", "Chainring easier"],
    ["LS2", "Chainring harder"],
    ["RS1", "Cassette easier"],
    ["RS2", "Cassette harder"],
  ],
  sram: [
    ["LS1 / LS2", "Cassette easier"],
    ["RS1 / RS2", "Cassette harder"],
    ["Both sides", "Toggle chainring"],
  ],
};

const ACTION_OPTIONS: ButtonAction[] = [
  "none",
  "shiftEasier",
  "shiftHarder",
  "frontToggle",
  "rangeNext",
  "rangePrev",
  "trimDown",
  "trimUp",
  "learnBrake",
  "toggleDiagnostics",
  "openSettings",
  "select",
  "back",
  "navigateUp",
  "navigateDown",
  "navigateLeft",
  "navigateRight",
];

const MAPPABLE: RideButton[] = [
  "a",
  "b",
  "y",
  "z",
  "up",
  "down",
  "left",
  "right",
  "powerUpL",
  "powerUpR",
  "onOffL",
  "onOffR",
];

export default function SetupView({
  snapshot,
  send,
  update,
  configPath,
  openDiagnostics,
}: {
  snapshot: Snapshot;
  send: (command: UiCommand) => void;
  update: (patch: Partial<Config>) => void;
  configPath: string;
  openDiagnostics: () => void;
}) {
  const [rings, setRings] = useState(teethText(snapshot.config.customRings));
  const [cogs, setCogs] = useState(teethText(snapshot.config.customCogs));
  const [testRaw, setTestRaw] = useState(60);

  const caps = snapshot.trainerCaps;
  const connected = snapshot.trainerStatus === "connected";
  const showFtmsControls =
    snapshot.trainerProtocol === "ftms" || snapshot.config.trainerMode === "ftms";
  const minRes = caps.resistanceRange?.[0] ?? 0;
  const maxRes = caps.resistanceRange?.[1] ?? 200;

  const setAction = (button: RideButton, action: ButtonAction) => {
    const exists = snapshot.config.buttonMap.some((binding) => binding.button === button);
    const buttonMap = exists
      ? snapshot.config.buttonMap.map((binding) =>
          binding.button === button ? { ...binding, action } : binding,
        )
      : [...snapshot.config.buttonMap, { button, action }];
    update({ buttonMap });
  };

  return (
    <div className="space-y-4">
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <SectionTitle title="Drivetrain & shifting" hint="One gear per press by default." />
          <div className="space-y-1.5 rounded-xl border border-[#223047] bg-black/20 p-3">
            {STYLE_ROWS[snapshot.shiftStyle].map(([button, action]) => (
              <div key={button} className="flex items-center justify-between text-xs">
                <span className="font-mono text-slate-300">{button}</span>
                <span className="flex items-center gap-1.5 text-slate-400">
                  <ArrowRight className="h-3 w-3" /> {action}
                </span>
              </div>
            ))}
          </div>

          <div className="mt-4 space-y-4">
            <Slider
              label="Resistance trim"
              value={snapshot.trim}
              min={0.6}
              max={1.6}
              step={0.01}
              format={(value) => `${Math.round(value * 100)}%`}
              onChange={(value) => update({ trim: value })}
            />
            <Toggle
              label="Repeat while held"
              checked={snapshot.config.shiftRepeat}
              onChange={(checked) => update({ shiftRepeat: checked })}
              description="Off by default. On repeats after 250 ms, then every 120 ms."
            />
          </div>

          <div className="mt-4 border-t border-[#1e2937] pt-4">
            <div className="mb-2 text-xs font-medium text-slate-300">Custom drivetrain</div>
            <div className="grid gap-2.5 sm:grid-cols-2">
              <label className="space-y-1">
                <span className="text-[11px] text-slate-500">Chainrings</span>
                <input
                  value={rings}
                  onChange={(event) => setRings(event.target.value)}
                  placeholder="50, 34"
                  className="h-9 w-full rounded-lg border border-[#2a3546] bg-[#0d131b] px-2.5 font-mono text-xs text-slate-200 outline-none"
                />
              </label>
              <label className="space-y-1">
                <span className="text-[11px] text-slate-500">Cassette</span>
                <input
                  value={cogs}
                  onChange={(event) => setCogs(event.target.value)}
                  placeholder="11, 12, 13, 14, 15, 17, 19, 21, 24, 27, 30"
                  className="h-9 w-full rounded-lg border border-[#2a3546] bg-[#0d131b] px-2.5 font-mono text-xs text-slate-200 outline-none"
                />
              </label>
            </div>
            <div className="mt-2.5 flex justify-end">
              <Button
                size="sm"
                onClick={() => {
                  const ringValues = parseTeeth(rings);
                  const cogValues = parseTeeth(cogs);
                  if (!ringValues.length || !cogValues.length) return;
                  send({ type: "setCustom", rings: ringValues, cogs: cogValues });
                }}
              >
                Apply custom gears
              </Button>
            </div>
          </div>
        </Card>

        <Card>
          <SectionTitle title="Braking & rider" hint="Levers brake by raising simulated grade." />
          <div className="space-y-4">
            <Slider
              label="Brake strength"
              value={snapshot.config.brakeStrengthPct}
              min={0}
              max={25}
              step={0.5}
              format={(value) => `${value.toFixed(1)}% grade`}
              onChange={(value) => update({ brakeStrengthPct: value })}
            />
            <Toggle
              label="Analog brake pressure"
              checked={snapshot.config.brakeAnalog}
              onChange={(checked) => update({ brakeAnalog: checked })}
              description="Off matches Zwift's on/off braking. On follows lever travel."
            />
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap gap-3">
                <Toggle
                  label="Invert left"
                  checked={snapshot.config.invertLeft}
                  onChange={(checked) => update({ invertLeft: checked })}
                />
                <Toggle
                  label="Invert right"
                  checked={snapshot.config.invertRight}
                  onChange={(checked) => update({ invertRight: checked })}
                />
              </div>
              <Button size="sm" onClick={() => send({ type: "learnBrake" })}>
                Learn from squeeze
              </Button>
            </div>
            <div className="grid gap-4 border-t border-[#1e2937] pt-4 sm:grid-cols-2">
              <Slider
                label="Rider weight"
                value={snapshot.config.riderKg}
                min={40}
                max={140}
                step={0.5}
                format={(value) => `${value.toFixed(1)} kg`}
                onChange={(value) => update({ riderKg: value })}
              />
              <Slider
                label="Bike weight"
                value={snapshot.config.bikeKg}
                min={4}
                max={25}
                step={0.5}
                format={(value) => `${value.toFixed(1)} kg`}
                onChange={(value) => update({ bikeKg: value })}
              />
            </div>
          </div>
        </Card>
      </div>

      <Card>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-[13px] font-semibold uppercase tracking-[0.16em] text-slate-400">
              Trainer protocol
            </h2>
            <p className="mt-1 text-xs text-slate-500">
              Auto prefers Native Zwift (`19ca`) and falls back to FTMS (`1826`). Applies on next
              connect.
            </p>
          </div>
          <Segmented
            value={snapshot.config.trainerMode}
            options={[
              { value: "auto", label: "Auto" },
              { value: "nativeZwift", label: "Native Zwift" },
              { value: "ftms", label: "FTMS" },
            ]}
            onChange={(value) => update({ trainerMode: value as TrainerMode })}
          />
        </div>

        {showFtmsControls ? (
          <div className="mt-4 grid gap-4 border-t border-[#1e2937] pt-4 md:grid-cols-3">
            <Slider
              label="FTMS base resistance"
              value={snapshot.config.ftmsBasePct}
              min={0}
              max={100}
              step={1}
              format={(value) => `${value}%`}
              onChange={(value) => update({ ftmsBasePct: value })}
            />
            <Slider
              label="FTMS resistance span"
              value={snapshot.config.ftmsSpanPct}
              min={0}
              max={100}
              step={1}
              format={(value) => `${value}%`}
              onChange={(value) => update({ ftmsSpanPct: value })}
            />
            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <span className="text-sm text-slate-300">Test resistance</span>
                <Button
                  size="sm"
                  disabled={!connected || snapshot.trainerProtocol !== "ftms" || !caps.resistance}
                  onClick={() => send({ type: "testResistance", raw: testRaw })}
                >
                  Send {testRaw}
                </Button>
              </div>
              <Slider
                label="Raw target"
                value={testRaw}
                min={minRes}
                max={Math.max(minRes + 1, maxRes)}
                step={1}
                onChange={setTestRaw}
              />
            </div>
          </div>
        ) : (
          <p className="mt-3 text-[11px] text-slate-500">
            Native Zwift sends exact gear ratios directly and needs no FTMS resistance calibration.
          </p>
        )}
      </Card>

      <Card>
        <SectionTitle
          title="Button map"
          hint="Non-shifter buttons. Shift paddles always follow the selected shift style."
        />
        <div className="grid gap-2 md:grid-cols-2">
          {MAPPABLE.map((button) => {
            const current =
              snapshot.config.buttonMap.find((binding) => binding.button === button)?.action ??
              "none";
            return (
              <div
                key={button}
                className="flex items-center justify-between gap-3 rounded-xl border border-[#223047] bg-black/20 px-3 py-2"
              >
                <span className="flex items-center gap-2.5 text-xs">
                  <span className="flex h-7 min-w-7 items-center justify-center rounded-md border border-[#2a3546] bg-[#151c26] px-1.5 font-mono text-[11px] text-slate-200">
                    {buttonLabel[button]}
                  </span>
                  <span className="text-slate-300">{buttonName[button]}</span>
                </span>
                <select
                  value={current}
                  onChange={(event) => setAction(button, event.target.value as ButtonAction)}
                  className="h-8 max-w-[180px] flex-1 rounded-lg border border-[#2a3546] bg-[#0d131b] px-2 text-xs text-slate-200 outline-none"
                >
                  {ACTION_OPTIONS.map((action) => (
                    <option key={action} value={action}>
                      {actionLabel[action]}
                    </option>
                  ))}
                </select>
              </div>
            );
          })}
        </div>
      </Card>

      <Card className="px-4 py-3">
        <div className="flex flex-wrap items-center justify-between gap-3 text-xs text-slate-400">
          <div className="min-w-0">
            <span className="text-slate-500">← / → shift · Shift+←/→ front · Esc console</span>
            {configPath ? (
              <div className="mt-0.5 truncate font-mono text-[10px] text-slate-600">
                {configPath}
              </div>
            ) : null}
          </div>
          <div className="flex items-center gap-2">
            {snapshot.trainerProtocol === "zwift" ? (
              <Button size="sm" onClick={() => send({ type: "requestGearInfo" })}>
                Request gear info
              </Button>
            ) : null}
            <Button size="sm" onClick={openDiagnostics}>
              <Terminal className="h-3.5 w-3.5" /> Open Console
            </Button>
          </div>
        </div>
      </Card>
    </div>
  );
}
