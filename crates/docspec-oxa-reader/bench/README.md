# Benchmark harness for the oxa reader prototype

Reference code for the parser comparison in [`docs/streaming-json.md`](https://github.com/docspec/docspec/blob/main/docs/streaming-json.md). It is its own Cargo workspace, outside DocSpec's workspace and lints, and uses `unsafe` for a counting global allocator that measures the heap peak of each reader pass.

```sh
python3 gen.py 250000 first long first.json      # ~100 MB, `type` first
python3 gen.py 250000 sorted long sorted.json    # ~100 MB, sorted keys
python3 gen.py 1000000 first short short.json    # ~250 MB, short texts
cargo build --release
# FIRST: struson | serde | jep | actson | scanner    SECOND: struson | jep | actson
target/release/oxa-reader-bench run first.json scanner actson
```

`run` prints pass 1 seconds, pass 2 seconds, total seconds, the event count, and the heap peak of each pass. Wrap it in `/usr/bin/time -f %M` for peak RSS. Other modes (`tree`, `slice`, `ignored`, `ignored-mem`, `skip`, `skip-nopath`, `mem-struson`, `mem-serde`) time the baselines quoted in the document.
