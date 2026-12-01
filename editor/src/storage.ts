// Where projects live: a folder on disk (File System Access API, Chrome and Edge), a zip,
// and the autosaved session in IndexedDB.

import * as db from "./db";
import { changedPaths } from "./history";
import type { Project } from "./project";
import { readZip, writeZip } from "./zip";

// The File System Access API isn't in TypeScript's DOM types everywhere yet.
interface DirHandle {
  kind: "directory";
  name: string;
  values(): AsyncIterable<DirHandle | FileHandle>;
  getDirectoryHandle(name: string, o?: { create?: boolean }): Promise<DirHandle>;
  getFileHandle(name: string, o?: { create?: boolean }): Promise<FileHandle>;
  removeEntry(name: string): Promise<void>;
  requestPermission?(o: { mode: "readwrite" }): Promise<PermissionState>;
}
interface FileHandle {
  kind: "file";
  name: string;
  getFile(): Promise<File>;
  createWritable(): Promise<{ write(d: BufferSource): Promise<void>; close(): Promise<void> }>;
}
export type Folder = DirHandle;

declare global {
  interface Window {
    showDirectoryPicker?(o?: { mode?: "readwrite" }): Promise<DirHandle>;
  }
}

export const canUseFolders = () => typeof window !== "undefined" && "showDirectoryPicker" in window;

/** Files a project folder keeps: not build output or hidden files. */
const skip = (name: string) => name.startsWith(".") || name === "build" || name === "node_modules";

async function readDir(dir: DirHandle, prefix: string, out: Map<string, Uint8Array>) {
  for await (const e of dir.values()) {
    if (skip(e.name)) continue;
    if (e.kind === "directory") await readDir(e, `${prefix}${e.name}/`, out);
    else out.set(prefix + e.name, new Uint8Array(await (await e.getFile()).arrayBuffer()));
  }
}

/** Ask for a folder and read the project in it. */
export async function openFolder(): Promise<{ folder: Folder; project: Project }> {
  const folder = await window.showDirectoryPicker!({ mode: "readwrite" });
  const files = new Map<string, Uint8Array>();
  await readDir(folder, "", files);
  if (!files.has("project.json")) throw new Error(`“${folder.name}” has no project.json: pick a project's folder`);
  return { folder, project: { name: folder.name, files } };
}

/** Ask for an empty (or new) folder to save a project into for the first time. */
export async function chooseFolder(): Promise<Folder> {
  return window.showDirectoryPicker!({ mode: "readwrite" });
}

/** Write the files that differ from `saved` (or all of them), and remove deleted ones. */
export async function saveToFolder(folder: Folder, project: Project, saved: Project | null): Promise<number> {
  if ((await folder.requestPermission?.({ mode: "readwrite" })) === "denied") throw new Error("no permission to write there");
  const paths = saved ? changedPaths(saved, project) : [...project.files.keys()];
  for (const path of paths) {
    const parts = path.split("/");
    let dir = folder;
    for (const d of parts.slice(0, -1)) dir = await dir.getDirectoryHandle(d, { create: true });
    const data = project.files.get(path);
    if (data) {
      const w = await (await dir.getFileHandle(parts[parts.length - 1], { create: true })).createWritable();
      await w.write(data as BufferSource);
      await w.close();
    } else {
      await dir.removeEntry(parts[parts.length - 1]).catch(() => {});
    }
  }
  return paths.length;
}

/** A zip of the project, its files under a folder named after it. */
export function projectZip(p: Project): Promise<Uint8Array> {
  return writeZip([...p.files].sort(([a], [b]) => a.localeCompare(b)).map(([k, v]) => [`${p.name}/${k}`, v]));
}

/** A project from a zip: its project.json may be at the top or one folder down. */
export async function projectFromZip(name: string, zip: Uint8Array): Promise<Project> {
  const all = await readZip(zip);
  const top = [...all.keys()].find((k) => k === "project.json" || /^[^/]+\/project\.json$/.test(k));
  if (!top) throw new Error("the zip has no project.json");
  const prefix = top.slice(0, -"project.json".length);
  const files = new Map<string, Uint8Array>();
  for (const [k, v] of all) {
    if (!k.startsWith(prefix)) continue;
    const rel = k.slice(prefix.length);
    if (rel.split("/").some(skip)) continue;
    files.set(rel, v);
  }
  return { name: prefix ? prefix.slice(0, -1) : name.replace(/\.zip$/i, ""), files };
}

/** Save the working project, so a reload or a crash loses nothing. */
export function autosave(p: Project): Promise<void> {
  return db.put("session", "current", { name: p.name, files: [...p.files] });
}

export async function restore(): Promise<Project | undefined> {
  const s = await db.get<{ name: string; files: [string, Uint8Array][] }>("session", "current");
  return s && { name: s.name, files: new Map(s.files) };
}
