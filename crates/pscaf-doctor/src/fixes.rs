//! Safe repair helpers used by the fixable issues.

use std::path::{Path, PathBuf};

use pscaf_core::{pscaf_metadata_block, TomlValue};

use crate::checks::{to_toml_value, Options};
use crate::context::DoctorContext;

fn chmod(path: &Path, mode: u32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
    }
    Ok(())
}

fn mode_of(path: &Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|meta| meta.permissions().mode())
            .unwrap_or(0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        0
    }
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Write a file only when it does not exist yet.
pub fn fix_write_missing(
    root: PathBuf,
    rel: String,
    content: String,
    mode: u32,
) -> impl Fn() -> bool {
    move || {
        let path = root.join(&rel);
        if path.exists() {
            return false;
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::write(&path, &content).is_err() {
            return false;
        }
        if mode & 0o111 != 0 {
            let _ = chmod(&path, mode);
        }
        true
    }
}

/// Add the executable bits a file needs.
pub fn fix_chmod(root: PathBuf, rel: String, mode: u32) -> impl Fn() -> bool {
    move || {
        let path = root.join(&rel);
        if !path.exists() {
            return false;
        }
        chmod(&path, mode_of(&path) | (mode & 0o111)).is_ok()
    }
}

/// Drop every `[_.pscaf*]` and `[_.prj*]` section from a TOML document.
pub fn remove_pscaf_sections(text: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') {
            if let Some(end) = trimmed.find(']') {
                let header = trimmed[1..end].trim();
                let rest = trimmed[end + 1..].trim_end_matches('\n');
                let rest = rest.trim_end();
                let valid = rest.is_empty() || rest.starts_with('#');
                if valid {
                    if header == "_.pscaf"
                        || header == "_.prj"
                        || header.starts_with("_.pscaf.")
                        || header.starts_with("_.prj.")
                    {
                        skip = true;
                        continue;
                    }
                    skip = false;
                }
            }
        }
        if !skip {
            out.push_str(line);
        }
    }
    out.trim_end().to_string() + "\n\n"
}

fn metadata_block_for(ctx: &DoctorContext, options: &Options) -> String {
    let created = ctx
        .metadata
        .get("created")
        .and_then(toml::Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .unwrap_or_else(today);
    let values: Vec<(String, TomlValue)> = options
        .iter()
        .map(|(key, value)| (key.clone(), to_toml_value(value)))
        .collect();
    pscaf_metadata_block(&ctx.stack_name, &created, &values)
}

/// Append the metadata block when the file has none.
pub fn fix_add_metadata(ctx: &DoctorContext, options: &Options) -> impl Fn() -> bool {
    let ctx = ctx.clone();
    let options = options.clone();
    move || {
        let path = ctx.root.join("mise.toml");
        if !path.exists() {
            return false;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            return false;
        };
        let Ok(data) = text.parse::<toml::Table>() else {
            return false;
        };
        let under = data.get("_").and_then(toml::Value::as_table);
        for key in ["pscaf", "prj"] {
            if let Some(meta) = under
                .and_then(|table| table.get(key))
                .and_then(toml::Value::as_table)
            {
                if meta
                    .get("stack")
                    .map(crate::context::truthy)
                    .unwrap_or(false)
                {
                    return false;
                }
            }
        }
        let block = metadata_block_for(&ctx, &options);
        std::fs::write(&path, format!("{}\n\n{}", text.trim_end(), block)).is_ok()
    }
}

/// Replace the metadata block with a fresh one for this stack.
pub fn fix_replace_metadata(ctx: &DoctorContext, options: &Options) -> impl Fn() -> bool {
    let ctx = ctx.clone();
    let options = options.clone();
    move || {
        let path = ctx.root.join("mise.toml");
        if !path.exists() {
            return false;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            return false;
        };
        if text.parse::<toml::Table>().is_err() {
            return false;
        }
        let cleaned = remove_pscaf_sections(&text);
        std::fs::write(&path, cleaned + &metadata_block_for(&ctx, &options)).is_ok()
    }
}

fn json_str(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| format!("\"{value}\""))
}

fn py_str(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        toml::Value::Integer(number) => number.to_string(),
        toml::Value::Float(number) => number.to_string(),
        toml::Value::Boolean(flag) => (if *flag { "True" } else { "False" }).to_string(),
        toml::Value::Array(items) => format!(
            "[{}]",
            items.iter().map(py_str).collect::<Vec<_>>().join(", ")
        ),
        toml::Value::Datetime(datetime) => datetime.to_string(),
        other => other.to_string(),
    }
}

fn toml_task_table(name: &str, value: &toml::Value) -> String {
    match value {
        toml::Value::String(run) => format!("[tasks.{name}]\nrun = {}", json_str(run)),
        toml::Value::Table(table) => {
            let mut lines = vec![format!("[tasks.{name}]")];
            if let Some(toml::Value::String(run)) = table.get("run") {
                lines.push(format!("run = {}", json_str(run)));
            }
            if let Some(toml::Value::String(description)) = table.get("description") {
                lines.push(format!("description = {}", json_str(description)));
            }
            if let Some(toml::Value::Array(depends)) = table.get("depends") {
                if !depends.is_empty() {
                    let rendered: Vec<String> = depends
                        .iter()
                        .map(|dep| json_str(dep.as_str().unwrap_or("")))
                        .collect();
                    lines.push(format!("depends = [{}]", rendered.join(", ")));
                }
            }
            lines.join("\n")
        }
        other => format!("[tasks.{name}]\nrun = {}", json_str(&py_str(other))),
    }
}

fn insert_tasks(text: &str, missing: &[(String, toml::Value)]) -> String {
    let blocks: Vec<String> = missing
        .iter()
        .map(|(name, value)| toml_task_table(name, value))
        .collect();
    let base = text.trim_end();
    let mut out = String::new();
    if !base.is_empty() {
        out.push_str(base);
        out.push_str("\n\n");
    }
    out.push_str(&blocks.join("\n\n"));
    out.push('\n');
    out
}

/// Add the missing mise task tables.
pub fn fix_add_tasks(
    ctx: &DoctorContext,
    expected: Vec<(String, toml::Value)>,
) -> impl Fn() -> bool {
    let ctx = ctx.clone();
    move || {
        let path = ctx.root.join("mise.toml");
        if !path.exists() {
            return false;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            return false;
        };
        let Ok(data) = text.parse::<toml::Table>() else {
            return false;
        };
        let current = data
            .get("tasks")
            .and_then(toml::Value::as_table)
            .cloned()
            .unwrap_or_default();
        let missing: Vec<(String, toml::Value)> = expected
            .iter()
            .filter(|(key, _)| !current.contains_key(key))
            .cloned()
            .collect();
        if missing.is_empty() {
            return false;
        }
        std::fs::write(&path, insert_tasks(&text, &missing)).is_ok()
    }
}
