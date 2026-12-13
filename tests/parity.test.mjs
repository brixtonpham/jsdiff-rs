import assert from "node:assert/strict";
import { describe, it } from "node:test";
import * as upstream from "diff";
import * as rs from "../index.js";

function reconstructOld(changes) {
  return changes.filter((c) => !c.added).map((c) => c.value).join("");
}

function reconstructNew(changes) {
  return changes.filter((c) => !c.removed).map((c) => c.value).join("");
}

describe("Differential parity vs npm diff 9.0.0", () => {
  it("diffChars matches reconstruction & ignoreCase", () => {
    const a = "beep boop hello";
    const b = "beep boob blah";
    const res = rs.diffChars(a, b);
    assert.equal(reconstructOld(res), a);
    assert.equal(reconstructNew(res), b);

    const ci = rs.diffChars("Hello", "hello", { ignoreCase: true });
    assert.equal(ci.length, 1);
    assert.equal(ci[0].added, false);
    assert.equal(ci[0].removed, false);
  });

  it("diffWords and diffWordsWithSpace work cleanly", () => {
    const a = "The quick brown fox";
    const b = "The   fast brown dog";
    const w = rs.diffWords(a, b);
    assert.equal(w.some((c) => c.removed && c.value.includes("quick")), true);
    assert.equal(w.some((c) => c.added && c.value.includes("fast")), true);
    assert.equal(w.some((c) => c.removed && c.value.includes("fox")), true);
    assert.equal(w.some((c) => c.added && c.value.includes("dog")), true);

    const ws = rs.diffWordsWithSpace("a  b", "a b");
    assert.equal(reconstructOld(ws), "a  b");
    assert.equal(reconstructNew(ws), "a b");
  });

  it("diffLines, diffTrimmedLines, stripTrailingCr, ignoreNewlineAtEof, newlineIsToken", () => {
    const a = "alpha\nbeta\ngamma\n";
    const b = "alpha\nBETA\ngamma\n";
    const res = rs.diffLines(a, b);
    const up = upstream.diffLines(a, b);
    assert.equal(res.length, up.length);
    for (let i = 0; i < res.length; i++) {
      assert.equal(res[i].value, up[i].value);
      assert.equal(res[i].added, Boolean(up[i].added));
      assert.equal(res[i].removed, Boolean(up[i].removed));
    }

    const cr = rs.diffLines("a\r\nb\r\n", "a\nb\n", { stripTrailingCr: true });
    assert.equal(cr.every((c) => !c.added && !c.removed), true);

    const eof = rs.diffLines("hello\n", "hello", { ignoreNewlineAtEof: true });
    assert.equal(eof.every((c) => !c.added && !c.removed), true);

    const trimmed = rs.diffTrimmedLines("  foo  \nbar\n", "foo\nbar\n");
    assert.equal(trimmed.every((c) => !c.added && !c.removed), true);

    const nlt = rs.diffLines("a\nb", "a\nc", { newlineIsToken: true });
    assert.equal(reconstructNew(nlt), "a\nc");
  });

  it("diffSentences, diffCss, diffJson", () => {
    const s = rs.diffSentences("Hello world. How are you?", "Hello world. I am fine!");
    assert.equal(reconstructOld(s), "Hello world. How are you?");
    assert.equal(reconstructNew(s), "Hello world. I am fine!");

    const css = rs.diffCss(".a { color: red; }", ".a { color: blue; }");
    assert.equal(reconstructOld(css), ".a { color: red; }");
    assert.equal(reconstructNew(css), ".a { color: blue; }");

    const j = rs.diffJson({ b: 2, a: 1 }, { a: 1, b: 3, c: 4 });
    assert.equal(j.some((c) => c.removed && c.value.includes('"b": 2')), true);
    assert.equal(j.some((c) => c.added && c.value.includes('"b": 3')), true);
    assert.equal(j.some((c) => c.added && c.value.includes('"c": 4')), true);
  });

  it("structuredPatch, createTwoFilesPatch, createPatch, parsePatch, applyPatch, reversePatch, formatPatch", () => {
    const oldSrc = "line 1\nline 2\nline 3\nline 4\nline 5\n";
    const newSrc = "line 1\nline TWO\nline 3\nline 4\nline 5\nline 6\n";

    const patchText = rs.createPatch("src/app.ts", oldSrc, newSrc, "v1", "v2");
    assert.match(patchText, /^Index: src\/app\.ts\n/);
    assert.match(patchText, /--- src\/app\.ts\tv1\n/);
    assert.match(patchText, /\+\+\+ src\/app\.ts\tv2\n/);

    // Cross-compatibility: upstream diff.applyPatch can apply our patch AND our applyPatch can apply upstream's patch!
    assert.equal(upstream.applyPatch(oldSrc, patchText), newSrc);
    const upPatch = upstream.createPatch("src/app.ts", oldSrc, newSrc, "v1", "v2");
    assert.equal(rs.applyPatch(oldSrc, upPatch), newSrc);

    // Reverse patch roundtrip
    const parsed = rs.parsePatch(patchText);
    assert.equal(parsed.length, 1);
    const rev = rs.reversePatch(parsed[0]);
    assert.equal(rs.applyPatch(newSrc, rev), oldSrc);

    // Header modes
    const omit = rs.formatPatch(parsed[0], rs.OMIT_HEADERS);
    assert.equal(omit.startsWith("@@ "), true);
    const fileOnly = rs.formatPatch(parsed[0], rs.FILE_HEADERS_ONLY);
    assert.equal(fileOnly.startsWith("--- "), true);
  });

  it("applyPatches multi-file callback API", async () => {
    const p1 = rs.createPatch("a.txt", "foo\n", "bar\n");
    const p2 = rs.createPatch("b.txt", "1\n2\n", "1\n3\n");
    const files = { "a.txt": "foo\n", "b.txt": "1\n2\n" };
    const out = {};

    await new Promise((resolve, reject) => {
      rs.applyPatches(`${p1}\n${p2}`, {
        loadFile(patch, cb) {
          cb(undefined, files[patch.oldFileName]);
        },
        patched(patch, content, cb) {
          out[patch.newFileName] = content;
          cb(undefined);
        },
        complete(err) {
          if (err) reject(err);
          else resolve();
        },
      });
    });

    assert.equal(out["a.txt"], "bar\n");
    assert.equal(out["b.txt"], "1\n3\n");
  });

  it("convertChangesToXML escapes HTML and wraps ins/del", () => {
    const changes = rs.diffChars("a<b", "a>b");
    const xml = rs.convertChangesToXML(changes);
    assert.equal(xml, "a<del>&lt;</del><ins>&gt;</ins>b");
  });

  it("supports callback mode and maxEditLength", () => {
    let cbResult = null;
    const ret = rs.diffChars("abc", "axc", (r) => {
      cbResult = r;
    });
    assert.equal(ret, undefined);
    assert.equal(Array.isArray(cbResult), true);

    const exceeded = rs.diffChars("aaaaaa", "bbbbbb", { maxEditLength: 2 });
    assert.equal(exceeded, undefined);
  });
});
