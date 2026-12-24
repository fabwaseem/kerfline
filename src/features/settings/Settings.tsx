// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import type { ReactNode } from "react";
import { Button, Check, Field, Seg } from "@/components/ui/basics";
import { MoneyInput, PercentInput, Pick, TextInput } from "@/components/ui/inputs";
import { CURRENCIES } from "@/lib/currencies";
import { api, type Setup } from "@/lib/ipc";
import { OS } from "@/lib/os";
import { act, boot, loadRoom, loadRows, saved, say, switchWorkspace, useApp } from "@/lib/store";

const Row = ({ title, note, children }: { title: string; note?: string; children: ReactNode }) => (
  <section className="grid grid-cols-[minmax(150px,230px)_minmax(0,1fr)] gap-x-8 border-rule border-b py-5">
    <div>
      <h2 className="font-semibold">{title}</h2>
      {note && <p className="mt-1 text-pencil">{note}</p>}
    </div>
    <div className="max-w-[560px]">{children}</div>
  </section>
);

/** Opens something outside Kerfline, only when clicked. */
const Out = ({ go, children }: { go: () => Promise<unknown>; children: ReactNode }) => (
  <button type="button" className="underline underline-offset-2" onClick={() => void act(go)}>
    {children}
  </button>
);

export function Settings() {
  const b = useApp((s) => s.boot);
  if (!b) return null;
  const { setup: k } = b;
  const save = (c: Partial<Setup>) =>
    void act(
      () => api.saveSetup({ ...k, ...c }),
      () => void boot(),
    );
  return (
    <div className="h-full overflow-y-auto bg-sheet px-6 pb-12">
      <h1 className="pt-4 pb-1 font-bold text-lg">Settings</h1>
      <Row title="Your workshop" note="Printed at the top of quotes.">
        <div className="grid gap-3">
          <Field label="Name">
            <TextInput
              value={k.shop.name}
              maxLength={200}
              onValue={(name) => save({ shop: { ...k.shop, name } })}
            />
          </Field>
          <Field label="Address">
            <TextInput
              value={k.shop.address}
              maxLength={400}
              onValue={(address) => save({ shop: { ...k.shop, address } })}
            />
          </Field>
          <Field label="Phone, email or web">
            <TextInput
              value={k.shop.contact}
              maxLength={400}
              onValue={(contact) => save({ shop: { ...k.shop, contact } })}
            />
          </Field>
        </div>
      </Row>
      <Row
        title="Units and money"
        note="New jobs and the stock room use this unit. Jobs you have keep theirs."
      >
        <div className="flex flex-wrap items-end gap-4">
          <div>
            <span className="mb-1 block text-pencil text-sm">Measure in</span>
            <Seg
              label="Measure in"
              value={k.unit}
              onChange={(unit) => save({ unit })}
              options={[
                ["mm", "Millimetres"],
                ["in", "Inches and fractions"],
              ]}
            />
          </div>
          <Field label="Currency" className="w-[220px]">
            <Pick
              label="Currency"
              value={k.currency}
              options={
                CURRENCIES.some((c) => c.value === k.currency)
                  ? CURRENCIES
                  : [...CURRENCIES, { value: k.currency, label: k.currency }]
              }
              onValue={(currency) => save({ currency })}
            />
          </Field>
        </div>
      </Row>
      <Row title="Costs of a new job" note="Starting values. Every job can have its own.">
        <div className="flex flex-wrap gap-4">
          <Field label="Price of an hour" className="w-[130px]">
            <MoneyInput value={k.rate} currency={k.currency} onValue={(rate) => save({ rate })} />
          </Field>
          <Field label="Markup, %" className="w-[90px]">
            <PercentInput value={k.markup} onValue={(markup) => save({ markup })} />
          </Field>
          <Field label="Tax, %" className="w-[90px]">
            <PercentInput value={k.tax} onValue={(tax) => save({ tax })} />
          </Field>
        </div>
      </Row>
      <Row title="Planning">
        <Check
          checked={k.autoPlan}
          onChange={(autoPlan) => save({ autoPlan })}
          note="Stops once you have ticked off a cut, so that a plan at the saw never changes under you"
        >
          Plan again by itself after each change
        </Check>
      </Row>
      <Row title="Printing">
        <div className="flex flex-wrap items-end gap-4">
          <div>
            <span className="mb-1 block text-pencil text-sm">Paper</span>
            <Seg
              label="Paper"
              value={k.paper}
              onChange={(paper) => save({ paper })}
              options={[
                ["a4", "A4"],
                ["letter", "Letter"],
              ]}
            />
          </div>
          <Field label="Part labels" className="w-[260px]">
            <Pick
              label="Part labels"
              value={k.label}
              options={b.labels.map((x) => ({ value: x.id, label: x.name }))}
              onValue={(label) => save({ label })}
            />
          </Field>
        </div>
      </Row>
      <Row title="Appearance">
        <Seg
          label="Appearance"
          value={b.prefs.theme}
          onChange={(t) =>
            void act(
              () => api.setTheme(t),
              () => void boot(),
            )
          }
          options={[
            ["light", "Light"],
            ["dark", "Dark"],
            ["system", OS === "windows" ? "As Windows" : "As the system"],
          ]}
        />
      </Row>
      <Row
        title="Your data"
        note="Jobs and stock are kept in one folder on this computer. Nothing is sent anywhere."
      >
        <p data-copy className="break-all text-pencil">
          {b.dataDir}
        </p>
        <div className="mt-3 flex flex-wrap gap-2">
          <Button onClick={() => void act(() => api.openDataFolder())}>Open the folder</Button>
          <Button onClick={() => void act(api.exportAll, saved)}>Back up everything</Button>
          <Button
            onClick={() =>
              useApp.setState({
                dialog: {
                  kind: "ask",
                  title: "Restore a backup?",
                  text: `Choose the backup in the next window. It takes the place of ${b.prefs.sample ? "the jobs and stock in your own workshop, not of this sample" : "the jobs and stock you see now"}. The present data stays in the data folder, so nothing is lost.`,
                  yes: "Choose a backup",
                  run: () =>
                    void act(api.restoreAll, async (done) => {
                      if (!done) return;
                      useApp.setState({ open: null });
                      await boot();
                      await Promise.all([loadRows(), loadRoom()]);
                      say("Backup restored");
                    }),
                },
              })
            }
          >
            Restore a backup
          </Button>
        </div>
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <Button onClick={() => void switchWorkspace(!b.prefs.sample)}>
            {b.prefs.sample ? "Go to my own workshop" : "Open the sample workshop"}
          </Button>
          {b.prefs.sample && (
            <Button
              onClick={() =>
                void act(api.resetSample, async () => {
                  useApp.setState({ open: null });
                  await Promise.all([loadRows(), loadRoom()]);
                  say("The sample is as it was at first");
                })
              }
            >
              Start the sample afresh
            </Button>
          )}
        </div>
      </Row>
      <Row title="About">
        <p>Kerfline {b.version}</p>
        <p className="mt-1 max-w-[60ch] text-pencil">
          Every plan is checked by a second program that saws each sheet on paper, step by step and to the
          nanometre, before you see it.
        </p>
        <div className="mt-3 flex flex-wrap items-center gap-3">
          <Button onClick={() => useApp.setState({ dialog: { kind: "shortcuts" } })}>
            Keyboard shortcuts
          </Button>
          {b.updates ? (
            <Button
              onClick={() =>
                void act(api.checkForUpdate, (v) =>
                  v
                    ? say(`Kerfline ${v} is ready`, {
                        label: "Install",
                        run: () => void act(() => api.installUpdate()),
                      })
                    : say("This is the newest version"),
                )
              }
            >
              Look for updates
            </Button>
          ) : (
            <span className="text-pencil">This version does not look for updates.</span>
          )}
        </div>
        <p className="mt-3 text-pencil">
          Made by <Out go={api.openAuthor}>Waseem Anjum</Out>. Free software under the{" "}
          <Out go={api.openLicence}>GNU AGPL, version 3</Out>.
        </p>
        <p className="mt-1 flex flex-wrap gap-x-4 gap-y-1 text-pencil">
          <Out go={api.openSourceCode}>Source code</Out>
          <Out go={api.openNotices}>Open-source notices</Out>
        </p>
      </Row>
    </div>
  );
}
