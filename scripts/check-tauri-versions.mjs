// The Tauri build stops when a JavaScript package and its Rust crate are on different minor
// versions, and CI never runs that build. This compares them in its place.
import { readFileSync } from "node:fs";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const minor = (version) => version.split(".").slice(0, 2).join(".");

const cargoLock = read("Cargo.lock");
const { dependencies } = JSON.parse(read("package.json"));

const crateName = (packageName) =>
  packageName === "@tauri-apps/api"
    ? "tauri"
    : packageName.replace("@tauri-apps/plugin-", "tauri-plugin-");

const crateVersion = (name) =>
  cargoLock.match(new RegExp(`name = "${name}"\\r?\\nversion = "([^"]+)"`))?.[1];

const mismatches = Object.keys(dependencies)
  .filter((name) => name === "@tauri-apps/api" || name.startsWith("@tauri-apps/plugin-"))
  .map((name) => ({
    name,
    version: JSON.parse(read(`node_modules/${name}/package.json`)).version,
    crate: crateName(name),
    crateVersion: crateVersion(crateName(name)),
  }))
  .filter((pair) => !pair.crateVersion || minor(pair.version) !== minor(pair.crateVersion));

for (const pair of mismatches) {
  console.error(
    `${pair.name} is ${pair.version}, but the ${pair.crate} crate is ${pair.crateVersion ?? "missing from Cargo.lock"}.`,
  );
}

if (mismatches.length > 0) {
  console.error("Bring each pair to the same minor version, or the Tauri build will stop.");
  process.exit(1);
}
