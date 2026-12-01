// Browser smoke test: headless Chrome over the DevTools protocol, against a running dev
// server (`npm run dev`). Picks the BIOS dumps from ../Game.com Recomp/Roms, presses Play,
// walks right and saves screenshots to the folder given (default: the OS temp folder).
//   node scripts/smoke.mjs [http://localhost:5173] [out-dir]
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const url = process.argv[2] ?? "http://localhost:5173/";
const out = process.argv[3] ?? tmpdir();
const roms = join(import.meta.dirname, "..", "..", "..", "Game.com Recomp", "Roms");
const dumps = readdirSync(roms)
  .filter((n) => !n.toLowerCase().endsWith(".tgc"))
  .map((n) => join(roms, n))
  .filter((p) => [4096, 262144].includes(statSync(p).size));
const chrome = [
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/usr/bin/google-chrome",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
].find(existsSync);
const port = 9333;
const proc = spawn(chrome, [
  "--headless=new",
  `--remote-debugging-port=${port}`,
  `--user-data-dir=${mkdtempSync(join(tmpdir(), "gcs-smoke-"))}`,
  "--window-size=1100,750",
  "about:blank",
]);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
// Never hang: give up after two minutes.
setTimeout(() => {
  console.error("smoke: timed out at:", step);
  proc.kill();
  process.exit(1);
}, 120000).unref();
let step = "start";

let target;
for (let i = 0; i < 50 && !target; i++) {
  await sleep(200);
  try {
    target = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === "page");
  } catch {}
}
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((r) => (ws.onopen = r));
let id = 0;
const pending = new Map();
ws.onmessage = (m) => {
  const msg = JSON.parse(m.data);
  if (msg.id && pending.has(msg.id)) {
    pending.get(msg.id)(msg);
    pending.delete(msg.id);
  }
};
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const n = ++id;
    pending.set(n, (msg) => (msg.error ? reject(new Error(`${method}: ${msg.error.message}`)) : resolve(msg.result)));
    ws.send(JSON.stringify({ id: n, method, params }));
  });
const evaluate = async (expr) => {
  step = expr.slice(0, 80);
  const r = await send("Runtime.evaluate", { expression: expr, awaitPromise: true });
  if (r.exceptionDetails) throw new Error(`${expr.slice(0, 80)}: ${r.exceptionDetails.exception?.description ?? r.exceptionDetails.text}`);
  return r.result.value;
};
const shot = async (name) => {
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(join(out, name), Buffer.from(data, "base64"));
  console.log("wrote", join(out, name));
};
const waitFor = async (expr, ms = 20000) => {
  for (let t = 0; t < ms; t += 200) {
    if (await evaluate(expr)) return;
    await sleep(200);
  }
  throw new Error(`timed out waiting for ${expr}`);
};

try {
  await send("Page.enable");
  await send("DOM.enable");
  await send("Page.navigate", { url });
  await waitFor(`!!document.querySelector('.world-scene')`);
  await sleep(500);
  await shot("smoke-0-world.png");
  const nav = (name) => evaluate(`[...document.querySelectorAll('.nav li')].find(l => l.textContent === ${JSON.stringify(name)}).click()`);
  // The settings form: edit the cart name, then undo it.
  await nav("Game settings");
  await waitFor(`!!document.querySelector('.settings input')`);
  const setName = (v) =>
    evaluate(`(() => { const i = document.querySelector('.settings input');
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, ${JSON.stringify(v)});
      i.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  await setName("EDITED");
  await waitFor(`document.querySelector('.project').textContent.startsWith('EDITED')`);
  await evaluate(`[...document.querySelectorAll('button')].find(b => b.textContent === '↶').click()`);
  await waitFor(`document.querySelector('.project').textContent.startsWith('DEMO')`);
  await shot("smoke-0-settings.png");
  // The room: select the old man by clicking him on the canvas.
  await nav("Room");
  await waitFor(`!!document.querySelector('.scene-canvas')`);
  await sleep(500);
  const r = JSON.parse(await evaluate(`JSON.stringify(document.querySelector('.scene-canvas').getBoundingClientRect())`));
  const click = async (sx, sy) => {
    const x = r.left + ((sx + 0.5) / 200) * r.width;
    const y = r.top + ((sy + 0.5) / 160) * r.height;
    for (const type of ["mousePressed", "mouseReleased"])
      await send("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  };
  await click(146, 60); // the old man's body (his origin is 146, 66)
  await waitFor(`document.querySelector('.inspector h2')?.textContent === 'Actor'`);
  await shot("smoke-0-scene.png");
  const { root } = await send("DOM.getDocument");
  const { nodeId } = await send("DOM.querySelector", { nodeId: root.nodeId, selector: "input[multiple]" });
  await send("DOM.setFileInputFiles", { nodeId, files: dumps });
  await waitFor(`document.body.textContent.includes('BIOS saved')`);
  await evaluate(`[...document.querySelectorAll('button')].find(b => b.textContent.includes('Play')).click()`);
  await waitFor(`document.querySelector('.hint')?.textContent.includes('D-pad')`);
  await shot("smoke-1-started.png");
  const key = (type) =>
    send("Input.dispatchKeyEvent", { type, key: "ArrowRight", code: "ArrowRight", windowsVirtualKeyCode: 39 });
  await key("keyDown");
  await sleep(1000);
  await key("keyUp");
  await sleep(300);
  await shot("smoke-2-walked.png");
  // A new project, named in the prompt, plays too.
  await evaluate(`[...document.querySelectorAll('button')].find(b => b.textContent.includes('Stop')).click()`);
  const dialog = new Promise((resolve) => {
    const prev = ws.onmessage;
    ws.onmessage = (m) => {
      prev(m);
      if (JSON.parse(m.data).method === "Page.javascriptDialogOpening") resolve();
    };
  });
  evaluate(`[...document.querySelectorAll('button')].find(b => b.textContent === 'New').click()`);
  await dialog;
  await send("Page.handleJavaScriptDialog", { accept: true, promptText: "Smoke test" });
  await waitFor(`[...document.querySelectorAll('.nav li')].some(l => l.textContent === 'Start')`);
  await evaluate(`[...document.querySelectorAll('button')].find(b => b.textContent.includes('Play')).click()`);
  await waitFor(`document.querySelector('.hint')?.textContent.includes('D-pad')`);
  await sleep(500);
  await shot("smoke-3-new-project.png");
  console.log("smoke: ok");
} finally {
  ws.close();
  proc.kill();
}
