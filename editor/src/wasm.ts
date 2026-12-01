// The compiler and the emulator, from crates/gc-web built by `npm run wasm`.

import init, { Emu, Project as WasmProject, check_cart, image_pens, text_problem } from "./pkg/gc_web.js";
import type { Files } from "./project";

export { Emu };

let ready: Promise<unknown> | null = null;

/** Load the WASM module once. Tests pass the module's bytes; the browser fetches it. */
export function loadWasm(bytes?: BufferSource): Promise<unknown> {
  ready ??= bytes ? init({ module_or_path: bytes }) : init();
  return ready;
}

export interface Diagnostic {
  file: string;
  message: string;
}

export interface Build {
  ok: boolean;
  rom: Uint8Array;
  /** Variables, scenes and events with their addresses (docs/studio.md). */
  map: string;
  source: string;
  summary: string;
  errors: Diagnostic[];
  warnings: Diagnostic[];
}

/** Compile a project with gc-studio, as `gcs studio build` does. */
export async function build(files: Files): Promise<Build> {
  await loadWasm();
  const p = new WasmProject();
  try {
    for (const [path, data] of files) p.add(path, data);
    const r = p.build();
    const plain = (ds: { file: string; message: string; free(): void }[]) =>
      ds.map((d) => {
        const out = { file: d.file, message: d.message };
        d.free();
        return out;
      });
    const out: Build = {
      ok: r.ok,
      rom: r.rom,
      map: r.map,
      source: r.source,
      summary: r.summary,
      errors: plain(r.errors),
      warnings: plain(r.warnings),
    };
    r.free();
    return out;
  } finally {
    p.free();
  }
}

/** An image converted to pens as a build converts it; `owner` is its background or sprite JSON. */
export async function imagePens(path: string, data: Uint8Array, owner: string) {
  await loadWasm();
  const r = image_pens(path, data, owner);
  const out = { w: r.w, h: r.h, px: r.px, frameW: r.frame_w, frameH: r.frame_h };
  r.free();
  return out;
}

/** Why a text box page doesn't fit, or "" (the compiler's own rule). Needs loadWasm first. */
export const textProblem = (page: string): string => text_problem(page);

/** "ok: NAME, program id XXXX" or "error: ..." for a cart image. */
export async function checkCart(rom: Uint8Array): Promise<string> {
  await loadWasm();
  return check_cart(rom);
}
