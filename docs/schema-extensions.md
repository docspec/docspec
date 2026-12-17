# Schema Extensions: Proof of Concept

BlockNote, TipTap and ProseMirror let an application add its own node types to the editor schema. DocSpec's event set is fixed, so a document could never be converted into such a node. This document describes a proof of concept that makes the event model extensible, what it showed, and the designs it was weighed against.

Status: proof of concept. It covers custom **blocks** between the HTML reader and the BlockNote writer. Nothing here is a stable API yet.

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

Three pieces:

| Piece | API | Role |
| --- | --- | --- |
| Core | `Event::StartCustomBlock { name, attributes, id }` / `Event::EndCustomBlock` | A block identified by `name`, with a key-sorted map of boolean, integer or string attributes |
| HTML reader | `HtmlReader::with_custom_element("x-alert", "alert")` | Maps a custom element to a custom block; the element's attributes become string attributes, `id` becomes the block id |
| BlockNote writer | `BlockNoteWriter::with_custom_block("alert", CustomBlock::inline("alert"))` | Emits the custom block as a block of the editor's schema, with the attributes as `props` |

`CustomBlock::inline` describes a block with `content: "inline"` in its BlockNote block spec. `CustomBlock::without_content` describes one with `content: "none"`, such as a page break.

### The fallback rule

The rule that makes this safe is well-formedness Rule 14 in `docspec_core::event`: the children of a custom block must be well-formed block content on their own. Inline content is wrapped in a paragraph, never placed directly in the custom block.

A sink that does not know a name can therefore ignore the `StartCustomBlock` / `EndCustomBlock` pair and process the children as if the wrapper were not there. The extension degrades to its plain content instead of disappearing. Existing writers get this behaviour without any change, because they already ignore events they do not handle.

The BlockNote writer does the opposite translation for a registered inline block: it absorbs the paragraph boundaries and puts the inline content into the block's `content[]`, the same way it already treats paragraphs inside table cells.

### Try it

```sh
cargo run -p docspec-blocknote-writer --example custom_block
```

Input:

```html
<p>Before deploying:</p><x-alert type="warning">Back up the database first.</x-alert><p>Then run the migration.</p>
```

Output (formatted):

```json
[
  { "type": "paragraph", "content": [{ "type": "text", "text": "Before deploying:", "styles": {} }], "children": [] },
  { "type": "alert", "props": { "type": "warning" },
    "content": [{ "type": "text", "text": "Back up the database first.", "styles": {} }], "children": [] },
  { "type": "paragraph", "content": [{ "type": "text", "text": "Then run the migration.", "styles": {} }], "children": [] }
]
```

## Results

What the proof of concept showed:

