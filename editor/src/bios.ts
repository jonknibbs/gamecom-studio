// The user's BIOS dumps: picked once, kept in this browser's IndexedDB, never uploaded.
// Studio games boot through the real BIOS until the open BIOS exists (plan.md phase 8).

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

const DB = "gc-studio";
const STORE = "bios";

function open(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(STORE);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

export async function loadBios(): Promise<Bios | undefined> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const req = db.transaction(STORE).objectStore(STORE).get("dumps");
    req.onsuccess = () => resolve(req.result as Bios | undefined);
    req.onerror = () => reject(req.error);
  });
}

export async function saveBios(b: Bios): Promise<void> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE, "readwrite");
    tx.objectStore(STORE).put(b, "dumps");
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
}
