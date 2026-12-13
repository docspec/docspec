# docspec-oxa-reader

**oxa.dev JSON to DocSpec event stream reader. Experimental prototype, not published.**

`docspec-oxa-reader` turns an [oxa.dev](https://oxa.dev/) JSON document into a DocSpec event stream without building a tree.

## Key order

A start event needs a node's `type` (and `level`) before its `children` or `value`, but JSON objects have no key order. The reader reads seekable input twice:

1. The first pass records a small header for each node whose `type` or `level` comes after its content.
2. The input is rewound, and the second pass streams events, taking each recorded header when it reaches that node.

Input that writes `type` first, as `docspec-oxa-writer` does, records nothing and stays in constant memory. Sorted keys (`jq -S`) record one header per container node, capped at `MAX_DEFERRED_HEADERS`.

## What it reads

`Document`, `Paragraph`, `Heading`, `ThematicBreak`, `Text`, and `Strong`, `Emphasis`, `Subscript` and `Superscript` as text styles. Other node types are dropped with their children; unknown keys are skipped.

Input must implement `Read + Seek`. Standard input and other streams are not supported yet.
