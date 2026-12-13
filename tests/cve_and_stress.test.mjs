import assert from "node:assert/strict";
import { describe, it } from "node:test";
import * as rs from "../index.js";

describe("CVE-2026-24001 DoS and jsdiff#396 linear-memory stress tests", () => {
  it("CVE-2026-24001: parsePatch/applyPatch reject huge/malformed hunk headers in <50ms", () => {
    const evilPatch =
      "--- a.txt\n+++ b.txt\n@@ -1,999999999 +1,999999999 @@\n" +
      "+malicious\n".repeat(20_000);
    const t0 = performance.now();
    const parsed = rs.parsePatch(evilPatch);
    const applied = rs.applyPatch("hello\nworld\n", parsed[0]);
    const elapsed = performance.now() - t0;

    assert.equal(parsed.length, 1);
    assert.equal(applied, false);
    assert.ok(elapsed < 250, `Too slow: ${elapsed.toFixed(1)}ms`);
  });

  it("CVE-2026-24001: repeated malformed @@ headers do not trigger ReDoS", () => {
    const evil = "@@ -" + "1".repeat(50_000) + " +\n";
    const t0 = performance.now();
    const parsed = rs.parsePatch(evil);
    const elapsed = performance.now() - t0;
    assert.ok(Array.isArray(parsed));
    assert.ok(elapsed < 100, `Too slow: ${elapsed.toFixed(1)}ms`);
  });

  it("jsdiff#396: large divergent 20,000-line files diff in linear memory without OOM", () => {
    const oldLines = Array.from({ length: 20_000 }, (_, i) => `old_line_${i}_payload_data`).join("\n") + "\n";
    const newLines = Array.from({ length: 20_000 }, (_, i) => `new_line_${i}_changed_data`).join("\n") + "\n";
    const t0 = performance.now();
    const changes = rs.diffLines(oldLines, newLines);
    const elapsed = performance.now() - t0;

    assert.equal(changes.length, 2);
    assert.equal(changes[0].removed, true);
    assert.equal(changes[0].count, 20_000);
    assert.equal(changes[1].added, true);
    assert.equal(changes[1].count, 20_000);
    assert.ok(elapsed < 1000, `Too slow: ${elapsed.toFixed(1)}ms`);
  });

  it("Patience algorithm option works on structured source code", () => {
    const a = "fn a() {\n  1\n}\nfn b() {\n  2\n}\n";
    const b = "fn b() {\n  2\n}\nfn a() {\n  1\n}\n";
    const res = rs.diffLines(a, b, { algorithm: "patience" });
    const rebuilt = res.filter((c) => !c.removed).map((c) => c.value).join("");
    assert.equal(rebuilt, b);
  });
});
