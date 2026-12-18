// What the @docspec/wasm npm package is: its manifest and its files.
// assemble.mjs builds the package from this, smoke.mjs checks what npm packs
// against it, and verify-artifact.mjs checks the build artifact against it
// before the `publish-npm-wasm` job publishes. That job imports this file
// while it holds the release identity, so it imports nothing itself.

/** The package.json at the package root, for one version. */
export function packageManifest(version) {
  return {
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
  };
}

/**
 * Every file of the package, relative to the package root and sorted. The
 * package directory holds these files and nothing else, and npm packs all of
 * them.
 */
export const PACKAGE_FILES = [
  "LICENSE",
  "README.md",
  "node/docspec_wasm.d.ts",
  "node/docspec_wasm.js",
  "node/docspec_wasm_bg.wasm",
  "node/docspec_wasm_bg.wasm.d.ts",
  "node/index.d.mts",
  "node/index.mjs",
  "node/package.json",
  "package.json",
  "web/docspec_wasm.d.ts",
  "web/docspec_wasm.js",
  "web/docspec_wasm_bg.wasm",
  "web/docspec_wasm_bg.wasm.d.ts",
  "web/package.json",
];
