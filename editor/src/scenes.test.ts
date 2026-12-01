import { beforeAll, describe, expect, it } from "vitest";
import {
  addActor,
  addScene,
  addTrigger,
  deleteScene,
  doorOf,
  isSolid,
  newId,
  projectJson,
  sceneById,
  setCell,
  setDoor,
  setSpeech,
  speechOf,
  updateScene,
} from "./model";
import { blankProject } from "./template";
import { example, haveWasm, initWasm, testBios } from "./testutil";
import { Emu, build, textProblem } from "./wasm";

describe("scene model", () => {
  it("makes ids no file uses", () => {
    const p = example();
    expect(newId(p, "sc")).toBe("sc_1");
    expect(newId(p, "e_m")).toBe("e_m_1");
    expect(newId(p, "sc", new Set(["sc_1"]))).toBe("sc_2");
  });

  it("adds and deletes scenes, but not the start scene", () => {
    const p = example();
    const { project: q, id } = addScene(p, "Cellar");
    const s = sceneById(q, id)!;
    expect(s.path).toBe("scenes/cellar.json");
    expect(s.scene.world!.x).toBe(480); // right of the garden at 240
    expect(addScene(q, "Cellar").project.files.has("scenes/cellar_2.json")).toBe(true);
    expect(deleteScene(q, "sc_room")).toMatch(/starts in this scene/);
    const r = deleteScene(q, id);
    expect(typeof r !== "string" && sceneById(r, id)).toBeUndefined();
  });

  it("paints walls", () => {
    const p = updateScene(example(), "sc_room", (s) => setCell(s, 5, 5, true));
    expect(isSolid(sceneById(p, "sc_room")!.scene, 5, 5)).toBe(true);
    const q = updateScene(p, "sc_room", (s) => setCell(s, 5, 5, false));
    expect(isSolid(sceneById(q, "sc_room")!.scene, 5, 5)).toBe(false);
  });

  it("makes doors and speech, and leaves real scripts alone", () => {
    const p = example();
    const room = sceneById(p, "sc_room")!.scene;
    expect(doorOf(room.triggers!.t_door)).toEqual({ scene: "sc_garden", x: 15, y: 83 });
    expect(speechOf(room.actors!.a_old_man)).toBeUndefined(); // a script of its own
    const { project: q, id } = addTrigger(p, "sc_room", { x: 10, y: 10, w: 8, h: 8 });
    expect(doorOf(sceneById(q, "sc_room")!.scene.triggers![id])).toBeNull();
    const r = setDoor(q, "sc_room", id, { scene: "sc_garden", x: 50, y: 60 });
    expect(doorOf(sceneById(r, "sc_room")!.scene.triggers![id])).toEqual({ scene: "sc_garden", x: 50, y: 60 });
    expect(doorOf(sceneById(setDoor(r, "sc_room", id, null), "sc_room")!.scene.triggers![id])).toBeNull();
    const { project: s, id: a } = addActor(p, "sc_room", "sp_old_man", 50, 50);
    const t = setSpeech(s, "sc_room", a, "Hello!\n\nSecond box.");
    const actor = sceneById(t, "sc_room")!.scene.actors![a];
    expect(actor.scripts!.interact![0]).toMatchObject({ type: "text.show", pages: ["Hello!", "Second box."] });
    expect(speechOf(actor)).toBe("Hello!\n\nSecond box.");
    expect(speechOf(sceneById(setSpeech(t, "sc_room", a, ""), "sc_room")!.scene.actors![a])).toBeNull();
  });
});

describe("a two-room game made in the editor", () => {
  beforeAll(initWasm);

  it.skipIf(!haveWasm)("checks text with the compiler's rule", () => {
    expect(textProblem("Hi!")).toBe("");
    expect(textProblem("1\n2\n3\n4")).toMatch(/4 lines/);
  });

  // What a new user does: New, add a scene, draw a door in the doorway and point it at the
  // new scene, put someone there who says something. Then it must build and play.
  it.skipIf(!haveWasm)("builds and plays: through the door, then talk", async () => {
    let p = await blankProject("Two rooms", example());
    const garden = addScene(p, "Garden");
    p = garden.project;
    const door = addTrigger(p, "sc_start", { x: 196, y: 72, w: 4, h: 16 }); // the right wall's gap
    p = setDoor(door.project, "sc_start", door.id, { scene: garden.id, x: 30, y: 84 });
    const npc = addActor(p, garden.id, "sp_hero", 70, 84);
    p = setSpeech(npc.project, garden.id, npc.id, "Welcome to the garden!");
    expect(projectJson(p).start.scene).toBe("sc_start");
    const r = await build(p.files);
    expect(r.errors).toEqual([]);
    expect(r.summary).toMatch(/2 scenes/);

    const bios = testBios();
    if (!bios) return;
    const emu = new Emu(bios.internal, bios.kernel);
    emu.insert(0, r.rom);
    while (!emu.launch_step());
    const x = () => emu.peek(0xe102); // the player's hitbox x
    const hold = (buttons: number, frames: number) => {
      emu.set_buttons(buttons);
      for (let i = 0; i < frames; i++) emu.frame();
      emu.set_buttons(0);
      for (let i = 0; i < 4; i++) emu.frame();
    };
    // The player's feet start a row below the doorway (y 72-87): up a little, then right.
    hold(1 << 0, 6);
    emu.set_buttons(1 << 3);
    let through = false;
    for (let i = 0; i < 300 && !through; i++) {
      const before = x();
      emu.frame();
      through = x() < before - 50; // back at the arrival point, x 30
    }
    expect(through).toBe(true);
    expect(x()).toBe(25); // arrived at 30 (origin), hitbox 5 to the left
    hold(1 << 3, 120); // on, into the NPC
    expect(emu.peek(0xe019)).toBe(0); // no text yet
    hold(1 << 7, 2); // A
    expect(emu.peek(0xe019)).not.toBe(0); // the text box is open
    emu.free();
  });
});
