"use strict";

const native = require("./native.js");

const INCLUDE_HEADERS = Object.freeze({
  includeIndex: true,
  includeUnderline: true,
  includeFileHeaders: true,
  _mode: 0,
});

const FILE_HEADERS_ONLY = Object.freeze({
  includeIndex: false,
  includeUnderline: false,
  includeFileHeaders: true,
  _mode: 1,
});

const OMIT_HEADERS = Object.freeze({
  includeIndex: false,
  includeUnderline: false,
  includeFileHeaders: false,
  _mode: 2,
});

function splitCallbackAndOpts(options) {
  if (typeof options === "function") {
    return { callback: options, optsJson: null, impossible: false };
  }
  if (!options || typeof options !== "object") {
    return { callback: null, optsJson: null, impossible: false };
  }
  const callback = typeof options.callback === "function" ? options.callback : null;
  const clean = {};
  if (options.ignoreCase !== undefined) clean.ignoreCase = Boolean(options.ignoreCase);
  if (options.ignoreWhitespace !== undefined) clean.ignoreWhitespace = Boolean(options.ignoreWhitespace);
  if (options.stripTrailingCr !== undefined) clean.stripTrailingCr = Boolean(options.stripTrailingCr);
  if (options.ignoreNewlineAtEof !== undefined) clean.ignoreNewlineAtEof = Boolean(options.ignoreNewlineAtEof);
  if (options.newlineIsToken !== undefined) clean.newlineIsToken = Boolean(options.newlineIsToken);
  if (options.oneChangePerToken !== undefined) clean.oneChangePerToken = Boolean(options.oneChangePerToken);
  if (options.maxEditLength !== undefined) {
    const n = Number(options.maxEditLength);
    if (Number.isNaN(n) || n < 0) {
      return { callback, optsJson: null, impossible: true };
    }
    if (Number.isFinite(n)) {
      clean.maxEditLength = Math.floor(n);
    }
  }
  if (options.algorithm !== undefined) clean.algorithm = String(options.algorithm);
  const optsJson = Object.keys(clean).length > 0 ? JSON.stringify(clean) : null;
  return { callback, optsJson, impossible: false };
}

function maybeCallback(result, callback) {
  if (callback) {
    callback(result);
    return undefined;
  }
  return result;
}

function diffChars(oldStr, newStr, options) {
  const { callback, optsJson, impossible } = splitCallbackAndOpts(options);
  if (impossible) return maybeCallback(undefined, callback);
  const res = native.diffCharsNative(String(oldStr), String(newStr), optsJson);
  return maybeCallback(res === null ? undefined : res, callback);
}

function diffWords(oldStr, newStr, options) {
  const { callback, optsJson, impossible } = splitCallbackAndOpts(options);
  if (impossible) return maybeCallback(undefined, callback);
  const res = native.diffWordsNative(String(oldStr), String(newStr), optsJson);
  return maybeCallback(res === null ? undefined : res, callback);
}

function diffWordsWithSpace(oldStr, newStr, options) {
  const { callback, optsJson, impossible } = splitCallbackAndOpts(options);
  if (impossible) return maybeCallback(undefined, callback);
  const res = native.diffWordsWithSpaceNative(String(oldStr), String(newStr), optsJson);
  return maybeCallback(res === null ? undefined : res, callback);
}

function diffLines(oldStr, newStr, options) {
  const { callback, optsJson, impossible } = splitCallbackAndOpts(options);
  if (impossible) return maybeCallback(undefined, callback);
  const res = native.diffLinesNative(String(oldStr), String(newStr), optsJson);
  return maybeCallback(res === null ? undefined : res, callback);
}

function diffTrimmedLines(oldStr, newStr, options) {
  const { callback, optsJson, impossible } = splitCallbackAndOpts(options);
  if (impossible) return maybeCallback(undefined, callback);
  const res = native.diffTrimmedLinesNative(String(oldStr), String(newStr), optsJson);
  return maybeCallback(res === null ? undefined : res, callback);
}

function diffSentences(oldStr, newStr, options) {
  const { callback, optsJson, impossible } = splitCallbackAndOpts(options);
  if (impossible) return maybeCallback(undefined, callback);
  const res = native.diffSentencesNative(String(oldStr), String(newStr), optsJson);
  return maybeCallback(res === null ? undefined : res, callback);
}

function diffCss(oldStr, newStr, options) {
  const { callback, optsJson, impossible } = splitCallbackAndOpts(options);
  if (impossible) return maybeCallback(undefined, callback);
  const res = native.diffCssNative(String(oldStr), String(newStr), optsJson);
  return maybeCallback(res === null ? undefined : res, callback);
}

