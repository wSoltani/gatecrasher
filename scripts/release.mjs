// Sets the app version everywhere it lives and checks that a release is ready to tag.
// Write the version's CHANGELOG.md notes first.
//   pnpm release <version>   set the version, then check
//   pnpm release --check     check only
import { readFileSync, writeFileSync } from "node:fs";

const FILES = ["package.json", "Cargo.toml", "Cargo.lock"];
const CRATES = ["gatecrasher", "gatecrasher-core"];

const path = (file) => new URL(`../${file}`, import.meta.url);
const read = (file) => readFileSync(path(file), "utf8");

const patterns = {
  "package.json": [/^(\s*"version":\s*")([^"]+)(")/m],
  "Cargo.toml": [/^(\[workspace\.package\]\r?\nversion = ")([^"]+)(")/m],
  "Cargo.lock": CRATES.map(
    (name) => new RegExp(`^(name = "${name}"\\r?\\nversion = ")([^"]+)(")`, "m"),
  ),
};

function versions() {
  return FILES.flatMap((file) => {
    const text = read(file);
    return patterns[file].map((pattern) => ({ file, version: text.match(pattern)?.[2] }));
  });
}

function setVersion(version) {
  for (const file of FILES) {
    let text = read(file);
    for (const pattern of patterns[file]) {
      if (!pattern.test(text)) throw new Error(`No version found in ${file}`);
      text = text.replace(pattern, `$1${version}$3`);
    }
    writeFileSync(path(file), text);
  }
}

function changelogSection(version) {
  const lines = read("CHANGELOG.md").split(/\r?\n/);
  const start = lines.indexOf(`## ${version}`);
  if (start === -1) return null;
  const end = lines.findIndex((line, index) => index > start && line.startsWith("## "));
  return lines
    .slice(start + 1, end === -1 ? undefined : end)
    .join("\n")
    .trim();
}

function check() {
  const found = versions();
  const problems = found
    .filter(({ version }) => version !== found[0].version)
    .map(
      ({ file, version }) =>
        `${file} has ${version ?? "no version"}, package.json has ${found[0].version}`,
    );
  const version = found[0].version;
  if (!changelogSection(version)) problems.push(`CHANGELOG.md has no notes under "## ${version}"`);
  return { version, problems };
}

const [arg] = process.argv.slice(2);
if (!arg) {
  console.error("Usage: pnpm release <version> | pnpm release --check");
  process.exit(1);
}

if (arg !== "--check") {
  const version = arg.replace(/^v/, "");
  if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) {
    console.error(`"${arg}" isn't a version like 1.0.0 or 1.0.0-rc.3`);
    process.exit(1);
  }
  if (!changelogSection(version)) {
    console.error(`Add notes under "## ${version}" in CHANGELOG.md first`);
    process.exit(1);
  }
  setVersion(version);
}

const { version, problems } = check();
if (problems.length > 0) {
  for (const problem of problems) console.error(problem);
  process.exit(1);
}
console.log(`Ready to release ${version}. Tag: v${version}`);
