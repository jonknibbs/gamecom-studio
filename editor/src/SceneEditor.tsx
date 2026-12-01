// The scene editor: the scene drawn as the cart will draw it, with tools to place actors,
// paint walls (the collision grid) and draw triggers, and an inspector for what's selected.

import { useEffect, useMemo, useRef, useState } from "react";
import { type Pens, bitmap, frameRect, frameRgba, pensOf, standingFrame, toRgba } from "./images";
import {
  type Actor,
  type Dir,
  GRID_H,
  GRID_W,
  type Scene,
  type SpriteJson,
  addActor,
  addTrigger,
  backgrounds,
  deleteScene,
  doorOf,
  isSolid,
  projectJson,
  sceneById,
  sceneFiles,
  setCell,
  setDoor,
  setSpeech,
  speechOf,
  sprites,
  updateProjectJson,
  updateScene,
} from "./model";
import type { Project } from "./project";
import { textProblem } from "./wasm";

type Tool = "select" | "walls" | "trigger";
type Selection = { kind: "actor" | "trigger"; id: string } | { kind: "start" } | null;
type Box = { x: number; y: number; w: number; h: number };
type Edit = (p: Project, tag?: string) => void;

const DIRS: Dir[] = ["down", "up", "left", "right"];
const W = 200;
const H = 160;

interface Props {
  project: Project;
  sceneId: string;
  edit: Edit;
  /** Called when the scene is deleted. */
  onClose: () => void;
}

/** Where a sprite's standing frame is drawn for an actor at x, y, and its picture. */
interface Placed extends Box {
  picture?: HTMLCanvasElement;
}

