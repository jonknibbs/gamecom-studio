// Play: the game in the emulator. Boots the BIOS, taps the Cartridge icon and waits for the
// game as fast as it can, then runs at the LCD's rate with the keyboard and the mouse.

import { useEffect, useRef, useState } from "react";
import type { Bios } from "./bios";
import { Emu } from "./wasm";

/** The emulator's frame rate (gc-core: 59.73 Hz). */
const FPS = 59.73;
const W = 200;
const H = 160;
/** Frames of the boot-and-launch sequence to run per animation frame while launching. */
const LAUNCH_CHUNK = 50;

// gc_core::button bits.
export const KEYS: Record<string, number> = {
  ArrowUp: 1 << 0,
  ArrowDown: 1 << 1,
  ArrowLeft: 1 << 2,
  ArrowRight: 1 << 3,
  Enter: 1 << 5, // Pause
  z: 1 << 7, // A
  x: 1 << 8, // B
  c: 1 << 9, // C
  v: 1 << 11, // D
};

export function Play({ rom, bios, scale = 3 }: { rom: Uint8Array; bios: Bios; scale?: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const emuRef = useRef<Emu | null>(null);
  const [status, setStatus] = useState("Starting the console…");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let emu: Emu;
    try {
      emu = new Emu(bios.internal, bios.kernel);
      emu.insert(0, rom);
    } catch (e) {
      setError(String(e));
      return;
    }
    emuRef.current = emu;
    const ctx = canvas.current!.getContext("2d")!;
    const image = ctx.createImageData(W, H);
    let buttons = 0;
    let launched = false;
    let raf = 0;
    let last = performance.now();
    let behind = 0;
    const draw = () => {
      image.data.set(emu.rgba());
      ctx.putImageData(image, 0, 0);
    };
    const tick = (now: number) => {
      if (!launched) {
        for (let i = 0; i < LAUNCH_CHUNK && !launched; i++) launched = emu.launch_step();
        setStatus(launched ? "" : `Starting the console… ${Math.round((emu.frames() / 1130) * 100)}%`);
        last = now;
      } else {
        behind += now - last;
        last = now;
        let n = 0;
        while (behind >= 1000 / FPS && n < 4) {
          emu.set_buttons(buttons);
          emu.frame();
          behind -= 1000 / FPS;
          n++;
        }
        if (behind > 4000 / FPS) behind = 0; // a long pause (another tab): don't race to catch up
      }
      draw();
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    const key = (down: boolean) => (e: KeyboardEvent) => {
      const bit = KEYS[e.key.length === 1 ? e.key.toLowerCase() : e.key];
      if (bit === undefined || (e.target as HTMLElement)?.closest?.("input, textarea, select")) return;
      e.preventDefault();
      buttons = down ? buttons | bit : buttons & ~bit;
    };
    const kd = key(true);
    const ku = key(false);
    const blur = () => (buttons = 0);
    window.addEventListener("keydown", kd);
    window.addEventListener("keyup", ku);
    window.addEventListener("blur", blur);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("keydown", kd);
      window.removeEventListener("keyup", ku);
      window.removeEventListener("blur", blur);
      emuRef.current = null;
      emu.free();
    };
  }, [rom, bios]);

  const stylus = (e: React.PointerEvent<HTMLCanvasElement>, down: boolean) => {
    const emu = emuRef.current;
    if (!emu) return;
    if (!down) return emu.release_stylus();
    const r = e.currentTarget.getBoundingClientRect();
    const x = Math.floor(((e.clientX - r.left) / r.width) * W);
    const y = Math.floor(((e.clientY - r.top) / r.height) * H);
    emu.press_stylus(Math.max(0, Math.min(W - 1, x)), Math.max(0, Math.min(H - 1, y)));
  };

  if (error) return <div className="error">The emulator couldn't start: {error}</div>;
  return (
    <div className="play">
      <canvas
        ref={canvas}
        width={W}
        height={H}
        style={{ width: W * scale, height: H * scale }}
        onPointerDown={(e) => stylus(e, true)}
        onPointerUp={(e) => stylus(e, false)}
        onPointerLeave={(e) => stylus(e, false)}
      />
      <div className="hint">{status || "Arrows: D-pad · Z: A · X: B · C: C · V: D · Enter: Pause · click: tap"}</div>
    </div>
  );
}
