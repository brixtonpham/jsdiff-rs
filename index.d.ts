export interface Change {
  count: number;
  value: string;
  added: boolean;
  removed: boolean;
}

export type DiffCallback = (result: Change[] | undefined) => void;

export interface DiffOptions {
  ignoreCase?: boolean;
  ignoreWhitespace?: boolean;
  stripTrailingCr?: boolean;
  ignoreNewlineAtEof?: boolean;
  newlineIsToken?: boolean;
  oneChangePerToken?: boolean;
  maxEditLength?: number;
  algorithm?: "myers" | "patience" | "lcs";
  callback?: DiffCallback;
}

export interface JsonDiffOptions extends DiffOptions {
  stringifyReplacer?: (key: string, value: unknown) => unknown;
}

export interface Hunk {
  oldStart: number;
  oldLines: number;
  newStart: number;
  newLines: number;
  lines: string[];
}

export interface StructuredPatch {
  oldFileName: string;
  newFileName: string;
  oldHeader: string;
  newHeader: string;
  hunks: Hunk[];
  index?: string;
}

export interface HeaderOptions {
  includeIndex: boolean;
  includeUnderline: boolean;
  includeFileHeaders: boolean;
}

export interface PatchOptions {
  context?: number;
  ignoreWhitespace?: boolean;
  stripTrailingCr?: boolean;
  headerOptions?: HeaderOptions;
}

export interface ApplyPatchOptions {
  fuzzFactor?: number;
  autoConvertLineEndings?: boolean;
}

export interface ApplyPatchesOptions extends ApplyPatchOptions {
  loadFile: (patch: StructuredPatch, callback: (err: unknown, data?: string) => void) => void;
  patched: (patch: StructuredPatch, content: string | false, callback: (err?: unknown) => void) => void;
  complete: (err?: unknown) => void;
}

export const INCLUDE_HEADERS: HeaderOptions;
export const FILE_HEADERS_ONLY: HeaderOptions;
export const OMIT_HEADERS: HeaderOptions;

export function diffChars(oldStr: string, newStr: string, options?: DiffOptions | DiffCallback): Change[] | undefined;
export function diffWords(oldStr: string, newStr: string, options?: DiffOptions | DiffCallback): Change[] | undefined;
export function diffWordsWithSpace(oldStr: string, newStr: string, options?: DiffOptions | DiffCallback): Change[] | undefined;
export function diffLines(oldStr: string, newStr: string, options?: DiffOptions | DiffCallback): Change[] | undefined;
export function diffTrimmedLines(oldStr: string, newStr: string, options?: DiffOptions | DiffCallback): Change[] | undefined;
export function diffSentences(oldStr: string, newStr: string, options?: DiffOptions | DiffCallback): Change[] | undefined;
export function diffCss(oldStr: string, newStr: string, options?: DiffOptions | DiffCallback): Change[] | undefined;
export function diffJson(oldObj: string | object, newObj: string | object, options?: JsonDiffOptions | DiffCallback): Change[] | undefined;

export function structuredPatch(
  oldFileName: string,
  newFileName: string,
  oldStr: string,
  newStr: string,
  oldHeader?: string,
  newHeader?: string,
  options?: PatchOptions
): StructuredPatch;

export function createTwoFilesPatch(
  oldFileName: string,
  newFileName: string,
  oldStr: string,
  newStr: string,
  oldHeader?: string,
  newHeader?: string,
  options?: PatchOptions
): string;

export function createPatch(
  fileName: string,
  oldStr: string,
  newStr: string,
  oldHeader?: string,
  newHeader?: string,
  options?: PatchOptions
): string;

export function formatPatch(diff: StructuredPatch | StructuredPatch[], headerOptions?: HeaderOptions): string;
export function parsePatch(uniDiff: string): StructuredPatch[];
export function applyPatch(
  source: string,
  uniDiff: string | StructuredPatch | StructuredPatch[],
  options?: ApplyPatchOptions
): string | false;
export function applyPatches(uniDiff: string | StructuredPatch[], options: ApplyPatchesOptions): void;
export function reversePatch(patch: StructuredPatch): StructuredPatch;
export function reversePatch(patch: StructuredPatch[]): StructuredPatch[];
export function convertChangesToXML(changes: Change[]): string;
