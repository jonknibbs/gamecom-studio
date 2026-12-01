// A small PNG encoder for art the editor makes (templates, later the pixel editor): pens as
// 8-bit grey plus alpha, the same greys as gc-studio's encode_png, so imports read back the
// same pens.

import { crc32 } from "./zip";

/** The grey each pen is drawn as in project images (gc_studio::image::GREYS). */
export const GREYS = [255, 170, 85, 0];

/** A pen image: w x h pens (0-3), row by row. */
export interface Pens {
  w: number;
  h: number;
  px: Uint8Array;
}

export function pens(w: number, h: number, f: (x: number, y: number) => number): Pens {
  const px = new Uint8Array(w * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px[y * w + x] = f(x, y);
  return { w, h, px };
}

async function zlib(data: Uint8Array): Promise<Uint8Array> {
  const out = new Response(new Blob([data as BlobPart]).stream().pipeThrough(new CompressionStream("deflate")));
  return new Uint8Array(await out.arrayBuffer());
}

function chunk(type: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length);
  const v = new DataView(out.buffer);
  v.setUint32(0, data.length);
  for (let i = 0; i < 4; i++) out[4 + i] = type.charCodeAt(i);
  out.set(data, 8);
  v.setUint32(8 + data.length, crc32(out.subarray(4, 8 + data.length)));
  return out;
}

/** Encode pens; with `transparent`, pen 0 is see-through (sprites). */
export async function encodePng(p: Pens, transparent: boolean): Promise<Uint8Array> {
  const ihdr = new Uint8Array(13);
  const v = new DataView(ihdr.buffer);
  v.setUint32(0, p.w);
  v.setUint32(4, p.h);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 4; // grey + alpha
  const raw = new Uint8Array(p.h * (1 + 2 * p.w));
  for (let y = 0; y < p.h; y++) {
    const row = y * (1 + 2 * p.w);
    for (let x = 0; x < p.w; x++) {
      const pen = p.px[y * p.w + x];
      raw[row + 1 + 2 * x] = GREYS[pen];
      raw[row + 2 + 2 * x] = transparent && pen === 0 ? 0 : 255;
    }
  }
  const parts = [
    new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", await zlib(raw)),
    chunk("IEND", new Uint8Array()),
  ];
  const out = new Uint8Array(parts.reduce((n, c) => n + c.length, 0));
  let at = 0;
  for (const c of parts) {
    out.set(c, at);
    at += c.length;
  }
  return out;
}
