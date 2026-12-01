// The world view: every scene at its place, with arrows from each door to where it leads.
// Drag a scene to move it (only the editor uses the layout), click it to open it.

import { useEffect, useRef, useState } from "react";
import { type Pens, LCD, pensOf } from "./images";
import { type Scene, addScene, backgrounds, doorOf, projectJson, sceneFiles, updateScene } from "./model";
import type { Project } from "./project";

const SCALE = 0.5;
const W = 200;
const H = 160;

function Thumb({ project, scene }: { project: Project; scene: Scene }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [pens, setPens] = useState<Pens | null>(null);
  const bg = backgrounds(project).find((b) => b.id === scene.background);
  useEffect(() => {
    let live = true;
    if (bg) pensOf(project, bg.source, bg.json).then((r) => live && typeof r !== "string" && setPens(r));
    return () => {
      live = false;
    };
    // bg is rebuilt every render; the project and the scene's background say when it changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project, scene.background]);
  useEffect(() => {
    const ctx = ref.current?.getContext("2d");
    if (!ctx || !pens) return;
    const img = ctx.createImageData(pens.w, pens.h);
    pens.px.forEach((v, i) => img.data.set([...LCD[v & 3], 255], i * 4));
    ctx.putImageData(img, 0, 0);
  }, [pens]);
  return <canvas ref={ref} width={W} height={H} style={{ width: W * SCALE, height: H * SCALE }} />;
}

export function World({ project, edit, open }: { project: Project; edit: (p: Project, tag?: string) => void; open: (id: string) => void }) {
  const scenes = sceneFiles(project).map((s) => s.scene);
  const start = projectJson(project).start.scene;
  const drag = useRef<{ id: string; x: number; y: number; wx: number; wy: number; moved: boolean; tag: string } | null>(null);
  const n = useRef(0);
  const pos = (s: Scene) => s.world ?? { x: 0, y: 0 };
  const minX = Math.min(0, ...scenes.map((s) => pos(s).x));
  const minY = Math.min(0, ...scenes.map((s) => pos(s).y));
  const at = (x: number, y: number) => ({ left: (x - minX) * SCALE + 20, top: (y - minY) * SCALE + 20 });
  const width = (Math.max(...scenes.map((s) => pos(s).x), 0) - minX + W) * SCALE + 40;
  const height = (Math.max(...scenes.map((s) => pos(s).y), 0) - minY + H) * SCALE + 40;

  const arrows = scenes.flatMap((s) =>
    Object.values(s.triggers ?? {}).flatMap((t) => {
      const d = doorOf(t);
      const to = d && scenes.find((o) => o.id === d.scene);
      if (!d || !to) return [];
      const a = at(pos(s).x + t.rect.x + t.rect.w / 2, pos(s).y + t.rect.y + t.rect.h / 2);
      const b = at(pos(to).x + (d.x ?? W / 2), pos(to).y + (d.y ?? H / 2));
      return [{ a, b, key: `${s.id}-${t.name}-${to.id}` }];
    }),
  );

  return (
    <div className="world">
      <div className="tools">
        <button
          onClick={() => {
            const name = prompt("Name of the new scene?", `Scene ${scenes.length + 1}`);
            if (!name) return;
            const r = addScene(project, name);
            edit(r.project);
            open(r.id);
          }}
        >
          + Scene
        </button>
        <span className="hint">Drag scenes to arrange them; click one to edit it. Arrows show where doors lead.</span>
      </div>
      <div className="world-map" style={{ width, height }}>
        {scenes.map((s) => (
          <div
            key={s.id}
            className="world-scene"
            style={at(pos(s).x, pos(s).y)}
            onPointerDown={(e) => {
              e.currentTarget.setPointerCapture(e.pointerId);
              drag.current = { id: s.id, x: e.clientX, y: e.clientY, wx: pos(s).x, wy: pos(s).y, moved: false, tag: `world:${++n.current}` };
            }}
            onPointerMove={(e) => {
              const d = drag.current;
              if (!d || d.id !== s.id) return;
              const dx = Math.round((e.clientX - d.x) / SCALE / 8) * 8;
              const dy = Math.round((e.clientY - d.y) / SCALE / 8) * 8;
              if (!d.moved && Math.abs(dx) + Math.abs(dy) < 8) return;
              d.moved = true;
              edit(updateScene(project, s.id, (x) => (x.world = { x: d.wx + dx, y: d.wy + dy })), d.tag);
            }}
            onPointerUp={() => {
              const d = drag.current;
              drag.current = null;
              if (d && !d.moved) open(s.id);
            }}
          >
            <Thumb project={project} scene={s} />
            <div className="label">
              {s.name}
              {s.id === start && " ★"}
            </div>
          </div>
        ))}
        <svg className="arrows" width={width} height={height}>
          <defs>
            <marker id="head" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto">
              <path d="M0,0 L8,4 L0,8 z" fill="currentColor" />
            </marker>
          </defs>
          {arrows.map(({ a, b, key }) => (
            <line key={key} x1={a.left} y1={a.top} x2={b.left} y2={b.top} markerEnd="url(#head)" />
          ))}
        </svg>
      </div>
    </div>
  );
}
