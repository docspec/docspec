# Changelog

All notable changes to DocSpec are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and DocSpec uses **ecosystem-level Semantic Versioning**: all 12 crates share a
single version, and any breaking change in any crate increments the ecosystem
major version. See [`RELEASING.md`](RELEASING.md) for the full policy.

For pre-1.5.0 history of individual crates, see git tags matching
`{crate}-v{version}` (e.g., `docspec-cli-v1.3.1`).

## [Unreleased]

## [2.0.0-rc.6](https://github.com/docspec/docspec/compare/v2.0.0-rc.5...v2.0.0-rc.6) - 2027-01-02

### Added

- [**breaking**] let readers take sources that are not Send

### Fixed

- *(markdown-reader)* drop a raw <br> outside any block

### Other

- [**breaking**] document thread-local conversion and asset streaming
- *(http,xml,test-utils)* explain must_use where ignoring the result hides a bug
- Merge pull request #600 from docspec/fix/markdown-leading-br
- *(deps)* update dependencies
- update Cargo.lock dependencies

## [2.0.0-rc.5](https://github.com/docspec/docspec/compare/v2.0.0-rc.4...v2.0.0-rc.5) - 2026-12-15

### Added

- *(oxa-writer)* write soft and hard line breaks as text
- *(oxa-writer)* write superscript text
- *(oxa-writer)* write subscript text
- *(oxa-writer)* write italic text as Emphasis
- *(oxa-writer)* write bold text as Strong

### Fixed

- *(odt-reader)* clamp heading levels above 9
- *(docx-reader)* keep the w:anchor fragment on external hyperlinks
- *(docx-reader)* reject '+' in hex colour and symbol values

### Other

- *(features)* run clippy on every docspec feature selection
- Merge pull request #704 from docspec/refactor/blocknote-writer-dead-code
- *(writers)* assert exact values in four writer tests
- *(blocknote-writer)* remove no-op helpers and an unreachable schema entry
- *(blocknote-writer)* correct list item and blockquote nesting in crate docs
- Merge pull request #697 from docspec/fix/docx-hex-plus-sign
- Merge pull request #701 from docspec/test/http-internal-exact-messages
- Merge pull request #700 from docspec/docs/drop-min-ident-chars-claim
- *(http)* assert exact Internal messages in conversion tests
- *(standards)* drop the unenforced min_ident_chars claim

## [2.0.0-rc.4](https://github.com/docspec/docspec/compare/v2.0.0-rc.3...v2.0.0-rc.4) - 2026-12-15

### Added

- *(docspec)* name each format once and parse it with FromStr
- *(oxa-writer)* write thematic breaks
- *(oxa-writer)* write headings

### Other

- Merge pull request #624 from docspec/feat/oxa-headings
- Merge pull request #560 from docspec/refactor/http-serde-json-bodies
- *(http)* serialize discovery and problem bodies with serde_json

## [2.0.0-rc.3](https://github.com/docspec/docspec/compare/v2.0.0-rc.1...v2.0.0-rc.3) - 2026-12-13

### Added

