// The example project (examples/demo), bundled with the editor.

import type { Project } from "./project";

const urls = import.meta.glob("../../examples/demo/**/*", { query: "?url", import: "default", eager: true }) as Record<
  string,
  string
>;
const PREFIX = "../../examples/demo/";

export async function loadExample(): Promise<Project> {
  const files = new Map<string, Uint8Array>();
  await Promise.all(
    Object.entries(urls)
      .filter(([k]) => !k.slice(PREFIX.length).startsWith("build/"))
      .map(async ([k, url]) => {
        const data = new Uint8Array(await (await fetch(url)).arrayBuffer());
        files.set(k.slice(PREFIX.length), data);
      }),
  );
  return { name: "demo", files };
}