function stringifyForJsonDiff(obj, replacer, hasUndefRepl, undefRepl) {
  const effReplacer = hasUndefRepl
    ? (k, v) => {
        const next = v === undefined ? undefRepl : v;
        return typeof replacer === "function" ? replacer(k, next) : next;
      }
    : replacer;
  const serialized = JSON.stringify(obj, effReplacer);
  return serialized === undefined ? "undefined" : serialized;
}

function diffJson(oldObj, newObj, options) {
  const { callback, optsJson, impossible } = splitCallbackAndOpts(options);
  if (impossible) return maybeCallback(undefined, callback);
  if (typeof oldObj === "string" && typeof newObj === "string") {
    const res = native.diffLinesNative(oldObj, newObj, optsJson);
    return maybeCallback(res === null ? undefined : res, callback);
  }
  const hasOpts = options && typeof options === "object";
  const replacer = hasOpts ? options.stringifyReplacer : undefined;
  const hasUndefRepl = hasOpts && Object.prototype.hasOwnProperty.call(options, "undefinedReplacement");
  const undefRepl = hasUndefRepl ? options.undefinedReplacement : undefined;

  const oldStr =
    typeof oldObj === "string"
      ? oldObj
      : stringifyForJsonDiff(oldObj, replacer, hasUndefRepl, undefRepl);
  const newStr =
    typeof newObj === "string"
      ? newObj
      : stringifyForJsonDiff(newObj, replacer, hasUndefRepl, undefRepl);

  if (typeof oldObj === "string" || typeof newObj === "string") {
    const res = native.diffLinesNative(oldStr, newStr, optsJson);
    return maybeCallback(res === null ? undefined : res, callback);
  }
  const res = native.diffJsonNative(oldStr, newStr, optsJson);
  return maybeCallback(res === null ? undefined : res, callback);
}

function resolveHeaderMode(headerOptions) {
  if (!headerOptions) return 0;
  if (typeof headerOptions._mode === "number") return headerOptions._mode;
  if (headerOptions.includeFileHeaders === false) return 2;
  if (headerOptions.includeIndex === false && headerOptions.includeUnderline === false) return 1;
  return 0;
}

function clampNonNegInt(val, fallback) {
  const n = Number(val);
  if (!Number.isFinite(n) || n < 0) return fallback;
  return Math.min(Math.floor(n), 0xffffffff);
}

function extractPatchOpts(options) {
  if (!options || typeof options !== "object") return { optsJson: null, headerMode: 0 };
  const clean = {};
  if (options.context !== undefined) clean.context = clampNonNegInt(options.context, 4);
  if (options.ignoreWhitespace !== undefined) clean.ignoreWhitespace = Boolean(options.ignoreWhitespace);
  if (options.stripTrailingCr !== undefined) clean.stripTrailingCr = Boolean(options.stripTrailingCr);
  const optsJson = Object.keys(clean).length > 0 ? JSON.stringify(clean) : null;
  const headerMode = resolveHeaderMode(options.headerOptions);
  return { optsJson, headerMode };
}

function normalizeStructuredPatch(p) {
  return {
    oldFileName: p && p.oldFileName != null ? String(p.oldFileName) : "",
    newFileName: p && p.newFileName != null ? String(p.newFileName) : "",
    oldHeader: p && p.oldHeader != null ? String(p.oldHeader) : "",
    newHeader: p && p.newHeader != null ? String(p.newHeader) : "",
    hunks: Array.isArray(p && p.hunks)
      ? p.hunks.map((h) => ({
          oldStart: clampNonNegInt(h.oldStart, 0),
          oldLines: clampNonNegInt(h.oldLines, 0),
          newStart: clampNonNegInt(h.newStart, 0),
          newLines: clampNonNegInt(h.newLines, 0),
          lines: Array.isArray(h.lines) ? h.lines.map(String) : [],
        }))
      : [],
    index: p && p.index != null ? String(p.index) : undefined,
  };
}

function structuredPatch(
  oldFileName,
  newFileName,
  oldStr,
  newStr,
  oldHeader = "",
  newHeader = "",
  options = undefined
) {
  const { optsJson } = extractPatchOpts(options);
  return native.structuredPatchNative(
    String(oldFileName),
    String(newFileName),
    String(oldStr),
    String(newStr),
    oldHeader ? String(oldHeader) : "",
    newHeader ? String(newHeader) : "",
    optsJson
  );
}

function formatPatch(diff, headerOptions) {
  const mode = resolveHeaderMode(headerOptions);
  if (Array.isArray(diff)) {
    return diff.map((p) => native.formatPatchNative(normalizeStructuredPatch(p), mode)).join("\n");
  }
  return native.formatPatchNative(normalizeStructuredPatch(diff), mode);
}

