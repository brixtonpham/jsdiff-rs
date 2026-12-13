use napi::bindgen_prelude::*;
use napi_derive::napi;

use crate::diff_engine::{self, ChangeObject, DiffOptions};
use crate::patch_engine::{self, ApplyOptions, HeaderMode, Hunk, PatchOptions, StructuredPatch};

#[napi(object)]
pub struct JsChangeObject {
    pub count: u32,
    pub value: String,
    pub added: bool,
    pub removed: bool,
}

impl From<ChangeObject> for JsChangeObject {
    fn from(c: ChangeObject) -> Self {
        Self {
            count: u32::try_from(c.count).unwrap_or(u32::MAX),
            value: c.value,
            added: c.added,
            removed: c.removed,
        }
    }
}

impl From<JsChangeObject> for ChangeObject {
    fn from(c: JsChangeObject) -> Self {
        Self {
            count: c.count as usize,
            value: c.value,
            added: c.added,
            removed: c.removed,
        }
    }
}

#[napi(object)]
pub struct JsHunk {
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<String>,
}

impl From<Hunk> for JsHunk {
    fn from(h: Hunk) -> Self {
        Self {
            old_start: u32::try_from(h.old_start).unwrap_or(u32::MAX),
            old_lines: u32::try_from(h.old_lines).unwrap_or(u32::MAX),
            new_start: u32::try_from(h.new_start).unwrap_or(u32::MAX),
            new_lines: u32::try_from(h.new_lines).unwrap_or(u32::MAX),
            lines: h.lines,
        }
    }
}

impl From<JsHunk> for Hunk {
    fn from(h: JsHunk) -> Self {
        Self {
            old_start: h.old_start as usize,
            old_lines: h.old_lines as usize,
            new_start: h.new_start as usize,
            new_lines: h.new_lines as usize,
            lines: h.lines,
        }
    }
}

#[napi(object)]
pub struct JsStructuredPatch {
    pub old_file_name: String,
    pub new_file_name: String,
    pub old_header: String,
    pub new_header: String,
    pub hunks: Vec<JsHunk>,
    pub index: Option<String>,
}

impl From<StructuredPatch> for JsStructuredPatch {
    fn from(p: StructuredPatch) -> Self {
        Self {
            old_file_name: p.old_file_name,
            new_file_name: p.new_file_name,
            old_header: p.old_header,
            new_header: p.new_header,
            hunks: p.hunks.into_iter().map(Into::into).collect(),
            index: p.index,
        }
    }
}

impl From<JsStructuredPatch> for StructuredPatch {
    fn from(p: JsStructuredPatch) -> Self {
        Self {
            old_file_name: p.old_file_name,
            new_file_name: p.new_file_name,
            old_header: p.old_header,
            new_header: p.new_header,
            hunks: p.hunks.into_iter().map(Into::into).collect(),
            index: p.index,
        }
    }
}

fn parse_diff_opts(opts_json: Option<String>) -> Result<DiffOptions> {
    match opts_json {
        Some(s) if !s.is_empty() => serde_json::from_str(&s)
            .map_err(|e| Error::new(Status::InvalidArg, format!("Invalid options: {e}"))),
        _ => Ok(DiffOptions::default()),
    }
}

fn parse_patch_opts(opts_json: Option<String>) -> Result<PatchOptions> {
    match opts_json {
        Some(s) if !s.is_empty() => serde_json::from_str(&s)
            .map_err(|e| Error::new(Status::InvalidArg, format!("Invalid options: {e}"))),
        _ => Ok(PatchOptions::default()),
    }
}

fn parse_apply_opts(opts_json: Option<String>) -> Result<ApplyOptions> {
    match opts_json {
        Some(s) if !s.is_empty() => serde_json::from_str(&s)
            .map_err(|e| Error::new(Status::InvalidArg, format!("Invalid options: {e}"))),
        _ => Ok(ApplyOptions::default()),
    }
}

fn parse_header_mode(mode: Option<u32>) -> HeaderMode {
    match mode.unwrap_or(0) {
        1 => HeaderMode::FileHeadersOnly,
        2 => HeaderMode::OmitHeaders,
        _ => HeaderMode::IncludeHeaders,
    }
}

#[napi]
pub fn diff_chars_native(
    old_str: String,
    new_str: String,
    opts_json: Option<String>,
) -> Result<Option<Vec<JsChangeObject>>> {
    let opts = parse_diff_opts(opts_json)?;
    Ok(diff_engine::diff_chars(&old_str, &new_str, &opts)
        .map(|v| v.into_iter().map(Into::into).collect()))
}

#[napi]
pub fn diff_words_native(
    old_str: String,
    new_str: String,
    opts_json: Option<String>,
) -> Result<Option<Vec<JsChangeObject>>> {
    let opts = parse_diff_opts(opts_json)?;
    Ok(diff_engine::diff_words(&old_str, &new_str, &opts)
        .map(|v| v.into_iter().map(Into::into).collect()))
}

#[napi]
pub fn diff_words_with_space_native(
    old_str: String,
    new_str: String,
    opts_json: Option<String>,
) -> Result<Option<Vec<JsChangeObject>>> {
    let opts = parse_diff_opts(opts_json)?;
    Ok(
        diff_engine::diff_words_with_space(&old_str, &new_str, &opts)
            .map(|v| v.into_iter().map(Into::into).collect()),
    )
}

