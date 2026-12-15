# Streaming JSON Documents

DocSpec readers emit events in document order and never hold a whole document in memory. JSON document formats such as [oxa.dev](https://oxa.dev/) and BlockNote put that rule under pressure, because JSON does not fix the order of an object's keys. This document records how we prototyped a streaming JSON reader, which designs we rejected, how five JSON parsers compared, and what we recommend.

The prototype lives on the [`feat/oxa-reader-prototype`](https://github.com/docspec/docspec/tree/64f69b65c8933a61634da584af1941a4528131fc/crates/docspec-oxa-reader) branch as an unpublished `docspec-oxa-reader` crate. It is reference code, not a release.

---

## 1. The Problem

A reader turns each JSON node into a start event, its children, and an end event. The start event needs the node's `type`, and for a heading its `level`, before the reader reaches the node's content:

```json
{"type": "Heading", "level": 2, "children": [{"type": "Text", "value": "Title"}]}
```

That works when `type` comes first, as DocSpec's own OXA writer emits it. JSON objects are unordered, though, and plenty of producers sort keys (`jq -S`, many serializers):

```json
{"children": [{"type": "Text", "value": "Title"}], "level": 2, "type": "Heading"}
```

Now the reader meets the children before it knows it is inside a heading. Any `value` before `type` causes the same problem for text nodes.

Parsing into a tree solves this trivially, and is exactly what DocSpec refuses to do: on our 100 MB test document a `serde_json::Value` tree peaked at 1.46 GB.

## 2. Options Considered

| | Approach | Memory | Why we did not pick it alone |
|---|---|---|---|
| A | Require `type` and scalars before `children` | constant | Rejects valid JSON from producers that sort keys |
| B | Buffer scalar keys until `type` arrives | bounded | Does not help when `children` comes first |
| C | On `children` before `type`, skip ahead to find `type`, then seek back | constant | Re-reads nested subtrees, O(n × depth) in the worst case, and needs byte positions |
| D | Buffer the subtree until `type` arrives | unbounded | Breaks the "never buffer full documents" rule |
| E | Guess the type from which keys are present | constant | Breaks as soon as two node types share keys |

Option C pointed at the design we kept: if the input can be read twice, the first read can find out everything the second read needs to know in advance.

## 3. The Two-Pass Design

The reader takes seekable input (`Read + Seek`) and reads it twice.

**Pass 1** walks the whole document and records a small *header* (`type` and `level`) for each node whose header keys come after its content keys (`children` or `value`). Every other node needs no record, because the second pass will read its header before its content anyway. Each record is keyed by the node's *ordinal*: its position in document order, counting every node object.

**Rewind** to the start of the input.

**Pass 2** streams events. It counts nodes the same way, and when it opens a node whose ordinal matches the next record, it takes that header. Because both passes count the same objects, they cannot disagree about which header belongs to which node.

A worked example, with sorted keys:

```json
{"children": [
  {"children": [{"type": "Text", "value": "Hi"}], "level": 2, "type": "Heading"}
], "type": "Document"}
```

| Ordinal | Node | Header after content? | Pass 1 records |
|---|---|---|---|
| 0 | Document | yes | `Document` |
| 1 | Heading | yes | `Heading`, level 2 |
| 2 | Text | no (`type` sorts before `value`) | nothing |

Pass 2 then emits `StartDocument`, `StartHeading { level: 2 }`, `Text("Hi")`, `EndHeading`, `EndDocument`, the same events as for the `type`-first version.

Details that matter:

- **Records are sparse.** Input that writes every header key (`type`, and `level` for a heading) before `children` and `value` records nothing, so memory stays constant. `type` first is not enough on its own: `{"type": "Heading", "children": [], "level": 2}` still needs a record, because `level` follows the content. Sorted input records one header per container node; text nodes never need one, because `"type"` sorts before `"value"`.
- **Records are sorted once.** Nodes close child-first but pass 2 meets them parent-first, so pass 1 sorts its records by ordinal before it finishes.
- **Dropped nodes are walked, not skipped.** A node of unknown type is dropped with its children, but pass 2 still walks the subtree so that the ordinals inside it stay in step with pass 1.
- **Limits.** Pass 1 rejects input with more than `MAX_DEFERRED_HEADERS` (1,000,000) records, and every parser enforces a JSON nesting depth of 128.
- **Errors come first.** With a validating pass 1, malformed JSON, a node without `type`, or a heading level outside 1–9 is reported before the first event is emitted.
- **Seekable input only.** Standard input and HTTP bodies cannot be rewound. The options for them are a single pass that requires `type` first and fails clearly otherwise, or spooling the input to a temporary file.

## 4. The Parsers Compared

The two passes need different things from a parser. Pass 1 only needs the structure, the four key names and two scalar values; pass 2 needs every string. We tried five ways to read the JSON:

| Parser | Style | Used for | How it plugs in |
|---|---|---|---|
| [struson](https://github.com/Marcono1234/struson) | pull reader with `skip_value` | pass 1 and 2 | Written directly against its API: `begin_object`, `next_name`, `skip_value` |
| [serde_json](https://github.com/serde-rs/json) | visitor callbacks | pass 1 | `DeserializeSeed` visitors that only look at node keys; serde has no pull API to stream pass 2 with |
| [json-event-parser](https://github.com/oxigraph/json-event-parser) | pull, one event per token | pass 1 and 2 | 49-line adapter to a shared token stream |
| [actson](https://github.com/michel-kraemer/actson-rs) | push parser with a feeder | pass 1 and 2 | 70-line adapter: refill the feeder on `NeedMoreInput`, read values with `current_str()` |
| Hand-written scanner | byte scanner using [memchr](https://github.com/BurntSushi/memchr) | pass 1 only | Follows only nesting, quotes and key names; does not validate or unescape, so an escaped key such as `"\u0074ype"` is not recognised as `type` and pass 1 rejects the node as having no `type`. `type` values are not unescaped either: a node whose header follows its content and whose `type` value contains an escape (`"Head\u0069ng"`) is recorded as an unknown type, and pass 2 then drops it and its children without an error |

json-event-parser, actson and the scanner all produce a flat stream of tokens (start and end of object and array, key, string, number, literal). Pass 1 and pass 2 are each written once against a small `Tokens` trait, so those three parsers share all of the reader's logic: key handling, header parsing, the depth limit and the event state machine.

All fifteen combinations of first and second pass produce identical events on every test document, including sorted and reversed key orders. No test document contains escaped keys or `type` values, where the scanner differs.

## 5. How We Measured

- **Documents.** A [generator](https://github.com/docspec/docspec/blob/64f69b65c8933a61634da584af1941a4528131fc/crates/docspec-oxa-reader/bench/gen.py) writes headings, paragraphs and bold text:
  - *long text, `type` first*: 250,000 sections, 100 MB, 2.5 M events; 76% of its bytes are inside strings, mostly paragraph text;
  - *long text, sorted keys*: the same content with keys sorted, which needs 750,001 records;
  - *short text*: 1,000,000 sections with 12-character paragraphs, 250 MB, 10 M events, to make tokens denser.
- **Harness.** A [benchmark binary](https://github.com/docspec/docspec/tree/64f69b65c8933a61634da584af1941a4528131fc/crates/docspec-oxa-reader/bench) times each pass separately and uses a counting global allocator to record each pass's heap peak. Peak RSS comes from `/usr/bin/time -f %M`.
- **Runs.** Files cached in memory, release build, medians of 3 runs (5 for the scanner chunk comparison).
- **Machine.** AMD Ryzen 9 5900X (12 cores), 32 GB RAM, Linux 6.18, rustc 1.100.1.

These are one document shape on one machine. The explanations in [section 7](#7-what-we-learned) are inferred from timings; we could not profile, because `perf` is not permitted on the test machine.

## 6. Results

### Speed of pass 1

Pass 2 fixed to struson. Seconds, lower is better.

| Pass 1 parser | Long text, `type` first (100 MB) | Long text, sorted (100 MB) | Short text (250 MB) |
|---|---|---|---|
| struson | 0.644 | 0.710 | 2.520 |
| serde_json | 0.331 | 0.376 | 1.107 |
| json-event-parser | 0.486 | 0.485 | 1.639 |
| actson | 0.381 | 0.388 | 1.360 |
| scanner (64 KiB chunks) | 0.203 | 0.193 | 0.729 |

### Speed of pass 2

Pass 1 fixed to serde_json. Seconds, lower is better.

| Pass 2 parser | Long text, `type` first | Long text, sorted |
|---|---|---|
| struson | 0.848 | 0.824 |
| json-event-parser | 0.615 | 0.596 |
| actson | 0.530 | 0.494 |

### End to end

| Combination | Long text, `type` first | Long text, sorted |
|---|---|---|
| struson + struson | 1.401 s (~70 MB/s) | 1.533 s |
| serde_json + struson | 1.218 s | 1.201 s |
| json-event-parser + json-event-parser | ~1.1 s (sum of the two pass medians) | ~1.1 s |
| scanner (8 KiB) + actson | 0.713 s (~140 MB/s) | 0.681 s |
| *serde_json tree, for comparison* | *1.00 s, 1.46 GB peak* | |

### Memory per pass

Heap peak of each pass on the long-text documents. The numbers include the harness's own 8 KB `BufReader`.

| Parser | Pass 1, `type` first | Pass 2, `type` first | Either pass, sorted |
|---|---|---|---|
| struson | 8.6 KB | 8.8 KB | +16 MB of records |
| serde_json | 16.0 KB | — | +16 MB of records |
| json-event-parser | 12.2 KB | 12.3 KB | +16 MB of records |
| actson | 16.4 KB | 16.6 KB | +16 MB of records |
| scanner, 64 KiB chunks | 136.2 KB | — | +16 MB of records |
| scanner, 8 KiB chunks | 16.3 KB | — | +16 MB of records |

Peak RSS of the whole process was 2.4–2.8 MB with `type` first and 13.8–15.9 MB with sorted keys, for every combination. Most of the first figure is the program itself.

### Scanner chunk size

Scanner for pass 1, actson for pass 2, medians of 5 runs.

| Document | 64 KiB: pass 1 / total | 8 KiB, allocated once: pass 1 / total |
|---|---|---|
| Long text, `type` first | 0.203 / 0.723 s | 0.189 / 0.713 s |
| Long text, sorted | 0.207 / 0.729 s | 0.200 / 0.681 s |
| Short text | 0.798 / 2.494 s | 0.655 / 2.284 s |

The smaller buffer is never slower, and 18% faster on the dense short-text document, probably because it stays in the CPU's fastest caches.

## 7. What We Learned

- **Memory does not depend on the parser.** Every parser works in kilobytes, independent of document size. The only thing that grows with the document is the record list for out-of-order nodes, and it is the same for every parser. Separately, each text value is copied whole into one `Text` event, so memory also grows with the largest single string value, even when no records are stored; the test documents only have short ones.
- **The record cap is too low.** The 100 MB sorted document needed 750,001 records, so a sorted document of about 133 MB would hit the 1,000,000 cap while using only about 16 MB. Records take 16 bytes and `Vec` doubling rounds the allocation up to 16 MB; 8-byte records and `shrink_to_fit` would bring it to about 6 MB, and the cap should rise or be expressed in bytes.
- **Cost per token dominates.** Every parser slows down per megabyte on the short-text document, where tokens are denser.
- **struson pays for its error messages.** It tracks the JSON path (`$.children[3]`) for errors; turning that off made a plain struson skip about 35% faster. It also needs several calls per token in pass 1 (`has_next`, `peek`, `next_name`, `skip_value`).
- **std's byte-reading fast path needs an owned `BufReader`.** serde_json reads one byte at a time. Passing it `&mut BufReader` lost std's fast path and made serde no faster than struson; wrapping the input in its own `BufReader` brought pass 1 from about 0.59 s to 0.36 s.
- **Copying strings costs.** actson copies every string, including text that pass 1 throws away; json-event-parser borrows unescaped strings but still UTF-8-validates every one.
- **The scanner wins by doing less.** It jumps to the end of each string with `memchr2`, and never validates, unescapes or copies. The price is that malformed JSON is only reported by pass 2, after events have gone out, and it needs fuzz testing before anyone relies on it.
- **actson was the fastest pass 2,** despite being a push parser: its events carry no payload, and values are read from its buffer only when asked for.
- **A gap in one combination.** With the scanner first and struson second, trailing data after the document is accepted, because the struson pass 2 stops reading when the root object closes.
- **Speed rarely matters here.** Real OXA documents are kilobytes to a few megabytes, so the difference between the fastest and slowest combination is milliseconds.

## 8. Ratings

Stars are relative to each other. *Eloquence* rates how clearly the code expresses the problem. *Total* weighs speed, memory and eloquence equally.

### Pass 1

| Parser | Speed | Memory | Eloquence | Total |
|---|---|---|---|---|
| json-event-parser | ⭐⭐⭐ | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐⭐ |
| actson | ⭐⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐⭐ | ⭐⭐⭐⭐ |
| struson | ⭐⭐ | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐⭐⭐ |
| scanner (8 KiB) | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐ | ⭐⭐⭐⭐ |
| serde_json | ⭐⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐ | ⭐⭐⭐ |

### Pass 2

| Parser | Speed | Memory | Eloquence | Total |
|---|---|---|---|---|
| json-event-parser | ⭐⭐⭐⭐ | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐⭐ |
| actson | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐⭐ | ⭐⭐⭐⭐ |
| struson | ⭐⭐⭐ | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐⭐⭐ |

### Why each eloquence rating

- **json-event-parser ⭐⭐⭐⭐⭐**: its events map one-to-one onto tokens and its `Cow<str>` borrows pass straight through; the adapter is a single `match`.
- **struson ⭐⭐⭐⭐**: the code reads like the problem (`begin_object`, `next_name`, `skip_value`), but every call needs an error conversion and the children loop needs a `has_next` / `peek` dance.
- **actson ⭐⭐⭐**: events carry no values, so each key or string needs a separate `current_str()` call that is only valid until the next event; I/O arrives as a `NeedMoreInput` event; three error types need mapping; and reading numbers with `current_str()` relies on undocumented behaviour.
- **serde_json ⭐⭐**: about 300 lines of seeds and visitors to say "walk the keys", with control flow inverted into callbacks and our own errors carried through a side channel.
- **scanner ⭐⭐**: careful index arithmetic with keep, shift and refill bookkeeping, plus deliberate shortcuts (long strings come back empty, escapes stay raw) whose invariants are easy to break.

### Project activity

As of 2026-12-13. Popularity, not quality; not part of the totals.

| Project | GitHub stars | crates.io downloads (all time / last 90 days) |
|---|---|---|
| serde_json | 5,832 | 1.82 B / 528 M |
| struson | 106 | 425 K / 171 K |
| actson | 49 | 384 K / 78 K |
| json-event-parser | 17 | 1.69 M / 685 K |
| memchr (used by the scanner) | 1,618 | 1.96 B / 557 M |

json-event-parser has few stars but many downloads: it is maintained by the Oxigraph project, which depends on it. All five projects had commits in the two weeks before this comparison.

## 9. Recommendation

**Use json-event-parser for both passes.**

- Both passes share the token code, so they count nodes identically by construction.
- Malformed input is rejected before the first event, with a line and column.
- It has the cleanest adapter and memory within a few kilobytes of the leanest (struson), at about 1.1 s per 100 MB.
- It is one dependency with no dependencies of its own.
- One limit to weigh against your inputs: the prototype's adapter keeps the parser's default 16 MiB buffer, so a document with a single token larger than that, such as one very long text value, fails in pass 1. `with_max_buffer_size` changes the limit.

If error messages with a JSON path matter more, use struson for both passes instead (about 1.4 s per 100 MB).

### Open questions

- **Non-seekable input.** Choose between a single `type`-first pass and spooling to a temporary file for standard input and HTTP bodies.
- **Record size and cap.** Move to 8-byte records, shrink the list after pass 1, and raise the cap or express it in bytes.
- **Async input.** json-event-parser and actson both offer tokio readers; the second pass could run over an async body.
- **BlockNote JSON.** Its blocks have the same shape (`type`, `props`, `content`, `children`), so the same design and token layer should carry over.

## 10. Reproducing

The prototype branch, by commit:

| Commit | What it adds |
|---|---|
| [`85a6ce6`](https://github.com/docspec/docspec/commit/85a6ce62c0a942e742e0cafcea0376d002b2ab0b) | The two-pass reader on struson |
| [`a0743d8`](https://github.com/docspec/docspec/commit/a0743d8372707dc6500b823828de94fc7345320c) | A serde_json first pass |
| [`cded31d`](https://github.com/docspec/docspec/commit/cded31dc3182277fed28f39f30beda10c2f1c58b) | json-event-parser, actson and the scanner, over a shared token layer |
| [`eb50fe6`](https://github.com/docspec/docspec/commit/eb50fe6932779592eab73d17dc0f10a557cf9974) | 8 KiB scanner chunks |
| [`64f69b6`](https://github.com/docspec/docspec/commit/64f69b65c8933a61634da584af1941a4528131fc) | The benchmark harness and document generator |

```sh
git switch feat/oxa-reader-prototype
cargo test -p docspec-oxa-reader          # every pass combination, same events
cd crates/docspec-oxa-reader/bench
python3 gen.py 250000 first long first.json
python3 gen.py 250000 sorted long sorted.json
python3 gen.py 1000000 first short short.json
cargo build --release
target/release/oxa-reader-bench run first.json jep jep
```

`OxaReader::with_passes(reader, FirstPass::…, SecondPass::…)` selects the parser for each pass.
