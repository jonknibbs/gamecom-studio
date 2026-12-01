// Editing scenes, actors and triggers. Every function returns a new project (project.ts):
// the files stay the source of truth, in the formats of schemas/.

import { type Project, readJson, withJson } from "./project";
import { roomCollision } from "./template";

export type Dir = "down" | "up" | "left" | "right";
export type Event = { id: string; type: string; [k: string]: unknown };

export interface Actor {
  name: string;
  sprite: string;
  x: number;
  y: number;
  direction?: Dir;
  solid?: boolean;
  visible?: boolean;
  scripts?: { interact?: Event[]; [k: string]: Event[] | undefined };
  [k: string]: unknown;
}

export interface Trigger {
  name: string;
  rect: { x: number; y: number; w: number; h: number };
  scripts?: { enter?: Event[]; leave?: Event[] };
}

export interface Scene {
  format: "gcs-scene";
  version: 1;
  id: string;
  name: string;
  type: string;
  world?: { x: number; y: number };
  background: string;
  collision?: string[];
  actors?: Record<string, Actor>;
  triggers?: Record<string, Trigger>;
  [k: string]: unknown;
}

export interface Frame {
  rect?: { x: number; y: number; w: number; h: number };
  sourceFrame?: number;
  origin: { x: number; y: number };
  duration: number;
}

export interface SpriteJson {
  id: string;
  name: string;
  source: string;
  hitbox: { x: number; y: number; w: number; h: number };
  animations: Record<string, { facings: Partial<Record<"all" | "down" | "up" | "side" | "left", Frame[]>> }>;
  [k: string]: unknown;
}

export interface ProjectJson {
  cart: { name: string; programId: string };
  start: { scene: string; x: number; y: number; direction?: Dir };
  player: { sprite: string; speed: number };
  [k: string]: unknown;
}

export const GRID_W = 25;
export const GRID_H = 20;

export const projectJson = (p: Project) => readJson(p, "project.json") as ProjectJson;

/** Every scene file, with its scene. */
export function sceneFiles(p: Project): { path: string; scene: Scene }[] {
  return [...p.files.keys()]
    .filter((k) => /^scenes\/[^/]+\.json$/.test(k))
    .sort()
    .map((path) => ({ path, scene: readJson(p, path) as Scene }))
    .filter((s) => s.scene?.id);
}

export function sceneById(p: Project, id: string): { path: string; scene: Scene } | undefined {
  return sceneFiles(p).find((s) => s.scene.id === id);
}

export function sprites(p: Project): SpriteJson[] {
  return [...p.files.keys()]
    .filter((k) => /^sprites\/[^/]+\.json$/.test(k))
    .sort()
    .map((k) => readJson(p, k) as SpriteJson)
    .filter((s) => s?.id);
}

export function backgrounds(p: Project): { id: string; name: string; source: string; json: unknown }[] {
  return [...p.files.keys()]
    .filter((k) => /^backgrounds\/[^/]+\.json$/.test(k))
    .sort()
    .map((k) => readJson(p, k) as { id: string; name: string; source: string })
    .filter((b) => b?.id)
    .map((b) => ({ ...b, json: b }));
}

/** An id not used anywhere in the project: `prefix_n`. */
export function newId(p: Project, prefix: string, taken: Set<string> = new Set()): string {
  const text = [...p.files.entries()]
    .filter(([k]) => k.endsWith(".json"))
    .map(([, v]) => new TextDecoder().decode(v))
    .join("\n");
  for (let n = 1; ; n++) {
    const id = `${prefix}_${n}`;
    if (!taken.has(id) && !text.includes(`"${id}"`)) return id;
  }
}

/** Apply `f` to a copy of the scene and write it back. */
export function updateScene(p: Project, sceneId: string, f: (s: Scene) => void): Project {
  const found = sceneById(p, sceneId);
  if (!found) return p;
  const s = structuredClone(found.scene);
  f(s);
  return withJson(p, found.path, s);
}

export function updateProjectJson(p: Project, f: (j: ProjectJson) => void): Project {
  const j = structuredClone(projectJson(p));
  f(j);
  return withJson(p, "project.json", j);
}

/** A file name for a scene: its name, lower case, made unique. */
function scenePath(p: Project, name: string): string {
  const stem = name.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_|_$/g, "") || "scene";
  for (let n = 1; ; n++) {
    const path = `scenes/${n === 1 ? stem : `${stem}_${n}`}.json`;
    if (!p.files.has(path)) return path;
  }
}

