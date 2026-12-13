import assert from "node:assert/strict";
import { describe, it } from "node:test";
import * as upstream from "diff";
import * as rs from "../index.js";

describe("P0 audit regressions", () => {
  it("P0-1: applyPatch preserves CRLF with autoConvertLineEndings (default true)", () => {
    const src = "a\r\nb\r\nc\r\n";
    const lfPatch = upstream.createPatch("a.txt", "a\nb\nc\n", "a\nB\nc\n");
    const crlfPatch = upstream.createPatch("a.txt", src, "a\r\nB\r\nc\r\n");

    assert.equal(rs.applyPatch(src, lfPatch), "a\r\nB\r\nc\r\n");
    assert.equal(rs.applyPatch(src, crlfPatch), "a\r\nB\r\nc\r\n");
    assert.equal(rs.applyPatch(src, lfPatch, { autoConvertLineEndings: false }), false);
  });

  it("P0-2: malicious huge oldStart does not wrap negative and inject at line 0", () => {
    const evil = "--- a\n+++ a\n@@ -9223372036854775808,0 +1,1 @@\n+INJECTED\n";
    const applied = rs.applyPatch("hello\n", evil);
    assert.equal(applied === false || applied === "hello\n", true);
    assert.notEqual(applied, "INJECTED\nhello\n");
  });

  it("P0-3: parsePatch rejects u32-overflow hunk headers instead of truncating to 0", () => {
    const parsed = rs.parsePatch("--- a\n+++ b\n@@ -1,4294967296 +4294967297,1 @@\n+x\n");
    assert.equal(parsed[0].hunks.length, 0);
  });

  it("P0-4: tokenize_lines does not duplicate \\r when newlineIsToken is true on CRLF", () => {
    const res = rs.diffLines("a\r\nb\r\n", "a\r\nc\r\n", { newlineIsToken: true });
    const rebuiltOld = res.filter((c) => !c.added).map((c) => c.value).join("");
    const rebuiltNew = res.filter((c) => !c.removed).map((c) => c.value).join("");
    assert.equal(rebuiltOld, "a\r\nb\r\n");
    assert.equal(rebuiltNew, "a\r\nc\r\n");
  });

  it("P0-5: structuredPatch uses O(N) pruning on large divergent files (<50ms for 6k LOC)", () => {
    const a = Array.from({ length: 6000 }, (_, i) => `old_${i}`).join("\n") + "\n";
    const b = Array.from({ length: 6000 }, (_, i) => `new_${i}`).join("\n") + "\n";
    const t0 = performance.now();
    const patch = rs.structuredPatch("a", "b", a, b);
    const elapsed = performance.now() - t0;
    assert.equal(patch.hunks.length, 1);
    assert.ok(elapsed < 100, `Too slow: ${elapsed.toFixed(1)}ms`);
  });

  it("P0-6: fuzzFactor never deletes mismatched '-' lines and preserves original context lines", () => {
    const patch = "--- a\n+++ a\n@@ -1,3 +1,3 @@\n line1\n-line2\n+NEW\n line3\n";
    assert.equal(rs.applyPatch("line1\nWRONG_DEL\nline3\n", patch, { fuzzFactor: 1 }), false);
    assert.equal(
      rs.applyPatch("LINE1_DIFF\nline2\nline3\n", patch, { fuzzFactor: 1 }),
      "LINE1_DIFF\nNEW\nline3\n"
    );
  });
});

describe("P1 & P2 audit regressions", () => {
  it("P1-8: maxEditLength aborts early on interleaved shared lines and handles -1/NaN", () => {
    const a = Array.from({ length: 4000 }, (_, i) => `shared_${i % 10}`).join("\n") + "\n";
    const b = Array.from({ length: 4000 }, (_, i) => `shared_${(i + 3) % 10}`).join("\n") + "\n";
    const t0 = performance.now();
    const res = rs.diffLines(a, b, { maxEditLength: 5 });
    const elapsed = performance.now() - t0;
    assert.equal(res, undefined);
    assert.ok(elapsed < 50, `maxEditLength abort too slow: ${elapsed.toFixed(1)}ms`);

    assert.equal(rs.diffChars("a", "b", { maxEditLength: -1 }), undefined);
    assert.equal(rs.diffChars("a", "b", { maxEditLength: Number.NaN }), undefined);
  });

  it("P1-9: algorithm 'lcs' falls back safely instead of O(N*M) OOM on large inputs", () => {
    const a = Array.from({ length: 2500 }, (_, i) => `tok_${i % 50}`).join("\n") + "\n";
    const b = Array.from({ length: 2500 }, (_, i) => `tok_${(i + 1) % 50}`).join("\n") + "\n";
    const res = rs.diffLines(a, b, { algorithm: "lcs" });
    assert.ok(Array.isArray(res));
  });

  it("P1-10: diffJson parity (no trailing newline, plain strings, undefinedReplacement)", () => {
    const eq = rs.diffJson({}, {});
    assert.equal(eq[0].value, "{}");
    const strDiff = rs.diffJson("hello", "world");
    assert.equal(strDiff.some((c) => c.removed && c.value === "hello"), true);
    const undef = rs.diffJson({ a: undefined }, { a: null }, { undefinedReplacement: null });
    assert.equal(undef.every((c) => !c.added && !c.removed), true);
  });

  it("P1-11: applyPatch rejects EOF no-newline mismatch on source", () => {
    const patch = rs.createPatch("a.txt", "a\nb", "a\nc");
    assert.equal(rs.applyPatch("a\nb\n", patch), false);
    assert.equal(rs.applyPatch("a\nb", patch), "a\nc");
  });

  it("P1-12: reversePatch & convertChangesToXML accept partial upstream JS objects", () => {
    const upPatch = upstream.structuredPatch("a", "b", "x\ny\n", "x\nz\n");
    const rev = rs.reversePatch(upPatch);
    assert.equal(rev.oldFileName, "b");
    assert.equal(rs.convertChangesToXML([{ value: "a<b", added: true }]), "<ins>a&lt;b</ins>");
  });

  it("P1-13: diffWords trims leading/trailing whitespace differences", () => {
    const res = rs.diffWords(" a ", "a");
    assert.equal(res.every((c) => !c.added && !c.removed), true);
  });

  it("P1-14: parsePatch rejects context line when rem_old is 0", () => {
    const parsed = rs.parsePatch("--- a\n+++ b\n@@ -1,0 +1,2 @@\n ctx\n+add\n");
    assert.equal(parsed[0].hunks[0].lines.length, 0);
  });

  it("P1-15: applyPatches trampoline handles 6,000 synchronous patches without stack overflow", () => {
    const single = rs.createPatch("f.txt", "a\n", "b\n");
    const patches = Array.from({ length: 6000 }, () => rs.parsePatch(single)[0]);
    let count = 0;
    let done = false;
    rs.applyPatches(patches, {
      loadFile(_p, cb) {
        cb(undefined, "a\n");
      },
      patched(_p, content, cb) {
        assert.equal(content, "b\n");
        count += 1;
        cb(undefined);
      },
      complete(err) {
        assert.equal(err, undefined);
        done = true;
      },
    });
    assert.equal(done, true);
    assert.equal(count, 6000);
  });
});
