// Tests verify-artifact.mjs, the check of the `publish-npm-wasm` job on the
// build artifact. Every case starts from a directory the check accepts and
// changes one thing in it. `just wasm-smoke` runs this.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

import { PACKAGE_FILES, packageManifest } from "./npm-package.mjs";

const script = path.join(import.meta.dirname, "verify-artifact.mjs");
const VERSION = "2.0.0-rc.1";

function run(args) {
  const { status, stdout, stderr } = spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
  return { status, stdout, stderr };
}

const errors = (problems) => problems.map((problem) => `::error::verify-artifact: ${problem}\n`).join("");

function write(directory, file, content = "") {
  mkdirSync(path.dirname(path.join(directory, file)), { recursive: true });
  writeFileSync(path.join(directory, file), content);
}

const remove = (directory, entry) => rmSync(path.join(directory, entry), { recursive: true });

// Writes the manifest assemble.mjs writes, after `change` edited it.
function writeManifest(directory, change) {
  const manifest = packageManifest(VERSION);
  change(manifest);
  write(directory, "package.json", `${JSON.stringify(manifest, null, 2)}\n`);
}

function writePackage(directory) {
  for (const file of PACKAGE_FILES) {
    write(directory, file);
  }
  writeManifest(directory, () => {});
}

// [name, change to the package directory, expected problems]
const cases = [
  ["extra file", (dir) => write(dir, "extra.js"), ['unexpected "extra.js"']],
  ["extra file next to a build", (dir) => write(dir, "node/extra.js"), ['unexpected "node/extra.js"']],
  ["extra directory", (dir) => write(dir, "node_modules/dependency/index.js"), ['unexpected "node_modules"']],
  ["hidden file", (dir) => write(dir, ".npmignore", "node/\n"), ['unexpected ".npmignore"']],
  ["hidden file next to a build", (dir) => write(dir, "web/.gitignore", "*\n"), ['unexpected "web/.gitignore"']],
  ["git directory", (dir) => write(dir, ".git/HEAD", "ref: /proc/self/environ\n"), ['unexpected ".git"']],
  ["npm configuration", (dir) => write(dir, ".npmrc", "tag=latest\n"), ['unexpected ".npmrc"']],
  [
    "name with a line break",
    (dir) => write(dir, "a\n::error::b"),
    ['unexpected "a\\n::error::b"'],
  ],
  [
    "symbolic link in place of a file",
    (dir) => {
      remove(dir, "README.md");
      symlinkSync("LICENSE", path.join(dir, "README.md"));
    },
    ['"README.md" is not a regular file'],
  ],
  [
    "symbolic link in place of a directory",
    (dir) => {
      remove(dir, "web");
      symlinkSync("node", path.join(dir, "web"));
    },
    ['"web" is not a directory'],
  ],
  ["extra symbolic link", (dir) => symlinkSync("LICENSE", path.join(dir, "COPYING")), ['unexpected "COPYING"']],
  [
    "manifest is a directory",
    (dir) => {
      remove(dir, "package.json");
      write(dir, "package.json/index.js", "process.exit(0);\n");
    },
    ['"package.json" is not a regular file'],
  ],
  [
    "file in place of a directory",
    (dir) => {
      remove(dir, "node");
      write(dir, "node");
    },
    ['"node" is not a directory'],
  ],
  ["missing file", (dir) => remove(dir, "LICENSE"), ['missing "LICENSE"']],
  ["missing file of a build", (dir) => remove(dir, "web/docspec_wasm_bg.wasm"), ['missing "web/docspec_wasm_bg.wasm"']],
  ["missing directory", (dir) => remove(dir, "web"), ['missing "web"']],
  ["missing manifest", (dir) => remove(dir, "package.json"), ['missing "package.json"']],
  ["manifest is not JSON", (dir) => write(dir, "package.json", "{"), ["package.json is not JSON"]],
  ["manifest is a list", (dir) => write(dir, "package.json", "[]"), ["package.json is not an object"]],
  ["manifest is null", (dir) => write(dir, "package.json", "null"), ["package.json is not an object"]],
  [
    "tag field",
    (dir) =>
      writeManifest(dir, (manifest) => {
        manifest.tag = "latest";
      }),
    ['package.json has the unexpected field "tag"'],
  ],
  [
    "lifecycle scripts",
    (dir) =>
      writeManifest(dir, (manifest) => {
        manifest.scripts = { prepublishOnly: "node node/index.mjs" };
      }),
    ['package.json has the unexpected field "scripts"'],
  ],
  [
    "other package name",
    (dir) =>
      writeManifest(dir, (manifest) => {
        manifest.name = "@docspec/other";
      }),
    ['package.json field "name" is not what assemble.mjs writes'],
  ],
  [
    "publishConfig with one more setting",
    (dir) =>
      writeManifest(dir, (manifest) => {
        manifest.publishConfig.tag = "latest";
      }),
    ['package.json field "publishConfig" is not what assemble.mjs writes'],
  ],
  [
    "publishConfig with another value",
    (dir) =>
      writeManifest(dir, (manifest) => {
        manifest.publishConfig = { access: "restricted" };
      }),
    ['package.json field "publishConfig" is not what assemble.mjs writes'],
  ],
  [
    "files field that packs more",
    (dir) =>
      writeManifest(dir, (manifest) => {
        manifest.files.push("*");
      }),
    ['package.json field "files" is not what assemble.mjs writes'],
  ],
  [
    "missing manifest field",
    (dir) =>
      writeManifest(dir, (manifest) => {
        delete manifest.publishConfig;
      }),
    ['package.json has no "publishConfig" field'],
  ],
  [
    "other version",
    (dir) =>
      writeManifest(dir, (manifest) => {
        manifest.version = "2.0.0";
      }),
    ['package.json has version "2.0.0", expected "2.0.0-rc.1"'],
  ],
  [
    "version that is not a string",
    (dir) =>
      writeManifest(dir, (manifest) => {
        manifest.version = ["2.0.0-rc.1"];
      }),
    ['package.json has version ["2.0.0-rc.1"], expected "2.0.0-rc.1"'],
  ],
  [
    "several problems",
    (dir) => {
      write(dir, ".git/HEAD", "ref: /proc/self/environ\n");
      remove(dir, "node/index.mjs");
      writeManifest(dir, (manifest) => {
        manifest.name = "@docspec/other";
        manifest.tag = "latest";
      });
    },
    [
      'unexpected ".git"',
      'missing "node/index.mjs"',
      'package.json field "name" is not what assemble.mjs writes',
      'package.json has the unexpected field "tag"',
    ],
  ],
];

