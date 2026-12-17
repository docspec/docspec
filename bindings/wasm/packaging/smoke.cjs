// Runs the real .wasm in Node: `just wasm-smoke` builds the package this loads.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "..", "..", "..");
const { convert } = require(path.join(root, "bindings/wasm/pkg-node/docspec_wasm.js"));

const docx = fs.readFileSync(path.join(root, "tests/fixtures/docx/pandoc/inline_code.docx"));
const output = convert(docx, "docx", "blocknote");
assert.ok(output instanceof Uint8Array);

const text = (value, styles = {}) => ({ type: "text", text: value, styles });
assert.deepEqual(JSON.parse(new TextDecoder().decode(output)), [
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
]);

assert.throws(() => convert(docx, "pdf", "blocknote"), {
  name: "Error",
  message: 'unsupported input format: "pdf"',
});

console.log("wasm smoke test passed");
