// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { useState } from "react";
import { Button, Field, Seg } from "@/components/ui/basics";
import { Pick } from "@/components/ui/inputs";
import { CURRENCIES, guessCurrency } from "@/lib/currencies";
import { api, type Unit } from "@/lib/ipc";
import { act, boot, loadRoom, newJob, switchWorkspace } from "@/lib/store";
import { Sawn } from "./Sawn";

/** First run: units, money, and straight to a job. */
export function Welcome() {
  const us = /-(US|CA|LR|MM)$/i.test(navigator.language);
  const [unit, setUnit] = useState<Unit>(us ? "in" : "mm");
  const [currency, setCurrency] = useState(guessCurrency(navigator.language));
  const [busy, setBusy] = useState(false);
  const [opening, setOpening] = useState(false);
  const start = async () => {
    setBusy(true);
    await act(async () => {
      await api.begin(unit, currency);
      await boot();
      await loadRoom();
      await newJob();
    });
    setBusy(false);
  };
  return (
    <>
      <div className="ply-edge" />
      <main className="grid min-h-0 grow grid-cols-[minmax(380px,460px)_1fr] overflow-hidden bg-sheet">
        <div className="flex flex-col justify-center overflow-y-auto px-10 py-8">
          <h1 className="max-w-[16ch] font-bold text-[30px] leading-[36px]">Cut more from every sheet</h1>
          <p className="mt-3 max-w-[44ch] text-lg text-pencil">
            Type in your parts. Kerfline lays them out on your stock and gives you the cuts in the order to
            make them.
          </p>
          <div className="mt-8">
            <span className="mb-1 block text-pencil text-sm">Measure in</span>
            <Seg
              label="Measure in"
              value={unit}
              onChange={setUnit}
              options={[
                ["mm", "Millimetres"],
                ["in", "Inches and fractions"],
              ]}
            />
          </div>
          <Field label="Currency" className="mt-4 w-[240px]">
            <Pick label="Currency" value={currency} options={CURRENCIES} onValue={setCurrency} />
          </Field>
          <div className="mt-8 flex flex-wrap gap-2">
            <Button
              look="main"
              className="!h-[32px] !px-4"
              busy={busy}
              disabled={opening}
              onClick={() => void start()}
            >
              Start a job
            </Button>
            <Button
              className="!h-[32px]"
              disabled={busy}
              busy={opening}
              onClick={() => {
                setOpening(true);
                void switchWorkspace(true).finally(() => setOpening(false));
              }}
            >
              {opening ? "Planning the sample kitchen" : "Look at a sample kitchen first"}
            </Button>
          </div>
          <p className="mt-5 max-w-[44ch] text-pencil">
            Common sheet and timber sizes are filled in for you. Change them any time in the stock room. Your
            jobs stay on this computer.
          </p>
        </div>
        <Sawn unit={unit} />
      </main>
    </>
  );
}
