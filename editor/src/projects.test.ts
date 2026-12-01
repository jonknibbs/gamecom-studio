import { beforeAll, describe, expect, it } from "vitest";
import { LIMIT, apply, changedPaths, redo, start, undo } from "./history";
import { encodePng, pens } from "./png";
import { type Project, readJson, withJson } from "./project";
import { projectFromZip, projectZip } from "./storage";
import { blankProject, cartNameFor, roomCollision } from "./template";
import { example, haveWasm, initWasm, testBios } from "./testutil";
import { Emu, build } from "./wasm";
import { crc32, readZip, writeZip } from "./zip";

const named = (p: Project, name: string) => withJson(p, "project.json", { ...(readJson(p, "project.json") as object), n: name });

describe("history", () => {
  it("undoes and redoes, and a new edit drops the redo steps", () => {
    const a = example();
    const [b, c, d] = ["b", "c", "d"].map((n) => named(a, n));
    let h = apply(apply(start(a), b), c);
    expect(h.past).toEqual([a, b]);
    h = undo(h);
    expect(h.present).toBe(b);
    h = redo(h);
    expect(h.present).toBe(c);
    h = apply(undo(h), d);
    expect(h.future).toEqual([]);
    expect(undo(undo(undo(undo(h)))).present).toBe(a);
    expect(redo(h)).toBe(h);
  });

  it("merges a run of edits with the same tag into one step", () => {
    const a = example();
    let h = start(a);
    for (const n of ["x", "xy", "xyz"]) h = apply(h, named(a, n), "settings:name");
    expect(h.past.length).toBe(1);
    h = apply(h, named(a, "other"), "settings:id");
    expect(h.past.length).toBe(2);
    expect(undo(undo(h)).present).toBe(a);
  });

  it("keeps a limited number of steps", () => {
    let h = start(example());
    for (let i = 0; i < LIMIT + 20; i++) h = apply(h, named(h.present, String(i)));
    expect(h.past.length).toBe(LIMIT);
  });

  it("finds changed, added and removed files", () => {
    const a = example();
    const b = withJson(a, "scenes/new.json", {});
    const files = new Map(b.files);
    files.delete("icon.png");
    files.set("project.json", new Uint8Array(a.files.get("project.json")!)); // same bytes, new array
    expect(changedPaths(a, { ...b, files })).toEqual(["icon.png", "scenes/new.json"]);
  });
});

describe("zip", () => {
  it("round-trips a project, in a folder named after it", async () => {
    const p = example();
    const zip = await projectZip(p);
    const raw = await readZip(zip);
    expect([...raw.keys()]).toContain("demo/scenes/room.json");
    const back = await projectFromZip("x.zip", zip);
    expect(back.name).toBe("demo");
    expect(changedPaths(p, back)).toEqual([]);
  });

  it("finds a project at the top of a zip, and skips hidden files", async () => {
    const zip = await writeZip([
      ["project.json", new Uint8Array([123, 125])],
      [".git/HEAD", new Uint8Array([1])],
      ["scenes/a.json", new Uint8Array([1, 2])],
    ]);
    const p = await projectFromZip("mine.zip", zip);
    expect(p.name).toBe("mine");
    expect([...p.files.keys()].sort()).toEqual(["project.json", "scenes/a.json"]);
    await expect(projectFromZip("x.zip", await writeZip([["readme.txt", new Uint8Array()]]))).rejects.toThrow(/no project.json/);
    await expect(readZip(new Uint8Array(100))).rejects.toThrow(/not a zip/);
  });

  it("computes CRC-32", () => {
    expect(crc32(new TextEncoder().encode("123456789"))).toBe(0xcbf43926);
  });
});

describe("new projects", () => {
  beforeAll(initWasm);

  it("names carts", () => {
    expect(cartNameFor("My great game")).toBe("MY GREAT");
    expect(cartNameFor("Smoke test")).toBe("SMOKE");
    expect(cartNameFor("Adventureland")).toBe("ADVENTURE");
    expect(cartNameFor("café")).toBe("CAF");
    expect(cartNameFor("  ")).toBe("GAME");
  });

  it("draws a room whose collision has 20 rows of 25", () => {
    const rows = roomCollision();
    expect(rows.length).toBe(20);
    expect(rows.every((r) => r.length === 25)).toBe(true);
    expect(rows[9].endsWith(".")).toBe(true); // the doorway
  });

  it.skipIf(!haveWasm)("compiles, with art from the PNG encoder", async () => {
    const p = await blankProject("Test game", example());
    const r = await build(p.files);
    expect(r.errors).toEqual([]);
    expect(r.summary).toMatch(/^TEST GAME: 1 scenes/);
    // An encoded background using all four pens (bands of 0-3) builds too.
    const bands = await encodePng(pens(200, 160, (x) => Math.floor(x / 50)), false);
    const q = new Map(p.files);
    q.set("backgrounds/room.png", bands);
    expect((await build(q)).ok).toBe(true);

    const bios = testBios();
    if (!bios) return;
    const emu = new Emu(bios.internal, bios.kernel);
    emu.insert(0, r.rom);
    while (!emu.launch_step());
    expect(emu.peek(0xe100) & 1).toBe(1); // the player is there
    const pensOnScreen = new Set(emu.pens());
    expect(pensOnScreen.size).toBeGreaterThanOrEqual(3); // the room is drawn
    emu.free();
  });
});
