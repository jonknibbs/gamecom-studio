import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import { INTERNAL_SIZE, KERNEL_SIZE, classify } from "./bios";
import { type Project, cartName, filesIn, fromPickedFolder, readJson, scenes, withJson } from "./project";
import { Emu, build, checkCart, loadWasm } from "./wasm";

const ROOT = join(__dirname, "..", "..");

/** A project folder read from disk, as the editor holds it. */
function readFolder(dir: string): Project {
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

const example = () => readFolder(join(ROOT, "examples", "demo"));

describe("project model", () => {
  it("reads and replaces files without changing the original", () => {
    const p = example();
    expect(cartName(p)).toBe("DEMO");
    expect(scenes(p).map((s) => s.id)).toEqual(["sc_garden", "sc_room"]);
    expect(filesIn(p, "sprites")).toContain("sprites/hero.json");
    const q = withJson(p, "project.json", { ...(readJson(p, "project.json") as object), cart: { name: "OTHER" } });
    expect(cartName(q)).toBe("OTHER");
    expect(cartName(p)).toBe("DEMO");
  });

  it("drops the folder name, build output and hidden files from a picked folder", async () => {
    const f = (path: string) => Object.assign(new File(["x"], path.split("/").pop()!), { webkitRelativePath: path });
    const p = await fromPickedFolder([f("game/project.json"), f("game/scenes/a.json"), f("game/build/game.tgc"), f("game/.git/HEAD")]);
    expect(p.name).toBe("game");
    expect([...p.files.keys()].sort()).toEqual(["project.json", "scenes/a.json"]);
  });
});

describe("bios", () => {
  it("tells the dumps apart by size", () => {
    const i = { name: "a", data: new Uint8Array(INTERNAL_SIZE) };
    const k = { name: "b", data: new Uint8Array(KERNEL_SIZE) };
    expect(classify([k, i])).toEqual({ internal: i.data, kernel: k.data });
    expect(classify([i])).toMatch(/external BIOS ROM is missing/);
    expect(classify([])).toMatch(/are missing/);
    expect(classify([i, { name: "Centipede.tgc", data: k.data }])).toMatch(/external BIOS ROM is missing/);
  });
});

describe("wasm (npm run wasm builds it)", () => {
  const pkg = join(__dirname, "pkg", "gc_web_bg.wasm");
  beforeAll(async () => {
    if (existsSync(pkg)) await loadWasm(readFileSync(pkg));
  });

  it.skipIf(!existsSync(pkg))("compiles the example like the CLI", async () => {
    const r = await build(example().files);
    expect(r.errors).toEqual([]);
    expect(r.ok).toBe(true);
    expect(r.summary).toMatch(/^DEMO: 2 scenes/);
    expect(await checkCart(r.rom)).toMatch(/^ok: DEMO/);
    expect(JSON.parse(r.map).variables.v_talks.address).toBe("E502");
    const broken = withJson(example(), "scenes/room.json", { format: "gcs-scene" });
    const b = await build(broken.files);
    expect(b.ok).toBe(false);
    expect(b.errors[0].file).toBe("scenes/room.json");
  });

  // The BIOS is the user's own; tests use the emulator repo's copy when it's there.
  const roms = join(ROOT, "..", "Game.com Recomp", "Roms");
  const dumps = existsSync(roms)
    ? readdirSync(roms)
        .filter((n) => !n.endsWith(".tgc"))
        .map((n) => ({ name: n, data: new Uint8Array(readFileSync(join(roms, n))) }))
    : [];
  const bios = classify(dumps);

  it.skipIf(!existsSync(pkg) || typeof bios === "string")("launches the example and takes input", async () => {
    if (typeof bios === "string") return;
    const r = await build(example().files);
    const emu = new Emu(bios.internal, bios.kernel);
    emu.insert(0, r.rom);
    while (!emu.launch_step());
    expect(emu.peek(0xe102)).toBe(40); // the player's x
    emu.set_buttons(1 << 3); // right
    for (let i = 0; i < 30; i++) emu.frame();
    expect(emu.peek(0xe102)).toBeGreaterThan(60);
    expect(emu.rgba().length).toBe(200 * 160 * 4);
    emu.free();
  });
});
