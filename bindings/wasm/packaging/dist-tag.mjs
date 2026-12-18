// Prints the dist-tag the `publish-npm-wasm` job passes to `npm publish --tag`
// for one version of @docspec/wasm:
//
//   npm view @docspec/wasm dist-tags --json | node dist-tag.mjs <version>
//
// A release candidate belongs to the `next` channel and a stable release to
// `latest`. An explicit `--tag` moves the tag even to an older version, so a
// version that is not newer than its channel's current target (an older
// release published late, such as a re-run after a newer release) gets
// `backfill` instead and the channel stays where it is.
import { readFileSync } from "node:fs";

// https://semver.org/#is-there-a-suggested-regular-expression-regex-to-check-a-semver-string
const SEMVER =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?(?:\+([0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*))?$/;

function fail(message) {
  console.error(`dist-tag: ${message}`);
  process.exit(1);
}

function parse(version) {
  const match = SEMVER.exec(version);
  if (match === null) {
    fail(`not a semantic version: ${JSON.stringify(version)}`);
  }
  return {
    core: match.slice(1, 4).map(BigInt),
    prerelease: match[4] === undefined ? [] : match[4].split("."),
  };
}

function order(a, b) {
  if (a < b) {
    return -1;
  }
  return a > b ? 1 : 0;
}

// Precedence as defined by https://semver.org/#spec-item-11.
function comparePrereleaseIdentifiers(a, b) {
  const aNumeric = /^\d+$/.test(a);
  const bNumeric = /^\d+$/.test(b);
  if (aNumeric && bNumeric) {
    return order(BigInt(a), BigInt(b));
  }
  if (aNumeric !== bNumeric) {
    return aNumeric ? -1 : 1;
  }
  return order(a, b);
}

function compare(a, b) {
  for (let i = 0; i < 3; i += 1) {
    if (a.core[i] !== b.core[i]) {
      return order(a.core[i], b.core[i]);
    }
  }
  // A version without a pre-release part outranks one that has it.
  if (a.prerelease.length === 0 || b.prerelease.length === 0) {
    return order(b.prerelease.length, a.prerelease.length);
  }
  const shared = Math.min(a.prerelease.length, b.prerelease.length);
  for (let i = 0; i < shared; i += 1) {
    const result = comparePrereleaseIdentifiers(a.prerelease[i], b.prerelease[i]);
    if (result !== 0) {
      return result;
    }
  }
  return order(a.prerelease.length, b.prerelease.length);
}

function readDistTags() {
  let distTags;
  try {
    distTags = JSON.parse(readFileSync(0, "utf8"));
  } catch {
    fail("stdin is not JSON");
  }
  if (distTags === null || typeof distTags !== "object" || Array.isArray(distTags)) {
    fail("stdin is not a dist-tags object");
  }
  return distTags;
}

if (process.argv.length !== 3) {
  fail("usage: npm view <package> dist-tags --json | node dist-tag.mjs <version>");
}
const version = parse(process.argv[2]);
const channel = version.prerelease.length === 0 ? "latest" : "next";
const current = readDistTags()[channel];
const movesChannel = current === undefined || compare(version, parse(current)) > 0;
console.log(movesChannel ? channel : "backfill");
