// The user's BIOS dumps: picked once, kept in this browser's IndexedDB, never uploaded.
// Studio games boot through the real BIOS until the open BIOS exists (plan.md phase 8).

import * as db from "./db";

export interface Bios {
  /** The CPU's internal ROM, 4 KiB. */
  internal: Uint8Array;
  /** The external BIOS ROM, 256 KiB. */
  kernel: Uint8Array;
}

export const INTERNAL_SIZE = 4096;
export const KERNEL_SIZE = 256 * 1024;

/**
 * Tell the two dumps apart by size (a 256 KiB cart is the external ROM's size too, so carts
 * are skipped). Returns what's missing if they aren't both there.
 */
export function classify(files: { name: string; data: Uint8Array }[]): Bios | string {
  const dumps = files.filter((f) => !/\.tgc$/i.test(f.name));
  const internal = dumps.find((f) => f.data.length === INTERNAL_SIZE);
  const kernel = dumps.find((f) => f.data.length === KERNEL_SIZE);
  if (internal && kernel) return { internal: internal.data, kernel: kernel.data };
  const missing = [!internal && "the 4 KiB internal ROM", !kernel && "the 256 KiB external BIOS ROM"].filter(Boolean);
  return `Pick both BIOS dumps: ${missing.join(" and ")} ${missing.length > 1 ? "are" : "is"} missing.`;
}

export const loadBios = () => db.get<Bios>("bios", "dumps");
export const saveBios = (b: Bios) => db.put("bios", "dumps", b);
