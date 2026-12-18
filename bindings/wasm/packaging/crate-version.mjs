// The version of the docspec-wasm crate, which is the version of the
// @docspec/wasm npm package. assemble.mjs writes it into the package and
// smoke.mjs checks the package against it.
import { execFileSync } from "node:child_process";
import path from "node:path";

const root = path.join(import.meta.dirname, "..", "..", "..");

export function crateVersion() {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      encoding: "utf8",
    }),
  );
  const crate = metadata.packages.find((pkg) => pkg.name === "docspec-wasm");
  if (crate === undefined) {
    throw new Error("cargo metadata has no docspec-wasm package");
  }
  return crate.version;
}
