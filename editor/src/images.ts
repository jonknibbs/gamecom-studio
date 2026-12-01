// Pictures for the editor's views, converted by the compiler itself (gc-web image_pens), so
// the canvas shows the pens the cart will have.

import type { Dir, Frame, SpriteJson } from "./model";
import type { Project } from "./project";
import { imagePens } from "./wasm";

export interface Pens {
  w: number;
  h: number;
  px: Uint8Array;
  /** Aseprite: each frame's size, frames side by side. */
  frameW: number;
  frameH: number;
}

/** The LCD's look for pens 0-3 (gc-core's colours with the engine's palette). */
export const LCD: [number, number, number][] = [
  [0xdf, 0xff, 0x8f],
  [0x6f, 0x8f, 0x4f],
  [0x0f, 0x4f, 0x2f],
  [0x00, 0x00, 0x00],
];

const cache = new WeakMap<Uint8Array, Map<string, Promise<Pens | string>>>();

/** A file's pens with the import settings of `owner` (its background or sprite JSON). */
export function pensOf(p: Project, path: string, owner: unknown): Promise<Pens | string> {
  const data = p.files.get(path);
  if (!data) return Promise.resolve(`${path} is missing`);
  const key = JSON.stringify((owner as { import?: unknown })?.import ?? null);
  let byImport = cache.get(data);
  if (!byImport) cache.set(data, (byImport = new Map()));
  let r = byImport.get(key);
  if (!r) {
    r = imagePens(path, data, JSON.stringify(owner ?? {})).catch((e) => `${path}: ${e}`);
    byImport.set(key, r);
  }
  return r;
}

/** Pens as RGBA: the LCD colours, pen 0 see-through if `transparent`. */
export function toRgba(px: Uint8Array, transparent: boolean): Uint8ClampedArray {
  const out = new Uint8ClampedArray(px.length * 4);
  px.forEach((v, i) => {
    const [r, g, b] = LCD[v & 3];
    out.set([r, g, b, transparent && v === 0 ? 0 : 255], i * 4);
  });
  return out;
}

/** A canvas holding an image (for drawImage). */
export function bitmap(w: number, h: number, rgba: Uint8ClampedArray): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  c.getContext("2d")!.putImageData(new ImageData(rgba as Uint8ClampedArray<ArrayBuffer>, w, h), 0, 0);
  return c;
}

/**
 * The frame an actor shows standing (animation `idle`, else the first) facing `dir`, as the
 * compiler picks it: `all`, or `side` (mirrored for left unless there is `left`), `down` and
 * `up` falling back to `side`.
 */
export function standingFrame(s: SpriteJson, dir: Dir, animation = "idle"): { frame: Frame; mirror: boolean } | undefined {
  const anim = s.animations[animation] ?? s.animations.idle ?? Object.values(s.animations)[0];
  if (!anim) return undefined;
  const f = anim.facings;
  let set: Frame[] | undefined;
  let mirror = false;
  if (f.all) set = f.all;
  else if (dir === "left" && f.left) set = f.left;
  else if (dir === "left") (set = f.side), (mirror = true);
  else if (dir !== "right" && f[dir]) set = f[dir];
  else set = f.side;
  return set?.[0] && { frame: set[0], mirror };
}

/** The rectangle of a frame in its sprite's pens. */
export function frameRect(frame: Frame, pens: Pens): { x: number; y: number; w: number; h: number } {
  if (frame.rect) return frame.rect;
  const n = frame.sourceFrame ?? 0;
  return { x: n * pens.frameW, y: 0, w: pens.frameW, h: pens.frameH };
}

/** Cut a frame out as RGBA (mirrored if asked), pen 0 see-through. */
export function frameRgba(pens: Pens, r: { x: number; y: number; w: number; h: number }, mirror: boolean): Uint8ClampedArray {
  const px = new Uint8Array(r.w * r.h);
  for (let y = 0; y < r.h; y++)
    for (let x = 0; x < r.w; x++) {
      const sx = r.x + (mirror ? r.w - 1 - x : x);
      const sy = r.y + y;
      px[y * r.w + x] = sx < pens.w && sy < pens.h ? pens.px[sy * pens.w + sx] : 0;
    }
  return toRgba(px, true);
}
