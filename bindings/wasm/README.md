# @docspec/wasm

**WebAssembly bindings for the DocSpec document conversion library.**

A thin `wasm-bindgen` layer over the [`docspec`](https://docs.rs/docspec) facade: one
function, `convert`, runs any DocSpec reader into any DocSpec writer inside the browser or
Node, with no server round-trip. The document never leaves the device.

## Install

```sh
npm install @docspec/wasm
```

The version matches the DocSpec release it was built from. Release candidates go under the
`next` dist-tag: `npm install @docspec/wasm@next`. Until 2.0.0 is released there are only
release candidates, and the plain command installs the first one published, so use `@next`.

## Use it

In a browser or with a bundler such as Vite or webpack, call `init()` once to fetch and
instantiate the `.wasm`:

```js
import init, { convert } from "@docspec/wasm";

await init();
const docx = new Uint8Array(await file.arrayBuffer());
const output = convert(docx, "docx", "blocknote"); // Uint8Array
const blocks = JSON.parse(new TextDecoder().decode(output));
```

In Node, the module is ready as soon as it is imported. The same code works there too, since
`init()` is a no-op in Node:

```js
import { readFile } from "node:fs/promises";
import { convert } from "@docspec/wasm";

const markdown = convert(await readFile("report.docx"), "docx", "markdown");
console.log(new TextDecoder().decode(markdown));
```

CommonJS works as well: `const { convert } = require("@docspec/wasm");`.

If you serve the `.wasm` yourself, pass its URL to `init()`. Bundlers can import it as
`@docspec/wasm/docspec_wasm_bg.wasm`.

`convert(input, from, to)` takes the document as a `Uint8Array` and returns the output as a
`Uint8Array`. Every writer emits UTF-8 text. It throws an `Error` carrying DocSpec's message
when a format name is unknown or the document cannot be converted.

| `from`     | `to`            |
|------------|-----------------|
| `docx`     | `blocknote`     |
| `html`     | `html`          |
| `markdown` | `oxa`           |
| `odt`      | `pandoc-native` |
|            | `markdown`      |

These are the same names the CLI takes for `--from` and `--to`, and the same pipeline: empty
headings, block quotes and paragraphs are dropped. See the [`docspec`](https://docs.rs/docspec)
crate docs for what each reader and writer preserves.

## Limits

- The whole input and the whole output sit in WebAssembly memory during the call. The event
  pipeline in between still streams, but this binding is not the constant-memory path; very
  large documents belong on the native CLI or server.
- `convert` is synchronous. Call it from a Web Worker to keep the page responsive.
- All readers and writers are compiled in; there is no per-format build yet.

## Build it from the workspace

This crate (`docspec-wasm`) is not published to crates.io. Building the npm package needs
[`wasm-pack`](https://wasm-bindgen.github.io/wasm-pack/) and Node 24:

```sh
just wasm-package  # Node and web builds, assembled into bindings/wasm/dist
just wasm-smoke    # install that package and convert a DOCX through every entry point
```

`packaging/` holds the assemble script, the smoke test, and the scripts the release job
uses to verify the package and pick its npm dist-tag. See
[bindings/README.md](https://github.com/docspec/docspec/blob/main/bindings/README.md) for
how bindings are laid out and released.

## Related

- [Architecture](https://github.com/docspec/docspec/blob/main/ARCHITECTURE.md) — the streaming pipeline and event model
- [`docspec`](https://docs.rs/docspec) — the native facade these bindings wrap
