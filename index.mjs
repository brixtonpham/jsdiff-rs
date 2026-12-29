import cjs from "./index.js";

export const {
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
} = cjs;

export default cjs;
