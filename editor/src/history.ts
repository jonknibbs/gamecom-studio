// Undo and redo over whole projects. A project value is never changed in place (project.ts),
// so the history is a list of values and every editor gets undo for free.

import type { Project } from "./project";

export interface History {
  readonly past: readonly Project[];
  readonly present: Project;
  readonly future: readonly Project[];
  /** What the last change was, so a run of the same edit (dragging, typing) is one step. */
  readonly lastTag?: string;
}

/** Steps kept; older ones are dropped. */
export const LIMIT = 200;

export function start(p: Project): History {
  return { past: [], present: p, future: [] };
}

/**
 * Record a change. Changes with the same `tag` in a row merge into one undo step (pass a tag
 * for continuous edits such as a drag; leave it out for one-off edits).
 */
export function apply(h: History, next: Project, tag?: string): History {
  if (next === h.present) return h;
  if (tag !== undefined && tag === h.lastTag) return { ...h, present: next, future: [] };
  return { past: [...h.past, h.present].slice(-LIMIT), present: next, future: [], lastTag: tag };
}

export function undo(h: History): History {
  if (h.past.length === 0) return h;
  return { past: h.past.slice(0, -1), present: h.past[h.past.length - 1], future: [h.present, ...h.future] };
}

export function redo(h: History): History {
  if (h.future.length === 0) return h;
  return { past: [...h.past, h.present], present: h.future[0], future: h.future.slice(1) };
}

/** Paths whose contents differ between two projects (added, changed or removed). */
export function changedPaths(a: Project, b: Project): string[] {
  const out = new Set<string>();
  for (const [k, v] of b.files) {
    const old = a.files.get(k);
    if (old !== v && !(old && sameBytes(old, v))) out.add(k);
  }
  for (const k of a.files.keys()) if (!b.files.has(k)) out.add(k);
  return [...out].sort();
}

export function sameBytes(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}