function createTwoFilesPatch(
  oldFileName,
  newFileName,
  oldStr,
  newStr,
  oldHeader = "",
  newHeader = "",
  options = undefined
) {
  const { optsJson, headerMode } = extractPatchOpts(options);
  return native.createTwoFilesPatchNative(
    String(oldFileName),
    String(newFileName),
    String(oldStr),
    String(newStr),
    oldHeader ? String(oldHeader) : "",
    newHeader ? String(newHeader) : "",
    optsJson,
    headerMode
  );
}

function createPatch(fileName, oldStr, newStr, oldHeader = "", newHeader = "", options = undefined) {
  return createTwoFilesPatch(fileName, fileName, oldStr, newStr, oldHeader, newHeader, options);
}

function parsePatch(uniDiff) {
  return native.parsePatchNative(String(uniDiff));
}

function applyPatch(source, uniDiff, options = undefined) {
  let optsJson = null;
  if (options && typeof options === "object") {
    const clean = {};
    if (options.fuzzFactor !== undefined) clean.fuzzFactor = clampNonNegInt(options.fuzzFactor, 0);
    if (options.autoConvertLineEndings !== undefined) {
      clean.autoConvertLineEndings = Boolean(options.autoConvertLineEndings);
    }
    if (Object.keys(clean).length > 0) optsJson = JSON.stringify(clean);
  }

  // Fast single-FFI-crossing path when patch is a string
  if (typeof uniDiff === "string") {
    const res = native.applyPatchStrNative(String(source), uniDiff, optsJson);
    return res === null ? false : res;
  }

  let patchObj = uniDiff;
  if (Array.isArray(uniDiff)) {
    if (uniDiff.length === 0) return String(source);
    if (uniDiff.length > 1) {
      throw new Error("applyPatch only works with a single input.");
    }
    patchObj = uniDiff[0];
  }

  const res = native.applyPatchNative(String(source), normalizeStructuredPatch(patchObj), optsJson);
  return res === null ? false : res;
}

function applyPatches(uniDiff, options) {
  const patches = typeof uniDiff === "string" ? parsePatch(uniDiff) : uniDiff;
  let index = 0;
  let running = false;
  let pending = false;

  function step() {
    if (running) {
      pending = true;
      return;
    }
    running = true;
    while (true) {
      pending = false;
      const patch = patches[index++];
      if (!patch) {
        running = false;
        if (options && typeof options.complete === "function") {
          options.complete(undefined);
        }
        return;
      }
      let syncDone = false;
      let asyncMode = false;
      options.loadFile(patch, (err, data) => {
        if (err) {
          running = false;
          if (typeof options.complete === "function") options.complete(err);
          return;
        }
        let updated;
        try {
          updated = applyPatch(data, patch, options);
        } catch (applyErr) {
          running = false;
          if (typeof options.complete === "function") options.complete(applyErr);
          return;
        }
        options.patched(patch, updated, (err2) => {
          if (err2) {
            running = false;
            if (typeof options.complete === "function") options.complete(err2);
            return;
          }
          if (asyncMode) {
            step();
          } else {
            syncDone = true;
          }
        });
      });
      if (!syncDone) {
        asyncMode = true;
        running = false;
        return;
      }
      if (!pending) {
        continue;
      }
    }
  }
  step();
}

function reversePatch(structuredPatchInput) {
  if (Array.isArray(structuredPatchInput)) {
    return structuredPatchInput
      .map((p) => native.reversePatchNative(normalizeStructuredPatch(p)))
      .reverse();
  }
  return native.reversePatchNative(normalizeStructuredPatch(structuredPatchInput));
}

function convertChangesToXML(changes) {
  const norm = changes.map((c) => ({
    count: c && c.count != null ? clampNonNegInt(c.count, 1) : 1,
    value: c && c.value != null ? String(c.value) : "",
    added: Boolean(c && c.added),
    removed: Boolean(c && c.removed),
  }));
  return native.convertChangesToXmlNative(norm);
}

module.exports = {
  diffChars,
  diffWords,
  diffWordsWithSpace,
  diffLines,
  diffTrimmedLines,
  diffSentences,
  diffCss,
  diffJson,
  structuredPatch,
  createTwoFilesPatch,
  createPatch,
  parsePatch,
  applyPatch,
  applyPatches,
  reversePatch,
  formatPatch,
  convertChangesToXML,
  INCLUDE_HEADERS,
  FILE_HEADERS_ONLY,
  OMIT_HEADERS,
};
