#![forbid(unsafe_code)]

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use similar::{Algorithm, ChangeTag, TextDiff};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChangeObject {
    pub count: usize,
    pub value: String,
    pub added: bool,
    pub removed: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffOptions {
    #[serde(default)]
    pub ignore_case: bool,
    #[serde(default)]
    pub ignore_whitespace: bool,
    #[serde(default)]
    pub strip_trailing_cr: bool,
    #[serde(default)]
    pub ignore_newline_at_eof: bool,
    #[serde(default)]
    pub newline_is_token: bool,
    #[serde(default)]
    pub one_change_per_token: bool,
    #[serde(default)]
    pub max_edit_length: Option<usize>,
    #[serde(default)]
    pub algorithm: Option<String>,
}

impl DiffOptions {
    fn algorithm(&self) -> Algorithm {
        match self.algorithm.as_deref() {
            Some("patience") => Algorithm::Patience,
            Some("lcs") => Algorithm::Lcs,
            _ => Algorithm::Myers,
        }
    }
}

/// Fast bounded-D Myers algorithm that aborts immediately if edit distance exceeds `max_d`.
/// Returns `Some(matched_pairs)` if edit distance <= `max_d`, or `None` if exceeded.
fn bounded_myers_matches(a: &[&str], b: &[&str], max_d: usize) -> Option<Vec<(usize, usize)>> {
    let n = a.len();
    let m = b.len();
    if n.abs_diff(m) > max_d {
        return None;
    }
    if n == 0 || m == 0 {
        return Some(Vec::new());
    }
    let offset = max_d as isize;
    let size = 2 * max_d + 1;
    let mut v = vec![0usize; size];
    let mut trace: Vec<Vec<usize>> = Vec::with_capacity(max_d.min(256) + 1);

    for d in 0..=max_d {
        trace.push(v.clone());
        let d_i = d as isize;
        let mut k = -d_i;
        while k <= d_i {
            let idx = (k + offset) as usize;
            let mut x = if k == -d_i || (k != d_i && v[idx - 1] < v[idx + 1]) {
                v[idx + 1]
            } else {
                v[idx - 1] + 1
            };
            let mut y_i = x as isize - k;
            if y_i < 0 {
                k += 2;
                continue;
            }
            let mut y = y_i as usize;
            while x < n && y < m && a[x] == b[y] {
                x += 1;
                y += 1;
            }
            v[idx] = x;
            if x >= n && y >= m {
                // Backtrack to recover exact (x, y) equal pairs
                let mut pairs = Vec::new();
                let mut cx = n;
                let mut cy = m;
                for step in (1..=d).rev() {
                    let prev_v = &trace[step];
                    let ck = cx as isize - cy as isize;
                    let step_i = step as isize;
                    let cidx = (ck + offset) as usize;
                    let prev_k =
                        if ck == -step_i || (ck != step_i && prev_v[cidx - 1] < prev_v[cidx + 1]) {
                            ck + 1
                        } else {
                            ck - 1
                        };
                    let prev_x = prev_v[(prev_k + offset) as usize];
                    let prev_y = (prev_x as isize - prev_k) as usize;
                    while cx > prev_x && cy > prev_y {
                        cx -= 1;
                        cy -= 1;
                        pairs.push((cx, cy));
                    }
                    cx = prev_x;
                    cy = prev_y;
                }
                while cx > 0 && cy > 0 {
                    cx -= 1;
                    cy -= 1;
                    pairs.push((cx, cy));
                }
                pairs.reverse();
                return Some(pairs);
            }
            y_i = y as isize;
            let _ = y_i;
            k += 2;
        }
    }
    None
}

/// Compute matched `(old_index, new_index)` pairs in O(N) space using common-prefix/suffix
/// stripping + unmatched-token pruning (mathematically exact LCS, eliminates O(D^2) stalls on
/// large divergent files like `kpdecker/jsdiff#396`) before running `similar`'s Myers/Patience/LCS.
/// When `max_edit_length` is provided, aborts early in O(D^2) if the edit distance exceeds it.
pub(crate) fn compute_matched_pairs(
    old_keys: &[&str],
    new_keys: &[&str],
    algorithm: Algorithm,
    max_edit_length: Option<usize>,
) -> Option<Vec<(usize, usize)>> {
    let old_len = old_keys.len();
    let new_len = new_keys.len();

    // 1. Common prefix
    let mut prefix = 0usize;
    while prefix < old_len && prefix < new_len && old_keys[prefix] == new_keys[prefix] {
        prefix += 1;
    }

    // 2. Common suffix
    let mut suffix = 0usize;
    while prefix + suffix < old_len
        && prefix + suffix < new_len
        && old_keys[old_len - 1 - suffix] == new_keys[new_len - 1 - suffix]
    {
        suffix += 1;
    }

    let mut pairs = Vec::with_capacity(old_len.min(new_len));
    for i in 0..prefix {
        pairs.push((i, i));
    }

    let old_mid_start = prefix;
    let old_mid_end = old_len - suffix;
    let new_mid_start = prefix;
    let new_mid_end = new_len - suffix;

    if old_mid_start < old_mid_end && new_mid_start < new_mid_end {
        // 3. Prune tokens absent from the opposite side (can never participate in any LCS)
        let new_set: HashSet<&str> = new_keys[new_mid_start..new_mid_end]
            .iter()
            .copied()
            .collect();
        let mut old_common_idx = Vec::new();
        let mut old_common_tok = Vec::new();
        for (offset, &tok) in old_keys[old_mid_start..old_mid_end].iter().enumerate() {
            if new_set.contains(tok) {
                old_common_idx.push(old_mid_start + offset);
                old_common_tok.push(tok);
            }
        }

        let old_pruned = (old_mid_end - old_mid_start) - old_common_tok.len();

        let mut new_common_idx = Vec::new();
        let mut new_common_tok = Vec::new();
        if !old_common_tok.is_empty() {
            let old_set: HashSet<&str> = old_common_tok.iter().copied().collect();
            for (offset, &tok) in new_keys[new_mid_start..new_mid_end].iter().enumerate() {
                if old_set.contains(tok) {
                    new_common_idx.push(new_mid_start + offset);
                    new_common_tok.push(tok);
                }
            }
        }
        let new_pruned = (new_mid_end - new_mid_start) - new_common_tok.len();
        let forced_edits = old_pruned + new_pruned;

        if let Some(max_e) = max_edit_length {
            if forced_edits > max_e {
                return None;
            }
            let rem_budget = max_e - forced_edits;
            if !old_common_tok.is_empty() && !new_common_tok.is_empty() {
                if rem_budget <= 2048 {
                    let sub_pairs =
                        bounded_myers_matches(&old_common_tok, &new_common_tok, rem_budget)?;
                    for (oi_c, ni_c) in sub_pairs {
                        pairs.push((old_common_idx[oi_c], new_common_idx[ni_c]));
                    }
                } else {
                    let safe_algo = if algorithm == Algorithm::Lcs
                        && old_common_tok.len().saturating_mul(new_common_tok.len()) > 4_000_000
                    {
                        Algorithm::Myers
                    } else {
                        algorithm
                    };
                    let diff = TextDiff::configure()
                        .algorithm(safe_algo)
                        .diff_slices(&old_common_tok, &new_common_tok);
                    for op in diff.ops() {
                        for change in diff.iter_changes(op) {
                            if change.tag() == ChangeTag::Equal {
                                let oi = old_common_idx[change.old_index().unwrap()];
                                let ni = new_common_idx[change.new_index().unwrap()];
                                pairs.push((oi, ni));
                            }
                        }
                    }
                }
            }
        } else if !old_common_tok.is_empty() && !new_common_tok.is_empty() {
            // Guard Algorithm::Lcs against O(N*M) memory blowup (fall back to linear-space Myers)
            let safe_algo = if algorithm == Algorithm::Lcs
                && old_common_tok.len().saturating_mul(new_common_tok.len()) > 4_000_000
            {
                Algorithm::Myers
            } else {
                algorithm
            };
            let diff = TextDiff::configure()
                .algorithm(safe_algo)
                .diff_slices(&old_common_tok, &new_common_tok);
            for op in diff.ops() {
                for change in diff.iter_changes(op) {
                    if change.tag() == ChangeTag::Equal {
                        let oi = old_common_idx[change.old_index().unwrap()];
                        let ni = new_common_idx[change.new_index().unwrap()];
                        pairs.push((oi, ni));
                    }
                }
            }
        }
    } else if let Some(max_e) = max_edit_length {
        let rem = (old_mid_end - old_mid_start) + (new_mid_end - new_mid_start);
        if rem > max_e {
            return None;
        }
    }

    for k in 0..suffix {
        pairs.push((old_len - suffix + k, new_len - suffix + k));
    }
    Some(pairs)
}

/// Core linear-memory diff over two token slices with optional normalized comparison keys.
/// Uses common-vocabulary pruning + `similar`'s linear-space Myers (or Patience/LCS) algorithm —
/// solving `kpdecker/jsdiff#396` O(D^2) RAM & CPU stalls on large divergent inputs.
fn diff_tokens_with_keys(
    old_orig: &[String],
    new_orig: &[String],
    old_keys: &[String],
    new_keys: &[String],
    opts: &DiffOptions,
) -> Option<Vec<ChangeObject>> {
    if old_orig.is_empty() && new_orig.is_empty() {
        return Some(Vec::new());
    }

    let old_refs: Vec<&str> = old_keys.iter().map(String::as_str).collect();
    let new_refs: Vec<&str> = new_keys.iter().map(String::as_str).collect();
    let matches =
        compute_matched_pairs(&old_refs, &new_refs, opts.algorithm(), opts.max_edit_length)?;

    let mut out: Vec<ChangeObject> = Vec::new();
    let mut edit_distance: usize = 0;

    let push_tok =
        |out: &mut Vec<ChangeObject>, tok: &str, added: bool, removed: bool, one_per_tok: bool| {
            if !one_per_tok {
                if let Some(last) = out.last_mut() {
                    if last.added == added && last.removed == removed {
                        last.value.push_str(tok);
                        last.count += 1;
                        return;
                    }
                }
            }
            out.push(ChangeObject {
                count: 1,
                value: tok.to_string(),
                added,
                removed,
            });
        };

    let mut oi = 0usize;
    let mut ni = 0usize;

    for (m_old, m_new) in matches {
        while oi < m_old {
            edit_distance += 1;
            if let Some(max_e) = opts.max_edit_length {
                if edit_distance > max_e {
                    return None;
                }
            }
            push_tok(
                &mut out,
                &old_orig[oi],
                false,
                true,
                opts.one_change_per_token,
            );
            oi += 1;
        }
        while ni < m_new {
            edit_distance += 1;
            if let Some(max_e) = opts.max_edit_length {
                if edit_distance > max_e {
                    return None;
                }
            }
            push_tok(
                &mut out,
                &new_orig[ni],
                true,
                false,
                opts.one_change_per_token,
            );
            ni += 1;
        }
        push_tok(
            &mut out,
            &new_orig[m_new],
            false,
            false,
            opts.one_change_per_token,
        );
        oi = m_old + 1;
        ni = m_new + 1;
    }

    while oi < old_orig.len() {
        edit_distance += 1;
        if let Some(max_e) = opts.max_edit_length {
            if edit_distance > max_e {
                return None;
            }
        }
        push_tok(
            &mut out,
            &old_orig[oi],
            false,
            true,
            opts.one_change_per_token,
        );
        oi += 1;
    }
    while ni < new_orig.len() {
        edit_distance += 1;
        if let Some(max_e) = opts.max_edit_length {
            if edit_distance > max_e {
                return None;
            }
        }
        push_tok(
            &mut out,
            &new_orig[ni],
            true,
            false,
            opts.one_change_per_token,
        );
        ni += 1;
    }

    Some(out)
}

pub fn diff_chars(old_str: &str, new_str: &str, opts: &DiffOptions) -> Option<Vec<ChangeObject>> {
    let old_orig: Vec<String> = old_str.chars().map(|c| c.to_string()).collect();
    let new_orig: Vec<String> = new_str.chars().map(|c| c.to_string()).collect();
    if opts.ignore_case {
        let old_keys: Vec<String> = old_orig.iter().map(|s| s.to_lowercase()).collect();
        let new_keys: Vec<String> = new_orig.iter().map(|s| s.to_lowercase()).collect();
        diff_tokens_with_keys(&old_orig, &new_orig, &old_keys, &new_keys, opts)
    } else {
        diff_tokens_with_keys(&old_orig, &new_orig, &old_orig, &new_orig, opts)
    }
}

fn tokenize_words(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = input.char_indices().peekable();
    while let Some(&(start, ch)) = chars.peek() {
        if ch == '\r' || ch == '\n' {
            chars.next();
            if ch == '\r' {
                if let Some(&(_, '\n')) = chars.peek() {
                    chars.next();
                    tokens.push("\r\n".to_string());
                    continue;
                }
            }
            tokens.push(ch.to_string());
        } else if ch.is_whitespace() {
            let mut end = start + ch.len_utf8();
            chars.next();
            while let Some(&(idx, c)) = chars.peek() {
                if c.is_whitespace() && c != '\r' && c != '\n' {
                    end = idx + c.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            tokens.push(input[start..end].to_string());
        } else if ch.is_alphanumeric() || ch == '_' {
            let mut end = start + ch.len_utf8();
            chars.next();
            while let Some(&(idx, c)) = chars.peek() {
                if c.is_alphanumeric() || c == '_' {
                    end = idx + c.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            tokens.push(input[start..end].to_string());
        } else {
            chars.next();
            tokens.push(ch.to_string());
        }
    }
    tokens
}

pub fn diff_words_with_space(
    old_str: &str,
    new_str: &str,
    opts: &DiffOptions,
) -> Option<Vec<ChangeObject>> {
    let old_orig = tokenize_words(old_str);
    let new_orig = tokenize_words(new_str);
    if opts.ignore_case {
        let old_keys: Vec<String> = old_orig.iter().map(|s| s.to_lowercase()).collect();
        let new_keys: Vec<String> = new_orig.iter().map(|s| s.to_lowercase()).collect();
        diff_tokens_with_keys(&old_orig, &new_orig, &old_keys, &new_keys, opts)
    } else {
        diff_tokens_with_keys(&old_orig, &new_orig, &old_orig, &new_orig, opts)
    }
}

/// Word diff ignoring whitespace-only differences (matching `kpdecker/jsdiff` `diffWords`).
pub fn diff_words(old_str: &str, new_str: &str, opts: &DiffOptions) -> Option<Vec<ChangeObject>> {
    let old_orig = tokenize_words(old_str.trim());
    let new_orig = tokenize_words(new_str.trim());
    let norm = |tok: &str| -> String {
        if tok.chars().all(char::is_whitespace) {
            " ".to_string()
        } else if opts.ignore_case {
            tok.to_lowercase()
        } else {
            tok.to_string()
        }
    };
    let old_keys: Vec<String> = old_orig.iter().map(|s| norm(s)).collect();
    let new_keys: Vec<String> = new_orig.iter().map(|s| norm(s)).collect();
    diff_tokens_with_keys(&old_orig, &new_orig, &old_keys, &new_keys, opts)
}

pub fn tokenize_lines(input: &str, strip_trailing_cr: bool, newline_is_token: bool) -> Vec<String> {
    if input.is_empty() {
        return Vec::new();
    }
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'\n' {
            if newline_is_token {
                let has_cr = i > start && bytes[i - 1] == b'\r';
                let line_end = if has_cr { i - 1 } else { i };
                if line_end > start {
                    tokens.push(input[start..line_end].to_string());
                }
                if has_cr && !strip_trailing_cr {
                    tokens.push("\r\n".to_string());
                } else {
                    tokens.push("\n".to_string());
                }
            } else if strip_trailing_cr && i > start && bytes[i - 1] == b'\r' {
                let mut line = String::with_capacity(i - start);
                line.push_str(&input[start..i - 1]);
                line.push('\n');
                tokens.push(line);
            } else {
                tokens.push(input[start..=i].to_string());
            }
            start = i + 1;
        }
        i += 1;
    }

    if start < bytes.len() {
        let mut tail = &input[start..];
        if strip_trailing_cr {
            tail = tail.strip_suffix('\r').unwrap_or(tail);
        }
        if !tail.is_empty() {
            tokens.push(tail.to_string());
        }
    }

    tokens
}

pub fn diff_lines(old_str: &str, new_str: &str, opts: &DiffOptions) -> Option<Vec<ChangeObject>> {
    let old_orig = tokenize_lines(old_str, opts.strip_trailing_cr, opts.newline_is_token);
    let new_orig = tokenize_lines(new_str, opts.strip_trailing_cr, opts.newline_is_token);

    let need_norm = opts.ignore_whitespace || opts.ignore_case || opts.ignore_newline_at_eof;
    if !need_norm {
        return diff_tokens_with_keys(&old_orig, &new_orig, &old_orig, &new_orig, opts);
    }

    let make_keys = |lines: &[String]| -> Vec<String> {
        let len = lines.len();
        lines
            .iter()
            .enumerate()
            .map(|(idx, line)| {
                let mut s = line.as_str();
                if opts.ignore_newline_at_eof && idx + 1 == len {
                    s = s.trim_end_matches(['\r', '\n']);
                }
                if opts.ignore_whitespace {
                    s = s.trim();
                }
                if opts.ignore_case {
                    s.to_lowercase()
                } else {
                    s.to_string()
                }
            })
            .collect()
    };

    let old_keys = make_keys(&old_orig);
    let new_keys = make_keys(&new_orig);
    diff_tokens_with_keys(&old_orig, &new_orig, &old_keys, &new_keys, opts)
}

pub fn diff_trimmed_lines(
    old_str: &str,
    new_str: &str,
    opts: &DiffOptions,
) -> Option<Vec<ChangeObject>> {
    let mut trimmed_opts = opts.clone();
    trimmed_opts.ignore_whitespace = true;
    diff_lines(old_str, new_str, &trimmed_opts)
}

fn tokenize_sentences(input: &str) -> Vec<String> {
    if input.is_empty() {
        return Vec::new();
    }
    let mut tokens = Vec::new();
    let chars: Vec<(usize, char)> = input.char_indices().collect();
    let mut start = 0usize;
    let mut i = 0usize;

    while i < chars.len() {
        let (byte_idx, ch) = chars[i];
        if matches!(ch, '.' | '!' | '?') {
            let next_is_ws_or_eof = i + 1 >= chars.len() || chars[i + 1].1.is_whitespace();
            if next_is_ws_or_eof {
                let end = byte_idx + ch.len_utf8();
                tokens.push(input[start..end].to_string());
                start = end;
                // Emit separating whitespace as its own token (matching jsdiff)
                let ws_start = start;
                while i + 1 < chars.len() && chars[i + 1].1.is_whitespace() {
                    i += 1;
                    start = chars[i].0 + chars[i].1.len_utf8();
                }
                if start > ws_start {
                    tokens.push(input[ws_start..start].to_string());
                }
            }
        }
        i += 1;
    }

    if start < input.len() {
        tokens.push(input[start..].to_string());
    }
    tokens
}

pub fn diff_sentences(
    old_str: &str,
    new_str: &str,
    opts: &DiffOptions,
) -> Option<Vec<ChangeObject>> {
    let old_orig = tokenize_sentences(old_str);
    let new_orig = tokenize_sentences(new_str);
    if opts.ignore_case {
        let old_keys: Vec<String> = old_orig.iter().map(|s| s.to_lowercase()).collect();
        let new_keys: Vec<String> = new_orig.iter().map(|s| s.to_lowercase()).collect();
        diff_tokens_with_keys(&old_orig, &new_orig, &old_keys, &new_keys, opts)
    } else {
        diff_tokens_with_keys(&old_orig, &new_orig, &old_orig, &new_orig, opts)
    }
}

fn tokenize_css(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = input.char_indices().peekable();
    while let Some(&(start, ch)) = chars.peek() {
        if matches!(ch, '{' | '}' | ':' | ';' | ',') {
            chars.next();
            tokens.push(ch.to_string());
        } else if ch.is_whitespace() {
            let mut end = start + ch.len_utf8();
            chars.next();
            while let Some(&(idx, c)) = chars.peek() {
                if c.is_whitespace() {
                    end = idx + c.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            tokens.push(input[start..end].to_string());
        } else {
            let mut end = start + ch.len_utf8();
            chars.next();
            while let Some(&(idx, c)) = chars.peek() {
                if !c.is_whitespace() && !matches!(c, '{' | '}' | ':' | ';' | ',') {
                    end = idx + c.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            tokens.push(input[start..end].to_string());
        }
    }
    tokens
}

pub fn diff_css(old_str: &str, new_str: &str, opts: &DiffOptions) -> Option<Vec<ChangeObject>> {
    let old_orig = tokenize_css(old_str);
    let new_orig = tokenize_css(new_str);
    if opts.ignore_case {
        let old_keys: Vec<String> = old_orig.iter().map(|s| s.to_lowercase()).collect();
        let new_keys: Vec<String> = new_orig.iter().map(|s| s.to_lowercase()).collect();
        diff_tokens_with_keys(&old_orig, &new_orig, &old_keys, &new_keys, opts)
    } else {
        diff_tokens_with_keys(&old_orig, &new_orig, &old_orig, &new_orig, opts)
    }
}

fn canonicalize_json_value(val: serde_json::Value) -> serde_json::Value {
    match val {
        serde_json::Value::Object(map) => {
            let mut entries: Vec<(String, serde_json::Value)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let mut sorted = serde_json::Map::new();
            for (k, v) in entries {
                sorted.insert(k, canonicalize_json_value(v));
            }
            serde_json::Value::Object(sorted)
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.into_iter().map(canonicalize_json_value).collect())
        }
        other => other,
    }
}

pub fn canonicalize_json_str(input: &str) -> Result<String, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid JSON: {e}"))?;
    let canon = canonicalize_json_value(parsed);
    serde_json::to_string_pretty(&canon).map_err(|e| e.to_string())
}

pub fn diff_json_strings(
    old_json: &str,
    new_json: &str,
    opts: &DiffOptions,
) -> Result<Option<Vec<ChangeObject>>, String> {
    let old_canon = canonicalize_json_str(old_json)?;
    let new_canon = canonicalize_json_str(new_json)?;
    Ok(diff_lines(&old_canon, &new_canon, opts))
}

pub fn convert_changes_to_xml(changes: &[ChangeObject]) -> String {
    let mut out = String::new();
    for change in changes {
        if change.added {
            out.push_str("<ins>");
        } else if change.removed {
            out.push_str("<del>");
        }
        for ch in change.value.chars() {
            match ch {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                _ => out.push(ch),
            }
        }
        if change.added {
            out.push_str("</ins>");
        } else if change.removed {
            out.push_str("</del>");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_chars_and_lines_work() {
        let opts = DiffOptions::default();
        let res = diff_chars("beep boop", "beep boob blah", &opts).unwrap();
        let reconstructed_new: String = res
            .iter()
            .filter(|c| !c.removed)
            .map(|c| c.value.as_str())
            .collect();
        assert_eq!(reconstructed_new, "beep boob blah");

        let lines = diff_lines("a\nb\nc\n", "a\nB\nc\n", &opts).unwrap();
        assert!(lines.iter().any(|c| c.removed && c.value == "b\n"));
        assert!(lines.iter().any(|c| c.added && c.value == "B\n"));
    }

    #[test]
    fn large_divergent_diff_uses_linear_memory() {
        let old_s: String = (0..10_000).map(|i| format!("old_line_{i}\n")).collect();
        let new_s: String = (0..10_000).map(|i| format!("new_line_{i}\n")).collect();
        let res = diff_lines(&old_s, &new_s, &DiffOptions::default()).unwrap();
        assert_eq!(res.len(), 2);
        assert!(res[0].removed && res[0].count == 10_000);
        assert!(res[1].added && res[1].count == 10_000);
    }
}
