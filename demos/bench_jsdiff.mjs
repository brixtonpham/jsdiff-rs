import { createRequire } from "node:module";
import * as upstream from "diff";
import * as rs from "../index.js";

const require = createRequire(import.meta.url);
const diffPkg = require("diff/package.json");
const rsPkg = require("../package.json");

function median(arr) {
  const s = [...arr].sort((a, b) => a - b);
  const mid = Math.floor(s.length / 2);
  return s.length % 2 ? s[mid] : (s[mid - 1] + s[mid]) / 2;
}

function benchMs(fn, rounds = 15, warmup = 3) {
  for (let i = 0; i < warmup; i++) fn();
  const times = [];
  for (let i = 0; i < rounds; i++) {
    const t0 = performance.now();
    fn();
    times.push(performance.now() - t0);
  }
  return median(times);
}

// 1. Realistic 2,000-line source file with ~5% scattered edits
const srcOld = Array.from({ length: 2000 }, (_, i) => `export function handler_${i}(req: Request): Response { return ok(${i}); }`).join("\n") + "\n";
const srcNew = Array.from({ length: 2000 }, (_, i) =>
  i % 20 === 0
    ? `export async function handler_${i}(req: Request, ctx: Ctx): Promise<Response> { return ok(${i + 1}); }`
    : `export function handler_${i}(req: Request): Response { return ok(${i}); }`
).join("\n") + "\n";

// 2. Divergent 500-line file (upstream jsdiff degrades quadratically above ~1k divergent lines)
const divOld = Array.from({ length: 500 }, (_, i) => `old_entry_${i}: { hash: "${i.toString(16)}", version: "1.0.${i % 99}" }`).join("\n") + "\n";
const divNew = Array.from({ length: 500 }, (_, i) =>
  i % 5 === 0
    ? `old_entry_${i}: { hash: "${i.toString(16)}", version: "1.0.${i % 99}" }`
    : `new_entry_${i}: { hash: "${(i * 7).toString(16)}", version: "2.0.${i % 99}" }`
).join("\n") + "\n";

// 3. Patch generate + parse + apply roundtrip on 2,000-line source file
const samplePatch = rs.createPatch("src/handlers.ts", srcOld, srcNew);

// 4. Large JSON config diff (1,500 keys)
const jsonOld = Object.fromEntries(Array.from({ length: 1500 }, (_, i) => [`key_${String(i).padStart(4, "0")}`, { id: i, enabled: i % 2 === 0 }]));
const jsonNew = Object.fromEntries(Array.from({ length: 1500 }, (_, i) => [`key_${String(i).padStart(4, "0")}`, { id: i, enabled: i % 3 === 0 }]));

const cases = [
  ["diffLines (2k LOC, 5% edits)", () => upstream.diffLines(srcOld, srcNew), () => rs.diffLines(srcOld, srcNew), 15],
  ["diffLines (500 LOC, 80% divergent)", () => upstream.diffLines(divOld, divNew), () => rs.diffLines(divOld, divNew), 7, 1],
  ["createPatch (2k LOC)", () => upstream.createPatch("app.ts", srcOld, srcNew), () => rs.createPatch("app.ts", srcOld, srcNew), 15],
  ["parsePatch + applyPatch (2k LOC)", () => upstream.applyPatch(srcOld, samplePatch), () => rs.applyPatch(srcOld, samplePatch), 15],
  ["diffJson (1,500 keys)", () => upstream.diffJson(jsonOld, jsonNew), () => rs.diffJson(jsonOld, jsonNew), 7],
];

console.log(`diff ${diffPkg.version} vs jsdiff-rs ${rsPkg.version} (Node ${process.version})`);
console.log(`${"Workload".padEnd(36)} ${"diff (ms)".padStart(12)} ${"jsdiff-rs (ms)".padStart(16)} ${"Speedup".padStart(10)}`);
console.log("-".repeat(78));
for (const [name, upFn, rsFn, rounds, warmup = 3] of cases) {
  const upMs = benchMs(upFn, rounds, warmup);
  const rsMs = benchMs(rsFn, rounds, warmup);
  const speedup = upMs / rsMs;
  console.log(`${name.padEnd(36)} ${upMs.toFixed(3).padStart(12)} ${rsMs.toFixed(3).padStart(16)} ${(speedup.toFixed(1) + "x").padStart(10)}`);
}