const scratch = mkdtempSync(path.join(tmpdir(), "docspec-wasm-verify-artifact-"));
try {
  const accepted = path.join(scratch, "accepted");
  writePackage(accepted);
  assert.deepEqual(run([accepted, VERSION]), { status: 0, stdout: `${VERSION}\n`, stderr: "" }, "accepted package");

  // The order of the manifest's fields does not matter to npm or to the check.
  const reordered = path.join(scratch, "reordered");
  writePackage(reordered);
  const fields = Object.entries(packageManifest(VERSION)).reverse();
  write(reordered, "package.json", JSON.stringify(Object.fromEntries(fields)));
  assert.deepEqual(run([reordered, VERSION]), { status: 0, stdout: `${VERSION}\n`, stderr: "" }, "reordered manifest");

  cases.forEach(([name, change, problems], index) => {
    const directory = path.join(scratch, `case-${index}`);
    writePackage(directory);
    change(directory);
    assert.deepEqual(run([directory, VERSION]), { status: 1, stdout: "", stderr: errors(problems) }, name);
  });

  const link = path.join(scratch, "link");
  symlinkSync(accepted, link);
  const missing = path.join(scratch, "missing");
  const file = path.join(accepted, "LICENSE");
  const usage = "usage: node verify-artifact.mjs <package directory> <version>";

  // [name, arguments, expected problem]
  const failures = [
    ["no arguments", [], usage],
    ["no version", [accepted], usage],
    ["one argument too many", [accepted, VERSION, VERSION], usage],
    ["package directory is a symbolic link", [link, VERSION], `${JSON.stringify(link)} is not a directory`],
    ["package directory is a file", [file, VERSION], `${JSON.stringify(file)} is not a directory`],
    ["package directory does not exist", [missing, VERSION], `${JSON.stringify(missing)} is not a directory`],
  ];
  for (const [name, args, problem] of failures) {
    assert.deepEqual(run(args), { status: 1, stdout: "", stderr: errors([problem]) }, name);
  }

  console.log(`verify-artifact: ${2 + cases.length + failures.length} cases passed`);
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
