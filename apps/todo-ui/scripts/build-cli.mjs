// Baut die CLI passend zum App-Build und legt sie dort ab, wo Tauri sie als
// Beilage (externalBin) erwartet: src-tauri/binaries/todo-<Zielplattform>.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..");
const root = join(app, "..", "..");
const target =
  process.env.TAURI_ENV_TARGET_TRIPLE ??
  execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(/^host: (.+)$/m)[1].trim();
const debug = process.env.TAURI_ENV_DEBUG === "true";
const ext = target.includes("windows") ? ".exe" : "";

const args = ["build", "--locked", "-p", "todo", "--target", target];
if (!debug) args.push("--release");
execFileSync("cargo", args, { cwd: root, stdio: "inherit" });

const out = join(app, "src-tauri", "binaries");
mkdirSync(out, { recursive: true });
copyFileSync(
  join(root, "target", target, debug ? "debug" : "release", `todo${ext}`),
  join(out, `todo-${target}${ext}`),
);
