// The editor: projects (new, open, save, zip, autosave, undo), Play, Export and build
// problems. Scene, event and asset editing come in milestones 3-5 (docs/editor.md).

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { type Bios, classify, loadBios, saveBios } from "./bios";
import { loadExample } from "./example";
import { type History, apply, changedPaths, redo, start, undo } from "./history";
import { Play } from "./Play";
import { SceneEditor } from "./SceneEditor";
import { World } from "./World";
import { type Project, cartName, fromPickedFolder, scenes } from "./project";
import { Settings } from "./Settings";
import * as storage from "./storage";
import { blankProject } from "./template";
import { type Build, build, loadWasm } from "./wasm";

/** What the main area shows. */
type View = { kind: "settings" } | { kind: "world" } | { kind: "scene"; id: string };

/** Where the project was opened from, and is saved to. */
type Home = { kind: "folder"; folder: storage.Folder } | { kind: "zip" } | { kind: "none" };

const download = (data: Uint8Array, name: string) => {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([data as BlobPart], { type: "application/octet-stream" }));
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
};

const fileStem = (s: string) => s.trim().toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "game";

export function App() {
  const [history, setHistory] = useState<History | null>(null);
  const [saved, setSaved] = useState<Project | null>(null);
  const [home, setHome] = useState<Home>({ kind: "none" });
  const [result, setResult] = useState<Build | null>(null);
  const [playing, setPlaying] = useState<Uint8Array | null>(null);
  const [bios, setBios] = useState<Bios | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [view, setView] = useState<View>({ kind: "world" });
  const folderInput = useRef<HTMLInputElement>(null);
  const zipInput = useRef<HTMLInputElement>(null);
  const biosInput = useRef<HTMLInputElement>(null);
  const project = history?.present ?? null;

  const dirty = useMemo(
    () => !!project && (saved === null || (saved !== project && changedPaths(saved, project).length > 0)),
    [project, saved],
  );

  /** Replace the project with another (opened, new): asks first if there are unsaved edits. */
  const load = useCallback(
    (p: Project, h: Home, isSaved: boolean) => {
      if (dirty && home.kind !== "none" && !confirm("Your changes since the last save will be lost. Go on?")) return;
      setHistory(start(p));
      setSaved(isSaved ? p : null);
      setHome(h);
      setPlaying(null);
      setResult(null);
      setView({ kind: "world" });
    },
    [dirty, home],
  );

  /** Apply an edit. Edits with the same tag in a row are one undo step. */
  const edit = useCallback((next: Project, tag?: string) => setHistory((h) => h && apply(h, next, tag)), []);

  useEffect(() => {
    loadWasm();
    loadBios().then((b) => b && setBios(b), () => {});
    storage
      .restore()
      .catch(() => undefined)
      .then(async (p) => {
        setHistory(start(p ?? (await loadExample())));
        if (p) setNote("Restored your last session (autosaved in this browser).");
      });
  }, []);

  // Autosave every change, so a reload or a crash loses nothing.
  useEffect(() => {
    if (!project) return;
    const t = setTimeout(() => storage.autosave(project).catch(() => {}), 400);
    return () => clearTimeout(t);
  }, [project]);

  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || (e.target as HTMLElement)?.closest?.("input, textarea, select")) return;
      const k = e.key.toLowerCase();
      if (k === "z" && !e.shiftKey) setHistory((h) => h && undo(h));
      else if (k === "y" || (k === "z" && e.shiftKey)) setHistory((h) => h && redo(h));
      else if (k === "s") save();
      else return;
      e.preventDefault();
    };
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  });

  const compile = async (): Promise<Build | null> => {
    if (!project) return null;
    setBusy(true);
    try {
      const r = await build(project.files);
      setResult(r);
      return r;
    } finally {
      setBusy(false);
    }
  };

  const play = async () => {
    if (!bios) return biosInput.current?.click();
    const r = await compile();
    if (r?.ok) setPlaying(r.rom);
  };

  const exportCart = async () => {
    const r = await compile();
    if (r?.ok && project) download(r.rom, `${fileStem(cartName(project))}.tgc`);
  };

  const save = async () => {
    if (!project) return;
    try {
      if (home.kind === "folder") {
        const n = await storage.saveToFolder(home.folder, project, saved);
        setNote(n ? `Saved ${n} file(s) to “${home.folder.name}”.` : "Nothing to save.");
      } else if (storage.canUseFolders()) {
        const folder = await storage.chooseFolder();
        await storage.saveToFolder(folder, project, null);
        setHome({ kind: "folder", folder });
        setNote(`Saved to “${folder.name}”. Later saves go there too.`);
      } else {
        download(await storage.projectZip(project), `${fileStem(project.name)}.zip`);
        setHome({ kind: "zip" });
        setNote("Saved as a zip (this browser can't write to folders).");
      }
      setSaved(project);
    } catch (e) {
      if ((e as Error).name !== "AbortError") setNote(`Couldn't save: ${(e as Error).message}`);
    }
  };

  const open = async () => {
    if (!storage.canUseFolders()) return folderInput.current?.click();
    try {
      const { folder, project } = await storage.openFolder();
      load(project, { kind: "folder", folder }, true);
    } catch (e) {
      if ((e as Error).name !== "AbortError") setNote((e as Error).message);
    }
  };

  const newProject = async () => {
    const name = prompt("What's your game called?", "My game");
    if (!name) return;
    load(await blankProject(name, await loadExample()), { kind: "none" }, false);
    setNote("A new game: one room and the player. Press Play to try it.");
  };

  const pickedBios = async (list: FileList | null) => {
    if (!list) return;
    const files = await Promise.all([...list].map(async (f) => ({ name: f.name, data: new Uint8Array(await f.arrayBuffer()) })));
    const b = classify(files);
    if (typeof b === "string") return setNote(b);
    await saveBios(b);
    setBios(b);
    setNote("BIOS saved in this browser.");
  };

  return (
    <div className="app">
      <header>
        <h1>Game.com Studio</h1>
        <span className="project">
          {project ? `${cartName(project)} (${project.name})` : "loading…"}
          {dirty && <span title="Not saved yet (autosaved in this browser)"> •</span>}
        </span>
        <div className="actions">
          <button onClick={newProject}>New</button>
          <button onClick={open}>Open…</button>
          <button onClick={() => zipInput.current?.click()}>Import .zip</button>
          <button disabled={!project} onClick={save} title="Ctrl+S">
            Save
          </button>
          <button disabled={!project} onClick={async () => project && download(await storage.projectZip(project), `${fileStem(project.name)}.zip`)}>
            Save .zip
          </button>
          <span className="sep" />
          <button disabled={!history?.past.length} onClick={() => setHistory((h) => h && undo(h))} title="Ctrl+Z">
            ↶
          </button>
          <button disabled={!history?.future.length} onClick={() => setHistory((h) => h && redo(h))} title="Ctrl+Y">
            ↷
          </button>
          <span className="sep" />
          {playing ? (
            <button onClick={() => setPlaying(null)}>■ Stop</button>
          ) : (
            <button className="primary" disabled={!project || busy} onClick={play}>
              ▶ Play
            </button>
          )}
          <button disabled={!project || busy} onClick={exportCart}>
            ⬇ Export
          </button>
          <button onClick={() => biosInput.current?.click()}>{bios ? "BIOS ✓" : "BIOS…"}</button>
        </div>
        <input
          ref={folderInput}
          type="file"
          hidden
          {...{ webkitdirectory: "" }}
          onChange={async (e) => {
            if (e.target.files?.length) load(await fromPickedFolder(e.target.files), { kind: "none" }, true);
            e.target.value = "";
          }}
        />
        <input
          ref={zipInput}
          type="file"
          accept=".zip"
          hidden
          onChange={async (e) => {
            const f = e.target.files?.[0];
            e.target.value = "";
            if (!f) return;
            try {
              load(await storage.projectFromZip(f.name, new Uint8Array(await f.arrayBuffer())), { kind: "zip" }, true);
            } catch (err) {
              setNote(`Couldn't open ${f.name}: ${(err as Error).message}`);
            }
          }}
        />
        <input ref={biosInput} type="file" hidden multiple onChange={(e) => pickedBios(e.target.files)} />
      </header>
      <main>
        <aside>
          <ul className="nav">
            <li className={view.kind === "settings" ? "on" : ""} onClick={() => (setPlaying(null), setView({ kind: "settings" }))}>
              Game settings
            </li>
            <li className={view.kind === "world" ? "on" : ""} onClick={() => (setPlaying(null), setView({ kind: "world" }))}>
              World
            </li>
          </ul>
          <h2>Scenes</h2>
          <ul className="nav">
            {project &&
              scenes(project).map((s) => (
                <li
                  key={s.path}
                  className={view.kind === "scene" && view.id === s.id ? "on" : ""}
                  onClick={() => (setPlaying(null), setView({ kind: "scene", id: s.id }))}
                >
                  {s.name}
                </li>
              ))}
          </ul>
          <details>
            <summary>Files</summary>
            <ul className="files">{project && [...project.files.keys()].sort().map((f) => <li key={f}>{f}</li>)}</ul>
          </details>
        </aside>
        <section className="stage">
          {playing && bios ? (
            <Play rom={playing} bios={bios} />
          ) : (
            <>
              {project && view.kind === "settings" && <Settings project={project} edit={edit} />}
              {project && view.kind === "world" && <World project={project} edit={edit} open={(id) => setView({ kind: "scene", id })} />}
              {project && view.kind === "scene" && (
                <SceneEditor key={view.id} project={project} sceneId={view.id} edit={edit} onClose={() => setView({ kind: "world" })} />
              )}
              {!bios && view.kind === "settings" && (
                <p className="welcome">
                  Play needs your console's two BIOS dumps (the 4 KiB internal ROM and the 256 KiB external ROM). Pick both
                  with “BIOS…”. They stay in this browser.
                </p>
              )}
            </>
          )}
          {note && <p className="note">{note}</p>}
        </section>
      </main>
      <footer>
        {busy && "Building…"}
        {!busy && result?.ok && result.summary}
        {!busy && result && !result.ok && <span className="bad">{result.errors.length} problem(s) stop the build</span>}
        {result && [...result.errors, ...result.warnings].length > 0 && (
          <ul className="problems">
            {result.errors.map((d, i) => (
              <li key={"e" + i} className="bad">
                {d.file && <b>{d.file}: </b>}
                {d.message}
              </li>
            ))}
            {result.warnings.map((d, i) => (
              <li key={"w" + i} className="warn">
                {d.file && <b>{d.file}: </b>}
                {d.message}
              </li>
            ))}
          </ul>
        )}
      </footer>
    </div>
  );
}
