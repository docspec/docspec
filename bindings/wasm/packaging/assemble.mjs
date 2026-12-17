// Turns the two wasm-pack builds in bindings/wasm/dist/{node,web} into the
// publishable @docspec/wasm npm package rooted at bindings/wasm/dist.
// `just wasm-package` runs the wasm-pack builds and then this script.
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";

const binding = path.join(import.meta.dirname, "..");
const root = path.join(binding, "..", "..");
const dist = path.join(binding, "dist");

const BUILD_FILES = ["docspec_wasm.js", "docspec_wasm.d.ts", "docspec_wasm_bg.wasm"];
const WASM_PACK_EXTRAS = ["package.json", ".gitignore", "README.md"];

function fail(message) {
  console.error(`assemble: ${message}`);
  process.exit(1);
}

function writeJson(file, value) {
  writeFileSync(file, `${JSON.stringify(value, null, 2)}\n`);
}

function crateVersion() {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      encoding: "utf8",
    }),
  );
  const crate = metadata.packages.find((pkg) => pkg.name === "docspec-wasm");
  if (crate === undefined) {
    fail("cargo metadata has no docspec-wasm package");
  }
  return crate.version;
}

const version = crateVersion();

for (const flavour of ["node", "web"]) {
  const dir = path.join(dist, flavour);
  for (const file of BUILD_FILES) {
    if (!existsSync(path.join(dir, file))) {
      fail(`missing ${path.relative(root, path.join(dir, file))}; run wasm-pack first`);
    }
  }
  for (const file of WASM_PACK_EXTRAS) {
    rmSync(path.join(dir, file), { force: true });
  }
}

// wasm-pack's nodejs target is CommonJS and its web target is ESM; the package
// root is "type": "module", so each build states its own module type.
writeJson(path.join(dist, "node", "package.json"), { type: "commonjs" });
writeJson(path.join(dist, "web", "package.json"), { type: "module" });

// The Node ESM entry. The CommonJS build instantiates the module on load, so
// `init` and `initSync` are no-ops that keep `import init, { convert }` working
// unchanged across Node and browsers.
writeFileSync(
  path.join(dist, "node", "index.mjs"),
  `import wasm from "./docspec_wasm.js";

export const { convert } = wasm;

/** No-op in Node: the module is instantiated when it is imported. */
export default async function init(_moduleOrPath) {}

/** No-op in Node: the module is instantiated when it is imported. */
export function initSync(_module) {}
`,
);
writeFileSync(
  path.join(dist, "node", "index.d.mts"),
  `export { convert } from "./docspec_wasm.js";

/** No-op in Node: the module is instantiated when it is imported. */
export default function init(moduleOrPath?: unknown): Promise<void>;

/** No-op in Node: the module is instantiated when it is imported. */
export function initSync(module?: unknown): void;
`,
);

copyFileSync(path.join(binding, "README.md"), path.join(dist, "README.md"));
copyFileSync(path.join(root, "LICENSE"), path.join(dist, "LICENSE"));

writeJson(path.join(dist, "package.json"), {
  name: "@docspec/wasm",
  version,
  description: "WebAssembly build of DocSpec, the streaming document conversion library.",
  license: "MIT",
  repository: {
    type: "git",
    url: "git+https://github.com/docspec/docspec.git",
    directory: "bindings/wasm",
  },
  homepage: "https://github.com/docspec/docspec/tree/main/bindings/wasm#readme",
  bugs: "https://github.com/docspec/docspec/issues",
  keywords: ["document", "conversion", "docx", "odt", "markdown", "html", "blocknote", "wasm"],
  type: "module",
  sideEffects: false,
  files: ["node/", "web/", "README.md", "LICENSE"],
  main: "./node/docspec_wasm.js",
  module: "./web/docspec_wasm.js",
  types: "./web/docspec_wasm.d.ts",
  exports: {
    ".": {
      node: {
        import: { types: "./node/index.d.mts", default: "./node/index.mjs" },
        require: { types: "./node/docspec_wasm.d.ts", default: "./node/docspec_wasm.js" },
      },
      default: { types: "./web/docspec_wasm.d.ts", default: "./web/docspec_wasm.js" },
    },
    "./docspec_wasm_bg.wasm": "./web/docspec_wasm_bg.wasm",
    "./package.json": "./package.json",
  },
  publishConfig: { access: "public" },
});

console.log(`assembled @docspec/wasm ${version} in ${path.relative(root, dist)}`);
