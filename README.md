# jsdiff-rs

Fast, linear-memory Rust drop-in replacement for [`kpdecker/jsdiff`](https://github.com/kpdecker/jsdiff) backed by [`similar`](https://docs.rs/similar) and NAPI-RS (`#![forbid(unsafe_code)]`, zero runtime npm dependencies).

## Why `jsdiff-rs`?

- **Solves `kpdecker/jsdiff#396` O(D²) memory crashes**: uses linear-space Myers (and optional Patience/LCS) diffing in Rust (`O(N + M)` memory) so large divergent source files and lockfiles never OOM Node.js.
- **Solves `CVE-2026-24001` DoS**: O(n) non-backtracking `parsePatch` and bounded-search `applyPatch` with zero ReDoS or runaway allocations on malformed hunk headers.
- **Drop-in `jsdiff` API**: `diffChars`, `diffWords`, `diffWordsWithSpace`, `diffLines`, `diffTrimmedLines`, `diffSentences`, `diffCss`, `diffJson`, `structuredPatch`, `createTwoFilesPatch`, `createPatch`, `parsePatch`, `applyPatch`, `applyPatches`, `reversePatch`, `formatPatch`, `convertChangesToXML`.

## Benchmarks

Measured on Apple Silicon (`npm run bench`, `diff 9.0.0` vs `jsdiff-rs 0.1.0`, Node v26.13.1, warmed-up median latency):

| Workload | `diff` (ms) | `jsdiff-rs` (ms) | Speedup |
| --- | ---: | ---: | ---: |
| `diffLines` (2k LOC, 5% edits) | 2.075 | 0.704 | **2.9x** |
| `diffLines` (500 LOC, 80% divergent) | 15.980 | 0.188 | **85.2x** |
| `createPatch` (2k LOC) | 2.227 | 0.796 | **2.8x** |
| `parsePatch` + `applyPatch` (2k LOC) | 0.223 | 0.193 | **1.2x** |
| `diffJson` (1,500 keys) | 293.861 | 7.355 | **40.0x** |

On 20,000 completely divergent lines (`jsdiff#396` stress test), `jsdiff-rs` completes in **6.6 ms** in linear memory.

## Installation

```bash
npm install jsdiff-rs
```

## Quick Start

```js
const { diffLines, createPatch, applyPatch } = require("jsdiff-rs");

const changes = diffLines("alpha\nbeta\ngamma\n", "alpha\nBETA\ngamma\n");
const patch = createPatch("app.ts", "alpha\nbeta\n", "alpha\nBETA\n");
const updated = applyPatch("alpha\nbeta\n", patch);
```

## License

MIT
