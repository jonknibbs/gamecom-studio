// New projects. The blank template is one walled room with the player in it: the smallest
// project that builds and plays, to grow from. The player's sprite comes from the example.

import { encodePng, pens } from "./png";
import { type Project, readJson, withFile, withJson } from "./project";

const GRID_W = 25;
const GRID_H = 20;

/** A cart name from a project name: up to 9 plain characters, upper case, whole words if it can. */
export function cartNameFor(name: string): string {
  const all = name.toUpperCase().replace(/[^ -~]/g, "").trim();
  let s = all.slice(0, 9);
  if (all.length > 9 && all[9] !== " " && s.includes(" ")) s = s.slice(0, s.lastIndexOf(" "));
  return s.trim() || "GAME";
}

/** Is the cell at cx, cy a wall of the blank room? A gap in the right wall is a doorway. */
const wall = (cx: number, cy: number) =>
  (cx === 0 || cy === 0 || cy === GRID_H - 1 || cx === GRID_W - 1) && !(cx === GRID_W - 1 && cy >= 9 && cy <= 10);

/** The blank room: walls of brick in pens 2 and 3, a floor of pen 0 with pen 1 studs. */
export function roomPens() {
  return pens(200, 160, (x, y) => {
    if (wall(Math.floor(x / 8), Math.floor(y / 8))) return y % 4 === 0 || (x + 4 * (Math.floor(y / 4) % 2)) % 8 === 0 ? 3 : 2;
    return x % 16 === 8 && y % 16 === 8 ? 1 : 0;
  });
}

export function roomCollision(): string[] {
  return Array.from({ length: GRID_H }, (_, cy) =>
    Array.from({ length: GRID_W }, (_, cx) => (wall(cx, cy) ? "#" : ".")).join(""),
  );
}

/** A new project called `name`, with the example's hero as the player. */
export async function blankProject(name: string, example: Project): Promise<Project> {
  let p: Project = { name, files: new Map() };
  p = withJson(p, "project.json", {
    $schema: "../schemas/project.schema.json",
    format: "gcs-project",
    version: 1,
    cart: { name: cartNameFor(name), programId: "0000" },
    start: { scene: "sc_start", x: 100, y: 90, direction: "down" },
    player: { sprite: "sp_hero", speed: 1 },
    variables: {},
  });
  p = withFile(p, "backgrounds/room.png", await encodePng(roomPens(), false));
  p = withJson(p, "backgrounds/room.json", {
    format: "gcs-background",
    version: 1,
    id: "bg_room",
    name: "Room",
    source: "backgrounds/room.png",
  });
  p = withJson(p, "scenes/start.json", {
    format: "gcs-scene",
    version: 1,
    id: "sc_start",
    name: "Start",
    type: "topdown",
    world: { x: 0, y: 0 },
    background: "bg_room",
    collision: roomCollision(),
  });
  const hero = readJson(example, "sprites/hero.json");
  const heroPng = example.files.get("sprites/hero.png");
  if (!hero || !heroPng) throw new Error("the example's hero sprite is missing");
  p = withJson(p, "sprites/hero.json", hero);
  p = withFile(p, "sprites/hero.png", heroPng);
  return p;
}