- **It works end to end.** An HTML custom element converts to a custom BlockNote block with its props, through the unchanged `pipe` function.
- **No existing writer had to change.** The Markdown writer was not touched, and a new test confirms it writes a custom block's paragraph as an ordinary paragraph. The other writers were not tested individually; they compile unchanged because `Event` is `#[non_exhaustive]` and they already carry a wildcard arm.
- **Nothing that existed broke.** All existing workspace tests pass unchanged, and `cargo clippy --workspace --all-targets` is clean under the workspace's `pedantic` and `restriction` lints.
- **It stays streaming.** The reader keeps one tag name per open custom element. The writer keeps one small entry per open custom block. Neither buffers content. The one exception is a custom block inside a table cell, which is buffered and lifted out after the table like every other block in a cell (the existing behaviour tracked in #416).
- **The change is small.** About 420 added lines in library source, doc comments included, across three crates; another 510 lines are tests. The core change is two event variants, one `BlockKind` variant, and two types.
- **It is tested.** 11 new BlockNote writer tests, 10 new HTML reader tests, 2 new core tests, 1 new Markdown writer test, and a doctest each for the reader and the writer registration. Of the 149 new or changed executable source lines, 148 are covered; the uncovered one is the wildcard arm for future `AttributeValue` kinds, which cannot be reached today.

What it showed about the hard parts:

- **Nesting is where the cost is.** BlockNote's inline-content blocks cannot hold block children in `content[]`. When a heading or list appears inside an inline custom block, the writer ends the custom block and emits the rest as siblings. That is valid output, but the grouping is lost. A custom block with `content: "none"` plus real `children[]` nesting would need more of the writer's container machinery.
- **Paragraph boundaries are lost inside an inline custom block.** Two paragraphs concatenate without a separator, as they already do in table cells.
- **`StackTrackingSink` needed to know the new pair.** It tracks open containers by kind, so the new events had to be added to its table. Any adapter that keeps its own list of container events has the same obligation.

## Known limits

- Blocks only. Custom inline content and custom styles (ProseMirror marks) are not modelled.
- Library API only. The CLI, the HTTP server and the WASM binding cannot register extensions.
- Only the HTML reader produces custom blocks, and only the BlockNote writer consumes them.
- Integer attributes are `u32`, because that is the only number `docspec-json` writes today. HTML attributes always arrive as strings.
- Names are agreed out-of-band. Nothing checks that a reader and a writer mean the same thing by `"alert"`, and there is no namespacing.

## Alternatives considered

### A typed event per feature

Add `StartAlert`, `StartCallout` and so on to `Event` as needs arise. This is how DocSpec has grown so far, and it is the right answer for constructs many formats share: every writer can give a typed event a faithful rendering. It is the wrong answer for application-specific nodes. Core would need a release for each one, and it would accumulate events only one application understands. The two approaches combine well: a custom block that turns out to be common can be promoted to a typed event later.

### Raw passthrough

Pandoc's `RawBlock` carries a format name and a verbatim string that only the writer for that format emits. A reader could emit ready-made BlockNote JSON. It needs no schema knowledge anywhere, but the reader must know the target format, which breaks the decoupling of readers and writers that the architecture rests on. Other writers lose the content entirely, the content is a buffered string rather than a stream of events, and embedded images would bypass asset streaming.

### Generic events: `Event<X>`

Make the event type generic over an application-defined extension type, so extensions are checked at compile time. This gives the strongest typing, but the parameter spreads to `EventSource`, `EventSink`, every adapter, reader and writer, and the `AnyWriter` facade. Readers and writers from different authors could no longer be combined unless they agreed on `X`, and the CLI and HTTP server, which are configured at run time, could not use it at all.

### A handler trait on the writer

Instead of describing a custom block as data, let the application implement a trait that receives the event and writes JSON itself. This is the most flexible writer-side option: it can rename props, compute values, or emit several blocks. It is only usable from Rust, though, so it cannot be driven from a CLI flag or a config file, and a handler that writes into the middle of the writer's output can produce an invalid document. It is not exclusive with the data-driven registration; a trait could be added behind the same `with_custom_block` entry point if the data-driven form proves too narrow.

### Convention on existing events

Encode the extension in events that already exist, for example a block quote whose first line is `[!WARNING]` (the GitHub alert convention), and add an adapter or writer option that recognises it. This needs no core change and degrades naturally. It only works for extensions that resemble an existing block, it has nowhere to put arbitrary attributes, and a convention hidden in text is easy to trigger by accident.

### A generic attributed container with classes

Pandoc's `Div` and `Span` carry an identifier, a list of classes and key-value pairs, and filters give them meaning. The design here is the same idea with a single `name` instead of a class list. One name gives a writer an unambiguous lookup key; a class list would need a rule for which class decides the node type. Markdown's directive proposal (`:::alert{type=warning}`) uses a single name as well, and would be the natural Markdown syntax for a reader and writer of custom blocks.

### Other fallback rules

For a sink that does not know a name, the alternatives to "ignore the wrapper, keep the children" are to drop the whole subtree or to fail the conversion. Dropping loses content silently. Failing makes every extension a breaking change for every writer that has not been taught about it. Keeping the children matches how the pipeline already treats unsupported events and loses only the grouping.

## Open questions

1. **Is data-driven registration enough?** It is small and could be loaded from a config file for the CLI. A handler trait is more flexible but Rust-only.
2. **Should custom elements stay opt-in in the HTML reader?** Opt-in leaves existing conversions untouched. Mapping every hyphenated element automatically would need no reader configuration, but changes the event stream for existing input.
3. **Do custom blocks need real nesting?** Supporting `children[]` for custom blocks is the largest piece of missing writer work.
4. **Inline nodes and marks.** `StartCustomInline` and a `TextStyleKind::Custom` would follow the same pattern; whether they are needed depends on real schemas.
5. **How does the CLI and HTTP server expose this?** A mapping file (`element → name`, `name → block type + content kind`) is the obvious candidate.
6. **Attribute values.** Whether to widen numbers beyond `u32`, and whether readers should be able to declare attribute types so `<x-alert priority="2">` arrives as an integer.