- *(odt-reader)* read lists as bullet lists
- *(odt-reader)* read hyperlinks
- *(odt-reader)* read headings
- *(html-writer)* write thematic breaks as hr
- *(html-writer)* write headings as h1–h6
- *(odt-reader)* read paragraphs from content.xml
- *(odt-reader)* add placeholder ODT input that yields an empty document
- *(odt-reader)* keep the text of text-namespace elements inside paragraphs
- *(http)* serve an RFC 9727 API catalog at /.well-known/api-catalog
- *(http)* publish an OpenAPI 3.1 document at /openapi.json
- *(http)* serve /.well-known/docspec discovery document
- *(http)* list supported media types on GET /conversion ([#518](https://github.com/docspec/docspec/pull/518))

### Fixed

- *(odt-reader)* take the input in constructors and reject directories
- *(markdown-reader)* close text styles around links
- *(docx-reader)* open run styles only for text
- *(html-reader)* treat self-closing <p/> as a plain start tag
- *(html-reader)* close the open paragraph when a new <p> starts
- *(html-reader)* recover from HTML parse errors the way browsers do
- *(odt-reader)* close a link only at its own anchor's end
- *(odt-reader)* match text attributes by local name
- *(http)* return std::io::Error from openapi_json
- *(http)* weigh Accept by most specific range and strict qvalues
- *(http)* stop reporting 422 client errors to Sentry and PostHog
- *(http)* honour q weights in Accept negotiation
- *(http)* leave the API catalog out of the OpenAPI document
- *(http)* make the api-catalog Link header resolve under a path prefix
- *(http)* leave the discovery endpoints out of the OpenAPI document
- *(http)* describe Accept in prose and keep utoipa out of the public API
- *(http)* make discovery links resolve under a path prefix
- *(cli)* refuse an identical missing path and report identity lookup errors
- *(cli)* refuse converting a file onto itself under any spelling of its path

### Other

- Merge pull request #556 from docspec/test/cli-exact-assertions
- Merge pull request #561 from docspec/refactor/bom-probe-take
- *(docspec)* name and document the BOM probe length
- *(docspec)* read the BOM probe with Read::take
- *(cli)* assert exact values instead of substrings on DocSpec's own output
- *(docker)* move the builder off the EOL rust:alpine3.20 tag
- Merge pull request #602 from docspec/fix/docx-empty-style-span
- *(docx-reader)* cover a styled run whose drawing resolves to an image
- *(xml)* extract docspec-xml from the docx and odt readers
- *(docx-reader)* drop the dead-code workaround that clippy 1.100 rejects
- *(zip)* extract docspec-zip from docx-reader
- Merge pull request #609 from docspec/fix/592-html-recoverable-errors
- *(html-reader)* name the p tag as a constant
- *(odt-reader)* name element names as constants
- Merge pull request #543 from docspec/docs/security-md-writer-buffers
- list the BlockNote and Pandoc writer buffers in SECURITY.md
- *(http)* publish openapi.json as a CI and release artifact
- Merge pull request #550 from docspec/refactor/http-server-config
- Merge pull request #549 from docspec/fix/http-422-telemetry
- *(http)* [**breaking**] take ServerConfig directly and remove the never-parsed clap Args
- Merge pull request #552 from docspec/refactor/http-drop-unused-async-allows
- Merge pull request #540 from docspec/fix/http-accept-q-values
- *(http)* delete the 11 dead unused_async allows
- Merge pull request #554 from docspec/build/docker-builder-image
- Merge pull request #547 from docspec/docs/http-readme-sentry-release
- *(http)* check the read-only 405 problem body on the API catalog
- *(http)* remove the /.well-known/docspec discovery document
- *(http)* note the rc pre-release pin until 2.0.0 ships
- *(http)* capture 500s with sentry::capture_error directly
- *(http)* drop the SENTRY_RELEASE bullet and fix the dependency version snippets
- *(http)* give the real reason discovery endpoints are not described
- *(http)* download the OAS 3.1 meta-schema on demand instead of vendoring it
- *(http)* check problem body members match the Problem schema
- *(http)* drop trailing slash from discovery base URL example
- *(http)* build 406 and 415 details from the MIME tables ([#517](https://github.com/docspec/docspec/pull/517))
- Merge pull request #605 from docspec/fix/579-same-file
- Merge pull request #604 from docspec/docs/599-odt-readme
- *(cli)* make the lookup-error tests fail under fail-open and gate them to Linux
- *(cli)* call odt a placeholder in the --from values
- *(cli)* list odt among the --from values in the README
- *(cli)* pin the clap bin name and strip forced colour in usage tests

## [2.0.0-rc.2](https://github.com/docspec/docspec/compare/v2.0.0-rc.1...v2.0.0-rc.2) - 2026-11-09

### Added

- *(odt-reader)* add placeholder ODT input that yields an empty document
- *(http)* serve an RFC 9727 API catalog at /.well-known/api-catalog
- *(http)* publish an OpenAPI 3.1 document at /openapi.json
- *(http)* serve /.well-known/docspec discovery document
- *(http)* list supported media types on GET /conversion ([#518](https://github.com/docspec/docspec/pull/518))

### Fixed

- *(odt-reader)* take the input in constructors and reject directories
- *(blocknote-writer)* clamp heading levels to 1–6
- *(docx-reader)* read hyperlink text inside ins/sdt/smartTag wrappers
- *(http)* weigh Accept by most specific range and strict qvalues
- *(http)* stop reporting 422 client errors to Sentry and PostHog
- *(http)* honour q weights in Accept negotiation
- *(http)* leave the API catalog out of the OpenAPI document
- *(http)* make the api-catalog Link header resolve under a path prefix
- *(http)* leave the discovery endpoints out of the OpenAPI document
- *(http)* describe Accept in prose and keep utoipa out of the public API
- *(http)* make discovery links resolve under a path prefix

### Other

- Merge pull request #556 from docspec/test/cli-exact-assertions
- Merge pull request #561 from docspec/refactor/bom-probe-take
- *(docspec)* name and document the BOM probe length
- *(docspec)* read the BOM probe with Read::take
- *(cli)* assert exact values instead of substrings on DocSpec's own output
- *(docker)* move the builder off the EOL rust:alpine3.20 tag
- Merge pull request #536 from docspec/fix/blocknote-heading-level-clamp
- Merge pull request #559 from docspec/refactor/blocknote-drop-leaf-child-kind
- *(blocknote-writer)* rewrap the lifted-content paragraphs
- *(blocknote-writer)* say lifted cell content becomes siblings of the outermost table
- *(blocknote-writer)* say block content in table cells is lifted, not dropped
- Merge pull request #558 from docspec/test/blocknote-use-test-utils
- Merge pull request #543 from docspec/docs/security-md-writer-buffers
- *(blocknote-writer)* delete the unconstructed ChildKind::Leaf and const _ dead-code dodges
- *(blocknote-writer)* use the shared builders and run_events helpers
- list the BlockNote and Pandoc writer buffers in SECURITY.md
- Merge pull request #539 from docspec/fix/docx-hyperlink-wrapped-runs
- Merge pull request #563 from docspec/test/docx-symbol-font-tables
- drop the per-test literal-suffix allows
- Merge pull request #562 from docspec/refactor/docx-parse-hex-color
- Merge pull request #564 from docspec/docs/docx-reader-crate-docs
- Merge pull request #545 from docspec/build/docx-reader-coverage-cfg
- Merge pull request #554 from docspec/build/docker-builder-image
- *(docx-reader)* pin that deletions inside a hyperlink stay dropped
- *(docx-reader)* cover non-ASCII input to parse_hex_color
- *(docx-reader)* one sortedness test for the five symbol-font tables
- *(docx-reader)* parse hex colours with from_str_radix
- *(docx-reader)* make the crate docs match the emitted event set
- *(deps)* bump zip to 9
- *(docx-reader)* run unit tests under coverage
- Merge pull request #551 from docspec/refactor/markdown-reader-mem-forget-expect
- *(markdown-reader)* replace the hidden mem_forget allow with a reasoned expect
- Merge pull request #549 from docspec/fix/http-422-telemetry
- Merge pull request #552 from docspec/refactor/http-drop-unused-async-allows
- Merge pull request #540 from docspec/fix/http-accept-q-values
- *(http)* delete the 11 dead unused_async allows
- Merge pull request #547 from docspec/docs/http-readme-sentry-release
- *(http)* check the read-only 405 problem body on the API catalog
- *(http)* remove the /.well-known/docspec discovery document
- *(http)* note the rc pre-release pin until 2.0.0 ships
- *(http)* capture 500s with sentry::capture_error directly
- *(http)* drop the SENTRY_RELEASE bullet and fix the dependency version snippets
- *(http)* give the real reason discovery endpoints are not described
- *(http)* download the OAS 3.1 meta-schema on demand instead of vendoring it
- *(http)* check problem body members match the Problem schema
- *(http)* drop trailing slash from discovery base URL example
- *(http)* build 406 and 415 details from the MIME tables ([#517](https://github.com/docspec/docspec/pull/517))
- *(cli)* pin the clap bin name and strip forced colour in usage tests

## [2.0.0-rc.1](https://github.com/docspec/docspec/compare/v1.21.11...v2.0.0-rc.1) - 2026-11-03

### Added

- *(http)* [**breaking**] add RFC 9457 problem types and the request id as instance
- *(cli)* [**breaking**] map errors to sysexits exit codes

### Fixed

- *(docx-reader)* one path rule for rels targets, parsed in a single pass
- *(pandoc-native-writer)* keep line breaks inside code blocks
- *(http)* set problem instance only for hyphenated UUID request ids
- *(http)* drop redundant variant from wildcard match arm
- *(http)* [**breaking**] use RFC 9110 phrase for 422 and drop charset from JSON media types
- *(cli)* exit by I/O kind for unreadable input and list codes in convert --help

### Other

- *(security)* list exactly the resource limits that exist
- Merge pull request #494 from docspec/feat/487-cli-exit-codes

## [1.21.11](https://github.com/docspec/docspec/compare/v1.21.10...v1.21.11) - 2026-10-21

### Fixed

- *(http)* classify conversion errors by kind, not by call position

### Other

- *(docx-reader)* share XML error, attribute and EOF helpers
- *(http)* cite RFC 9457 for problem details and document 422 detail policy

## [1.21.10](https://github.com/docspec/docspec/compare/v1.21.9...v1.21.10) - 2026-10-21

### Fixed

- *(docx-reader)* emit no text styles inside preformatted blocks
- *(docx-reader)* close preformatted block before a paragraph without pPr
- *(deps)* update rust crate html5ever to 0.40

### Other

- satisfy clippy lints introduced in Rust 1.99
- satisfy clippy lints introduced in Rust 1.98
- *(json)* remove duplicated emitter and backend logic
- Merge pull request #457 from docspec/refactor/blocknote-writer-cleanup
- *(blocknote-writer)* remove duplicated list and text-block logic
- *(cli,writers)* remove dead parameters and stale ignore-lists
- *(markdown-reader)* dedupe HTML translator and reader helpers
- *(pandoc-native-writer)* deduplicate block open/close paths
- *(http)* single MIME table and shared header/telemetry helpers

## [1.21.9](https://github.com/docspec/docspec/compare/v1.21.8...v1.21.9) - 2026-08-13

### Fixed

- *(deps)* update rust crate posthog-rs to 0.23.0
- *(cli)* correct DOCX support in convert help

### Other

- *(html-writer)* cover orphan end document

## [1.21.8](https://github.com/docspec/docspec/compare/v1.21.7...v1.21.8) - 2026-08-04

### Fixed

- *(docspec)* compile the reader doc examples only with their format
- *(docspec)* gate the Send assertions on a reader being compiled in
- *(docspec)* derive the reader and writer cfgs in build.rs
- *(docspec)* compile under every reader and writer feature selection

### Other

- *(docspec)* trim the comments around the derived cfgs
- *(docx-reader)* split document parsing into text, props, and media modules
- *(http)* extract conversion analytics into a private module

## [1.21.7](https://github.com/docspec/docspec/compare/v1.21.6...v1.21.7) - 2026-08-04

### Other

- *(docx-reader)* use a where clause for the extend trait bound
- *(docx-reader)* extract XmlCursor, EmitState, and PackageContext

## [1.21.6](https://github.com/docspec/docspec/compare/v1.21.5...v1.21.6) - 2026-08-03

### Fixed

- *(blocknote-writer)* close open child paragraph before emitting sibling block
- *(http)* adapt Sentry client options to 0.49 builder API
- *(deps)* update rust crate sentry to 0.49

### Other

- assert JSON output as readable documents
- *(memory)* resolve memtest child binaries via Cargo's target directory
- distinguish supported from experimental formats

## [1.21.5](https://github.com/docspec/docspec/compare/v1.21.4...v1.21.5) - 2026-08-03

### Fixed

- *(docspec)* stream DOCX in AnyReader::from_path instead of buffering
- *(http)* avoid panic when serializing error responses

### Other

- correct invalid commands, nonexistent APIs, and false capability claims
- *(markdown-reader)* drop dead_code allow and unused classify_start_tag
- *(http)* remove redundant inline allows already set workspace-wide

## [1.21.4](https://github.com/docspec/docspec/compare/v1.21.3...v1.21.4) - 2026-07-31

### Fixed

- *(deps)* update rust crate base64 to 0.23

### Other

- improve documentation

## [1.21.3](https://github.com/docspec/docspec/compare/v1.21.2...v1.21.3) - 2026-07-21

### Fixed

- *(deps)* update rust crate posthog-rs to 0.21.0
- *(deps)* update rust crate posthog-rs to 0.20.0

### Other

- fix clippy warnings

## [1.21.2](https://github.com/docspec/docspec/compare/v1.21.1...v1.21.2) - 2026-07-08

### Fixed

- *(docspec-http)* enable posthog Cargo feature by default

## [1.21.1](https://github.com/docspec/docspec/compare/v1.21.0...v1.21.1) - 2026-07-08

### Fixed

- *(docspec-http)* capture usable stacktraces on Sentry errors

## [1.21.0](https://github.com/docspec/docspec/compare/v1.20.1...v1.21.0) - 2026-07-08

### Added

- *(docspec-http)* add optional posthog analytics integration
- *(docspec-http)* propagate internal error source to Sentry

### Fixed

- *(deps)* update rust crate posthog-rs to 0.17.0

### Other

- add posthog feature flags and cargo-deny config

## [1.20.1](https://github.com/docspec/docspec/compare/v1.20.0...v1.20.1) - 2026-07-03

### Fixed

- *(blocknote-writer)* drop id field on list items

### Other

- update Cargo.lock dependencies

## [1.20.0](https://github.com/docspec/docspec/compare/v1.19.0...v1.20.0) - 2026-06-30

### Added

- *(docx-reader)* emit effective counter as start value on list resumption

## [1.19.0](https://github.com/docspec/docspec/compare/v1.18.3...v1.19.0) - 2026-06-30

### Added

- *(blocknote-writer)* unified lift policy for block nesting and cell content

### Fixed

- *(docx-reader)* ignore w:bCs and w:iCs in non-complex-script bold/italic detection

## [1.18.3](https://github.com/docspec/docspec/compare/v1.18.2...v1.18.3) - 2026-06-30

### Fixed

- *(docx-reader)* eagerly close lists on non-numbered paragraphs
- *(deps)* update rust crate quick-xml to 0.41

### Other

- update Cargo.lock dependencies

## [1.18.2](https://github.com/docspec/docspec/compare/v1.18.1...v1.18.2) - 2026-06-24

### Fixed

- *(http)* remove default 2 MiB request body cap

## [1.18.1](https://github.com/docspec/docspec/compare/v1.18.0...v1.18.1) - 2026-06-24

### Fixed

- *(docx-reader)* migrate paragraph-level parsing to recursive descent
- *(docx-reader)* migrate run-level parsing to recursive descent

### Other

- *(docx-reader)* replace denied state machine with read_to_end_into and remove dead dispatch
- *(docx-reader)* migrate table parsing to recursive descent
- *(docx-reader)* migrate hyperlink parsing to recursive descent

## [1.18.0](https://github.com/docspec/docspec/compare/v1.17.0...v1.18.0) - 2026-06-23

### Added

- *(blocknote-writer)* propagate colspan and rowspan to tableCell props

## [1.17.0](https://github.com/docspec/docspec/compare/v1.16.1...v1.17.0) - 2026-06-23

### Added

- *(blocknote-writer)* lift in-cell images to siblings after enclosing table

## [1.16.1](https://github.com/docspec/docspec/compare/v1.16.0...v1.16.1) - 2026-06-23

### Fixed

- *(docx-reader,blocknote-writer)* drop spurious gray background from no-op OOXML shading

## [1.16.0](https://github.com/docspec/docspec/compare/v1.15.0...v1.16.0) - 2026-06-23

### Added

- *(cli,http)* suppress empty headings, block quotes, and paragraphs by default
- *(core)* add SkipEmptyBlocks source adapter for empty Heading/BlockQuote/Paragraph suppression

### Other

- *(core)* make SkipEmptyBlocks::next_event iterative to guarantee O(1) stack
- *(docx-reader)* document StartHeading/StartBlockQuote emission and fix Out-of-Scope list

## [1.15.0](https://github.com/docspec/docspec/compare/v1.14.0...v1.15.0) - 2026-06-23

### Added

- *(docx-reader)* parse w:pict VML images

### Other

- update Cargo.lock dependencies

## [1.14.0](https://github.com/docspec/docspec/compare/v1.13.1...v1.14.0) - 2026-06-23

### Added

- *(docx-reader)* parse w:pict VML images

## [1.13.1](https://github.com/docspec/docspec/compare/v1.13.0...v1.13.1) - 2026-06-22

### Fixed

- *(docx-reader)* narrow preformatted style list and scope Verbatim Char to character styles

## [1.13.0](https://github.com/docspec/docspec/compare/v1.12.0...v1.13.0) - 2026-06-22

### Added

- *(docx-reader)* consolidate consecutive preformatted paragraphs into one block

### Other

- *(docx-reader)* unify DOCX corpus snapshot harness into snapshots.rs
- *(docx-reader)* exercise both DocxReader constructors in pandoc corpus, drop redundant synthetic tests
- *(docx-reader)* mirror pandoc DOCX corpus
- update Cargo.lock dependencies

## [1.12.0](https://github.com/docspec/docspec/compare/v1.11.0...v1.12.0) - 2026-06-22

### Added

- *(docx-reader)* consolidate consecutive preformatted paragraphs into one block

### Other

- *(docx-reader)* unify DOCX corpus snapshot harness into snapshots.rs
- *(docx-reader)* exercise both DocxReader constructors in pandoc corpus, drop redundant synthetic tests
- *(docx-reader)* mirror pandoc DOCX corpus

## [1.11.0](https://github.com/docspec/docspec/compare/v1.10.1...v1.11.0) - 2026-06-22

### Added

- *(docx-reader)* stream document XML from path

### Fixed

- *(deps)* update rust crate tower-http to 0.7

### Other

- correct DOCX capability claims
- *(core)* promote StyleStack from markdown-reader::html to docspec-core (no behavior change yet)
- simplify docx run state and copy value types
- *(blocknote-writer)* document highlight color name divergences
- *(blocknote-writer)* switch handler params to Option<&str>
- *(docx-reader)* introduce pandoc DOCX corpus snapshots
- *(docx-reader)* extract ensure_inline_context and emit_list_item_* helpers
- *(docx-reader)* extract shared paragraph-property-leaf and inline-atom helpers

## [1.10.1](https://github.com/docspec/docspec/compare/v1.10.0...v1.10.1) - 2026-06-12

### Fixed

- embed asset access in ImageSource::Asset via AssetHandle trait

## [1.10.0](https://github.com/docspec/docspec/compare/v1.9.0...v1.10.0) - 2026-06-11

### Added

- *(markdown-writer)* minimal markdown writer
- *(docx-reader)* image support
- *(markdown-reader)* translate raw HTML to DocSpec events

### Fixed

- *(blocknote-writer)* lift embedded elements/blocks
- *(docspec-docx-reader)* continued lists

### Other

- *(tests)* share event builders via docspec-test-utils
- *(tests)* centralize synth_docx fixture in docspec-test-utils
- *(tests)* share FailingWriter mock via docspec-test-utils
- *(tests)* share collect_events harness via docspec-test-utils
- *(tests)* share writer drive harness via docspec-test-utils
- *(docx-reader)* consolidate test collect_events helpers
- *(http)* centralize MIME constants

## [1.9.0](https://github.com/docspec/docspec/compare/v1.8.0...v1.9.0) - 2026-06-11

### Added

- *(docx-reader)* minimal list support
- *(docx-reader)* StartLink/EndLink for w:hyperlink
- *(pandoc-native-writer)* CodeBlock, Code

## [1.8.0](https://github.com/docspec/docspec/compare/v1.7.1...v1.8.0) - 2026-06-10

### Added

- *(docx-reader,blocknote-writer)* text color and highlight support
- *(core)* replace TextStyle with wrapper events
- *(docx-reader)* replace opaque-subtree counter with typed enum stack; shrink denylist
- *(docx-reader)* gridSpan, colspan, tblHeader, StartTableHeader support
- *(docx-reader)* symbol font character normalization (Wingdings/Webdings/Symbol)
- *(docx-reader)* Heading, BlockQuote, Preformatted
- *(pandoc-native-writer)* Headings
- *(pandoc-native-writer)* HorizontalRule, LineBreak, SoftBreak

### Fixed

- *(pandoc-native-writer)* prevent cross-close between paragraph and heading

### Other

- *(docx-reader)* split DOCX reader modules

## [1.7.1](https://github.com/docspec/docspec/compare/v1.7.0...v1.7.1) - 2026-06-09

### Fixed

- *(blocknote-writer)* skip default color props
- *(blocknote-writer)* skip default text alignment

## [1.7.0](https://github.com/docspec/docspec/compare/v1.6.0...v1.7.0) - 2026-06-09

### Added

- *(docx-reader)* honour w:rPr and w:pPr properties

### Other

- update Cargo.lock dependencies

## [1.6.0](https://github.com/docspec/docspec/compare/v1.5.1...v1.6.0) - 2026-06-09

### Added

- add DOCX input support across facade, CLI, and HTTP
- unify reader constructors
- make public enums non-exhaustive
- *(pandoc-native-writer)* Pandoc native writer
- *(docx-reader)* emit table events
- *(docx-reader)* emit Text("\t") for <w:tab>
- *(docx-reader)* emit LineBreak for <w:br>
- *(cli)* unify docspec-http into docspec as http subcommand

### Other

- *(docspec)* append InputFormat::Docx to preserve discriminants
- enforce dead_code lint and drop unused CliError variants

## [1.5.1](https://github.com/docspec/docspec/compare/v1.5.0...v1.5.1) - 2026-06-08

### Fixed

- *(docspec)* correctly organize features

### Other

- loosen semver violation checks
