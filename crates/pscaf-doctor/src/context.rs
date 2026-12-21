//! Doctor context, issues, and tolerant metadata parsing.

use std::fmt;
use std::path::PathBuf;

/// Command-line arguments accepted by `pscaf doctor`.
#[derive(Clone, Debug, Default)]
pub struct DoctorArgs {
    pub path: String,
    pub stack: Option<String>,
    pub fix: bool,
    pub yes: bool,
}

/// Severity of a diagnostic issue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "ERROR",
            Severity::Warning => "WARN",
        }
    }
}

type Fixer = Box<dyn Fn() -> bool>;

/// One diagnostic finding, optionally carrying a safe repair.
pub struct Issue {
    pub code: String,
    pub message: String,
    pub severity: Severity,
    pub path: Option<String>,
    pub fixable: bool,
    pub fixer: Option<Fixer>,
}

impl fmt::Debug for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Issue")
            .field("code", &self.code)
            .field("message", &self.message)
            .field("severity", &self.severity)
            .field("path", &self.path)
            .field("fixable", &self.fixable)
            .finish()
    }
}

impl Issue {
    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(Severity::Error, code, message)
    }

    pub fn warning(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(Severity::Warning, code, message)
    }

    fn new(severity: Severity, code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            severity,
            path: None,
            fixable: false,
            fixer: None,
        }
    }

    pub fn at(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    pub fn repaired_by(mut self, fixer: impl Fn() -> bool + 'static) -> Self {
        self.fixable = true;
        self.fixer = Some(Box::new(fixer));
        self
    }

    /// Run the repair, if any; a failing repair counts as not fixed.
    pub fn fix(&self) -> bool {
        if !self.fixable {
            return false;
        }
        match &self.fixer {
            Some(fixer) => fixer(),
            None => false,
        }
    }
}

/// Everything the doctor knows about the project under inspection.
#[derive(Clone, Debug)]
pub struct DoctorContext {
    pub root: PathBuf,
    pub stack_name: String,
    pub source: String,
    pub metadata: toml::Table,
    pub options: toml::Table,
    pub toml: Option<toml::Table>,
    pub toml_error: Option<String>,
    pub mise_text: Option<String>,
    pub requested: bool,
}

impl DoctorContext {
    /// Project name from metadata, falling back to the directory name.
    pub fn name(&self) -> String {
        match self.metadata.get("name") {
            Some(toml::Value::String(name)) if !name.is_empty() => name.clone(),
            _ => self
                .root
                .file_name()
                .map(|part| part.to_string_lossy().into_owned())
                .unwrap_or_default(),
        }
    }

    /// A metadata option as text.
    pub fn option_str(&self, key: &str) -> Option<&str> {
        self.options.get(key).and_then(toml::Value::as_str)
    }

    /// A metadata option as a truthy value (Python truthiness).
    pub fn option_truthy(&self, key: &str) -> bool {
        self.options.get(key).map(truthy).unwrap_or(false)
    }
}

/// Collapse a multi-line parser diagnostic to one line, like the
/// reference implementation's single-line messages.
pub fn first_line(text: &str) -> String {
    text.lines()
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_string()
}

/// Python truthiness for TOML values.
pub fn truthy(value: &toml::Value) -> bool {
    match value {
        toml::Value::Boolean(flag) => *flag,
        toml::Value::Integer(number) => *number != 0,
        toml::Value::Float(number) => *number != 0.0,
        toml::Value::String(text) => !text.is_empty(),
        toml::Value::Array(items) => !items.is_empty(),
        toml::Value::Table(table) => !table.is_empty(),
        _ => true,
    }
}

/// Parse one scalar from a metadata line (regex fallback).
pub fn parse_scalar(raw: &str) -> toml::Value {
    let raw = raw.trim();
    if raw == "true" || raw == "false" {
        return toml::Value::Boolean(raw == "true");
    }
    if raw.len() >= 2
        && ((raw.starts_with('"') && raw.ends_with('"'))
            || (raw.starts_with('\'') && raw.ends_with('\'')))
    {
        if raw.starts_with('"') {
            if let Ok(toml::Value::String(text)) = raw.parse::<toml::Value>() {
                return toml::Value::String(text);
            }
            return toml::Value::String(raw.trim_matches('"').to_string());
        }
        return toml::Value::String(raw[1..raw.len() - 1].to_string());
    }
    if raw.starts_with('[') && raw.ends_with(']') {
        let inner = raw[1..raw.len() - 1].trim();
        if inner.is_empty() {
            return toml::Value::Array(Vec::new());
        }
        return toml::Value::Array(inner.split(',').map(parse_scalar).collect());
    }
    if let Ok(number) = raw.parse::<i64>() {
        return toml::Value::Integer(number);
    }
    if let Ok(number) = raw.parse::<f64>() {
        return toml::Value::Float(number);
    }
    toml::Value::String(raw.to_string())
}

/// Return (metadata, options, parse_error) from mise.toml text.
///
/// Falls back to line scanning when the file is not valid TOML, so a
/// project with a damaged config can still be detected. Legacy
/// `[_.prj]` metadata is accepted when no `[_.pscaf]` metadata exists.
pub fn extract_metadata(text: Option<&str>) -> (toml::Table, toml::Table, Option<String>) {
    let Some(text) = text else {
        return (toml::Table::new(), toml::Table::new(), None);
    };
    let data: toml::Table = match text.parse() {
        Ok(data) => data,
        Err(error) => {
            return (
                extract_metadata_regex(text),
                toml::Table::new(),
                Some(first_line(&error.to_string())),
            )
        }
    };
    let Some(under) = data.get("_").and_then(toml::Value::as_table) else {
        return (toml::Table::new(), toml::Table::new(), None);
    };
    let mut meta = under.get("pscaf").filter(|value| {
        value
            .as_table()
            .and_then(|table| table.get("stack"))
            .map(truthy)
            .unwrap_or(false)
    });
    if meta.is_none() {
        if let Some(legacy) = under.get("prj") {
            if legacy.is_table() {
                meta = Some(legacy);
            }
        }
    }
    let Some(meta) = meta.and_then(toml::Value::as_table) else {
        return (toml::Table::new(), toml::Table::new(), None);
    };
    let options = meta
        .get("options")
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();
    let clean = meta
        .iter()
        .filter(|(key, _)| key.as_str() != "options")
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    (clean, options, None)
}

fn extract_metadata_regex(text: &str) -> toml::Table {
    let mut meta = toml::Table::new();
    let mut section: Option<String> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = Some(line[1..line.len() - 1].trim().to_string());
            continue;
        }
        let current = section.as_deref().unwrap_or("");
        if !matches!(
            current,
            "_.pscaf" | "_.pscaf.options" | "_.prj" | "_.prj.options"
        ) || !line.contains('=')
        {
            continue;
        }
        let (key, value) = line.split_once('=').expect("contains =");
        let key = key.trim().trim_matches('"').to_string();
        if current == "_.pscaf" || current == "_.prj" {
            meta.insert(key, parse_scalar(value));
        }
    }
    meta
}
