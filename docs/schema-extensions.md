# Schema Extensions: Proposal

BlockNote, TipTap and ProseMirror let an application add its own node types to the editor schema. DocSpec's event set is fixed, so a document can never be converted into such a node. This document proposes a way to make the event model extensible, reports what a prototype showed, and compares the design with its alternatives.

**Status: proposal.** None of the API below exists on `main`. A prototype of the core, HTML reader and BlockNote writer parts was built to test the design; it lives on the branch [`extensible-schema-poc`](https://github.com/docspec/docspec/tree/extensible-schema-poc) and is not part of this document's pull request. The attribute typing, the shared extensions description and the WebAssembly, CLI and HTTP parts were not prototyped. Each section says which is which.

The event pair and the hooks on the reader and writer are needed whichever way extensions are configured. How an application *supplies* its extensions is a separate choice, and this document describes three ways: a data description passed at run time, extensions written in Rust and compiled into a custom build, and an expression language inside the description. They are compared at the end.

## The problem

An editor built on BlockNote might define an `alert` block:

```json
{ "type": "alert", "props": { "type": "warning" }, "content": [ ... ], "children": [] }
```

DocSpec has no `StartAlert` event, and adding one to core for every application's blocks does not scale: core would have to know every schema anyone builds. The question is how a node that core has never heard of can travel from a reader to a writer.

## The design

Core carries one generic, named container. The reader and the writer are each told what the name means on their side; core never learns it.

```text
HTML                        events                              BlockNote
<x-alert type="warning">    StartCustomBlock {                  { "type": "alert",
  Back up first.              name: "alert",                      "props": { "type": "warning" },
</x-alert>                    attributes: { type: "warning" }     "content": [ ...text... ],
                            }                                     "children": [] }
                            StartParagraph, Text, EndParagraph
                            EndCustomBlock
```

### Core (prototyped)

Two event variants and two supporting types in `docspec-core`:

```rust
pub enum Event {
    // ...
    /// Begin a custom (schema-extension) block.
    StartCustomBlock {
        /// Free-form attributes of the block, keyed by attribute name.
        attributes: Attributes,
        /// Optional block identifier.
        id: Option<String>,
        /// Name identifying the kind of custom block, e.g. "alert".
        name: String,
    },
    /// End a custom (schema-extension) block.
    EndCustomBlock,
}

#[non_exhaustive]
pub enum AttributeValue {
    Boolean(bool),
    Integer(u32),
    String(String),
}

/// Ordered by key, so attributes are read and written in a deterministic order.
pub type Attributes = BTreeMap<String, AttributeValue>;
```

`Event` is `#[non_exhaustive]`, so adding the variants is not a breaking change. `StackTrackingSink` tracks open containers by kind and needs a matching `BlockKind::CustomBlock` entry in its table.

### The fallback rule (prototyped)

One new well-formedness rule makes the extension safe for every sink that has not been told about it:

> The children of a custom block MUST be well-formed block content on their own. Inline content is wrapped in a paragraph, never placed directly in the custom block.

A sink that does not know a name can therefore ignore the `StartCustomBlock` / `EndCustomBlock` pair and process the children as if the wrapper were not there. The extension degrades to its plain content instead of disappearing. Existing writers get this behaviour without any change, because they already ignore events they do not handle.

### HTML reader (prototyped)

A custom element is registered against a custom block name:

```rust
let reader = HtmlReader::from_str(html).with_custom_element("x-alert", "alert");
```

- Each `<x-alert>` element becomes a `StartCustomBlock` / `EndCustomBlock` pair.
- Text directly inside the element is wrapped in a paragraph, to satisfy the fallback rule.
- A custom element ends the open paragraph. Its end tag also closes custom elements still open inside it, and end of input closes all of them.
- Elements that are not registered are ignored, as today.

### BlockNote writer (prototyped)

A custom block name is registered against a block of the editor's schema:

```rust
let writer = BlockNoteWriter::new(output)
    .with_custom_block("alert", CustomBlock::inline("alert"))
    .with_custom_block("page-break", CustomBlock::without_content("pageBreak"));
```

- `CustomBlock::inline` describes a block whose BlockNote spec has `content: "inline"`. The writer absorbs the paragraph boundaries inside the custom block and puts the inline content into the block's `content[]`, the way it already treats paragraphs inside table cells.
- `CustomBlock::without_content` describes a block with `content: "none"`. It is written with `"content": null`; anything inside the custom block follows as sibling blocks.
- A custom block whose name is not registered is transparent.
- Inside a table cell, custom blocks are lifted out after the table like other block-level content.

## Attributes

### What the prototype does

- `StartCustomBlock` carries the `Attributes` map shown above.
- The HTML reader copies every attribute of the custom element into the map as a **string**, except `id`, which becomes the block identifier. A valueless attribute such as `open` arrives as the empty string.
- The BlockNote writer writes the map as the block's `props`, in key order. Booleans and integers are written as JSON booleans and numbers. `props` is omitted when the map is empty.

So `<x-alert type="warning" priority="2">` produces `"props": {"priority": "2", "type": "warning"}`: `priority` is the string `"2"`, not a number. Booleans and integers only appear when Rust code builds the event itself.

### What is missing, and the proposed design (not prototyped)

**Attribute types.** HTML and most other source formats only have string attributes, while a BlockNote `propSchema` declares each prop as a string, number or boolean. The extension description should declare the type of each attribute, and the reader should convert:

| Declared type | Source value | Event value |
| --- | --- | --- |
| `string` | `type="warning"` | `String("warning")` |
| `integer` | `priority="2"` | `Integer(2)` |
| `boolean` | `open`, `open=""`, `open="true"` | `Boolean(true)` |
| `boolean` | attribute absent, `open="false"` | attribute omitted, `Boolean(false)` |

A value that does not parse as its declared type is a conversion error, in line with the fail-fast rule. An attribute with no declared type stays a string.

**Wider values.** `Integer(u32)` exists only because `docspec-json` writes no other number. A real implementation should carry `i64` and `f64`, which needs `write_number` variants in `docspec-json`. Arrays and nested objects are deliberately left out: BlockNote props are scalars, and scalar-only attributes keep events small and cheap to clone. `AttributeValue` is `#[non_exhaustive]`, so they can be added later if ProseMirror or TipTap targets need them.

**Renaming.** Source and target may disagree on a name (`data-kind` in HTML, `type` in BlockNote). The description should allow a per-side attribute name, defaulting to the same name on both sides.

**Unknown attributes.** The prototype passes every attribute through to `props`. Once types are declared, the writer could instead write only declared attributes, so stray HTML attributes such as `class` do not end up in the document. This is an open question below.

## One description for every entry point (not prototyped)

The prototype registers extensions through Rust builder methods on one reader and one writer. That is not enough: the CLI, the HTTP server and the WebAssembly binding construct readers and writers through the `docspec` facade (`AnyReader`, `AnyWriter`) and have no access to those builders.

The registration is plain data, not callbacks, so it can be described once and handed to every entry point. The proposal is a single extensions description, keyed by custom block name:

```json
{
  "customBlocks": {
    "alert": {
      "attributes": {
        "type": "string",
        "priority": "integer",
        "open": "boolean"
      },
      "html": { "element": "x-alert" },
      "blocknote": { "type": "alert", "content": "inline" }
    },
    "page-break": {
      "html": { "element": "x-page-break" },
      "blocknote": { "type": "pageBreak", "content": "none" }
    }
  }
}
```

Each format reads only its own key. A format without a key for a block treats it as unregistered: a reader does not produce it, and a writer falls back to the children.

In Rust this becomes one type in the `docspec` facade, passed when the reader and writer are built:

```rust
/// Parsed extensions description. `Deserialize` behind a `serde` feature.
pub struct Extensions { /* custom blocks keyed by name */ }

let reader = AnyReader::from_reader_with(input_format, input, &extensions)?;
let writer = AnyWriter::with_extensions(output_format, output, &extensions);
```

`AnyReader` and `AnyWriter` forward the relevant part to the reader or writer they construct, using the builder methods from the prototype. Formats that do not support custom blocks ignore it.

## WebAssembly (not prototyped)

Today the binding exposes one function, `convert(input, from, to)`, and a JavaScript caller cannot register an extension. This matters most for this feature: the application that defines a custom BlockNote block is a JavaScript application, and it is the natural place to describe it.

### Proposed API

`convert` takes an optional fourth argument holding the extensions description above:

```js
import init, { convert } from "docspec-wasm";

await init();
const output = convert(html, "html", "blocknote", {
  customBlocks: {
    alert: {
      attributes: { type: "string", priority: "integer" },
      html: { element: "x-alert" },
      blocknote: { type: "alert", content: "inline" },
    },
  },
});
const blocks = JSON.parse(new TextDecoder().decode(output));
```

Calls with three arguments keep working unchanged.

On the Rust side:

```rust
#[wasm_bindgen]
pub fn convert(
    input: Vec<u8>,
    from: &str,
    to: &str,
    options: JsValue, // undefined when omitted
) -> Result<Vec<u8>, JsError> {
    let extensions: docspec::Extensions = if options.is_undefined() {
        docspec::Extensions::default()
    } else {
        serde_wasm_bindgen::from_value(options)?
    };
    // build AnyReader and AnyWriter with `extensions`, then pipe as today
}
```

A malformed description throws a JavaScript `Error` before the document is read, the same way an unknown format name does today.

### Why data rather than JavaScript callbacks

The alternative is to let JavaScript pass a function that is called for each custom block and returns the JSON to write. It is more flexible, but:

- every call crosses the WebAssembly boundary, which is slow on a per-event path;
- a callback that writes into the middle of the writer's output can produce an invalid document;
- the same extension could not be reused from the CLI or the HTTP server.

A data description covers the common case (rename a block, pass typed props through) and is the same description for all entry points. A callback hook can be added later for cases the description cannot express.

### What it costs

- **New dependencies.** `docspec-wasm` depends only on `wasm-bindgen` today. Reading an options object needs `serde` and `serde-wasm-bindgen` (or `serde_json`, if the options are passed as a JSON string instead). This increases the size of the `.wasm` file; the increase should be measured before choosing between the two.
- **TypeScript types.** The generated `.d.ts` would type the argument as `any`. A hand-written interface for the description should be shipped with the package, via a `typescript_custom_section`.
- **Keeping the editor and the description in sync.** The BlockNote block spec and the DocSpec description are written separately. A small JavaScript helper that derives the `blocknote` part and the attribute types from a BlockNote block spec's `type`, `content` and `propSchema` would remove the duplication. It belongs in a JavaScript package, not in the Rust crates.

### CLI and HTTP server

The same description serves both, and neither was prototyped:

- CLI: `docspec convert --extensions extensions.json --to blocknote input.html --output output.json`.
- HTTP: the server loads one description at start-up from a configured path. Accepting a description per request is possible but turns it into untrusted input that needs size limits.

## Extending in Rust and compiling your own build (not prototyped)

Instead of passing extensions across the WebAssembly boundary at run time, an application can write them in Rust and compile its own DocSpec build. The extension level is then the Rust API, and nothing needs to be described as data.

### It is a small crate, not a fork

The published WebAssembly binding is about 45 lines: it parses the format names, builds a reader and a writer, and pipes one into the other. An application writes its own crate of that size, depending on the published DocSpec crates:

```toml
[package]
name = "my-docspec"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
docspec-core = "2"
docspec-html-reader = "2"
docspec-blocknote-writer = "2"
wasm-bindgen = "0.2"
```

```rust
use std::io::Cursor;

use docspec_blocknote_writer::{BlockNoteWriter, CustomBlock};
use docspec_core::StackTrackingSink;
use docspec_html_reader::HtmlReader;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn convert(input: Vec<u8>) -> Result<Vec<u8>, JsError> {
    let reader = HtmlReader::from_reader(Cursor::new(input))
        .map_err(|error| JsError::new(&error.to_string()))?
        .with_custom_element("x-alert", "alert");
    let mut output = Vec::new();
    let writer = BlockNoteWriter::new(&mut output)
        .with_custom_block("alert", CustomBlock::inline("alert"));
    docspec_core::pipe(reader, StackTrackingSink::new(writer))
        .map_err(|error| JsError::new(&error.to_string()))?;
    Ok(output)
}
```

```sh
wasm-pack build --release --target web
```

The application then ships that `.wasm` file instead of the published `docspec-wasm` package. The builder methods are the ones from the prototype.

### A handler becomes practical

With no boundary to cross, an extension can be code instead of a fixed set of fields. The writer hook could take a function that decides, per block, how to write it:

```rust
let writer = BlockNoteWriter::new(&mut output).with_custom_block_fn(|block| {
    // `block` exposes the event's name, id and attributes.
    match block.name() {
        "alert" => {
            let kind = block.attribute_str("kind").unwrap_or("info");
            Some(CustomBlock::inline("alert").with_prop("type", kind))
        }
        _ => None, // transparent, as for any unregistered block
    }
});
```

The function returns a description of the block (type, props, content kind) and the writer does the writing. That keeps the output valid, which a handler writing raw JSON could not guarantee. It covers renamed and computed props, defaults, and choosing the block type from an attribute.

The same route allows what no description can express: an application can put its own adapter in the pipeline (an `EventSource` wrapping the reader) to reshape events before the writer sees them, for example to turn a run of sibling elements into one nested custom block.

### What it buys

- **No boundary problem.** No options object, no `serde` in the binding, no calls into JavaScript per event.
- **Full power.** Anything Rust can compute, including the shape transformations a definition cannot describe.
- **Smaller binaries.** A custom build includes only the readers and writers the application uses.
- **Less for DocSpec to design and keep stable.** No description format, no CLI flag, no server configuration.

### What it costs

- **Audience.** The people defining custom BlockNote blocks are JavaScript developers. They need a Rust toolchain, `wasm-pack`, and a build step in CI.
- **They leave the published package.** No `npm install` of a ready-made binding; they own their build and rebuild it on every DocSpec upgrade.
- **The Rust API becomes the contract.** The builder methods and the handler signature must stay stable across releases, because applications compile against them.
- **The same applies to the CLI and the server.** `docspec-http` is a library crate, so a custom server binary is conceivable; `docspec-cli` is a binary only. Neither has an entry point today that accepts a configured reader and writer, and what that would take was not investigated.

### What DocSpec would provide

- The core event pair and the reader and writer hooks (build steps 1 to 4 below).
- A guide, "Build your own DocSpec binding", walking through the crate above.
- A template repository with the crate, the `wasm-pack` command and a CI workflow, so the starting cost is a clone rather than a blank page.

## An expression language in the description (not prototyped)

The data description is easy to pass around but can only express what its fields allow: a block type, a content kind, and attributes copied across. The Rust route can express anything but needs a compiler. A small expression language, in the style of `jq`, sits between the two: the description stays plain text that every entry point can carry, and individual values in it are computed.

### What it would look like

Anywhere the description takes a fixed value, it could take an expression evaluated against the custom block:

```json
{
  "customBlocks": {
    "alert": {
      "html": { "element": "x-alert" },
      "blocknote": {
        "type": "if .attributes.kind == \"quote\" then \"callout\" else \"alert\" end",
        "content": "inline",
        "props": {
          "type": ".attributes.kind // \"info\"",
          "priority": ".attributes.priority | tonumber",
          "dismissible": ".attributes | has(\"dismissible\")"
        }
      }
    }
  }
}
```

The input to each expression is the start event as a JSON value:

```json
{ "name": "alert", "id": "a1", "attributes": { "kind": "warning", "priority": "2" } }
```

That covers, without Rust and without callbacks:

- renaming attributes (`kind` in the source, `type` in the editor);
- converting types (`tonumber`), which would replace the separate attribute type declarations;
- defaults (`//`);
- computed and conditional values, including choosing the block type.

A real syntax would need a way to tell a literal string from an expression, for example a wrapper object (`{ "expr": "..." }`) or a prefix. The example above leaves that out.

### The streaming limit

`jq` works on a whole value. DocSpec has a stream, and must not buffer documents. The safe scope is therefore narrow: **an expression sees one start event** (name, id, attributes) and nothing else. That is a small, bounded value, evaluated once per custom block.

An expression cannot see the block's content or its neighbours. Letting it do so would mean buffering the block's subtree, which is unbounded. So an expression language does not help with the hard cases described under "Prototype results": turning flat events into nested blocks, or lifting content out of a container. Those stay code.

### Which language

- **`jq` itself**, through an existing Rust implementation such as `jaq`. Familiar syntax and well documented elsewhere. `jq` is a complete programming language with recursion, so an expression can loop forever; expressions from untrusted users would need a step or time limit.
- **A language designed to terminate**, such as CEL (Common Expression Language) or JMESPath. Less familiar, but safe to evaluate on input from strangers, which matters if the HTTP server ever accepts a description per request.
- **A small DocSpec-specific subset**: paths, literals, a default operator, a few conversions and a conditional. Smallest and safest, but DocSpec would then own a language: its parser, its documentation and its compatibility promises.

None of these was evaluated. The dependency size, in particular its effect on the `.wasm` file, and the maintenance state of the candidate crates would have to be checked before choosing.

### What it costs

- **A second thing to learn.** Users write JSON and an expression language, and get errors from both.
- **Errors arrive late.** A description can be syntax-checked when it is loaded, but `tonumber` on `"abc"` only fails when a document contains it. By the fail-fast rule that fails the conversion.
- **Dependency or maintenance weight**, as above.
- **A ceiling that is still there.** It raises what a description can express, but stops at the streaming limit. Applications beyond it need the Rust route anyway.

## Comparing the ways to supply extensions

All four rest on the same core event pair and the same reader and writer hooks.

| | Data description | Description with expressions | Rust, custom build | JavaScript callbacks |
| --- | --- | --- | --- | --- |
| Who can write an extension | Anyone who can write JSON | Anyone who can write JSON and learn the expression syntax | Rust developers | JavaScript developers |
| Rename and pass attributes | Yes | Yes | Yes | Yes |
| Computed and conditional values | No | Yes | Yes | Yes |
| Reshape the structure | No | No | Yes, with an adapter | Only by buffering |
| Works from the published npm package, CLI and server | Yes | Yes | No, needs a custom build | WebAssembly only |
| Cost per event at the WebAssembly boundary | None | None | None | One call per custom block |
| Can produce an invalid document | No | No | No, if the hook returns a description | Yes, if it writes JSON itself |
| New work for DocSpec | Description format, facade plumbing, three entry points | The same, plus a language | A guide and a template | Binding only |
| What DocSpec must keep stable | The description format | The format and the language | The Rust API | The callback signature |

They are layers rather than rivals. The Rust API has to exist first, because the others are built on it. A data description is a thin layer over that API, and expressions are an extension of the description.

A reasonable order is therefore: build the Rust API and document the custom build; add the data description when applications that cannot compile Rust ask for it; add expressions only if the description proves too narrow in practice. Each step is useful on its own and none blocks the next. Which of these to commit to is the first open question below.

## Prototype results

What the prototype on `extensible-schema-poc` showed, for the parts marked "prototyped":

- **It works end to end.** An HTML custom element converts to a custom BlockNote block with its props, through the unchanged `pipe` function:

  ```html
  <p>Before deploying:</p><x-alert type="warning">Back up the database first.</x-alert><p>Then run the migration.</p>
  ```

  ```json
  [
    { "type": "paragraph", "content": [{ "type": "text", "text": "Before deploying:", "styles": {} }], "children": [] },
    { "type": "alert", "props": { "type": "warning" },
      "content": [{ "type": "text", "text": "Back up the database first.", "styles": {} }], "children": [] },
    { "type": "paragraph", "content": [{ "type": "text", "text": "Then run the migration.", "styles": {} }], "children": [] }
  ]
  ```

- **No existing writer had to change.** The Markdown writer was not touched, and a test confirmed it writes a custom block's paragraph as an ordinary paragraph. The other writers were not tested individually; they compiled unchanged because they already carry a wildcard arm.
- **Nothing that existed broke.** All existing workspace tests passed unchanged, and `cargo clippy --workspace --all-targets` was clean under the workspace's `pedantic` and `restriction` lints.
- **It stays streaming.** The reader keeps one tag name per open custom element. The writer keeps one small entry per open custom block. Neither buffers content. The one exception is a custom block inside a table cell, which is buffered and lifted out after the table like every other block in a cell (the existing behaviour tracked in #416).
- **The change is small.** About 420 added lines of library source, doc comments included, across three crates, plus about 510 lines of tests.
- **It is testable to the project's standard.** 24 new tests with exact-value assertions; 148 of the 149 new or changed executable source lines were covered. The uncovered line is the wildcard arm for future `AttributeValue` kinds, which cannot be reached.

What it showed about the hard parts:

- **Nesting is where the cost is.** BlockNote's inline-content blocks cannot hold block children in `content[]`. When a heading or list appears inside an inline custom block, the prototype ends the custom block and writes the rest as siblings. That is valid output, but the grouping is lost. Writing those blocks into the custom block's `children[]` needs more of the writer's container machinery.
- **Paragraph boundaries are lost inside an inline custom block.** Two paragraphs concatenate without a separator, as they already do in table cells.
- **Adapters that list container events must learn the new pair.** `StackTrackingSink` did. `SkipEmptyBlocks` only drops empty headings, block quotes and paragraphs, so an empty custom block such as a page break passes through it; this was read from the code, not tested.

## Known limits of the design as proposed

- Blocks only. Custom inline content and custom styles (ProseMirror marks) are not modelled.
- Names are agreed out-of-band. Nothing checks that a reader and a writer mean the same thing by `"alert"`, and there is no namespacing.
- Only the HTML reader and the BlockNote writer are covered. Each further format needs its own mapping: Markdown directives (`:::alert{type=warning}`) are the natural syntax for the Markdown reader and writer.

## Alternatives considered

### A typed event per feature

Add `StartAlert`, `StartCallout` and so on to `Event` as needs arise. This is how DocSpec has grown so far, and it is the right answer for constructs many formats share: every writer can give a typed event a faithful rendering. It is the wrong answer for application-specific nodes. Core would need a release for each one, and it would accumulate events only one application understands. The two approaches combine well: a custom block that turns out to be common can be promoted to a typed event later.

### Raw passthrough

Pandoc's `RawBlock` carries a format name and a verbatim string that only the writer for that format emits. A reader could emit ready-made BlockNote JSON. It needs no schema knowledge anywhere, but the reader must know the target format, which breaks the decoupling of readers and writers that the architecture rests on. Other writers lose the content entirely, the content is a buffered string rather than a stream of events, and embedded images would bypass asset streaming.

### Generic events: `Event<X>`

Make the event type generic over an application-defined extension type, so extensions are checked at compile time. This gives the strongest typing, but the parameter spreads to `EventSource`, `EventSink`, every adapter, reader and writer, and the `AnyWriter` facade. Readers and writers from different authors could no longer be combined unless they agreed on `X`, and the CLI, HTTP server and WebAssembly binding, which are configured at run time, could not use it at all.

### A handler that writes the output itself

Let the application implement a trait (or, in WebAssembly, pass a function) that receives the event and writes JSON directly. It can do anything, but a handler that writes into the middle of the writer's output can produce an invalid document, and across the WebAssembly boundary it costs a call per block. The Rust section above proposes the safer form: a function that returns a description of the block and leaves the writing to the writer.

### Convention on existing events

Encode the extension in events that already exist, for example a block quote whose first line is `[!WARNING]` (the GitHub alert convention), and add an adapter or writer option that recognises it. This needs no core change and degrades naturally. It only works for extensions that resemble an existing block, it has nowhere to put arbitrary attributes, and a convention hidden in text is easy to trigger by accident.

### A generic attributed container with classes

Pandoc's `Div` and `Span` carry an identifier, a list of classes and key-value pairs, and filters give them meaning. The design here is the same idea with a single `name` instead of a class list. One name gives a writer an unambiguous lookup key; a class list would need a rule for which class decides the node type.

### Other fallback rules

For a sink that does not know a name, the alternatives to "ignore the wrapper, keep the children" are to drop the whole subtree or to fail the conversion. Dropping loses content silently. Failing makes every extension a breaking change for every writer that has not been taught about it. Keeping the children matches how the pipeline already treats unsupported events and loses only the grouping.

## Suggested build order

Each step is one pull request that builds and ships alone.

1. **Core**: the event pair, `Attributes`, the well-formedness rule, the `StackTrackingSink` entry.
2. **`docspec-json`**: signed and floating-point numbers, then widen `AttributeValue`.
3. **BlockNote writer**: `with_custom_block`, including `children[]` nesting if question 3 below is answered yes.
4. **HTML reader**: `with_custom_element`, with declared attribute types.
5. **Guide and template** for building a custom binding. After this step, extending DocSpec in Rust is complete and usable.

The remaining steps are only needed if extensions should also be supplied at run time:

6. **Facade**: `Extensions`, its JSON form, and the `AnyReader` / `AnyWriter` constructors.
7. **WebAssembly**: the optional fourth argument and the TypeScript types.
8. **CLI and HTTP server**: `--extensions` and the start-up configuration.
9. **Expressions** in the description, if the fixed fields prove too narrow.

Steps 1, 3 and 4 can start from the prototype branch.

## Open questions

1. **How far up the layers should DocSpec go?** Rust only, with a guide for custom builds; plus a data description for run-time use; plus expressions. See "Comparing the ways to supply extensions". The main trade-off is reach: the Rust route asks JavaScript developers to run a Rust build.
2. **Should custom elements stay opt-in in the HTML reader?** Opt-in leaves existing conversions untouched. Mapping every hyphenated element automatically would need no reader configuration, but changes the event stream for existing input.
3. **Do custom blocks need real nesting?** Supporting `children[]` for custom blocks is the largest piece of missing writer work.
4. **Should the writer drop undeclared attributes?** Passing everything through is simplest; writing only declared attributes keeps stray source attributes out of the document.
5. **Inline nodes and marks.** A `StartCustomInline` event and a `TextStyleKind::Custom` would follow the same pattern; whether they are needed depends on real schemas.
6. **Options object or JSON string in WebAssembly?** An object is more natural to call; a string avoids one dependency. The size difference should decide.
7. **Per-request extensions in the HTTP server?** Useful for multi-tenant deployments, but it makes the description untrusted input.
8. **If expressions, which language?** `jq` is the most familiar but does not guarantee termination; CEL and JMESPath do; a DocSpec-specific subset is the smallest but is a language to maintain.
9. **Should the Rust hook be a function or only fixed registrations?** A function returning a block description covers computed props without any expression language, for applications that build their own binding.
