// Toasts (Dioxus `state.rs`): info clears itself, errors stay until
// dismissed, so they get read. Only the newest few are kept.

/** How long an info toast stays up. */
export const INFO_TOAST_MS = 4000;
const MAX_TOASTS = 4;

export type Toast = { id: number; message: string; error: boolean };

export const toasts = $state({ list: [] as Toast[] });
let nextId = 0;

function push(message: string, error: boolean): void {
  const id = nextId++;
  toasts.list.push({ id, message, error });
  const excess = toasts.list.length - MAX_TOASTS;
  if (excess > 0) toasts.list.splice(0, excess);
  if (!error) setTimeout(() => dismiss(id), INFO_TOAST_MS);
}

export function info(message: string): void {
  push(message, false);
}

export function error(message: string): void {
  push(message, true);
}

export function dismiss(id: number): void {
  const i = toasts.list.findIndex((t) => t.id === id);
  if (i >= 0) toasts.list.splice(i, 1);
}
