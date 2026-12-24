// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

import { ContextMenu } from "@base-ui/react/context-menu";
import { Dialog } from "@base-ui/react/dialog";
import { Menu } from "@base-ui/react/menu";
import { Popover } from "@base-ui/react/popover";
import { type LucideIcon, X } from "lucide-react";
import { type ReactElement, type ReactNode, useRef } from "react";
import { Button, Keys } from "./basics";

/** Stops above the message strip, so that messages stay readable. */
export const BACKDROP =
  "fixed inset-x-0 top-0 bottom-[30px] z-40 bg-[rgb(var(--shade)/0.4)] transition-opacity duration-150 data-[ending-style]:opacity-0 data-[starting-style]:opacity-0";

export function Modal({
  title,
  onClose,
  children,
  footer,
  width = 460,
  tall,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  width?: number;
  tall?: boolean;
}) {
  const popup = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  return (
    <Dialog.Root open onOpenChange={(o) => !o && onClose()}>
      <Dialog.Portal>
        <Dialog.Backdrop className={BACKDROP} />
        <Dialog.Popup
          ref={popup}
          initialFocus={() =>
            body.current?.querySelector<HTMLElement>("[data-first]") ??
            body.current?.querySelector<HTMLElement>("input:not([type=checkbox]),textarea,[role=combobox]") ??
            popup.current
          }
          style={{ width }}
          className={`popup fixed top-[calc(50%-15px)] left-1/2 z-40 flex max-w-[calc(100vw-40px)] flex-col !translate-none [transform:translate(-50%,-50%)] ${
            tall ? "h-[min(720px,calc(100vh-70px))]" : "max-h-[calc(100vh-70px)]"
          }`}
        >
          <div className="flex shrink-0 items-center justify-between gap-4 py-2 pr-2 pl-5">
            <Dialog.Title className="min-w-0 truncate font-bold text-lg">{title}</Dialog.Title>
            <Button look="quiet" icon={X} aria-label="Close" onClick={onClose} />
          </div>
          <div ref={body} className="min-h-0 grow overflow-y-auto px-5 pt-1 pb-5">
            {children}
          </div>
          {footer && (
            <div className="flex shrink-0 flex-wrap items-center justify-end gap-2 border-rule border-t px-5 py-3">
              {footer}
            </div>
          )}
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

export type Act =
  { label: string; run: () => void; icon?: LucideIcon; keys?: string; off?: boolean; note?: string } | "line";

function Entries({ acts, kit: K }: { acts: Act[]; kit: typeof Menu | typeof ContextMenu }) {
  return acts.map((a, i) =>
    a === "line" ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: separators have no identity
      <K.Separator key={i} className="my-1 h-px bg-rule" />
    ) : (
      <K.Item key={a.label} className="option" disabled={a.off} onClick={a.run}>
        {a.icon ? (
          <a.icon size={15} strokeWidth={1.6} className="shrink-0 text-pencil" aria-hidden />
        ) : (
          <span className="w-[15px]" />
        )}
        <span className="grow">
          {a.label}
          {a.note && <span className="block text-pencil text-sm">{a.note}</span>}
        </span>
        {a.keys && <Keys text={a.keys} />}
      </K.Item>
    ),
  );
}

export function Drop({
  trigger,
  acts,
  align = "start",
}: {
  trigger: ReactElement;
  acts: Act[];
  align?: "start" | "end";
}) {
  return (
    <Menu.Root>
      <Menu.Trigger render={trigger} />
      <Menu.Portal>
        <Menu.Positioner sideOffset={4} align={align} className="z-50">
          <Menu.Popup className="popup min-w-[210px] max-w-[340px] py-1">
            <Entries acts={acts} kit={Menu} />
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}

export function RightClick({ acts, children }: { acts: Act[]; children: ReactElement }) {
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger render={children} />
      <ContextMenu.Portal>
        <ContextMenu.Positioner className="z-50">
          <ContextMenu.Popup className="popup min-w-[210px] py-1">
            <Entries acts={acts} kit={ContextMenu} />
          </ContextMenu.Popup>
        </ContextMenu.Positioner>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}

export function Pop({
  trigger,
  label,
  children,
  width = 260,
  align = "start",
}: {
  trigger: ReactElement;
  label: string;
  children: ReactNode;
  width?: number;
  align?: "start" | "center" | "end";
}) {
  return (
    <Popover.Root>
      <Popover.Trigger render={trigger} />
      <Popover.Portal>
        <Popover.Positioner sideOffset={4} align={align} className="z-50">
          <Popover.Popup aria-label={label} style={{ width }} className="popup p-3">
            {children}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
