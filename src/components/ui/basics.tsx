// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Tooltip } from "@base-ui/react/tooltip";
import type { LucideIcon } from "lucide-react";
import type { ButtonHTMLAttributes, ReactElement, ReactNode } from "react";
import { keyText } from "@/lib/os";

/** A hint on hover or focus, with its shortcut if it has one. */
export function Hint({ text, keys, children }: { text: string; keys?: string; children: ReactElement }) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger render={children} />
      <Tooltip.Portal>
        <Tooltip.Positioner sideOffset={6} className="z-50">
          <Tooltip.Popup className="popup max-w-72 px-2 py-1 text-xs">
            {text}
            {keys && <Keys text={keys} />}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

export const Keys = ({ text }: { text: string }) => (
  <kbd className="ml-2 font-sans text-pencil text-xs">{keyText(text)}</kbd>
);

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  look?: "plain" | "main" | "quiet";
  icon?: LucideIcon;
  hint?: string;
  keys?: string;
  busy?: boolean;
};

export function Button({
  look = "plain",
  icon: Icon,
  hint,
  keys,
  busy,
  className = "",
  children,
  disabled,
  ...rest
}: ButtonProps) {
  const b = (
    <button
      type="button"
      aria-label={children ? undefined : hint}
      aria-busy={busy || undefined}
      disabled={disabled || busy}
      className={`btn ${look === "main" ? "btn-main" : look === "quiet" ? "btn-quiet" : ""} ${
        children ? "" : "!w-[28px] !px-0"
      } ${className}`}
      {...rest}
    >
      {Icon && <Icon size={15} strokeWidth={1.6} aria-hidden />}
      {children}
    </button>
  );
  return hint ? (
    <Hint text={hint} keys={keys}>
      {b}
    </Hint>
  ) : (
    b
  );
}

export function Field({
  label,
  note,
  error,
  children,
  className = "",
}: {
  label: string;
  note?: ReactNode;
  error?: string | null;
  children: ReactNode;
  className?: string;
}) {
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: the control is passed in as a child
    <label className={`block min-w-0 ${className}`}>
      <span className="mb-1 block text-pencil text-sm">{label}</span>
      {children}
      {error ? (
        <span role="alert" className="mt-1 block text-red text-sm">
          {error}
        </span>
      ) : (
        note && <span className="mt-1 block text-pencil text-sm">{note}</span>
      )}
    </label>
  );
}

export function Check({
  checked,
  onChange,
  disabled,
  note,
  children,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  note?: string;
  children: ReactNode;
}) {
  return (
    <label className={`flex min-h-[28px] items-start gap-2 py-[5px] ${disabled ? "opacity-50" : ""}`}>
      <input
        type="checkbox"
        className="mt-[2px] size-[14px] shrink-0"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
      />
      <span>
        {children}
        {note && <span className="block text-pencil text-sm">{note}</span>}
      </span>
    </label>
  );
}

/** One of a few, all in view. */
export function Seg<T extends string>({
  label,
  value,
  options,
  onChange,
  disabled,
}: {
  label: string;
  value: T;
  options: [T, string][];
  onChange: (v: T) => void;
  disabled?: boolean;
}) {
  const step = (d: number) => {
    const i = options.findIndex(([v]) => v === value);
    const next = options[(i + d + options.length) % options.length];
    if (next) onChange(next[0]);
  };
  return (
    <div role="radiogroup" aria-label={label} className="seg">
      {options.map(([v, text]) => (
        // biome-ignore lint/a11y/useSemanticElements: a row of buttons that acts as radio buttons
        <button
          key={v}
          type="button"
          role="radio"
          disabled={disabled}
          aria-checked={v === value}
          tabIndex={v === value ? 0 : -1}
          onClick={() => onChange(v)}
          onKeyDown={(e) => {
            const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
            if (!d) return;
            e.preventDefault();
            step(d);
            const all = e.currentTarget.parentElement?.children;
            const i = options.findIndex(([x]) => x === v);
            (all?.[(i + d + options.length) % options.length] as HTMLElement | undefined)?.focus();
          }}
        >
          {text}
        </button>
      ))}
    </div>
  );
}

/** Nothing here yet: says what belongs here and offers the way to start. */
export function Blank({
  title,
  children,
  action,
}: {
  title: string;
  children: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="flex h-full flex-col items-start justify-start px-[10%] pt-[11vh]">
      <h2 className="font-bold text-xl">{title}</h2>
      <p className="mt-2 max-w-[56ch] text-pencil">{children}</p>
      {action && <div className="mt-5 flex flex-wrap gap-2">{action}</div>}
    </div>
  );
}

export function Bones({ rows = 9 }: { rows?: number }) {
  return (
    <div role="status" aria-label="Loading">
      {Array.from({ length: rows }, (_, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: placeholders never move
        <div key={i} className="flex h-[36px] items-center gap-6 border-rule border-b px-5">
          <div className="bone h-[10px]" style={{ width: `${18 + ((i * 37) % 26)}%` }} />
          <div className="bone ml-auto h-[10px] w-20" />
          <div className="bone h-[10px] w-16" />
        </div>
      ))}
    </div>
  );
}