export function SceneEditor({ project, sceneId, edit, onClose }: Props) {
  const found = sceneById(project, sceneId);
  const scene = found?.scene;
  const pj = projectJson(project);
  const [tool, setTool] = useState<Tool>("select");
  const [sel, setSel] = useState<Selection>(null);
  const [showWalls, setShowWalls] = useState(true);
  const [zoom, setZoom] = useState(3);
  const [problem, setProblem] = useState<string | null>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const strokes = useRef(0);
  const drag = useRef<
    | { kind: "move"; sel: NonNullable<Selection>; dx: number; dy: number; tag: string }
    | { kind: "resize"; id: string; tag: string }
    | { kind: "walls"; solid: boolean; tag: string }
    | { kind: "trigger"; x0: number; y0: number }
    | null
  >(null);
  const [preview, setPreview] = useState<Box | null>(null);

  // Pictures: the background and every sprite, converted by the compiler.
  const [bg, setBg] = useState<Pens | string | null>(null);
  const [spritePens, setSpritePens] = useState<Map<string, Pens>>(new Map());
  const spriteList = useMemo(() => sprites(project), [project]);
  const bgJson = backgrounds(project).find((b) => b.id === scene?.background);
  useEffect(() => {
    let live = true;
    if (bgJson) pensOf(project, bgJson.source, bgJson.json).then((r) => live && setBg(r));
    else setBg(`there is no background "${scene?.background}"`);
    Promise.all(spriteList.map(async (s) => [s.id, await pensOf(project, s.source, s)] as const)).then((all) => {
      if (live) setSpritePens(new Map(all.filter((e): e is [string, Pens] => typeof e[1] !== "string")));
    });
    return () => {
      live = false;
    };
    // bgJson is rebuilt every render; the project and the background's id say when it changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project, spriteList, scene?.background]);

  const bgPicture = useMemo(() => (bg && typeof bg !== "string" ? bitmap(bg.w, bg.h, toRgba(bg.px, false)) : null), [bg]);

  /** Where an actor (or the start) is drawn, as the engine draws its standing frame. */
  const pictures = useRef(new Map<string, HTMLCanvasElement>());
  const place = (spriteId: string, x: number, y: number, dir: Dir, anim?: string): Placed => {
    const s = spriteList.find((s) => s.id === spriteId);
    const pens = spritePens.get(spriteId);
    const sf = s && standingFrame(s, dir, anim);
    if (!s || !pens || !sf) return { x: x - 4, y: y - 8, w: 8, h: 8 };
    const r = frameRect(sf.frame, pens);
    const { x: ox, y: oy } = sf.frame.origin;
    const key = `${spriteId}|${r.x},${r.y},${r.w},${r.h}|${sf.mirror}`;
    let picture = pictures.current.get(key);
    if (!picture) pictures.current.set(key, (picture = bitmap(r.w, r.h, frameRgba(pens, r, sf.mirror))));
    // Mirrored frames are reflected about the origin, as the compiler does.
    return { x: sf.mirror ? x + ox - r.w : x - ox, y: y - oy, w: r.w, h: r.h, picture };
  };
  useEffect(() => pictures.current.clear(), [spritePens]);

  const isStartScene = pj.start.scene === sceneId;
  const actors = Object.entries(scene?.actors ?? {});
  const triggers = Object.entries(scene?.triggers ?? {});

  /** Things under the pointer, topmost first. */
  const boxes = (): { sel: NonNullable<Selection>; box: Box }[] => [
    ...(isStartScene ? [{ sel: { kind: "start" as const }, box: place(pj.player.sprite, pj.start.x, pj.start.y, pj.start.direction ?? "down") }] : []),
    ...actors
      .slice()
      .reverse()
      .map(([id, a]) => ({ sel: { kind: "actor" as const, id }, box: place(a.sprite, a.x, a.y, a.direction ?? "down", a.animation as string) })),
    ...triggers.map(([id, t]) => ({ sel: { kind: "trigger" as const, id }, box: t.rect })),
  ];

  // Draw.
  useEffect(() => {
    const c = canvas.current;
    if (!c || !scene) return;
    const ctx = c.getContext("2d")!;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.imageSmoothingEnabled = false;
    ctx.clearRect(0, 0, c.width, c.height);
    ctx.scale(zoom, zoom);
    if (bgPicture) ctx.drawImage(bgPicture, 0, 0);
    if (showWalls)
      for (let cy = 0; cy < GRID_H; cy++)
        for (let cx = 0; cx < GRID_W; cx++)
          if (isSolid(scene, cx, cy)) {
            ctx.fillStyle = "rgba(220, 40, 40, 0.35)";
            ctx.fillRect(cx * 8, cy * 8, 8, 8);
          }
    for (const [id, t] of triggers) {
      const r = t.rect;
      ctx.fillStyle = doorOf(t) ? "rgba(40, 110, 230, 0.35)" : "rgba(200, 130, 20, 0.35)";
      ctx.fillRect(r.x, r.y, r.w, r.h);
      ctx.strokeStyle = sel?.kind === "trigger" && sel.id === id ? "#fff" : "rgba(40, 110, 230, 0.9)";
      ctx.lineWidth = 1 / zoom;
      ctx.strokeRect(r.x, r.y, r.w, r.h);
      if (sel?.kind === "trigger" && sel.id === id) {
        ctx.fillStyle = "#fff";
        ctx.fillRect(r.x + r.w - 3, r.y + r.h - 3, 3, 3); // the resize handle
      }
    }
    const draw = (b: Placed, selected: boolean, colour: string) => {
      if (b.picture) ctx.drawImage(b.picture, b.x, b.y);
      else {
        ctx.fillStyle = colour;
        ctx.fillRect(b.x, b.y, b.w, b.h);
      }
      if (selected) {
        ctx.strokeStyle = "#fff";
        ctx.lineWidth = 1 / zoom;
        ctx.setLineDash([2 / zoom, 2 / zoom]);
        ctx.strokeRect(b.x - 1, b.y - 1, b.w + 2, b.h + 2);
        ctx.setLineDash([]);
      }
    };
    for (const [id, a] of actors)
      draw(place(a.sprite, a.x, a.y, a.direction ?? "down", a.animation as string), sel?.kind === "actor" && sel.id === id, "#c33");
    if (isStartScene) {
      const b = place(pj.player.sprite, pj.start.x, pj.start.y, pj.start.direction ?? "down");
      draw(b, sel?.kind === "start", "#33c");
      ctx.fillStyle = "rgba(255, 255, 255, 0.9)";
      ctx.font = "5px system-ui";
      ctx.fillText("start", b.x, b.y - 1);
    }
    if (preview) {
      ctx.strokeStyle = "#fff";
      ctx.lineWidth = 1 / zoom;
      ctx.strokeRect(preview.x, preview.y, preview.w, preview.h);
    }
  });

  if (!scene || !found) return <p className="bad">This scene is missing.</p>;

  const at = (e: React.PointerEvent) => {
    const r = e.currentTarget.getBoundingClientRect();
    return {
      x: Math.max(0, Math.min(W - 1, Math.floor(((e.clientX - r.left) / r.width) * W))),
      y: Math.max(0, Math.min(H - 1, Math.floor(((e.clientY - r.top) / r.height) * H))),
    };
  };
  const inside = (b: Box, x: number, y: number) => x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h;

  const down = (e: React.PointerEvent<HTMLCanvasElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    const { x, y } = at(e);
    const n = ++strokes.current;
    if (tool === "walls") {
      const solid = !isSolid(scene, x >> 3, y >> 3);
      drag.current = { kind: "walls", solid, tag: `walls:${n}` };
      edit(updateScene(project, sceneId, (s) => setCell(s, x >> 3, y >> 3, solid)), `walls:${n}`);
      return;
    }
    if (tool === "trigger") {
      drag.current = { kind: "trigger", x0: x, y0: y };
      setPreview({ x, y, w: 1, h: 1 });
      return;
    }
    if (sel?.kind === "trigger") {
      const r = scene.triggers?.[sel.id]?.rect;
      if (r && x >= r.x + r.w - 3 && x < r.x + r.w + 1 && y >= r.y + r.h - 3 && y < r.y + r.h + 1) {
        drag.current = { kind: "resize", id: sel.id, tag: `resize:${n}` };
        return;
      }
    }
    const hit = boxes().find((b) => inside(b.box, x, y));
    setSel(hit?.sel ?? null);
    if (!hit) return;
    const origin =
      hit.sel.kind === "start"
        ? { x: pj.start.x, y: pj.start.y }
        : hit.sel.kind === "actor"
          ? scene.actors![hit.sel.id]
          : scene.triggers![hit.sel.id].rect;
    drag.current = { kind: "move", sel: hit.sel, dx: x - origin.x, dy: y - origin.y, tag: `move:${n}` };
  };

  const move = (e: React.PointerEvent<HTMLCanvasElement>) => {
    const d = drag.current;
    if (!d) return;
    const { x, y } = at(e);
    if (d.kind === "walls") {
      if (isSolid(scene, x >> 3, y >> 3) !== d.solid) edit(updateScene(project, sceneId, (s) => setCell(s, x >> 3, y >> 3, d.solid)), d.tag);
    } else if (d.kind === "trigger") {
      setPreview({ x: Math.min(d.x0, x), y: Math.min(d.y0, y), w: Math.abs(x - d.x0) + 1, h: Math.abs(y - d.y0) + 1 });
    } else if (d.kind === "resize") {
      edit(
        updateScene(project, sceneId, (s) => {
          const r = s.triggers![d.id].rect;
          r.w = Math.max(1, x - r.x + 1);
          r.h = Math.max(1, y - r.y + 1);
        }),
        d.tag,
      );
    } else {
      const nx = x - d.dx;
      const ny = y - d.dy;
      if (d.sel.kind === "start") edit(updateProjectJson(project, (j) => ((j.start.x = nx), (j.start.y = ny))), d.tag);
      else if (d.sel.kind === "actor") {
        const id = d.sel.id;
        edit(updateScene(project, sceneId, (s) => ((s.actors![id].x = nx), (s.actors![id].y = ny))), d.tag);
      } else {
        const id = d.sel.id;
        edit(updateScene(project, sceneId, (s) => ((s.triggers![id].rect.x = Math.max(0, nx)), (s.triggers![id].rect.y = Math.max(0, ny)))), d.tag);
      }
    }
  };

  const up = () => {
    const d = drag.current;
    drag.current = null;
    if (d?.kind === "trigger" && preview) {
      const r = preview.w < 3 && preview.h < 3 ? { x: preview.x, y: preview.y, w: 16, h: 16 } : preview;
      const { project: p, id } = addTrigger(project, sceneId, r);
      edit(p);
      setSel({ kind: "trigger", id });
      setTool("select");
    }
    setPreview(null);
  };

  const remove = () => {
    if (sel?.kind === "actor" || sel?.kind === "trigger") {
      const id = sel.id;
      edit(
        updateScene(project, sceneId, (s) => {
          if (sel.kind === "actor") delete s.actors![id];
          else delete s.triggers![id];
        }),
      );
      setSel(null);
    }
  };

  const keyDown = (e: React.KeyboardEvent) => {
    if ((e.key === "Delete" || e.key === "Backspace") && !(e.target as HTMLElement).closest("input, textarea, select")) {
      e.preventDefault();
      remove();
    }
  };

  const otherSprites = spriteList.filter((s) => s.id !== pj.player.sprite);

  return (
    <div className="scene-editor" tabIndex={-1} onKeyDown={keyDown}>
      <div className="canvas-col">
        <div className="tools">
          {(["select", "walls", "trigger"] as Tool[]).map((t) => (
            <button key={t} className={tool === t ? "on" : ""} onClick={() => setTool(t)} title={TOOL_HELP[t]}>
              {TOOL_NAME[t]}
            </button>
          ))}
          <button
            onClick={() => {
              const sprite = (otherSprites[0] ?? spriteList[0])?.id;
              if (!sprite) return setProblem("Add a sprite first.");
              const { project: p, id } = addActor(project, sceneId, sprite, 100, 80);
              edit(p);
              setSel({ kind: "actor", id });
              setTool("select");
            }}
          >
            + Actor
          </button>
          <label className="check">
            <input type="checkbox" checked={showWalls} onChange={(e) => setShowWalls(e.target.checked)} /> walls
          </label>
          <select value={zoom} onChange={(e) => setZoom(+e.target.value)} title="Zoom">
            {[2, 3, 4, 5].map((z) => (
              <option key={z} value={z}>
                {z}×
              </option>
            ))}
          </select>
        </div>
        <canvas
          ref={canvas}
          width={W * zoom}
          height={H * zoom}
          className={`scene-canvas tool-${tool}`}
          onPointerDown={down}
          onPointerMove={move}
          onPointerUp={up}
        />
        <p className="hint">{typeof bg === "string" ? <span className="bad">{bg}</span> : TOOL_HELP[tool]}</p>
        {problem && <p className="bad">{problem}</p>}
      </div>
      <div className="inspector">
        {sel?.kind === "actor" && scene.actors?.[sel.id] ? (
          <ActorPanel
            project={project}
            sceneId={sceneId}
            id={sel.id}
            actor={scene.actors[sel.id]}
            sprites={spriteList}
            edit={edit}
            onDelete={remove}
          />
        ) : sel?.kind === "trigger" && scene.triggers?.[sel.id] ? (
          <TriggerPanel project={project} scene={scene} id={sel.id} edit={edit} onDelete={remove} />
        ) : sel?.kind === "start" ? (
          <form className="panel" onSubmit={(e) => e.preventDefault()}>
            <h2>Start</h2>
            <p className="hint">The player starts the game here. Drag it to move it.</p>
            <Num label="x" value={pj.start.x} set={(v) => edit(updateProjectJson(project, (j) => (j.start.x = v)), "start:x")} />
            <Num label="y" value={pj.start.y} set={(v) => edit(updateProjectJson(project, (j) => (j.start.y = v)), "start:y")} />
            <label>
              Facing
              <select
                value={pj.start.direction ?? "down"}
                onChange={(e) => edit(updateProjectJson(project, (j) => (j.start.direction = e.target.value as Dir)))}
              >
                {DIRS.map((d) => (
                  <option key={d}>{d}</option>
                ))}
              </select>
            </label>
          </form>
        ) : (
          <ScenePanel
            project={project}
            scene={scene}
            edit={edit}
            onDelete={() => {
              const r = deleteScene(project, sceneId);
              if (typeof r === "string") return setProblem(r);
              edit(r);
              onClose();
            }}
          />
        )}
      </div>
    </div>
  );
}

const TOOL_NAME: Record<Tool, string> = { select: "Select", walls: "Walls", trigger: "Trigger" };
const TOOL_HELP: Record<Tool, string> = {
  select: "Click to select, drag to move. Delete removes the selection. Drag a trigger's corner to resize it.",
  walls: "Click or drag to paint walls (red) the player can't walk through; on a wall, it rubs them out.",
  trigger: "Drag a rectangle for a trigger: something happens when the player steps in, such as going to another scene.",
};

function Num({ label, value, set, min, max }: { label: string; value: number; set: (v: number) => void; min?: number; max?: number }) {
  return (
    <label className="inline">
      {label}
      <input type="number" value={value} min={min} max={max} onChange={(e) => e.target.value !== "" && set(Math.round(+e.target.value))} />
    </label>
  );
}

function ScenePanel({ project, scene, edit, onDelete }: { project: Project; scene: Scene; edit: Edit; onDelete: () => void }) {
  const set = (field: string, f: (s: Scene) => void) => edit(updateScene(project, scene.id, f), `scene:${scene.id}:${field}`);
  return (
    <form className="panel" onSubmit={(e) => e.preventDefault()}>
      <h2>Scene</h2>
      <label>
        Name
        <input value={scene.name} onChange={(e) => set("name", (s) => (s.name = e.target.value))} />
      </label>
      <label>
        Background
        <select value={scene.background} onChange={(e) => set("bg", (s) => (s.background = e.target.value))}>
          {backgrounds(project).map((b) => (
            <option key={b.id} value={b.id}>
              {b.name}
            </option>
          ))}
        </select>
      </label>
      <p className="hint">
        {Object.keys(scene.actors ?? {}).length} actor(s), {Object.keys(scene.triggers ?? {}).length} trigger(s). Select one on the
        scene to change it.
      </p>
      <button type="button" className="danger" onClick={onDelete}>
        Delete scene
      </button>
    </form>
  );
}

function ActorPanel(props: {
  project: Project;
  sceneId: string;
  id: string;
  actor: Actor;
  sprites: SpriteJson[];
  edit: Edit;
  onDelete: () => void;
}) {
  const { project, sceneId, id, actor: a, edit } = props;
  const set = (field: string, f: (a: Actor) => void) =>
    edit(updateScene(project, sceneId, (s) => f(s.actors![id])), `actor:${id}:${field}`);
  const speech = speechOf(a);
  const pages = (speech ?? "").split(/\n\s*\n/).map((t) => t.trim()).filter(Boolean);
  const problems = pages.map((p, i) => [i, textProblem(p)] as const).filter(([, m]) => m);
  return (
    <form className="panel" onSubmit={(e) => e.preventDefault()}>
      <h2>Actor</h2>
      <label>
        Name
        <input value={a.name} onChange={(e) => set("name", (x) => (x.name = e.target.value))} />
      </label>
      <label>
        Sprite
        <select value={a.sprite} onChange={(e) => set("sprite", (x) => (x.sprite = e.target.value))}>
          {props.sprites.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))}
        </select>
      </label>
      <div className="row">
        <Num label="x" value={a.x} set={(v) => set("x", (x) => (x.x = v))} />
        <Num label="y" value={a.y} set={(v) => set("y", (x) => (x.y = v))} />
      </div>
      <label>
        Facing
        <select value={a.direction ?? "down"} onChange={(e) => set("dir", (x) => (x.direction = e.target.value as Dir))}>
          {DIRS.map((d) => (
            <option key={d}>{d}</option>
          ))}
        </select>
      </label>
      <label className="check">
        <input type="checkbox" checked={a.solid ?? true} onChange={(e) => set("solid", (x) => (x.solid = e.target.checked))} /> Solid:
        the player can't walk through it
      </label>
      <label className="check">
        <input type="checkbox" checked={a.visible ?? true} onChange={(e) => set("visible", (x) => (x.visible = e.target.checked))} />{" "}
        Visible
      </label>
      {speech === undefined ? (
        <p className="hint">Talking to this actor runs a script of {a.scripts?.interact?.length} events (the event editor comes next).</p>
      ) : (
        <label>
          When the player talks to it (A), it says:
          <textarea
            rows={4}
            value={speech ?? ""}
            placeholder="Hello! (A blank line starts a new box.)"
            onChange={(e) => edit(setSpeech(project, sceneId, id, e.target.value), `actor:${id}:speech`)}
          />
          {problems.map(([i, m]) => (
            <span key={i} className="bad">
              Box {i + 1}: {m}
            </span>
          ))}
        </label>
      )}
      <button type="button" className="danger" onClick={props.onDelete}>
        Delete actor
      </button>
    </form>
  );
}

