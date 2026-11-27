import * as React from "react";
import * as DialogPrimitive from "@radix-ui/react-dialog";
import * as SliderPrimitive from "@radix-ui/react-slider";
import * as SwitchPrimitive from "@radix-ui/react-switch";
import { X } from "lucide-react";
import { cn, statusDot, statusLabel } from "../lib/utils";
import type { LinkStatus } from "../lib/types";

export function Card({
  className,
  children,
  ...props
}: React.HTMLAttributes<HTMLDivElement>) {
  return (
    <div className={cn("card p-5", className)} {...props}>
      {children}
    </div>
  );
}

export function SectionTitle({
  title,
  hint,
  right,
}: {
  title: string;
  hint?: string;
  right?: React.ReactNode;
}) {
  return (
    <div className="mb-4 flex items-start justify-between gap-4">
      <div>
        <h2 className="text-[13px] font-semibold uppercase tracking-[0.16em] text-slate-400">
          {title}
        </h2>
        {hint ? <p className="mt-1 text-xs text-slate-500">{hint}</p> : null}
      </div>
      {right}
    </div>
  );
}

type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";
type ButtonSize = "sm" | "md" | "lg";

export function Button({
  variant = "secondary",
  size = "md",
  className,
  ...props
}: React.ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant;
  size?: ButtonSize;
}) {
  const variants: Record<ButtonVariant, string> = {
    primary:
      "bg-[#c8f135] text-[#0a0e13] hover:bg-[#d4ff57] active:bg-[#b6dd25] disabled:bg-[#61701f]",
    secondary:
      "border border-[#263346] bg-[#151c26] text-slate-200 hover:border-[#35465e] hover:bg-[#1a2330]",
    ghost: "text-slate-300 hover:bg-white/5 hover:text-white",
    danger:
      "border border-rose-500/30 bg-rose-500/10 text-rose-200 hover:bg-rose-500/20",
  };
  const sizes: Record<ButtonSize, string> = {
    sm: "h-8 rounded-lg px-3 text-xs",
    md: "h-9 rounded-xl px-4 text-sm",
    lg: "h-12 rounded-2xl px-6 text-base",
  };
  return (
    <button
      className={cn(
        "inline-flex items-center justify-center gap-2 font-medium transition-colors disabled:cursor-not-allowed disabled:opacity-50",
        variants[variant],
        sizes[size],
        className,
      )}
      {...props}
    />
  );
}

