// Run from npm so Windows, CI and cross-builds use the same locked inputs.
import { execFileSync } from "node:child_process";
import {
  cpSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";

process.chdir(import.meta.dirname);
const read = (file) => readFileSync(file, "utf8");
const target = "wasm32-unknown-unknown";
const run = (cmd, args) => execFileSync(cmd, args, { stdio: "inherit" });
const metadata = JSON.parse(
  execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"]),
);
const input = join(
  metadata.target_directory,
  target,
  "release",
  "savegit_ui.wasm",
);
run("cargo", [
  "build",
  "--locked",
  "--release",
  "--target",
  target,
  "-p",
  "savegit-ui",
]);
const output = "dist.new";
rmSync(output, { force: true, recursive: true });
mkdirSync(output, { recursive: true });
run("wasm-bindgen", [
  input,
  "--target",
  "web",
  "--out-dir",
  output,
  "--out-name",
  "savegit",
  "--no-typescript",
]);
for (const file of ["index.html", "start.js", "style.css"])
  cpSync(file, join(output, file));
cpSync("assets", output, { recursive: true });

// Ship only the selected Lucide paths. Color, size and stroke follow the control.
const symbols = read("icons.txt")
  .trim()
  .split(/\s+/)
  .map((name) => {
    const svg = read("node_modules/lucide-static/icons/" + name + ".svg");
    const paths = svg.split(/<svg[^>]*>/)[1].split("</svg>")[0];
    return `<symbol id="${name}" viewBox="0 0 24 24">${paths}</symbol>`;
  });
writeFileSync(
  join(output, "icons.svg"),
  `<svg xmlns="http://www.w3.org/2000/svg">${symbols.join("")}</svg>`,
);
rmSync("dist", { force: true, recursive: true });
renameSync(output, "dist");
