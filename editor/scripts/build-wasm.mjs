// Build crates/gc-web for the browser into src/pkg (git-ignored):
// cargo build --release --target wasm32-unknown-unknown -p gc-web, then wasm-bindgen.
// Needs `rustup target add wasm32-unknown-unknown` and a wasm-bindgen-cli matching the
// wasm-bindgen version in Cargo.lock.
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const editor = join(dirname(fileURLToPath(import.meta.url)), "..");
const root = join(editor, "..");
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit" });

run("cargo", ["build", "--release", "--target", "wasm32-unknown-unknown", "-p", "gc-web"]);
run("wasm-bindgen", [
  "--target",
  "web",
  "--out-dir",
  join(editor, "src", "pkg"),
  join(root, "target", "wasm32-unknown-unknown", "release", "gc_web.wasm"),
]);
