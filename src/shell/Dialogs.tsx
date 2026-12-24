// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { Button, Keys } from "@/components/ui/basics";
import { Modal } from "@/components/ui/overlay";
import { Compare } from "@/features/dialogs/Compare";
import { Import } from "@/features/dialogs/Import";
import { Print } from "@/features/dialogs/Print";
import { Template } from "@/features/dialogs/Template";
import { useApp } from "@/lib/store";

export const close = () => useApp.setState({ dialog: null });

const SHORTCUTS: [string, [string, string][]][] = [
  [
    "Anywhere",
    [
      ["Find or do", "Ctrl+K"],
      ["New job", "Ctrl+N"],
      ["Jobs", "Ctrl+1"],
      ["Stock room", "Ctrl+2"],
      ["Settings", "Ctrl+,"],
      ["Search the list", "Ctrl+F"],
    ],
  ],
  [
    "In a job",
    [
      ["Parts, Plan, Costs", "F6, F7, F8"],
      ["Plan cuts", "Ctrl+Enter"],
      ["Add a cabinet", "Ctrl+T"],
      ["Import a CSV file", "Ctrl+I"],
      ["Print", "Ctrl+P"],
      ["Undo, redo", "Ctrl+Z, Ctrl+Y"],
    ],
  ],
  [
    "Parts list",
    [
      ["Next field", "Tab"],
      ["Next part", "Enter"],
      ["Copy from the line above", "Ctrl+D"],
      ["Delete the line", "Ctrl+Del"],
      ["Paste rows", "Ctrl+V"],
    ],
  ],
  [
    "Plan and workshop",
    [
      ["Play the cuts, or cut made", "Space"],
      ["One cut on, one back", "→, ←"],
      ["Next sheet", "↓"],
      ["Workshop mode", "F9"],
      ["Take a cut back", "Backspace"],
      ["Something went wrong", "W"],
    ],
  ],
];

export function Dialogs() {
  const d = useApp((s) => s.dialog);
  if (!d) return null;
  switch (d.kind) {
    case "import":
      return <Import first={d.table} />;
    case "template":
      return <Template />;
    case "print":
      return <Print first={d.first ?? "diagrams"} />;
    case "compare":
      return <Compare />;
    case "shortcuts":
      return (
        <Modal title="Keyboard shortcuts" width={680} onClose={close}>
          <div className="grid grid-cols-2 gap-x-10 gap-y-5">
            {SHORTCUTS.map(([title, keys]) => (
              <section key={title}>
                <h3 className="mb-1 font-semibold">{title}</h3>
                {keys.map(([what, k]) => (
                  <p key={what} className="flex justify-between border-rule border-b py-1">
                    {what}
                    <Keys text={k} />
                  </p>
                ))}
              </section>
            ))}
          </div>
        </Modal>
      );
    case "ask":
      return (
        <Modal
          title={d.title}
          onClose={close}
          footer={
            <>
              <Button onClick={close}>Cancel</Button>
              <Button
                look={d.danger ? "plain" : "main"}
                className={d.danger ? "btn-red" : ""}
                onClick={() => {
                  close();
                  d.run();
                }}
              >
                {d.yes}
              </Button>
            </>
          }
        >
          <p className="max-w-[52ch]">{d.text}</p>
        </Modal>
      );
  }
}
