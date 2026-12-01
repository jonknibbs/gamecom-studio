// Helpers for the tests (Node only).

import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { type Bios, classify } from "./bios";
import type { Project } from "./project";
import { loadWasm } from "./wasm";

export const ROOT = join(__dirname, "..", "..");

/** A project folder read from disk, as the editor holds it. */
export function readFolder(dir: string): Project {
  const files = new Map<string, Uint8Array>();
  const walk = (rel: string) => {
    for (const name of readdirSync(join(dir, rel))) {
      const r = rel ? `${rel}/${name}` : name;
      if (statSync(join(dir, r)).isDirectory()) {
        if (name !== "build") walk(r);
      } else files.set(r, new Uint8Array(readFileSync(join(dir, r))));
    }
  };
  walk("");
  return { name: "demo", files };
}

export const example = () => readFolder(join(ROOT, "examples", "demo"));

const PKG = join(__dirname, "pkg", "gc_web_bg.wasm");
/** Whether `npm run wasm` has built the module. */
export const haveWasm = existsSync(PKG);
export const initWasm = () => (haveWasm ? loadWasm(readFileSync(PKG)) : Promise.resolve());

/** The BIOS from the emulator repo's Roms folder, if it's there. */
export function testBios(): Bios | undefined {
  const roms = join(ROOT, "..", "Game.com Recomp", "Roms");
  if (!existsSync(roms)) return undefined;
  const b = classify(readdirSync(roms).map((n) => ({ name: n, data: new Uint8Array(readFileSync(join(roms, n))) })));
  return typeof b === "string" ? undefined : b;
}
