// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type * as B from "./bindings";
import { type AppError, commands } from "./bindings";

/** Rust calls. They reject with `{ message, code }`, a sentence for the user. */
export const api = commands;

export type Boot = B.Boot_Serialize;
export type Built = B.Built_Serialize;
export type Edges = B.Edges_Serialize;
export type Extra = B.Extra_Serialize;
export type Imported = B.Imported_Serialize;
export type Job = B.Job_Serialize;
export type MaterialPlan = B.MaterialPlan_Serialize;
export type Opened = B.Opened_Serialize;
export type Part = B.Part_Serialize;
export type Plan = B.Plan_Serialize;
export type Print = B.Print_Serialize;
export type Setup = B.Setup_Serialize;
export type Spec = B.Spec_Serialize;
export type Table = B.Table_Serialize;
export type Sheet = B.Sheet_Serialize;
export type Rescue = B.Rescue_Serialize;
export type {
  Aim,
  Block,
  Costs,
  Cut,
  Field,
  FileKind,
  Finish,
  FirstCut,
  Kind,
  Lying,
  Material,
  Objective,
  Offcut,
  PartGrain,
  Placed,
  Printer,
  Rect,
  Room,
  Row,
  Shape,
  SheetGrain,
  Size,
  Tape,
  Theme,
  Unit,
} from "./bindings";

import { OS } from "./os";
export type Preview = { token: string; pages: [number, number][] };

export function message(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as AppError).message);
  return typeof e === "string" ? e : "Something went wrong. Your work is saved. Try again.";
}
export const code = (e: unknown): string =>
  e && typeof e === "object" && "code" in e ? String((e as AppError).code) : "";

export const pageUrl = (token: string, page: number, scale: number) =>
  `${OS === "windows" ? "http://kf.localhost" : "kf://localhost"}/page/${token}/${page}?s=${Math.round(scale * 100)}`;
