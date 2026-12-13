#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use similar::Algorithm;

use crate::diff_engine::{compute_matched_pairs, tokenize_lines};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Hunk {
    pub old_start: usize,
    pub old_lines: usize,
    pub new_start: usize,
    pub new_lines: usize,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StructuredPatch {
    pub old_file_name: String,
    pub new_file_name: String,
    pub old_header: String,
    pub new_header: String,
    pub hunks: Vec<Hunk>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderMode {
    IncludeHeaders,
    FileHeadersOnly,
    OmitHeaders,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchOptions {
    pub context: Option<usize>,
    #[serde(default)]
    pub ignore_whitespace: bool,
    #[serde(default)]
    pub strip_trailing_cr: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyOptions {
    #[serde(default)]
    pub fuzz_factor: usize,
    #[serde(default)]
    pub auto_convert_line_endings: Option<bool>,
}

/// Generate a structured unified diff patch matching `kpdecker/jsdiff` `structuredPatch`.
#[allow(clippy::too_many_arguments)]
pub fn structured_patch(
    old_file_name: &str,
    new_file_name: &str,
    old_str: &str,
    new_str: &str,
    old_header: &str,
    new_header: &str,
    opts: &PatchOptions,
) -> StructuredPatch {
    let context = opts.context.unwrap_or(4);
    let old_lines = tokenize_lines(old_str, opts.strip_trailing_cr, false);
    let new_lines = tokenize_lines(new_str, opts.strip_trailing_cr, false);

    let old_keys: Vec<String> = if opts.ignore_whitespace {
        old_lines.iter().map(|l| l.trim().to_string()).collect()
    } else {
        old_lines.clone()
    };
    let new_keys: Vec<String> = if opts.ignore_whitespace {
        new_lines.iter().map(|l| l.trim().to_string()).collect()
    } else {
        new_lines.clone()
    };

    let old_refs: Vec<&str> = old_keys.iter().map(String::as_str).collect();
    let new_refs: Vec<&str> = new_keys.iter().map(String::as_str).collect();

    // Use O(N) common-vocabulary pruning + linear-space Myers (prevents O(D^2) stalls on divergent files)
    let matches =
        compute_matched_pairs(&old_refs, &new_refs, Algorithm::Myers, None).unwrap_or_default();

    // Build flat edit sequence of (tag, old_idx, new_idx)
    #[derive(Clone, Copy)]
    enum EditOp {
        Equal(usize),
        Delete(usize),
        Insert(usize),
    }

    let mut edits: Vec<EditOp> = Vec::with_capacity(old_lines.len() + new_lines.len());
    let mut oi = 0usize;
    let mut ni = 0usize;
    for (mo, mn) in matches {
        while oi < mo {
            edits.push(EditOp::Delete(oi));
            oi += 1;
        }
        while ni < mn {
            edits.push(EditOp::Insert(ni));
            ni += 1;
        }
        edits.push(EditOp::Equal(mo));
        oi = mo + 1;
        ni = mn + 1;
    }
    while oi < old_lines.len() {
        edits.push(EditOp::Delete(oi));
        oi += 1;
    }
    while ni < new_lines.len() {
        edits.push(EditOp::Insert(ni));
        ni += 1;
    }

    // Group non-equal edit ranges with `context` lines before/after, merging overlapping hunks
    let mut change_ranges: Vec<(usize, usize)> = Vec::new();
    let mut idx = 0usize;
    while idx < edits.len() {
        if !matches!(edits[idx], EditOp::Equal(_)) {
            let start = idx.saturating_sub(context);
            let mut end = idx + 1;
            while end < edits.len() && !matches!(edits[end], EditOp::Equal(_)) {
                end += 1;
            }
            let ctx_end = (end + context).min(edits.len());
            if let Some(last) = change_ranges.last_mut() {
                if start <= last.1 {
                    last.1 = ctx_end;
                } else {
                    change_ranges.push((start, ctx_end));
                }
            } else {
                change_ranges.push((start, ctx_end));
            }
            idx = end;
        } else {
            idx += 1;
        }
    }

    // Precompute (old_pos, new_pos) before each edit index for O(1) hunk start lookup
    let mut old_pos = Vec::with_capacity(edits.len() + 1);
    let mut new_pos = Vec::with_capacity(edits.len() + 1);
    let (mut op_i, mut np_i) = (0usize, 0usize);
    for e in &edits {
        old_pos.push(op_i);
        new_pos.push(np_i);
        match e {
            EditOp::Equal(_) => {
                op_i += 1;
                np_i += 1;
            }
            EditOp::Delete(_) => op_i += 1,
            EditOp::Insert(_) => np_i += 1,
        }
    }

    let mut hunks = Vec::with_capacity(change_ranges.len());
    for (r_start, r_end) in change_ranges {
        let mut lines = Vec::new();
        let mut old_start = old_pos[r_start] + 1;
        let mut new_start = new_pos[r_start] + 1;
        let mut old_count = 0usize;
        let mut new_count = 0usize;

        for e in &edits[r_start..r_end] {
            match *e {
                EditOp::Equal(o_idx) => {
                    let raw = &old_lines[o_idx];
                    let has_nl = raw.ends_with('\n');
                    let stripped = raw.strip_suffix('\n').unwrap_or(raw);
                    lines.push(format!(" {stripped}"));
                    if !has_nl {
                        lines.push("\\ No newline at end of file".to_string());
                    }
                    old_count += 1;
                    new_count += 1;
                }
                EditOp::Delete(o_idx) => {
                    let raw = &old_lines[o_idx];
                    let has_nl = raw.ends_with('\n');
                    let stripped = raw.strip_suffix('\n').unwrap_or(raw);
                    lines.push(format!("-{stripped}"));
                    if !has_nl {
                        lines.push("\\ No newline at end of file".to_string());
                    }
                    old_count += 1;
                }
                EditOp::Insert(n_idx) => {
                    let raw = &new_lines[n_idx];
                    let has_nl = raw.ends_with('\n');
                    let stripped = raw.strip_suffix('\n').unwrap_or(raw);
                    lines.push(format!("+{stripped}"));
                    if !has_nl {
                        lines.push("\\ No newline at end of file".to_string());
                    }
                    new_count += 1;
                }
            }
        }

        if old_count == 0 {
            old_start = old_start.saturating_sub(1);
        }
        if new_count == 0 {
            new_start = new_start.saturating_sub(1);
        }

        hunks.push(Hunk {
            old_start,
            old_lines: old_count,
            new_start,
            new_lines: new_count,
            lines,
        });
    }

    StructuredPatch {
        old_file_name: old_file_name.to_string(),
        new_file_name: new_file_name.to_string(),
        old_header: old_header.to_string(),
        new_header: new_header.to_string(),
        hunks,
        index: if old_file_name == new_file_name {
            Some(old_file_name.to_string())
        } else {
            None
        },
    }
}

pub fn format_patch(patch: &StructuredPatch, mode: HeaderMode) -> String {
    let mut ret = Vec::new();
    if mode == HeaderMode::IncludeHeaders {
        if let Some(ref idx) = patch.index {
            ret.push(format!("Index: {idx}"));
        } else if patch.old_file_name == patch.new_file_name && !patch.old_file_name.is_empty() {
            ret.push(format!("Index: {}", patch.old_file_name));
        }
        ret.push("===================================================================".to_string());
    }
    if mode != HeaderMode::OmitHeaders {
        let old_hdr = if patch.old_header.is_empty() {
            String::new()
        } else {
            format!("\t{}", patch.old_header)
        };
        let new_hdr = if patch.new_header.is_empty() {
            String::new()
        } else {
            format!("\t{}", patch.new_header)
        };
        ret.push(format!("--- {}{old_hdr}", patch.old_file_name));
        ret.push(format!("+++ {}{new_hdr}", patch.new_file_name));
    }
    for hunk in &patch.hunks {
        ret.push(format!(
            "@@ -{},{} +{},{} @@",
            hunk.old_start, hunk.old_lines, hunk.new_start, hunk.new_lines
        ));
        for line in &hunk.lines {
            ret.push(line.clone());
        }
    }
    let mut out = ret.join("\n");
    out.push('\n');
    out
}

#[allow(clippy::too_many_arguments)]
pub fn create_two_files_patch(
    old_file_name: &str,
    new_file_name: &str,
    old_str: &str,
    new_str: &str,
    old_header: &str,
    new_header: &str,
    opts: &PatchOptions,
    mode: HeaderMode,
) -> String {
    let patch = structured_patch(
        old_file_name,
        new_file_name,
        old_str,
        new_str,
        old_header,
        new_header,
        opts,
    );
    format_patch(&patch, mode)
}

/// Parse a `@@ -a,b +c,d @@` hunk header in O(n) without regex backtracking (CVE-2026-24001 safe).
fn parse_hunk_header(line: &str) -> Option<(usize, usize, usize, usize)> {
    let rest = line.strip_prefix("@@ -")?;
    let end_idx = rest.find(" @@")?;
    let body = &rest[..end_idx];
    let (old_part, new_part) = body.split_once(" +")?;

    let parse_range = |s: &str| -> Option<(usize, usize)> {
        if let Some((a, b)) = s.split_once(',') {
            let av = a.parse::<u32>().ok()? as usize;
            let bv = b.parse::<u32>().ok()? as usize;
            Some((av, bv))
        } else {
            Some((s.parse::<u32>().ok()? as usize, 1))
        }
    };

    let (old_start, old_lines) = parse_range(old_part)?;
    let (new_start, new_lines) = parse_range(new_part)?;
    Some((old_start, old_lines, new_start, new_lines))
}

fn parse_file_header(rest: &str) -> (String, String) {
    let rest = rest.trim_end_matches('\r');
    if let Some((name, hdr)) = rest.split_once('\t') {
        (name.to_string(), hdr.to_string())
    } else {
        (rest.to_string(), String::new())
    }
}

/// Linear-time O(n) unified diff parser — immune to CVE-2026-24001 regex/line-splitting DoS.
pub fn parse_patch(uni_diff: &str) -> Vec<StructuredPatch> {
    let lines: Vec<&str> = uni_diff.split('\n').collect();
    let mut patches: Vec<StructuredPatch> = Vec::new();
    let mut i = 0usize;

    while i < lines.len() {
        let loop_start = i;
        let mut index: Option<String> = None;
        let mut old_file_name = String::new();
        let mut new_file_name = String::new();
        let mut old_header = String::new();
        let mut new_header = String::new();
        let mut saw_header = false;

        // Scan headers until first hunk or next patch
        while i < lines.len() {
            let line = lines[i].trim_end_matches('\r');
            if let Some(rest) = line.strip_prefix("Index: ") {
                if saw_header {
                    break;
                }
                index = Some(rest.to_string());
                saw_header = true;
                i += 1;
            } else if let Some(rest) = line.strip_prefix("--- ") {
                if !old_file_name.is_empty() {
                    break;
                }
                let (name, hdr) = parse_file_header(rest);
                old_file_name = name;
                old_header = hdr;
                saw_header = true;
                i += 1;
            } else if let Some(rest) = line.strip_prefix("+++ ") {
                let (name, hdr) = parse_file_header(rest);
                new_file_name = name;
                new_header = hdr;
                saw_header = true;
                i += 1;
            } else if line.starts_with("@@ -") {
                break;
            } else {
                i += 1;
            }
        }

        let mut hunks = Vec::new();
        while i < lines.len() {
            let line = lines[i].trim_end_matches('\r');
            let Some((old_start, old_lines, new_start, new_lines)) = parse_hunk_header(line) else {
                break;
            };
            i += 1;
            let mut hunk_lines = Vec::new();
            let mut rem_old = old_lines;
            let mut rem_new = new_lines;

            while i < lines.len() && (rem_old > 0 || rem_new > 0) {
                let raw = lines[i].trim_end_matches('\r');
                if let Some(first) = raw.as_bytes().first().copied() {
                    match first {
                        b'+' => {
                            if rem_new == 0 {
                                break;
                            }
                            rem_new -= 1;
                            hunk_lines.push(raw.to_string());
                            i += 1;
                        }
                        b'-' => {
                            if rem_old == 0 {
                                break;
                            }
                            rem_old -= 1;
                            hunk_lines.push(raw.to_string());
                            i += 1;
                        }
                        b' ' => {
                            if rem_old == 0 || rem_new == 0 {
                                break;
                            }
                            rem_old -= 1;
                            rem_new -= 1;
                            hunk_lines.push(raw.to_string());
                            i += 1;
                        }
                        b'\\' => {
                            hunk_lines.push(raw.to_string());
                            i += 1;
                        }
                        _ => break,
                    }
                } else {
                    // Empty line in patch acts as blank context line when lines remain
                    if rem_old > 0 && rem_new > 0 {
                        rem_old -= 1;
                        rem_new -= 1;
                        hunk_lines.push(" ".to_string());
                        i += 1;
                    } else {
                        break;
                    }
                }
            }
            // Trailing `\ No newline at end of file` after the last hunk line
            if i < lines.len() && lines[i].trim_end_matches('\r').starts_with('\\') {
                hunk_lines.push(lines[i].trim_end_matches('\r').to_string());
                i += 1;
            }

            hunks.push(Hunk {
                old_start,
                old_lines,
                new_start,
                new_lines,
                lines: hunk_lines,
            });
        }

        if saw_header || !hunks.is_empty() {
            patches.push(StructuredPatch {
                old_file_name,
                new_file_name,
                old_header,
                new_header,
                hunks,
                index,
            });
        }
        // Guarantee strict forward progress on malformed `@@ -...` lines (CVE-2026-24001)
        if i == loop_start {
            i += 1;
        }
    }

    patches
}

/// Apply a structured patch to `source` in bounded linear time (CVE-2026-24001 safe).
/// Returns `None` if any hunk fails to match cleanly within `fuzz_factor`.
pub fn apply_patch(source: &str, patch: &StructuredPatch, opts: &ApplyOptions) -> Option<String> {
    if patch.hunks.is_empty() {
        return Some(source.to_string());
    }

    let auto_eol = opts.auto_convert_line_endings.unwrap_or(true);
    let source_uses_crlf = source.contains("\r\n");
    let had_trailing_nl = source.ends_with('\n');
    let mut src_lines: Vec<String> = if source.is_empty() {
        Vec::new()
    } else {
        let body = if had_trailing_nl {
            &source[..source.len() - 1]
        } else {
            source
        };
        body.split('\n')
            .map(|l| {
                if auto_eol {
                    l.strip_suffix('\r').unwrap_or(l).to_string()
                } else {
                    l.to_string()
                }
            })
            .collect()
    };

    let mut result_trailing_nl = had_trailing_nl;
    let mut line_offset: i128 = 0;

    for hunk in &patch.hunks {
        // Guard against absurdly huge/malformed hunk headers (CVE-2026-24001 + overflow-safe)
        let max_old = src_lines
            .len()
            .saturating_add(opts.fuzz_factor)
            .saturating_add(1);
        if hunk.old_lines > max_old || hunk.old_start > src_lines.len().saturating_add(1) {
            return None;
        }

        // Collect expected old lines (with is_context flag) and replacement entries
        // Each old entry: (text, is_context)
        let mut expected_old: Vec<(&str, bool)> = Vec::new();
        // Each replacement entry: Either Context(index into expected_old) or Insert(&str)
        enum ReplItem<'a> {
            Context(usize),
            Insert(&'a str),
        }
        let mut repl_plan: Vec<ReplItem<'_>> = Vec::new();
        let mut old_no_nl_at_eof = false;
        let mut new_no_nl_at_eof = false;
        let mut last_tag: u8 = 0;

        for line in &hunk.lines {
            let line_clean = if auto_eol {
                line.strip_suffix('\r').unwrap_or(line.as_str())
            } else {
                line.as_str()
            };
            if let Some(first) = line_clean.as_bytes().first().copied() {
                match first {
                    b' ' => {
                        let old_k = expected_old.len();
                        expected_old.push((&line_clean[1..], true));
                        repl_plan.push(ReplItem::Context(old_k));
                        last_tag = b' ';
                    }
                    b'-' => {
                        expected_old.push((&line_clean[1..], false));
                        last_tag = b'-';
                    }
                    b'+' => {
                        repl_plan.push(ReplItem::Insert(&line_clean[1..]));
                        last_tag = b'+';
                    }
                    b'\\' => {
                        if last_tag == b'+' || last_tag == b' ' {
                            new_no_nl_at_eof = true;
                        }
                        if last_tag == b'-' || last_tag == b' ' {
                            old_no_nl_at_eof = true;
                        }
                    }
                    _ => {}
                }
            }
        }

        let target_idx_i128: i128 = if hunk.old_start == 0 {
            0
        } else {
            (hunk.old_start as i128 - 1) + line_offset
        };
        if target_idx_i128 < 0 {
            return None;
        }
        let target_idx = usize::try_from(target_idx_i128).ok()?;

        let matches_at = |pos: usize, lines: &[String]| -> bool {
            let Some(end) = pos.checked_add(expected_old.len()) else {
                return false;
            };
            if end > lines.len() {
                return false;
            }
            let mut context_mismatches = 0usize;
            for (k, &(exp, is_ctx)) in expected_old.iter().enumerate() {
                if lines[pos + k] != exp {
                    // NEVER allow fuzz to delete a mismatched `-` line!
                    if !is_ctx {
                        return false;
                    }
                    context_mismatches += 1;
                    if context_mismatches > opts.fuzz_factor {
                        return false;
                    }
                }
            }
            true
        };

        // Bounded search around `target_idx` (prevents O(N^2) scanning on huge adversarial patches)
        let max_search = src_lines.len().min(2048);
        let mut matched_pos: Option<usize> = None;
        if target_idx <= src_lines.len() && matches_at(target_idx, &src_lines) {
            matched_pos = Some(target_idx);
        } else {
            for delta in 1..=max_search {
                if let Some(up) = target_idx.checked_sub(delta) {
                    if up <= src_lines.len() && matches_at(up, &src_lines) {
                        matched_pos = Some(up);
                        break;
                    }
                }
                if let Some(down) = target_idx.checked_add(delta) {
                    if down <= src_lines.len() && matches_at(down, &src_lines) {
                        matched_pos = Some(down);
                        break;
                    }
                }
            }
        }

        let pos = matched_pos?;
        let end = pos.checked_add(expected_old.len())?;
        let is_at_eof = end == src_lines.len();

        // Check EOF trailing-newline consistency when matching at EOF
        if is_at_eof && !expected_old.is_empty() && old_no_nl_at_eof && result_trailing_nl {
            return None;
        }

        // Preserve original source lines for fuzz-matched context lines
        let repl: Vec<String> = repl_plan
            .iter()
            .map(|item| match *item {
                ReplItem::Context(old_k) => src_lines[pos + old_k].clone(),
                ReplItem::Insert(s) => s.to_string(),
            })
            .collect();

        let delta_lines = repl.len() as i128 - expected_old.len() as i128;
        src_lines.splice(pos..end, repl);
        line_offset += delta_lines;

        if is_at_eof {
            if new_no_nl_at_eof {
                result_trailing_nl = false;
            } else if !repl_plan.is_empty() {
                result_trailing_nl = true;
            }
        }
    }

    if src_lines.is_empty() {
        return Some(String::new());
    }
    let sep = if auto_eol && source_uses_crlf {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = src_lines.join(sep);
    if result_trailing_nl {
        out.push_str(sep);
    }
    Some(out)
}

pub fn reverse_patch(patch: &StructuredPatch) -> StructuredPatch {
    let hunks = patch
        .hunks
        .iter()
        .map(|h| {
            let lines = h
                .lines
                .iter()
                .map(|l| {
                    if let Some(rest) = l.strip_prefix('+') {
                        format!("-{rest}")
                    } else if let Some(rest) = l.strip_prefix('-') {
                        format!("+{rest}")
                    } else {
                        l.clone()
                    }
                })
                .collect();
            Hunk {
                old_start: h.new_start,
                old_lines: h.new_lines,
                new_start: h.old_start,
                new_lines: h.old_lines,
                lines,
            }
        })
        .collect();

    StructuredPatch {
        old_file_name: patch.new_file_name.clone(),
        new_file_name: patch.old_file_name.clone(),
        old_header: patch.new_header.clone(),
        new_header: patch.old_header.clone(),
        hunks,
        index: patch.index.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_structured_format_parse_apply_reverse() {
        let old_s = "line 1\nline 2\nline 3\nline 4\n";
        let new_s = "line 1\nline TWO\nline 3\nline 4\nline 5\n";
        let patch = structured_patch(
            "a.txt",
            "a.txt",
            old_s,
            new_s,
            "",
            "",
            &PatchOptions::default(),
        );
        let text = format_patch(&patch, HeaderMode::IncludeHeaders);
        let parsed = parse_patch(&text);
        assert_eq!(parsed.len(), 1);
        let applied = apply_patch(old_s, &parsed[0], &ApplyOptions::default()).unwrap();
        assert_eq!(applied, new_s);

        let rev = reverse_patch(&parsed[0]);
        let reverted = apply_patch(&applied, &rev, &ApplyOptions::default()).unwrap();
        assert_eq!(reverted, old_s);
    }

    #[test]
    fn cve_2026_24001_malformed_huge_patch_is_fast_and_safe() {
        let evil_patch = format!(
            "--- a.txt\n+++ b.txt\n@@ -1,999999999 +1,999999999 @@\n{}",
            "+x\n".repeat(10_000)
        );
        let parsed = parse_patch(&evil_patch);
        assert_eq!(parsed.len(), 1);
        let res = apply_patch("hello\n", &parsed[0], &ApplyOptions::default());
        assert!(res.is_none());
    }
}
