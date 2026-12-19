// SPDX-License-Identifier: GPL-3.0-or-later

export interface MenuItem {
  label: string;
  icon?: string;
  danger?: boolean;
  disabled?: boolean;
  action: () => void;
}

class MenuState {
  open = $state<{ x: number; y: number; items: (MenuItem | "sep")[] } | null>(null);

  show(e: MouseEvent, items: (MenuItem | "sep")[]) {
    e.preventDefault();
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement | null)?.getBoundingClientRect?.();
    const fromButton = e.type === "click" && r;
    this.open = { x: fromButton ? r.left : e.clientX, y: fromButton ? r.bottom + 4 : e.clientY, items };
  }

  close() {
    this.open = null;
  }
}

export const menu = new MenuState();

export const DRAG_TURNS = "application/x-cf-turns";
export const DRAG_PATH = "application/x-cf-path";