/** A new scene with the first background, placed right of the others in the world view. */
export function addScene(p: Project, name: string): { project: Project; id: string } {
  const id = newId(p, "sc");
  const bg = backgrounds(p)[0]?.id ?? "bg_room";
  const right = Math.max(-240, ...sceneFiles(p).map((s) => s.scene.world?.x ?? 0)) + 240;
  const scene: Scene = {
    format: "gcs-scene",
    version: 1,
    id,
    name,
    type: "topdown",
    world: { x: right, y: 0 },
    background: bg,
    collision: bg === "bg_room" ? roomCollision() : Array(GRID_H).fill(".".repeat(GRID_W)),
  };
  return { project: withJson(p, scenePath(p, name), scene), id };
}

/** Remove a scene. Refused (returns a reason) for the start scene. */
export function deleteScene(p: Project, id: string): Project | string {
  if (projectJson(p).start.scene === id) return "The game starts in this scene: pick another start scene first.";
  const found = sceneById(p, id);
  if (!found) return p;
  const files = new Map(p.files);
  files.delete(found.path);
  return { ...p, files };
}

export function setCell(s: Scene, cx: number, cy: number, solid: boolean) {
  const rows = s.collision ?? Array(GRID_H).fill(".".repeat(GRID_W));
  const row = rows[cy].split("");
  row[cx] = solid ? "#" : ".";
  rows[cy] = row.join("");
  s.collision = rows;
}

export const isSolid = (s: Scene, cx: number, cy: number) => s.collision?.[cy]?.[cx] === "#";

/** Add an actor with `sprite` at x, y; returns its id. */
export function addActor(p: Project, sceneId: string, sprite: string, x: number, y: number): { project: Project; id: string } {
  const id = newId(p, "a");
  const n = Object.keys(sceneById(p, sceneId)?.scene.actors ?? {}).length + 1;
  const project = updateScene(p, sceneId, (s) => {
    s.actors = { ...s.actors, [id]: { name: `Actor ${n}`, sprite, x, y, direction: "down" } };
  });
  return { project, id };
}

export function addTrigger(p: Project, sceneId: string, rect: Trigger["rect"]): { project: Project; id: string } {
  const id = newId(p, "t");
  const n = Object.keys(sceneById(p, sceneId)?.scene.triggers ?? {}).length + 1;
  const project = updateScene(p, sceneId, (s) => {
    s.triggers = { ...s.triggers, [id]: { name: `Trigger ${n}`, rect } };
  });
  return { project, id };
}

/** The destination of a trigger that is a plain door: its enter script is one scene change. */
export function doorOf(t: Trigger): { scene: string; x?: number; y?: number } | null | undefined {
  const enter = t.scripts?.enter;
  if (!enter?.length) return null; // no script: free to become a door
  if (enter.length === 1 && enter[0].type === "scene.change") {
    const e = enter[0] as Event & { scene: string; x?: number; y?: number };
    return { scene: e.scene, x: e.x, y: e.y };
  }
  return undefined; // a script of its own: not a plain door
}

/** Make a trigger a door to `scene`, arriving at x, y (or clear it with scene null). */
export function setDoor(p: Project, sceneId: string, triggerId: string, to: { scene: string; x: number; y: number } | null): Project {
  const eventId = newId(p, "e");
  return updateScene(p, sceneId, (s) => {
    const t = s.triggers?.[triggerId];
    if (!t) return;
    const old = t.scripts?.enter?.[0]?.id;
    t.scripts = { ...t.scripts };
    if (to) t.scripts.enter = [{ id: old ?? eventId, type: "scene.change", scene: to.scene, x: to.x, y: to.y, transition: "none" }];
    else delete t.scripts.enter;
  });
}

/** What an actor says when talked to, if its talk script is just that (one text box). */
export function speechOf(a: Actor): string | null | undefined {
  const s = a.scripts?.interact;
  if (!s?.length) return null;
  if (s.length === 1 && s[0].type === "text.show") return ((s[0] as Event & { pages: string[] }).pages ?? []).join("\n\n");
  return undefined;
}

/** Set the actor's talk script to saying `text` (pages split at blank lines); "" removes it. */
export function setSpeech(p: Project, sceneId: string, actorId: string, text: string): Project {
  const eventId = newId(p, "e");
  return updateScene(p, sceneId, (s) => {
    const a = s.actors?.[actorId];
    if (!a) return;
    const pages = text.split(/\n\s*\n/).map((t) => t.trim()).filter(Boolean);
    const old = a.scripts?.interact?.[0]?.id;
    a.scripts = { ...a.scripts };
    if (pages.length) a.scripts.interact = [{ id: old ?? eventId, type: "text.show", pages }];
    else delete a.scripts.interact;
  });
}
