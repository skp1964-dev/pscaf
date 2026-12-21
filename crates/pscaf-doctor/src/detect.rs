//! Stack detection and context construction.

use std::path::Path;

use pscaf_core::{Registry, Stack};

use crate::context::{extract_metadata, DoctorContext};

/// Result of looking for the project's stack.
pub struct DetectResult {
    pub stack: Option<&'static Stack>,
    pub source: String,
    pub candidates: Vec<String>,
}

/// Detect the stack from `--stack`, `[_.pscaf]` metadata, or files.
pub fn detect_stack(registry: &Registry, root: &Path, requested: Option<&str>) -> DetectResult {
    if let Some(name) = requested {
        return DetectResult {
            stack: registry.get(name),
            source: "option".to_string(),
            candidates: Vec::new(),
        };
    }
    let mise = root.join("mise.toml");
    let text = if mise.is_file() {
        std::fs::read_to_string(&mise).ok()
    } else {
        None
    };
    let (meta, _, _) = extract_metadata(text.as_deref());
    if let Some(toml::Value::String(stack)) = meta.get("stack") {
        if let Some(found) = registry.get(stack) {
            return DetectResult {
                stack: Some(found),
                source: "metadata".to_string(),
                candidates: Vec::new(),
            };
        }
    }
    let mut candidates = Vec::new();
    for stack in registry.sorted() {
        if stack.detect.map(|detect| detect(root)).unwrap_or(false) {
            candidates.push(stack.name.to_string());
        }
    }
    if candidates.len() == 1 {
        DetectResult {
            stack: registry.get(&candidates[0]),
            source: "detected".to_string(),
            candidates,
        }
    } else {
        DetectResult {
            stack: None,
            source: "none".to_string(),
            candidates,
        }
    }
}

/// Gather the context the checks operate on.
pub fn build_context(
    root: &Path,
    stack_name: &str,
    source: &str,
    requested: bool,
) -> DoctorContext {
    let mise = root.join("mise.toml");
    let mut text = None;
    let mut toml_data = None;
    let mut toml_error = None;
    if mise.is_file() {
        match std::fs::read_to_string(&mise) {
            Ok(content) => text = Some(content),
            Err(error) => toml_error = Some(error.to_string()),
        }
    }
    let (meta, options) = if let Some(content) = text.as_deref() {
        let (meta, options, parse_error) = extract_metadata(Some(content));
        toml_error = parse_error;
        if toml_error.is_none() {
            toml_data = content.parse::<toml::Table>().ok();
        }
        (meta, options)
    } else {
        (toml::Table::new(), toml::Table::new())
    };
    DoctorContext {
        root: root.to_path_buf(),
        stack_name: stack_name.to_string(),
        source: source.to_string(),
        metadata: meta,
        options,
        toml: toml_data,
        toml_error,
        mise_text: text,
        requested,
    }
}