function TriggerPanel({ project, scene, id, edit, onDelete }: { project: Project; scene: Scene; id: string; edit: Edit; onDelete: () => void }) {
  const t = scene.triggers![id];
  const set = (field: string, f: (r: Scene["triggers"] & object) => void) =>
    edit(updateScene(project, scene.id, (s) => f(s.triggers!)), `trigger:${id}:${field}`);
  const door = doorOf(t);
  const others = sceneFiles(project).map((s) => s.scene);
  return (
    <form className="panel" onSubmit={(e) => e.preventDefault()}>
      <h2>Trigger</h2>
      <label>
        Name
        <input value={t.name} onChange={(e) => set("name", (ts) => (ts[id].name = e.target.value))} />
      </label>
      <div className="row">
        <Num label="x" value={t.rect.x} set={(v) => set("x", (ts) => (ts[id].rect.x = v))} />
        <Num label="y" value={t.rect.y} set={(v) => set("y", (ts) => (ts[id].rect.y = v))} />
      </div>
      <div className="row">
        <Num label="w" value={t.rect.w} min={1} set={(v) => set("w", (ts) => (ts[id].rect.w = Math.max(1, v)))} />
        <Num label="h" value={t.rect.h} min={1} set={(v) => set("h", (ts) => (ts[id].rect.h = Math.max(1, v)))} />
      </div>
      {door === undefined ? (
        <p className="hint">Stepping in runs a script of {t.scripts?.enter?.length} events (the event editor comes next).</p>
      ) : (
        <>
          <label>
            Leads to
            <select
              value={door?.scene ?? ""}
              onChange={(e) =>
                edit(setDoor(project, scene.id, id, e.target.value ? { scene: e.target.value, x: door?.x ?? 100, y: door?.y ?? 80 } : null))
              }
            >
              <option value="">nowhere (not a door)</option>
              {others.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name}
                  {s.id === scene.id ? " (this scene)" : ""}
                </option>
              ))}
            </select>
          </label>
          {door && (
            <div className="row">
              <span>arriving at</span>
              <Num label="x" value={door.x ?? 100} set={(v) => edit(setDoor(project, scene.id, id, { scene: door.scene, x: v, y: door.y ?? 80 }), `door:${id}:x`)} />
              <Num label="y" value={door.y ?? 80} set={(v) => edit(setDoor(project, scene.id, id, { scene: door.scene, x: door.x ?? 100, y: v }), `door:${id}:y`)} />
            </div>
          )}
        </>
      )}
      <button type="button" className="danger" onClick={onDelete}>
        Delete trigger
      </button>
    </form>
  );
}
