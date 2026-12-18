// Installs the assembled @docspec/wasm package the way a user would and runs a
// real conversion through every entry point: Node CommonJS, Node ESM, and the
// web build. `just wasm-smoke` assembles the package this checks.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";

const binding = path.join(import.meta.dirname, "..");
const root = path.join(binding, "..", "..");
const dist = path.join(binding, "dist");
const fixture = path.join(root, "tests/fixtures/docx/pandoc/inline_code.docx");

const npm = (args, cwd) => execFileSync("npm", args, { cwd, encoding: "utf8" });

// The published file set, exactly.
const [packed] = JSON.parse(npm(["pack", "--dry-run", "--json", "--ignore-scripts"], dist));
assert.equal(packed.name, "@docspec/wasm");
assert.deepEqual(packed.files.map((file) => file.path).sort(), [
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
]);

// `publishConfig` is npm configuration inside the manifest. The
// `publish-npm-wasm` job refuses to publish a package with any other value.
const manifest = JSON.parse(readFileSync(path.join(dist, "package.json"), "utf8"));
assert.deepEqual(manifest.publishConfig, { access: "public" });

// Each consumer prints the BlockNote JSON it got and the message of the error
// an unknown input format raises.
const consumers = {
  "cjs.cjs": `
const fs = require("node:fs");
const { convert } = require("@docspec/wasm");
const docx = fs.readFileSync(process.argv[2]);
const blocks = JSON.parse(new TextDecoder().decode(convert(docx, "docx", "blocknote")));
let error = null;
try { convert(docx, "pdf", "blocknote"); } catch (e) { error = \`\${e.name}: \${e.message}\`; }
console.log(JSON.stringify({ blocks, error }));
`,
  "esm.mjs": `
import fs from "node:fs";
import init, { convert } from "@docspec/wasm";
await init();
const docx = fs.readFileSync(process.argv[2]);
const blocks = JSON.parse(new TextDecoder().decode(convert(docx, "docx", "blocknote")));
let error = null;
try { convert(docx, "pdf", "blocknote"); } catch (e) { error = \`\${e.name}: \${e.message}\`; }
console.log(JSON.stringify({ blocks, error }));
`,
  // Node always matches the "node" export condition, so the browser build is
  // loaded by path and instantiated from the exported .wasm bytes.
  "web.mjs": `
import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
const require = createRequire(import.meta.url);
const wasmPath = require.resolve("@docspec/wasm/docspec_wasm_bg.wasm");
const { initSync, convert } = await import(path.join(path.dirname(wasmPath), "docspec_wasm.js"));
initSync({ module: fs.readFileSync(wasmPath) });
const docx = fs.readFileSync(process.argv[2]);
const blocks = JSON.parse(new TextDecoder().decode(convert(docx, "docx", "blocknote")));
let error = null;
try { convert(docx, "pdf", "blocknote"); } catch (e) { error = \`\${e.name}: \${e.message}\`; }
console.log(JSON.stringify({ blocks, error }));
`,
};

const text = (value, styles = {}) => ({ type: "text", text: value, styles });
const expected = {
  blocks: [
    {
      type: "paragraph",
      content: [
        text("This is an example of"),
        text(" "),
        text("inline   code", { code: true }),
        text(" "),
        text("with three spaces."),
      ],
      children: [],
    },
  ],
  error: 'Error: unsupported input format: "pdf"',
};

const project = mkdtempSync(path.join(tmpdir(), "docspec-wasm-smoke-"));
try {
  const [tarball] = JSON.parse(npm(["pack", "--json", "--ignore-scripts", "--pack-destination", project], dist));
  writeFileSync(path.join(project, "package.json"), `${JSON.stringify({ private: true })}\n`);
  npm(
    ["install", "--offline", "--no-audit", "--no-fund", "--ignore-scripts", path.join(project, tarball.filename)],
    project,
  );
  for (const [file, source] of Object.entries(consumers)) {
    writeFileSync(path.join(project, file), source);
    const output = execFileSync(process.execPath, [file, fixture], { cwd: project, encoding: "utf8" });
    assert.deepEqual(JSON.parse(output), expected, file);
  }
} finally {
  rmSync(project, { recursive: true, force: true });
}

console.log(`@docspec/wasm ${packed.version} smoke test passed`);