#[napi]
pub fn diff_lines_native(
    old_str: String,
    new_str: String,
    opts_json: Option<String>,
) -> Result<Option<Vec<JsChangeObject>>> {
    let opts = parse_diff_opts(opts_json)?;
    Ok(diff_engine::diff_lines(&old_str, &new_str, &opts)
        .map(|v| v.into_iter().map(Into::into).collect()))
}

#[napi]
pub fn diff_trimmed_lines_native(
    old_str: String,
    new_str: String,
    opts_json: Option<String>,
) -> Result<Option<Vec<JsChangeObject>>> {
    let opts = parse_diff_opts(opts_json)?;
    Ok(diff_engine::diff_trimmed_lines(&old_str, &new_str, &opts)
        .map(|v| v.into_iter().map(Into::into).collect()))
}

#[napi]
pub fn diff_sentences_native(
    old_str: String,
    new_str: String,
    opts_json: Option<String>,
) -> Result<Option<Vec<JsChangeObject>>> {
    let opts = parse_diff_opts(opts_json)?;
    Ok(diff_engine::diff_sentences(&old_str, &new_str, &opts)
        .map(|v| v.into_iter().map(Into::into).collect()))
}

#[napi]
pub fn diff_css_native(
    old_str: String,
    new_str: String,
    opts_json: Option<String>,
) -> Result<Option<Vec<JsChangeObject>>> {
    let opts = parse_diff_opts(opts_json)?;
    Ok(diff_engine::diff_css(&old_str, &new_str, &opts)
        .map(|v| v.into_iter().map(Into::into).collect()))
}

#[napi]
pub fn diff_json_native(
    old_json: String,
    new_json: String,
    opts_json: Option<String>,
) -> Result<Option<Vec<JsChangeObject>>> {
    let opts = parse_diff_opts(opts_json)?;
    diff_engine::diff_json_strings(&old_json, &new_json, &opts)
        .map(|opt| opt.map(|v| v.into_iter().map(Into::into).collect()))
        .map_err(|e| Error::new(Status::InvalidArg, e))
}

#[napi]
pub fn convert_changes_to_xml_native(changes: Vec<JsChangeObject>) -> String {
    let core_changes: Vec<ChangeObject> = changes.into_iter().map(Into::into).collect();
    diff_engine::convert_changes_to_xml(&core_changes)
}

#[napi]
#[allow(clippy::too_many_arguments)]
pub fn structured_patch_native(
    old_file_name: String,
    new_file_name: String,
    old_str: String,
    new_str: String,
    old_header: String,
    new_header: String,
    opts_json: Option<String>,
) -> Result<JsStructuredPatch> {
    let opts = parse_patch_opts(opts_json)?;
    Ok(patch_engine::structured_patch(
        &old_file_name,
        &new_file_name,
        &old_str,
        &new_str,
        &old_header,
        &new_header,
        &opts,
    )
    .into())
}

#[napi]
pub fn format_patch_native(patch: JsStructuredPatch, header_mode: Option<u32>) -> String {
    let core_patch: StructuredPatch = patch.into();
    patch_engine::format_patch(&core_patch, parse_header_mode(header_mode))
}

#[napi]
#[allow(clippy::too_many_arguments)]
pub fn create_two_files_patch_native(
    old_file_name: String,
    new_file_name: String,
    old_str: String,
    new_str: String,
    old_header: String,
    new_header: String,
    opts_json: Option<String>,
    header_mode: Option<u32>,
) -> Result<String> {
    let opts = parse_patch_opts(opts_json)?;
    Ok(patch_engine::create_two_files_patch(
        &old_file_name,
        &new_file_name,
        &old_str,
        &new_str,
        &old_header,
        &new_header,
        &opts,
        parse_header_mode(header_mode),
    ))
}

#[napi]
pub fn parse_patch_native(uni_diff: String) -> Vec<JsStructuredPatch> {
    patch_engine::parse_patch(&uni_diff)
        .into_iter()
        .map(Into::into)
        .collect()
}

#[napi]
pub fn apply_patch_native(
    source: String,
    patch: JsStructuredPatch,
    opts_json: Option<String>,
) -> Result<Option<String>> {
    let opts = parse_apply_opts(opts_json)?;
    let core_patch: StructuredPatch = patch.into();
    Ok(patch_engine::apply_patch(&source, &core_patch, &opts))
}

#[napi]
pub fn apply_patch_str_native(
    source: String,
    uni_diff: String,
    opts_json: Option<String>,
) -> Result<Option<String>> {
    let opts = parse_apply_opts(opts_json)?;
    let parsed = patch_engine::parse_patch(&uni_diff);
    if parsed.is_empty() {
        return Ok(Some(source));
    }
    if parsed.len() > 1 {
        return Err(Error::new(
            Status::InvalidArg,
            "applyPatch only works with a single input.",
        ));
    }
    Ok(patch_engine::apply_patch(&source, &parsed[0], &opts))
}

#[napi]
pub fn reverse_patch_native(patch: JsStructuredPatch) -> JsStructuredPatch {
    let core_patch: StructuredPatch = patch.into();
    patch_engine::reverse_patch(&core_patch).into()
}
