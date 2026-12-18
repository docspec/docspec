// Checks that a directory is exactly the @docspec/wasm package that
// assemble.mjs builds for one version, and prints that version:
//
//   node verify-artifact.mjs <package directory> <version>
//
// The `publish-npm-wasm` job runs this on the artifact of `build-npm-wasm`
// before its first npm call. npm takes instructions from more than the code
// it packs: manifest fields such as `tag` and `publishConfig` and files such
// as `.git/HEAD` steer a publish. The artifact was built without the release
// identity, so it must not choose any of that. Instead of refusing the known
// cases, this script allows only what npm-package.mjs describes:
//
// - the directory holds the files of `PACKAGE_FILES` and nothing else;
// - every entry is a regular file or a directory, never a symbolic link;
// - package.json has the fields of `packageManifest(version)` with the same
//   values, and no other field.
//
// The content of the other files is not checked: it is the build's output.
// The artifact is read as data. Nothing from it is imported or run.
//
// Each problem is printed as a GitHub Actions `::error::` line. Names and
// values from the artifact are printed as JSON strings, so a line break in
// one cannot start a workflow command. smoke.mjs runs this on the assembled
// package, so a change to assemble.mjs that this script rejects fails on the
// pull request, not on release day.
import { lstatSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { isDeepStrictEqual } from "node:util";

import { PACKAGE_FILES, packageManifest } from "./npm-package.mjs";

function fail(problems) {
  for (const problem of problems) {
    console.error(`::error::verify-artifact: ${problem}`);
  }
  process.exit(1);
}

// Every path the package directory holds, mapped to "file" or "directory".
function expectedEntries() {
  const entries = new Map();
  for (const file of PACKAGE_FILES) {
    const parts = file.split("/");
    for (let depth = 1; depth < parts.length; depth += 1) {
      entries.set(parts.slice(0, depth).join("/"), "directory");
    }
    entries.set(file, "file");
  }
  return entries;
}

function parentOf(entry) {
  const slash = entry.lastIndexOf("/");
  return slash === -1 ? "" : entry.slice(0, slash);
}

function checkEntries(root) {
  const problems = [];
  const expected = expectedEntries();
  const found = new Set();
  const listed = new Set();
  const list = (directory) => {
    listed.add(directory);
    const dirents = readdirSync(path.join(root, directory), { withFileTypes: true });
    for (const dirent of dirents.sort((a, b) => (a.name < b.name ? -1 : 1))) {
      const entry = directory === "" ? dirent.name : `${directory}/${dirent.name}`;
      const kind = expected.get(entry);
      if (kind === undefined) {
        problems.push(`unexpected ${JSON.stringify(entry)}`);
        continue;
      }
      found.add(entry);
      // A Dirent has the type `lstat` reports, so a symbolic link is neither
      // a file nor a directory here, whatever it points at.
      if (kind === "file" && !dirent.isFile()) {
        problems.push(`${JSON.stringify(entry)} is not a regular file`);
      } else if (kind === "directory" && !dirent.isDirectory()) {
        problems.push(`${JSON.stringify(entry)} is not a directory`);
      } else if (kind === "directory") {
        list(entry);
      }
    }
  };
  list("");
  for (const entry of expected.keys()) {
    if (!found.has(entry) && listed.has(parentOf(entry))) {
      problems.push(`missing ${JSON.stringify(entry)}`);
    }
  }
  return problems;
}

function checkManifest(root, version) {
  const file = path.join(root, "package.json");
  if (!lstatSync(file, { throwIfNoEntry: false })?.isFile()) {
    // checkEntries reported it.
    return [];
  }
  const text = readFileSync(file, "utf8");
  let manifest;
  try {
    manifest = JSON.parse(text);
  } catch {
    return ["package.json is not JSON"];
  }
  if (manifest === null || typeof manifest !== "object" || Array.isArray(manifest)) {
    return ["package.json is not an object"];
  }
  const problems = [];
  const expected = packageManifest(version);
  for (const [field, value] of Object.entries(expected)) {
    if (!Object.hasOwn(manifest, field)) {
      problems.push(`package.json has no ${JSON.stringify(field)} field`);
    } else if (!isDeepStrictEqual(manifest[field], value)) {
      problems.push(
        field === "version"
          ? `package.json has version ${JSON.stringify(manifest.version)}, expected ${JSON.stringify(version)}`
          : `package.json field ${JSON.stringify(field)} is not what assemble.mjs writes`,
      );
    }
  }
  for (const field of Object.keys(manifest)) {
    if (!Object.hasOwn(expected, field)) {
      problems.push(`package.json has the unexpected field ${JSON.stringify(field)}`);
    }
  }
  return problems;
}

if (process.argv.length !== 4) {
  fail(["usage: node verify-artifact.mjs <package directory> <version>"]);
}
const [root, version] = process.argv.slice(2);
if (!lstatSync(root, { throwIfNoEntry: false })?.isDirectory()) {
  fail([`${JSON.stringify(root)} is not a directory`]);
}
const problems = [...checkEntries(root), ...checkManifest(root, version)];
if (problems.length > 0) {
  fail(problems);
}
console.log(version);
