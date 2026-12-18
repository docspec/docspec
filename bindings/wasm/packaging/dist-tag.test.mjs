// Tests dist-tag.mjs, the dist-tag choice of the `publish-npm-wasm` job.
// `just wasm-smoke` runs this.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import path from "node:path";

const script = path.join(import.meta.dirname, "dist-tag.mjs");

function run(args, stdin) {
  const { status, stdout, stderr } = spawnSync(process.execPath, [script, ...args], {
    input: stdin,
    encoding: "utf8",
  });
  return { status, stdout, stderr };
}

// [name, version to publish, dist-tags on the registry, expected dist-tag]
const cases = [
  ["first stable release", "2.0.0", {}, "latest"],
  ["first release candidate", "2.0.0-rc.0", {}, "next"],
  ["newer stable release", "2.0.1", { latest: "2.0.0" }, "latest"],
  ["newer minor is compared as a number", "2.10.0", { latest: "2.9.0" }, "latest"],
  ["older stable release published late", "2.0.0", { latest: "2.0.1" }, "backfill"],
  ["stable release replaces a candidate on latest", "2.0.0", { latest: "2.0.0-rc.3" }, "latest"],
  ["stable release ignores next", "2.0.1", { latest: "2.0.0", next: "3.0.0-rc.0" }, "latest"],
  ["version the channel already targets", "2.0.0", { latest: "2.0.0" }, "backfill"],
  ["newer candidate", "2.0.0-rc.2", { next: "2.0.0-rc.1" }, "next"],
  ["candidate number is compared as a number", "2.0.0-rc.10", { next: "2.0.0-rc.9" }, "next"],
  ["candidate of a newer release", "2.1.0-rc.0", { latest: "2.0.0", next: "2.0.0-rc.3" }, "next"],
  ["older candidate published late", "2.0.0-rc.1", { next: "2.0.0-rc.2" }, "backfill"],
  ["candidate of an older release", "2.0.0-rc.5", { next: "2.1.0-rc.0" }, "backfill"],
  ["candidate ignores latest", "2.0.0-rc.1", { latest: "2.0.0" }, "next"],
  ["candidate after a stable release took next", "2.0.0-rc.4", { next: "2.0.0" }, "backfill"],
  ["shorter pre-release part is older", "2.0.0-rc", { next: "2.0.0-rc.0" }, "backfill"],
  ["numeric identifier is older than a word", "2.0.0-1", { next: "2.0.0-alpha" }, "backfill"],
  ["words are compared in ASCII order", "2.0.0-rc.0", { next: "2.0.0-beta.7" }, "next"],
  ["build metadata is ignored", "2.0.0+build.2", { latest: "2.0.0+build.1" }, "backfill"],
];

for (const [name, version, distTags, expected] of cases) {
  assert.deepEqual(
    run([version], JSON.stringify(distTags)),
    { status: 0, stdout: `${expected}\n`, stderr: "" },
    name,
  );
}

const usage = "dist-tag: usage: npm view <package> dist-tags --json | node dist-tag.mjs <version>\n";

// [name, arguments, stdin, expected stderr]
const failures = [
  ["no version", [], "{}", usage],
  ["two versions", ["2.0.0", "2.0.1"], "{}", usage],
  ["release tag instead of a version", ["v2.0.0"], "{}", 'dist-tag: not a semantic version: "v2.0.0"\n'],
  ["channel target is not a version", ["2.0.0"], '{"latest":"stable"}', 'dist-tag: not a semantic version: "stable"\n'],
  ["registry answered with a list", ["2.0.0"], "[]", "dist-tag: stdin is not a dist-tags object\n"],
  ["registry answered with null", ["2.0.0"], "null", "dist-tag: stdin is not a dist-tags object\n"],
  ["registry answered with nothing", ["2.0.0"], "", "dist-tag: stdin is not JSON\n"],
];

for (const [name, args, stdin, stderr] of failures) {
  assert.deepEqual(run(args, stdin), { status: 1, stdout: "", stderr }, name);
}

console.log(`dist-tag: ${cases.length + failures.length} cases passed`);
