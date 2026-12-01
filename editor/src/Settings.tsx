// Project settings (project.json): the cart's name and id, where the game starts, the
// player's speed.

import { type Project, readJson, scenes, withJson } from "./project";

interface ProjectJson {
  cart: { name: string; programId: string; [k: string]: unknown };
  start: { scene: string; x: number; y: number; direction?: string };
  player: { sprite: string; speed: number };
  [k: string]: unknown;
}

const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 2, 2.5, 3];

export function Settings({ project, edit }: { project: Project; edit: (p: Project, tag?: string) => void }) {
  const j = readJson(project, "project.json") as ProjectJson | undefined;
  if (!j?.cart || !j.start || !j.player) return <p className="bad">project.json is missing or damaged.</p>;
  const set = (field: string, f: (j: ProjectJson) => void) => {
    const next = structuredClone(j);
    f(next);
    edit(withJson(project, "project.json", next), `settings:${field}`);
  };
  const nameOk = /^[ -~]{1,9}$/.test(j.cart.name);
  const idOk = /^[0-9A-F]{4}$/.test(j.cart.programId);
  return (
    <form className="settings" onSubmit={(e) => e.preventDefault()}>
      <h2>Game settings</h2>
      <label>
        Name on the cart
        <input value={j.cart.name} maxLength={9} onChange={(e) => set("name", (n) => (n.cart.name = e.target.value.toUpperCase()))} />
        {!nameOk && <span className="bad">1 to 9 plain letters, digits or symbols</span>}
      </label>
      <label>
        Program id
        <input
          value={j.cart.programId}
          maxLength={4}
          onChange={(e) => set("id", (n) => (n.cart.programId = e.target.value.toUpperCase()))}
        />
        <span className="hint">{idOk ? "4 hex digits; 0000 means the game doesn't save" : <span className="bad">4 hex digits, like 7A01</span>}</span>
      </label>
      <label>
        Start in
        <select value={j.start.scene} onChange={(e) => set("scene", (n) => (n.start.scene = e.target.value))}>
          {scenes(project).map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        Starting point
        <span className="pair">
          x <input type="number" min={0} max={199} value={j.start.x} onChange={(e) => set("x", (n) => (n.start.x = +e.target.value))} />
          y <input type="number" min={0} max={159} value={j.start.y} onChange={(e) => set("y", (n) => (n.start.y = +e.target.value))} />
        </span>
      </label>
      <label>
        Player speed (pixels a tick)
        <select value={j.player.speed} onChange={(e) => set("speed", (n) => (n.player.speed = +e.target.value))}>
          {(SPEEDS.includes(j.player.speed) ? SPEEDS : [...SPEEDS, j.player.speed].sort((a, b) => a - b)).map((s) => (
            <option key={s} value={s}>
              {s}
            </option>
          ))}
        </select>
      </label>
    </form>
  );
}
