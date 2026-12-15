# docspec-wasm

**WebAssembly bindings for the DocSpec document conversion library.**

A thin `wasm-bindgen` layer over the [`docspec`](https://docs.rs/docspec) facade: one
function, `convert`, runs any DocSpec reader into any DocSpec writer inside the browser or
Node, with no server round-trip. The document never leaves the device.

This crate is not published to crates.io or npm; you build it from the workspace.

## Build it

```sh
wasm-pack build crates/docspec-wasm --release --target web
```

Use `--target nodejs` for Node. `just wasm-smoke` builds the Node package and converts a
DOCX inside it.

## Use it

```js
import init, { convert } from "./pkg/docspec_wasm.js";

await init();
const docx = new Uint8Array(await file.arrayBuffer());
const output = convert(docx, "docx", "blocknote"); // Uint8Array
const blocks = JSON.parse(new TextDecoder().decode(output));
```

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

## Related

- [Architecture](https://github.com/docspec/docspec/blob/main/ARCHITECTURE.md) — the streaming pipeline and event model
- [`docspec`](https://docs.rs/docspec) — the native facade these bindings wrap
