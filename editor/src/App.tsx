// The editor shell (milestone 1): open a project, Play it, Export it, see build problems.
// Scene, event and asset editing come in milestones 2-5 (docs/editor.md).

import { useEffect, useRef, useState } from "react";
import { type Bios, classify, loadBios, saveBios } from "./bios";
import { loadExample } from "./example";
import { Play } from "./Play";
import { type Project, cartName, fromPickedFolder, scenes } from "./project";
import { type Build, build } from "./wasm";

export function App() {
  const [project, setProject] = useState<Project | null>(null);
  const [result, setResult] = useState<Build | null>(null);
  const [playing, setPlaying] = useState<Uint8Array | null>(null);
  const [bios, setBios] = useState<Bios | null>(null);
  const [biosNote, setBiosNote] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const folder = useRef<HTMLInputElement>(null);
  const biosPick = useRef<HTMLInputElement>(null);

  useEffect(() => {
    loadBios().then((b) => b && setBios(b), () => {});
    loadExample().then(setProject);
  }, []);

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
    if (!bios) {
      biosPick.current?.click();
      return;
    }
    const r = await compile();
    if (r?.ok) setPlaying(r.rom);
  };

  const exportCart = async () => {
    const r = await compile();
    if (!r?.ok || !project) return;
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([r.rom as BlobPart], { type: "application/octet-stream" }));
    a.download = `${cartName(project).trim().toLowerCase().replace(/[^a-z0-9]+/g, "-") || "game"}.tgc`;
    a.click();
    URL.revokeObjectURL(a.href);
  };

  const pickedBios = async (list: FileList | null) => {
    if (!list) return;
    const files = await Promise.all([...list].map(async (f) => ({ name: f.name, data: new Uint8Array(await f.arrayBuffer()) })));
    const b = classify(files);
    if (typeof b === "string") return setBiosNote(b);
    await saveBios(b);
    setBios(b);
    setBiosNote("BIOS saved in this browser.");
  };

  return (
    <div className="app">
      <header>
        <h1>Game.com Studio</h1>
        <span className="project">{project ? `${cartName(project)} (${project.name})` : "loading…"}</span>
        <div className="actions">
          <button onClick={() => loadExample().then((p) => (setProject(p), setPlaying(null), setResult(null)))}>Example</button>
          <button onClick={() => folder.current?.click()}>Open folder…</button>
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
          <button onClick={() => biosPick.current?.click()}>{bios ? "BIOS ✓" : "BIOS…"}</button>
        </div>
        <input
          ref={folder}
          type="file"
          hidden
          {...{ webkitdirectory: "" }}
          onChange={async (e) => {
            if (e.target.files?.length) {
              setProject(await fromPickedFolder(e.target.files));
              setPlaying(null);
              setResult(null);
            }
            e.target.value = "";
          }}
        />
        <input ref={biosPick} type="file" hidden multiple onChange={(e) => pickedBios(e.target.files)} />
      </header>
      <main>
        <aside>
          <h2>Scenes</h2>
          <ul>{project && scenes(project).map((s) => <li key={s.path}>{s.name}</li>)}</ul>
          <h2>Files</h2>
          <ul className="files">{project && [...project.files.keys()].sort().map((f) => <li key={f}>{f}</li>)}</ul>
        </aside>
        <section className="stage">
          {playing && bios ? (
            <Play rom={playing} bios={bios} />
          ) : (
            <div className="welcome">
              <p>Press Play to run the game in the emulator, or Export to save the cart image.</p>
              {!bios && (
                <p>
                  Play needs your console's two BIOS dumps (the 4 KiB internal ROM and the 256 KiB external ROM). Pick both
                  with “BIOS…”. They stay in this browser.
                </p>
              )}
            </div>
          )}
          {biosNote && <p className="note">{biosNote}</p>}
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
