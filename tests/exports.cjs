"use strict";

const assert = require("node:assert/strict");
const fromRelative = require("..");
const fromSelfRef = require("jsdiff-rs");
const pkg = require("jsdiff-rs/package.json");

const EXPECTED_EXPORTS = [
  "diffChars",
  "diffWords",
  "diffWordsWithSpace",
  "diffLines",
  "diffTrimmedLines",
  "diffSentences",
  "diffCss",
  "diffJson",
  "structuredPatch",
  "createTwoFilesPatch",
  "createPatch",
  "parsePatch",
  "applyPatch",
  "applyPatches",
  "reversePatch",
  "formatPatch",
  "convertChangesToXML",
  "INCLUDE_HEADERS",
  "FILE_HEADERS_ONLY",
  "OMIT_HEADERS",
];

assert.equal(pkg.name, "jsdiff-rs");
assert.equal(fromRelative, fromSelfRef);
assert.deepEqual(Object.keys(fromSelfRef).sort(), [...EXPECTED_EXPORTS].sort());

for (const name of EXPECTED_EXPORTS) {
  assert.notEqual(fromSelfRef[name], undefined, `missing CJS export: ${name}`);
}

const changes = fromSelfRef.diffChars("abc", "axc");
assert.deepEqual(changes, [
  { count: 1, value: "a", added: false, removed: false },
  { count: 1, value: "b", added: false, removed: true },
  { count: 1, value: "x", added: true, removed: false },
  { count: 1, value: "c", added: false, removed: false },
]);
assert.equal(fromSelfRef.INCLUDE_HEADERS.includeIndex, true);

console.log(`CJS exports OK (${EXPECTED_EXPORTS.length} symbols)`);
