//! Expected-file rendering and generic checks.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pscaf_core::{pscaf_metadata_block, InitRequest, Project, TomlValue};

use crate::context::{truthy, DoctorContext, Issue};

/// Ordered option map: updating a key keeps its position, like a Python dict.
#[derive(Clone, Debug, Default)]
pub struct Options(pub Vec<(String, toml::Value)>);

impl Options {
    pub fn insert(&mut self, key: impl Into<String>, value: toml::Value) {
        let key = key.into();
        if let Some(entry) = self.0.iter_mut().find(|(existing, _)| *existing == key) {
            entry.1 = value;
        } else {
            self.0.push((key, value));
        }
    }

    pub fn get(&self, key: &str) -> Option<&toml::Value> {
        self.0
            .iter()
            .find(|(existing, _)| existing == key)
            .map(|(_, value)| value)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = &(String, toml::Value)> {
        self.0.iter()
    }

    pub fn to_map(&self) -> BTreeMap<String, toml::Value> {
        self.0.iter().cloned().collect()
    }
}

/// Convert a parsed TOML value to the metadata renderer's value type.
pub fn to_toml_value(value: &toml::Value) -> TomlValue {
    match value {
        toml::Value::String(text) => TomlValue::Str(text.clone()),
        toml::Value::Boolean(flag) => TomlValue::Bool(*flag),
        toml::Value::Integer(number) => TomlValue::Int(*number),
        toml::Value::Float(number) => TomlValue::Float(*number),
        toml::Value::Array(items) => TomlValue::List(items.iter().map(to_toml_value).collect()),
        other => TomlValue::Str(other.to_string()),
    }
}

fn string(value: &str) -> toml::Value {
    toml::Value::String(value.to_string())
}

fn default_options(stack: &str) -> Options {
    let mut options = Options::default();
    match stack {
        "uv" => options.insert("python", string("3.12")),
        "pixi" => {
            options.insert("python", string("3.12"));
            options.insert("channels", toml::Value::Array(vec![string("conda-forge")]));
        }
        "node" | "node-ts" => options.insert("node", string("22")),
        "react" => {
            options.insert("node", string("22"));
            options.insert("pm", string("npm"));
        }
        "react-native" => {
            options.insert("node", string("22"));
            options.insert("expo", toml::Value::Boolean(false));
        }
        "go" => options.insert("go", string("1.23")),
        "c" | "cpp" | "python-c-ext" => options.insert("cmake", string("3.28")),
        "rust-ffi" | "cargo" => options.insert("rust", string("latest")),
        _ => {}
    }
    options
}

fn tools_table(ctx: &DoctorContext) -> toml::Table {
    ctx.toml
        .as_ref()
        .and_then(|data| data.get("tools"))
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default()
}

fn tool_str(tools: &toml::Table, key: &str) -> Option<String> {
    tools
        .get(key)
        .and_then(toml::Value::as_str)
        .map(str::to_string)
}

fn match_line_value(text: &str, keyword: &str) -> Option<String> {
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(keyword) {
            let trimmed = rest.trim_start();
            if trimmed.len() == rest.len() {
                continue;
            }
            if let Some(value) = trimmed.split_whitespace().next() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn match_kbuild_module(text: &str) -> Option<String> {
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("obj-m") else {
            continue;
        };
        let rest = rest.trim_start();
        let rest = rest.strip_prefix(':').unwrap_or(rest);
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() && rest[name.len()..].starts_with(".o") {
            return Some(name);
        }
    }
    None
}

fn is_expo(root: &Path) -> bool {
    match std::fs::read_to_string(root.join("app.json")) {
        Ok(text) => match text.parse::<serde_json::Value>() {
            Ok(serde_json::Value::Object(map)) => map.contains_key("expo"),
            _ => false,
        },
        Err(_) => false,
    }
}

fn derived_options(ctx: &DoctorContext) -> Options {
    let mut derived = Options::default();
    let tools = tools_table(ctx);
    if matches!(ctx.stack_name.as_str(), "uv" | "pixi") {
        if let Some(python) = tool_str(&tools, "python") {
            derived.insert("python", string(&python));
        } else {
            let version_file = ctx.root.join(".python-version");
            if version_file.is_file() {
                if let Ok(text) = std::fs::read_to_string(&version_file) {
                    let value = text.trim();
                    if !value.is_empty() {
                        derived.insert("python", string(value));
                    }
                }
            }
        }
    }
    if ctx.stack_name == "pixi" {
        if let Ok(text) = std::fs::read_to_string(ctx.root.join("pixi.toml")) {
            if let Ok(data) = text.parse::<toml::Table>() {
                if let Some(toml::Value::Array(channels)) =
                    data.get("workspace").and_then(|w| w.get("channels"))
                {
                    derived.insert("channels", toml::Value::Array(channels.clone()));
                }
            }
        }
    }
    if matches!(
        ctx.stack_name.as_str(),
        "node" | "node-ts" | "react" | "react-native"
    ) {
        if let Some(node) = tool_str(&tools, "node") {
            derived.insert("node", string(&node));
        }
    }
    if ctx.stack_name == "react-native" {
        derived.insert(
            "expo",
            toml::Value::Boolean(ctx.root.join("app.json").is_file() && is_expo(&ctx.root)),
        );
    }
    if ctx.stack_name == "go" {
        if let Some(go) = tool_str(&tools, "go") {
            derived.insert("go", string(&go));
        }
        if let Ok(text) = std::fs::read_to_string(ctx.root.join("go.mod")) {
            if let Some(module) = match_line_value(&text, "module") {
                derived.insert("go_module", string(&module));
            }
            if !derived.contains_key("go") {
                if let Some(version) = match_line_value(&text, "go") {
                    derived.insert("go", string(&version));
                }
            }
        }
        derived.insert(
            "go_service",
            toml::Value::Boolean(
                ctx.root
                    .join("cmd")
                    .join(ctx.name())
                    .join("main.go")
                    .is_file(),
            ),
        );
    }
    if matches!(
        ctx.stack_name.as_str(),
        "linux-driver-c" | "linux-driver-rust"
    ) {
        if let Ok(text) = std::fs::read_to_string(ctx.root.join("Kbuild")) {
            if let Some(module) = match_kbuild_module(&text) {
                derived.insert("module_name", string(&module));
            }
        }
    }
    if matches!(ctx.stack_name.as_str(), "c" | "cpp" | "python-c-ext") {
        if let Some(cmake) = tool_str(&tools, "cmake") {
            derived.insert("cmake", string(&cmake));
        }
    }
    if matches!(
        ctx.stack_name.as_str(),
        "rust-ffi" | "cargo" | "linux-driver-rust"
    ) {
        if let Some(rust) = tool_str(&tools, "rust") {
            derived.insert("rust", string(&rust));
        }
    }
    derived
}

/// Recover the stack options from metadata and existing project files.
pub fn expected_options(ctx: &DoctorContext) -> Options {
    let mut options = default_options(&ctx.stack_name);
    for (key, value) in derived_options(ctx).iter() {
        options.insert(key.clone(), value.clone());
    }
    for (key, value) in &ctx.options {
        options.insert(key.clone(), value.clone());
    }
    if ctx.stack_name == "go" {
        if !options.contains_key("go_module") {
            options.insert("go_module", string(&format!("example.com/{}", ctx.name())));
        }
        if !options.contains_key("go_service") {
            options.insert("go_service", toml::Value::Boolean(false));
        }
    }
    if matches!(
        ctx.stack_name.as_str(),
        "linux-driver-c" | "linux-driver-rust"
    ) && !options.contains_key("module_name")
    {
        options.insert("module_name", string(&sanitize_module(&ctx.name())));
    }
    options
}

/// Replace everything that is not alphanumeric or an underscore.
pub fn sanitize_module(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> std::io::Result<Self> {
        let unique = format!(
            "pscaf-doctor-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        );
        let path = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn collect_files(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.is_file() {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn file_mode(path: &Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|meta| meta.permissions().mode() & 0o777)
            .unwrap_or(0o644)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        0o644
    }
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Render the stack's expected files into a temporary project.
///
/// Returns the files (content plus mode), the options used, and an error
/// message when rendering failed.
pub fn render_files(
    ctx: &DoctorContext,
) -> (BTreeMap<String, (String, u32)>, Options, Option<String>) {
    let registry = pscaf_templates::stacks::registry();
    let Some(stack) = registry.get(&ctx.stack_name) else {
        return (
            BTreeMap::new(),
            expected_options(ctx),
            Some(format!("unknown stack: {}", ctx.stack_name)),
        );
    };
    if stack.render.is_none() {
        return (
            BTreeMap::new(),
            expected_options(ctx),
            Some("stack has no template renderer".to_string()),
        );
    }
    let options = expected_options(ctx);
    let temp = match TempDir::new() {
        Ok(temp) => temp,
        Err(error) => return (BTreeMap::new(), options, Some(error.to_string())),
    };
    let mut project = Project::new(temp.path().to_path_buf(), &InitRequest::default());
    project.name = ctx.name();
    project.create_env = false;
    project.git = false;
    project.envrc = false;
    project.pkg = None;
    project.yes = true;
    project.apply_options(&options.to_map());

    if let Err(error) = stack.render(&project) {
        return (BTreeMap::new(), options, Some(error.to_string()));
    }

    let mut files = BTreeMap::new();
    match collect_files(temp.path()) {
        Ok(paths) => {
            for path in paths {
                let rel = path
                    .strip_prefix(temp.path())
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                match std::fs::read_to_string(&path) {
                    Ok(content) => {
                        files.insert(rel, (content, file_mode(&path)));
                    }
                    Err(error) => return (BTreeMap::new(), options, Some(error.to_string())),
                }
            }
        }
        Err(error) => return (BTreeMap::new(), options, Some(error.to_string())),
    }

    if let Some((content, mode)) = files.get("mise.toml").cloned() {
        let created = ctx
            .metadata
            .get("created")
            .and_then(toml::Value::as_str)
            .filter(|text| !text.is_empty())
            .map(str::to_string)
            .unwrap_or_else(today);
        let content = if content.contains("[_.pscaf]") {
            content
        } else {
            let values: Vec<(String, TomlValue)> = options
                .iter()
                .map(|(key, value)| (key.clone(), to_toml_value(value)))
                .collect();
            format!(
                "{}\n\n{}",
                content.trim_end(),
                pscaf_metadata_block(&ctx.stack_name, &created, &values)
            )
        };
        files.insert("mise.toml".to_string(), (content, mode));
    }

    (files, options, None)
}

/// Checks shared by every stack.
pub fn generic_diagnose(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = Vec::new();
    let (expected, options, render_error) = render_files(ctx);
    if let Some(error) = render_error {
        issues.push(Issue::warning(
            "render-failed",
            format!("could not render {} templates: {error}", ctx.stack_name),
        ));
    }

    let mise_path = ctx.root.join("mise.toml");
    if !mise_path.exists() {
        if let Some((content, mode)) = expected.get("mise.toml") {
            issues.push(
                Issue::error("mise-missing", "mise.toml is missing")
                    .at("mise.toml")
                    .repaired_by(crate::fixes::fix_write_missing(
                        ctx.root.clone(),
                        "mise.toml".to_string(),
                        content.clone(),
                        *mode,
                    )),
            );
        } else {
            issues.push(Issue::error("mise-missing", "mise.toml is missing").at("mise.toml"));
        }
    } else if let Some(error) = &ctx.toml_error {
        issues.push(
            Issue::error(
                "mise-invalid-toml",
                format!("mise.toml is not valid TOML: {error}"),
            )
            .at("mise.toml"),
        );
    } else {
        let meta_stack = ctx.metadata.get("stack").filter(|value| truthy(value));
        match meta_stack {
            None => issues.push(
                Issue::warning(
                    "metadata-missing",
                    "mise.toml has no [_.pscaf] project metadata",
                )
                .at("mise.toml")
                .repaired_by(crate::fixes::fix_add_metadata(ctx, &options)),
            ),
            Some(value) => {
                let meta_text = match value {
                    toml::Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                if meta_text != ctx.stack_name {
                    issues.push(
                        Issue::warning(
                            "metadata-mismatch",
                            format!(
                                "metadata stack '{meta_text}' does not match '{}'",
                                ctx.stack_name
                            ),
                        )
                        .at("mise.toml")
                        .repaired_by(crate::fixes::fix_replace_metadata(ctx, &options)),
                    );
                }
            }
        }
    }

    for (rel, (content, mode)) in &expected {
        if rel == "mise.toml" {
            continue;
        }
        let path = ctx.root.join(rel);
        if !path.exists() {
            issues.push(
                Issue::error("file-missing", format!("missing file: {rel}"))
                    .at(rel.clone())
                    .repaired_by(crate::fixes::fix_write_missing(
                        ctx.root.clone(),
                        rel.clone(),
                        content.clone(),
                        *mode,
                    )),
            );
        } else if path.is_file() && (mode & 0o111) != 0 && (file_mode(&path) & 0o111) == 0 {
            issues.push(
                Issue::warning("file-not-executable", format!("{rel} is not executable"))
                    .at(rel.clone())
                    .repaired_by(crate::fixes::fix_chmod(
                        ctx.root.clone(),
                        rel.clone(),
                        *mode,
                    )),
            );
        }
    }

    if mise_path.exists() && ctx.toml.is_some() {
        if let Some((expected_text, _)) = expected.get("mise.toml") {
            let expected_data = expected_text.parse::<toml::Table>().unwrap_or_default();
            let exp_tasks = expected_data
                .get("tasks")
                .and_then(toml::Value::as_table)
                .cloned()
                .unwrap_or_default();
            let cur_tasks = ctx
                .toml
                .as_ref()
                .and_then(|data| data.get("tasks"))
                .and_then(toml::Value::as_table)
                .cloned()
                .unwrap_or_default();
            let missing: Vec<(String, toml::Value)> = exp_tasks
                .iter()
                .filter(|(key, value)| {
                    !cur_tasks.contains_key(*key)
                        && matches!(value, toml::Value::String(_) | toml::Value::Table(_))
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            if !missing.is_empty() {
                let mut names: Vec<&str> = missing.iter().map(|(key, _)| key.as_str()).collect();
                names.sort_unstable();
                issues.push(
                    Issue::warning(
                        "tasks-missing",
                        format!("missing mise tasks: {}", names.join(", ")),
                    )
                    .at("mise.toml")
                    .repaired_by(crate::fixes::fix_add_tasks(ctx, missing)),
                );
            }
        }
    }

    issues
}

/// Inspect a TOML file, reporting parse and table errors.
pub fn check_toml(
    ctx: &DoctorContext,
    issues: &mut Vec<Issue>,
    rel: &str,
    table: Option<&str>,
) -> Option<toml::Table> {
    let path = ctx.root.join(rel);
    if !path.is_file() {
        return None;
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            issues.push(
                Issue::error("invalid-toml", format!("{rel} is not valid TOML: {error}")).at(rel),
            );
            return None;
        }
    };
    let data: toml::Table = match text.parse() {
        Ok(data) => data,
        Err(error) => {
            issues.push(
                Issue::error(
                    "invalid-toml",
                    format!(
                        "{rel} is not valid TOML: {}",
                        crate::context::first_line(&error.to_string())
                    ),
                )
                .at(rel),
            );
            return None;
        }
    };
    if let Some(table) = table {
        if !matches!(data.get(table), Some(toml::Value::Table(_))) {
            issues
                .push(Issue::error("missing-table", format!("{rel} is missing [{table}]")).at(rel));
        }
    }
    Some(data)
}

/// Inspect a JSON file, reporting parse and key errors.
pub fn check_json(
    ctx: &DoctorContext,
    issues: &mut Vec<Issue>,
    rel: &str,
    key: Option<&str>,
) -> Option<serde_json::Value> {
    let path = ctx.root.join(rel);
    if !path.is_file() {
        return None;
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            issues.push(
                Issue::error("invalid-json", format!("{rel} is not valid JSON: {error}")).at(rel),
            );
            return None;
        }
    };
    let data: serde_json::Value = match serde_json::from_str(&text) {
        Ok(data) => data,
        Err(error) => {
            issues.push(
                Issue::error("invalid-json", format!("{rel} is not valid JSON: {error}")).at(rel),
            );
            return None;
        }
    };
    if let Some(key) = key {
        match &data {
            serde_json::Value::Object(map) => {
                if !map
                    .get(key)
                    .map(serde_json::Value::is_object)
                    .unwrap_or(false)
                {
                    issues.push(
                        Issue::error("missing-key", format!("{rel} is missing \"{key}\"")).at(rel),
                    );
                }
            }
            _ => issues.push(
                Issue::error("missing-key", format!("{rel} must contain a JSON object")).at(rel),
            ),
        }
    }
    Some(data)
}

/// Require a substring in a file.
pub fn check_contains(
    ctx: &DoctorContext,
    issues: &mut Vec<Issue>,
    rel: &str,
    needle: &str,
    what: Option<&str>,
) {
    let path = ctx.root.join(rel);
    if !path.is_file() {
        return;
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    if !text.contains(needle) {
        let label = what
            .map(str::to_string)
            .unwrap_or_else(|| format!("missing '{needle}'"));
        issues.push(Issue::error("content-missing", format!("{rel}: {label}")).at(rel));
    }
}

/// Require a file to have non-whitespace content.
pub fn check_nonempty(ctx: &DoctorContext, issues: &mut Vec<Issue>, rel: &str) {
    let path = ctx.root.join(rel);
    if path.is_file() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if text.trim().is_empty() {
                issues.push(Issue::error("file-empty", format!("{rel} is empty")).at(rel));
            }
        }
    }
}
