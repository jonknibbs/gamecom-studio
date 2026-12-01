// A project as the editor holds it: project-relative path -> file bytes, the same files
// the compiler and the CLI read (schemas/). Edits replace whole files, so a project value
// is never changed in place: that keeps undo simple (milestone 2).

export type Files = ReadonlyMap<string, Uint8Array>;

export interface Project {
  /** A name for the UI and for exported files (the folder's name). */
  readonly name: string;
  readonly files: Files;
}

const decoder = new TextDecoder();
const encoder = new TextEncoder();

export function readText(p: Project, path: string): string | undefined {
  const b = p.files.get(path);
  return b && decoder.decode(b);
}

export function readJson(p: Project, path: string): unknown {
  const t = readText(p, path);
  if (t === undefined) return undefined;
  try {
    return JSON.parse(t);
  } catch {
    return undefined;
  }
}

/** A copy of the project with one file replaced (or added). */
export function withFile(p: Project, path: string, data: Uint8Array): Project {
  const files = new Map(p.files);
  files.set(path, data);
  return { ...p, files };
}

/** JSON as the project files keep it: two-space indents and a final newline. */
export function withJson(p: Project, path: string, value: unknown): Project {
  return withFile(p, path, encoder.encode(JSON.stringify(value, null, 2) + "\n"));
}

/** The files in one of the project's folders (scenes, sprites, ...), sorted. */
export function filesIn(p: Project, dir: string): string[] {
  return [...p.files.keys()].filter((k) => k.startsWith(dir + "/") && !k.slice(dir.length + 1).includes("/")).sort();
}

/** A scene's id and display name, from scenes/*.json. */
export interface SceneInfo {
  path: string;
  id: string;
  name: string;
}

export function scenes(p: Project): SceneInfo[] {
  return filesIn(p, "scenes")
    .filter((f) => f.endsWith(".json"))
    .map((path) => {
      const j = readJson(p, path) as { id?: string; name?: string } | undefined;
      return { path, id: j?.id ?? "?", name: j?.name ?? path };
    });
}

/** The cart name from project.json, for titles and file names. */
export function cartName(p: Project): string {
  const j = readJson(p, "project.json") as { cart?: { name?: string } } | undefined;
  return j?.cart?.name ?? p.name;
}

/**
 * Files picked with a folder input (`webkitdirectory`): their paths start with the folder's
 * own name, which is dropped. Build output (build/) and hidden files are left out.
 */
export async function fromPickedFolder(list: Iterable<File>): Promise<Project> {
  const files = new Map<string, Uint8Array>();
  let name = "project";
  for (const f of list) {
    const parts = (f.webkitRelativePath || f.name).split("/");
    if (parts.length > 1) name = parts[0];
    const rel = parts.length > 1 ? parts.slice(1) : parts;
    if (rel[0] === "build" || rel.some((s) => s.startsWith("."))) continue;
    files.set(rel.join("/"), new Uint8Array(await f.arrayBuffer()));
  }
  return { name, files };
}
