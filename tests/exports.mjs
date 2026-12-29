import assert from "node:assert/strict";
import { createRequire } from "node:module";
import * as ns from "jsdiff-rs";
import def, { diffChars, INCLUDE_HEADERS } from "jsdiff-rs";
import * as direct from "../index.mjs";

const require = createRequire(import.meta.url);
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
assert.equal(ns.default, def);
assert.equal(direct.default, def);
assert.equal(diffChars, def.diffChars);
assert.equal(INCLUDE_HEADERS, def.INCLUDE_HEADERS);

for (const name of EXPECTED_EXPORTS) {
  assert.notEqual(ns[name], undefined, `missing ESM namespace export: ${name}`);
  assert.equal(ns[name], def[name], `ESM namespace mismatch: ${name}`);
  assert.equal(direct[name], def[name], `direct index.mjs mismatch: ${name}`);
}

const changes = diffChars("abc", "axc");
assert.deepEqual(changes, [
  { count: 1, value: "a", added: false, removed: false },
  { count: 1, value: "b", added: false, removed: true },
  { count: 1, value: "x", added: true, removed: false },
  { count: 1, value: "c", added: false, removed: false },
]);
assert.equal(INCLUDE_HEADERS.includeIndex, true);

console.log(`ESM exports OK (${EXPECTED_EXPORTS.length} symbols)`);
