# DocSpec

**Streaming document conversion that keeps as little of the document in memory as the format allows.**

Documents, as they flow. DocSpec reads a document as a stream of typed events and
writes it back out in another format — one event at a time, in constant memory for
DOCX and HTML read from a path apart from the cases under
[Not bounded](SECURITY.md#not-bounded); Markdown is bounded by its input size.
Streaming is the whole point; the [Manifesto](MANIFESTO.md) explains why.

**Funded by** [NLnet](https://nlnet.nl) through the [NGI0 Commons Fund](https://nlnet.nl/commonsfund/), and the Netherlands' [Ministry of the Interior and Kingdom Relations](https://www.rijksoverheid.nl/ministeries/ministerie-van-binnenlandse-zaken-en-koninkrijksrelaties).

<p>
  <a href="https://nlnet.nl"><img src="https://raw.githubusercontent.com/docspec/.github/main/assets/nlnet-banner.svg" alt="NLnet" height="40"></a>
  &nbsp;&nbsp;
  <a href="https://nlnet.nl/commonsfund/"><img src="https://raw.githubusercontent.com/docspec/.github/main/assets/ngi0-commons.svg" alt="NGI0 Commons Fund" height="40"></a>
  &nbsp;&nbsp;
  <a href="https://www.rijksoverheid.nl/ministeries/ministerie-van-binnenlandse-zaken-en-koninkrijksrelaties"><img src="https://raw.githubusercontent.com/docspec/.github/main/assets/minbzk.jpg" alt="Ministerie van Binnenlandse Zaken en Koninkrijksrelaties" height="40"></a>
</p>

**Used by** [DINUM — La Suite Numérique](https://lasuite.numerique.gouv.fr).

<p>
  <a href="https://lasuite.numerique.gouv.fr"><img src="https://raw.githubusercontent.com/docspec/.github/main/assets/dinum-gouv.svg" alt="Gouvernement" height="36"></a>
  &nbsp;&nbsp;
  <a href="https://lasuite.numerique.gouv.fr"><img src="https://raw.githubusercontent.com/docspec/.github/main/assets/lasuite.svg" alt="La Suite Numérique" height="36"></a>
</p>

## Getting started

Two ways in, depending on what you need.

### Convert a file — the CLI

Install with Cargo:

```sh
cargo install docspec-cli
```

Convert a document — the formats are inferred from the input and output file extensions:

```sh
docspec convert report.docx --output report.md
```

Or pipe through stdin and name the formats explicitly:

```sh
echo '# Hello' | docspec convert --from markdown --to blocknote
```

### Run the API — Docker or the CLI

The `ghcr.io/docspec/api` image is the conversion server, ready to run with no Rust toolchain:

```sh
docker run --rm -p 3000:3000 ghcr.io/docspec/api
```

Installed the CLI instead? It ships the same server:

```sh
docspec http            # serves on 127.0.0.1:3000
```

Either way, send it a document — the `Content-Type` picks the reader, the `Accept` header picks the writer (BlockNote JSON by default):

```sh
curl -X POST http://localhost:3000/conversion \
     -H 'Content-Type: text/markdown' \
     -d '# Hello'
```

`GET /conversion` lists the media types the running server reads and writes, `GET /openapi.json` describes the conversion and health endpoints in OpenAPI 3.1, `GET /health` is the liveness check; [`docspec-http`](crates/docspec-http) has the full endpoint, header, and format reference.

## What it reads and writes

Readers and writers are fully decoupled: any reader can feed any writer, because the
event stream is the only contract between them. That decoupling is *mechanical* — every
pairing runs, but a conversion is only as faithful as its least-capable endpoint.

Formats carry one of two statuses:

- **Supported** — intended for production use within its documented mapping. Common
  document structure is covered, and the known limitations are part of the maintained
  contract. This does not mean lossless interchange.
- **Experimental** — coverage is deliberately incomplete. Common structures may be
  **silently omitted from the output**. Don't rely on it where fidelity matters.

| Direction  | Format           | Status           | Coverage today                                                    |
| ---------- | ---------------- | ---------------- | ----------------------------------------------------------------- |
| **Reads**  | DOCX             | **Supported**    | Headings, tables, lists, hyperlinks, images, run styles, colors    |
| **Reads**  | Markdown         | **Supported**    | CommonMark + GFM tables and strikethrough[^markdown-memory]        |
| **Reads**  | HTML             | *Experimental*   | `<p>` elements and their text only — every other tag is dropped    |
| **Writes** | BlockNote JSON   | **Supported**    | Headings, lists, tables, links, images, styles, quotes, code       |
| **Writes** | Pandoc native    | *Experimental*   | Paragraphs, headings, styles, code; no lists, tables, links, images |
| **Writes** | Markdown         | *Experimental*   | Paragraphs and headings, text only                                 |
| **Writes** | HTML             | *Experimental*   | Paragraphs, headings, thematic breaks, code blocks and text        |
| **Writes** | oxa.dev JSON     | *Experimental*   | Paragraphs, headings, thematic breaks, bold, italic, subscript, superscript|

This table is the canonical statement of format maturity. Each crate's README remains the
authoritative reference for exactly which events it handles and drops.

[^markdown-memory]: The Markdown reader holds the whole source in memory while it parses
    (`pulldown-cmark` is borrow-based), so peak memory is about 3× the input size. Events
    still flow one at a time. DOCX and HTML read from a path stream in constant memory apart
    from the cases under [Not bounded](SECURITY.md#not-bounded).

## Why DocSpec?

Most document converters load the whole file into memory, build a tree, and hope it fits. That works until someone uploads a 200 MB report — or until you need the same converter to run inside a browser tab. DocSpec exists to turn real-world documents into what modern **web editors** actually consume — BlockNote JSON, oxa.dev — event by event, holding as little of the document as each parser allows.

Streaming event by event is the one decision everything else follows from:

- **It runs where your editor runs.** The same Rust compiles to a native server, a WebAssembly module in the browser, or an embedded target — one codebase, every surface, no separate front-end and back-end converters drifting apart.
- **Its memory stays flat.** For DOCX and HTML read from a path, a 1 KB note and a 500 MB document cost about the same to convert, apart from the cases under [Not bounded](SECURITY.md#not-bounded). Markdown is bounded by its input size.
- **It stays honest.** On corrupt input it stops and says so — no half-converted output quietly reaching your database.

DocSpec is the Rust successor to [NLdoc](https://gitlab.com/logius/nldoc), rebuilt for public-sector digital sovereignty: funded by [NLnet](https://nlnet.nl) and the Dutch Ministry of the Interior, and used in production by [La Suite](https://lasuite.numerique.gouv.fr) to import documents into its collaborative editor. The [Manifesto](MANIFESTO.md) is the long version of why.

## The crates

DocSpec is a Cargo workspace. Most users want the [`docspec`](crates/docspec) facade;
reach for the individual crates when you want the smallest possible dependency footprint.

**Core**

- [`docspec`](crates/docspec) — convenience facade; readers, writers, and core types behind feature flags
- [`docspec-core`](crates/docspec-core) — the event model, the `EventSource`/`EventSink` traits, and the streaming pipeline
- [`docspec-zip`](crates/docspec-zip) — ZIP container access shared by the DOCX and ODT readers
- [`docspec-xml`](crates/docspec-xml) — XML error and decoding helpers shared by the DOCX and ODT readers

**Readers**

- [`docspec-docx-reader`](crates/docspec-docx-reader) — DOCX
- [`docspec-html-reader`](crates/docspec-html-reader) — HTML
- [`docspec-markdown-reader`](crates/docspec-markdown-reader) — Markdown (CommonMark + GFM)
- [`docspec-odt-reader`](crates/docspec-odt-reader) — ODT (paragraphs, headings, links, and bullet lists)

**Writers**

- [`docspec-html-writer`](crates/docspec-html-writer) — HTML
- [`docspec-markdown-writer`](crates/docspec-markdown-writer) — Markdown
- [`docspec-blocknote-writer`](crates/docspec-blocknote-writer) — BlockNote JSON
- [`docspec-oxa-writer`](crates/docspec-oxa-writer) — oxa.dev JSON
- [`docspec-pandoc-native-writer`](crates/docspec-pandoc-native-writer) — Pandoc native

**Primitives & tooling**

- [`docspec-json`](crates/docspec-json) — streaming JSON emission primitives for custom writers
- [`docspec-cli`](crates/docspec-cli) — the `docspec` command-line binary
- [`docspec-http`](crates/docspec-http) — the HTTP conversion server
- [`@docspec/wasm`](bindings/wasm) — WebAssembly bindings, on npm

## Documentation

- [Manifesto](MANIFESTO.md) — philosophy and values
- [Architecture](ARCHITECTURE.md) — the streaming pipeline, reader/writer contracts, and the event model
- [Coding Standards](CODING_STANDARDS.md) — the code style and the review bar
- [Contributing](CONTRIBUTING.md) — workflow, commits, PRs, semver
- [Bug Triage & Reporting](TRIAGE.md) — filing actionable bug reports and how we triage them
- [Testing](TESTING.md) — the coverage floor and test philosophy
- [Security](SECURITY.md) — error handling by context, resource limits
- [Agents](AGENTS.md) — guidance for AI agents working in this repo

## What we stand for

- **Memory conscious** — constant memory for DOCX and HTML read from a path apart from the cases under [Not bounded](SECURITY.md#not-bounded), Markdown bounded by input size; every allocation earns its keep.
- **Streaming first** — events flow one at a time; for DOCX and HTML read from a path, nothing accumulates apart from the cases under [Not bounded](SECURITY.md#not-bounded).
- **Fail fast** — on corruption we stop and say so: no partial output, no silent truncation.
- **No unsafe** — the workspace forbids `unsafe` entirely.
- **Proven** — a 98% coverage floor on new and changed executable Rust lines in covered crates; no `unwrap` or `expect` in source.

## Status

DocSpec is under active development. The architecture is stable and the event model is
defined; readers and writers land incrementally. We keep the public API honest about
what is supported today versus what a crate silently drops.

## Contributing

DocSpec is built in the open, and contributions are welcome — a new reader or writer, a bug fix, a sharper doc, a failing test that pins down an edge case. We hold a high bar (no `unsafe`, no `unwrap` in source, a 98% coverage floor on new and changed executable Rust lines in covered crates), but the bar is written down, not hidden. Start with [CONTRIBUTING.md](CONTRIBUTING.md) for the full workflow.

A few good entry points:

- **Found a bug?** [Bug Triage & Reporting](TRIAGE.md) shows what makes a report we can fix today. Security issues go [privately](SECURITY.md) — never a public issue.
- **Have an idea, or a design to talk through?** Open an [issue](https://github.com/docspec/docspec/issues/new) and tag it as a proposal.
- **Ready to write code?** [Building and Running Locally](CONTRIBUTING.md#building-and-running-locally) gets you set up in a few commands.

Every contribution is attributed in the git history, and we treat review as collaboration, not gatekeeping.

## License

[MIT](LICENSE).

## Thanks

This work grew out of the mentoring and support of
[@virgile-dev](https://github.com/virgile-dev).
