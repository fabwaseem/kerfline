// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Select } from "@base-ui/react/select";
import { ChevronDown, Check as Tick } from "lucide-react";
import { type InputHTMLAttributes, type KeyboardEvent, useEffect, useState } from "react";
import { plainMoney, readMoney } from "@/lib/format";
import type { Unit } from "@/lib/ipc";
import { parse, show } from "@/lib/units";

type Base = Omit<InputHTMLAttributes<HTMLInputElement>, "value" | "onChange" | "defaultValue">;

/**
 * A field whose text means something else than text: a size, a price, a count.
 * It is read when the user leaves it or presses Enter. What cannot be read stays, with the reason.
 */
function Parsed({
  shown,
  read,
  onProblem,
  className = "field num text-right",
  ...rest
}: Base & {
  shown: string;
  read: (text: string) => string | null;
  onProblem?: (why: string | null) => void;
}) {
  const [text, setText] = useState(shown);
  const [bad, setBad] = useState<string | null>(null);
  useEffect(() => {
    setText(shown);
    setBad(null);
  }, [shown]);
  const commit = () => {
    if (text === shown) {
      setBad(null);
      onProblem?.(null);
      return;
    }
    const why = read(text);
    setBad(why);
    onProblem?.(why);
    // The same value written another way goes back to the usual way.
    if (why === null) setText(shown);
  };
  return (
    <input
      {...rest}
      className={className}
      value={text}
      title={bad ?? rest.title}
      aria-invalid={bad ? true : undefined}
      data-dirty={text !== shown}
      autoComplete="off"
      spellCheck={false}
      onFocus={(e) => {
        e.currentTarget.select();
        rest.onFocus?.(e);
      }}
      onChange={(e) => {
        setText(e.target.value);
        if (bad) setBad(null);
      }}
      onBlur={(e) => {
        commit();
        rest.onBlur?.(e);
      }}
      onKeyDown={(e: KeyboardEvent<HTMLInputElement>) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape" && text !== shown) {
          setText(shown);
          setBad(null);
          e.stopPropagation();
          e.preventDefault();
        }
        rest.onKeyDown?.(e);
      }}
    />
  );
}

export function SizeInput({
  value,
  unit,
  onValue,
  zero = "",
  ...rest
}: Base & {
  value: number;
  unit: Unit;
  onValue: (v: number) => void;
  /** Shown for 0. When it is empty, an empty field is read as 0. */
  zero?: string;
  onProblem?: (why: string | null) => void;
}) {
  return (
    <Parsed
      {...rest}
      shown={value === 0 ? zero : show(value, unit)}
      read={(t) => {
        if (t.trim() === "") {
          onValue(0);
          return null;
        }
        const r = parse(t, unit);
        if (!r.ok) return r.error;
        onValue(r.value);
        return null;
      }}
    />
  );
}

export function CountInput({
  value,
  onValue,
  min = 0,
  max = 9999,
  ...rest
}: Base & {
  value: number;
  onValue: (v: number) => void;
  min?: number;
  max?: number;
  onProblem?: (why: string | null) => void;
}) {
  return (
    <Parsed
      {...rest}
      shown={String(value)}
      read={(t) => {
        const n = /^\d{1,6}$/.test(t.trim()) ? Number(t) : Number.NaN;
        if (!(n >= min && n <= max)) return `Enter a whole number from ${min} to ${max}.`;
        onValue(n);
        return null;
      }}
    />
  );
}

export function MoneyInput({
  value,
  currency,
  onValue,
  ...rest
}: Base & { value: number; currency: string; onValue: (v: number) => void }) {
  return (
    <Parsed
      placeholder="0"
      {...rest}
      shown={value === 0 ? "" : plainMoney(value, currency)}
      read={(t) => {
        const n = readMoney(t, currency);
        if (n === null) return "Enter an amount such as 84.50.";
        onValue(n);
        return null;
      }}
    />
  );
}

/** Hundredths of a percent, shown as percent. */
export function PercentInput({
  value,
  onValue,
  ...rest
}: Base & { value: number; onValue: (v: number) => void }) {
  return (
    <Parsed
      placeholder="0"
      {...rest}
      shown={value === 0 ? "" : String(value / 100)}
      read={(t) => {
        const m = /^(\d{0,4})(?:[.,](\d{1,2}))?\s*%?$/.exec(t.trim());
        if (!m) return "Enter a percentage such as 7.5.";
        onValue(Number(m[1] || 0) * 100 + Number((m[2] ?? "").padEnd(2, "0")));
        return null;
      }}
    />
  );
}

/** A plain text field that is written when the user leaves it. */
export function TextInput({
  value,
  onValue,
  className = "field",
  ...rest
}: Base & { value: string; onValue: (v: string) => void }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  return (
    <input
      {...rest}
      className={className}
      value={text}
      autoComplete="off"
      onChange={(e) => setText(e.target.value)}
      onBlur={() => text !== value && onValue(text)}
      onKeyDown={(e) => {
        if (e.key === "Enter" && text !== value) onValue(text);
        rest.onKeyDown?.(e);
      }}
    />
  );
}

export type Option = { value: string; label: string; note?: string };

export function Pick({
  value,
  options,
  onValue,
  label,
  placeholder = "Choose",
  className = "field",
  disabled,
  invalid,
  onKeyDown,
  ...data
}: {
  value: string;
  options: Option[];
  onValue: (v: string) => void;
  label: string;
  placeholder?: string;
  className?: string;
  disabled?: boolean;
  invalid?: boolean;
  onKeyDown?: (e: KeyboardEvent<HTMLElement>) => void;
  "data-cell"?: string;
}) {
  const now = options.find((o) => o.value === value);
  return (
    <Select.Root
      value={now ? value : null}
      disabled={disabled}
      onValueChange={(v) => typeof v === "string" && onValue(v)}
    >
      <Select.Trigger
        aria-label={label}
        aria-invalid={invalid || undefined}
        title={now?.label}
        className={`${className} flex items-center gap-1.5 text-left`}
        onKeyDown={onKeyDown}
        {...data}
      >
        <span className={`min-w-0 grow truncate ${now ? "" : "text-pencil"}`}>
          {now?.label ?? placeholder}
        </span>
        <ChevronDown size={13} className="chevron shrink-0 text-pencil" aria-hidden />
      </Select.Trigger>
      <Select.Portal>
        <Select.Positioner sideOffset={2} alignItemWithTrigger={false} className="z-50">
          <Select.Popup className="popup max-h-[min(360px,var(--available-height))] min-w-[max(var(--anchor-width),160px)] max-w-[420px] overflow-y-auto py-1">
            {options.map((o) => (
              <Select.Item key={o.value} value={o.value} label={o.label} className="option">
                <Tick
                  size={13}
                  aria-hidden
                  className={`shrink-0 ${o.value === value ? "text-chalk" : "invisible"}`}
                />
                <Select.ItemText className="grow">
                  {o.label}
                  {o.note && <span className="block text-pencil text-sm">{o.note}</span>}
                </Select.ItemText>
              </Select.Item>
            ))}
          </Select.Popup>
        </Select.Positioner>
      </Select.Portal>
    </Select.Root>
  );
}