export function Badge({
  children,
  tone = "neutral",
  className,
}: {
  children: React.ReactNode;
  tone?: "neutral" | "lime" | "cyan" | "amber" | "rose";
  className?: string;
}) {
  const tones = {
    neutral: "border-[#2a3546] bg-white/[0.03] text-slate-300",
    lime: "border-lime-300/30 bg-lime-300/10 text-lime-200",
    cyan: "border-cyan-300/30 bg-cyan-300/10 text-cyan-200",
    amber: "border-amber-300/30 bg-amber-300/10 text-amber-200",
    rose: "border-rose-300/30 bg-rose-300/10 text-rose-200",
  };
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium",
        tones[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}

export function StatusPill({
  status,
  label,
  onClick,
}: {
  status: LinkStatus;
  label: string;
  onClick?: () => void;
}) {
  return (
    <button
      onClick={onClick}
      className="flex h-9 items-center gap-2 rounded-full border border-[#223047] bg-[#101722]/80 px-3 text-xs text-slate-300 transition-colors hover:border-[#31445f]"
    >
      <span className={cn("h-2 w-2 rounded-full", statusDot(status))} />
      <span className="font-medium text-slate-200">{label}</span>
      <span className="text-slate-500">{statusLabel(status)}</span>
    </button>
  );
}

export function Slider({
  label,
  value,
  min,
  max,
  step = 1,
  onChange,
  format,
  disabled,
  hint,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  format?: (value: number) => string;
  disabled?: boolean;
  hint?: string;
}) {
  return (
    <div className={cn("space-y-2", disabled && "opacity-50")}>
      <div className="flex items-baseline justify-between gap-4">
        <span className="text-sm text-slate-300">{label}</span>
        <span className="tabular text-sm font-semibold text-slate-100">
          {format ? format(value) : value}
        </span>
      </div>
      <SliderPrimitive.Root
        value={[value]}
        min={min}
        max={max}
        step={step}
        disabled={disabled}
        onValueChange={([next]) => onChange(next)}
        className="relative flex h-5 w-full touch-none items-center select-none"
      >
        <SliderPrimitive.Track className="relative h-1.5 w-full grow overflow-hidden rounded-full bg-[#283345]">
          <SliderPrimitive.Range className="absolute h-full bg-[#c8f135]" />
        </SliderPrimitive.Track>
        <SliderPrimitive.Thumb className="block h-4 w-4 rounded-full border-2 border-[#0a0e13] bg-[#e9ffa0] shadow-[0_0_0_1px_rgba(200,241,53,0.6)] transition-transform hover:scale-110" />
      </SliderPrimitive.Root>
      {hint ? <p className="text-[11px] text-slate-500">{hint}</p> : null}
    </div>
  );
}

export function Toggle({
  label,
  checked,
  onChange,
  description,
}: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  description?: string;
}) {
  return (
    <label className="flex cursor-pointer items-start justify-between gap-4 rounded-xl border border-transparent px-1 py-2 hover:border-[#223047]">
      <span>
        <span className="block text-sm text-slate-200">{label}</span>
        {description ? (
          <span className="mt-0.5 block text-[11px] leading-relaxed text-slate-500">
            {description}
          </span>
        ) : null}
      </span>
      <SwitchPrimitive.Root
        checked={checked}
        onCheckedChange={onChange}
        className={cn(
          "relative mt-0.5 h-5 w-9 shrink-0 rounded-full border transition-colors",
          checked
            ? "border-lime-300/50 bg-lime-300/80"
            : "border-[#2a3546] bg-[#1a2330]",
        )}
      >
        <SwitchPrimitive.Thumb
          className={cn(
            "block h-3.5 w-3.5 rounded-full bg-[#0a0e13] transition-transform",
            checked ? "translate-x-[19px]" : "translate-x-[3px]",
          )}
        />
      </SwitchPrimitive.Root>
    </label>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
}: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (value: T) => void;
}) {
  return (
    <div className="inline-flex rounded-xl border border-[#263346] bg-[#0d131b] p-1">
      {options.map((option) => (
        <button
          key={option.value}
          onClick={() => onChange(option.value)}
          className={cn(
            "rounded-lg px-3 py-1.5 text-xs font-medium transition-colors",
            value === option.value
              ? "bg-[#c8f135] text-[#0a0e13]"
              : "text-slate-400 hover:text-slate-200",
          )}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

export function Dialog({
  open,
  onOpenChange,
  title,
  description,
  children,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  children: React.ReactNode;
}) {
  return (
    <DialogPrimitive.Root open={open} onOpenChange={onOpenChange}>
      <DialogPrimitive.Portal>
        <DialogPrimitive.Overlay className="fixed inset-0 z-40 bg-black/60 backdrop-blur-sm" />
        <DialogPrimitive.Content className="fixed left-1/2 top-1/2 z-50 w-[min(560px,90vw)] -translate-x-1/2 -translate-y-1/2 rounded-3xl border border-[#263346] bg-[#11161f] p-6 shadow-2xl focus:outline-none">
          <div className="mb-4 flex items-start justify-between gap-4">
            <div>
              <DialogPrimitive.Title className="text-lg font-semibold text-white">
                {title}
              </DialogPrimitive.Title>
              {description ? (
                <DialogPrimitive.Description className="mt-1 text-sm text-slate-400">
                  {description}
                </DialogPrimitive.Description>
              ) : null}
            </div>
            <DialogPrimitive.Close className="rounded-lg p-1 text-slate-500 hover:bg-white/5 hover:text-slate-200">
              <X className="h-4 w-4" />
            </DialogPrimitive.Close>
          </div>
          {children}
        </DialogPrimitive.Content>
      </DialogPrimitive.Portal>
    </DialogPrimitive.Root>
  );
}

export function Meter({
  value,
  tone = "lime",
  height = "h-2",
}: {
  value: number;
  tone?: "lime" | "cyan" | "rose";
  height?: string;
}) {
  const colors = {
    lime: "bg-[#c8f135]",
    cyan: "bg-cyan-300",
    rose: "bg-rose-400",
  };
  return (
    <div className={cn("w-full overflow-hidden rounded-full bg-[#232e3f]", height)}>
      <div
        className={cn("h-full rounded-full transition-[width] duration-150", colors[tone])}
        style={{ width: `${Math.min(100, Math.max(0, value * 100))}%` }}
      />
    </div>
  );
}

export function Spinner() {
  return (
    <span className="inline-block h-3.5 w-3.5 animate-spin rounded-full border-2 border-slate-500 border-t-transparent" />
  );
}
