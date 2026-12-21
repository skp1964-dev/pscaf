//! Plugin manifest v1: strict model, JSONC loader and validation.
//!
//! Field names follow the illustrative manifest in `PLAN.md` §5.2
//! (camelCase JSON). Unknown top-level fields are rejected; unknown
//! capability names are preserved with a warning for forward
//! compatibility.

use std::fmt;
use std::path::{Path, PathBuf};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};

/// The only manifest schema this host understands.
pub const MANIFEST_SCHEMA: u32 = 1;

/// The manifest API major version supported by this host.
pub const HOST_API_MAJOR: u64 = 1;

/// Capabilities this host knows how to activate.
pub const KNOWN_CAPABILITIES: &[&str] = &[
    "init",
    "detect",
    "doctor",
    "version-sync",
    "update",
    "lifecycle",
    "package.deb",
    "package.appimage",
    "package.flatpak",
    "agent-tools",
];

/// A manifest validation failure.
#[derive(Debug)]
pub struct PluginError(String);

impl PluginError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PluginError {}

impl From<std::io::Error> for PluginError {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<serde_json::Error> for PluginError {
    fn from(error: serde_json::Error) -> Self {
        Self(error.to_string())
    }
}

/// The running host, for compatibility checks.
#[derive(Clone, Debug)]
pub struct HostInfo {
    pub version: Version,
    pub api_major: u64,
}

impl HostInfo {
    /// The current host version and supported API major.
    pub fn current() -> Self {
        Self {
            version: Version::parse(env!("CARGO_PKG_VERSION"))
                .expect("workspace version is semver"),
            api_major: HOST_API_MAJOR,
        }
    }
}

/// One capability a plugin provides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CapabilityDecl {
    pub capability: String,
    pub version: String,
}

/// A dependency on another plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginDep {
    pub id: String,
    pub version: String,
}

/// Where a required tool comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolSource {
    Mise,
    Path,
}

/// A tool the plugin needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolReq {
    pub name: String,
    pub version: String,
    pub source: ToolSource,
}

/// Plugin and tool requirements.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requirements {
    #[serde(default)]
    pub plugins: Vec<PluginDep>,
    #[serde(default)]
    pub tools: Vec<ToolReq>,
}

/// One detection rule for a stack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DetectRule {
    pub file: String,
    #[serde(default)]
    pub priority: u16,
}

/// A stack a plugin provides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StackDecl {
    pub name: String,
    pub summary: String,
    pub marker: String,
    #[serde(default)]
    pub options_schema: Option<String>,
    #[serde(default)]
    pub detect: Vec<DetectRule>,
    pub templates: String,
    #[serde(default)]
    pub manual: Option<String>,
}

/// Extra files a plugin contributes to generated projects.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Contributions {
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub tasks: Vec<String>,
    #[serde(default)]
    pub workflows: Vec<String>,
    #[serde(default)]
    pub packaging: Vec<String>,
    #[serde(default)]
    pub agent_tools: Vec<String>,
}

/// How an executable hook is reached.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HookSpec {
    pub transport: String,
    pub command: String,
    pub protocol: String,
    pub timeout_ms: u64,
}

/// A data migration shipped by a plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationDecl {
    pub from: String,
    pub to: String,
    pub file: String,
}

/// Optional manifest metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginMetadata {
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub maintainers: Vec<String>,
}

/// The host version range a plugin supports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostReq {
    pub version: String,
}

/// A plugin manifest, schema v1.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginManifest {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub schema_version: u32,
    pub api_version: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub host: HostReq,
    #[serde(default)]
    pub provides: Vec<CapabilityDecl>,
    #[serde(default)]
    pub requires: Requirements,
    #[serde(default)]
    pub stacks: Vec<StackDecl>,
    #[serde(default)]
    pub contributions: Contributions,
    #[serde(default)]
    pub hooks: Option<HookSpec>,
    #[serde(default)]
    pub migrations: Vec<MigrationDecl>,
    #[serde(default)]
    pub metadata: PluginMetadata,
}

impl PluginManifest {
    /// Parse a manifest from JSONC text.
    pub fn parse(text: &str) -> Result<Self, PluginError> {
        let stripped = crate::jsonc::strip(text);
        Ok(serde_json::from_str(&stripped)?)
    }

    /// Load a manifest from a JSONC file.
    pub fn load(path: &Path) -> Result<Self, PluginError> {
        Self::parse(&std::fs::read_to_string(path)?)
    }
}

fn is_reverse_dns(id: &str) -> bool {
    let labels: Vec<&str> = id.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty()
                && label
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
}

/// Capability versions are SemVer; `MAJOR.MINOR` is accepted for
/// compatibility with the illustrative manifest in `PLAN.md` §5.2.
fn is_semverish(text: &str) -> bool {
    if Version::parse(text).is_ok() {
        return true;
    }
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 2 && parts.iter().all(|part| part.parse::<u64>().is_ok())
}

fn is_relative_normalized(path: &str) -> bool {
    let path = Path::new(path);
    if path.is_absolute() || path.as_os_str().is_empty() {
        return false;
    }
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::Normal(part) => normalized.push(part),
            std::path::Component::CurDir => {}
            _ => return false,
        }
    }
    normalized.as_os_str() == path.as_os_str()
}

/// Validate the manifest against a host.
///
/// Returns non-fatal warnings (for example an unknown capability name);
/// hard contract violations are errors.
pub fn validate_manifest(
    manifest: &PluginManifest,
    host: &HostInfo,
) -> Result<Vec<String>, PluginError> {
    let mut warnings = Vec::new();

    if manifest.schema_version != MANIFEST_SCHEMA {
        return Err(PluginError::new(format!(
            "unsupported schemaVersion {} (expected {MANIFEST_SCHEMA})",
            manifest.schema_version
        )));
    }
    if !is_reverse_dns(&manifest.id) {
        return Err(PluginError::new(format!(
            "id '{}' is not reverse-DNS (for example dev.pscaf.stack.cargo)",
            manifest.id
        )));
    }
    Version::parse(&manifest.version)
        .map_err(|_| PluginError::new(format!("version '{}' is not SemVer", manifest.version)))?;

    let api: Vec<&str> = manifest.api_version.split('.').collect();
    if api.len() != 2 || api.iter().any(|part| part.parse::<u64>().is_err()) {
        return Err(PluginError::new(format!(
            "apiVersion '{}' must be MAJOR.MINOR",
            manifest.api_version
        )));
    }
    let api_major: u64 = api[0].parse().expect("checked above");
    if api_major != host.api_major {
        return Err(PluginError::new(format!(
            "apiVersion {} is not supported by host api {}",
            manifest.api_version, host.api_major
        )));
    }

    let requirement = VersionReq::parse(&manifest.host.version).map_err(|_| {
        PluginError::new(format!(
            "host.version '{}' is not a semver range",
            manifest.host.version
        ))
    })?;
    if !requirement.matches(&host.version) {
        return Err(PluginError::new(format!(
            "host version {} does not satisfy '{}'",
            host.version, manifest.host.version
        )));
    }

    for capability in &manifest.provides {
        if capability.capability.trim().is_empty() {
            return Err(PluginError::new("capability name must not be empty"));
        }
        if !KNOWN_CAPABILITIES.contains(&capability.capability.as_str()) {
            warnings.push(format!(
                "unknown capability '{}' is preserved but not activated",
                capability.capability
            ));
        }
        if !is_semverish(&capability.version) {
            return Err(PluginError::new(format!(
                "capability '{}' version '{}' is not SemVer",
                capability.capability, capability.version
            )));
        }
    }

    let mut stack_names = std::collections::BTreeSet::new();
    for stack in &manifest.stacks {
        if stack.name.trim().is_empty() {
            return Err(PluginError::new("stack name must not be empty"));
        }
        if !stack_names.insert(stack.name.clone()) {
            return Err(PluginError::new(format!(
                "duplicate stack '{}' in manifest",
                stack.name
            )));
        }
        if stack.marker.trim().is_empty() {
            return Err(PluginError::new(format!(
                "stack '{}' has an empty marker",
                stack.name
            )));
        }
        let mut paths: Vec<(&str, &str)> = vec![("templates", stack.templates.as_str())];
        if let Some(schema) = &stack.options_schema {
            paths.push(("optionsSchema", schema.as_str()));
        }
        if let Some(manual) = &stack.manual {
            paths.push(("manual", manual.as_str()));
        }
        for (field, path) in paths {
            if !is_relative_normalized(path) {
                return Err(PluginError::new(format!(
                    "stack '{}' {field} path '{}' must be relative and normalized",
                    stack.name, path
                )));
            }
        }
    }

    for path in manifest
        .contributions
        .files
        .iter()
        .chain(&manifest.contributions.tasks)
        .chain(&manifest.contributions.workflows)
        .chain(&manifest.contributions.packaging)
        .chain(&manifest.contributions.agent_tools)
    {
        if !is_relative_normalized(path) {
            return Err(PluginError::new(format!(
                "contribution path '{path}' must be relative and normalized"
            )));
        }
    }

    for migration in &manifest.migrations {
        if !is_relative_normalized(&migration.file) {
            return Err(PluginError::new(format!(
                "migration path '{}' must be relative and normalized",
                migration.file
            )));
        }
    }

    if let Some(hooks) = &manifest.hooks {
        if hooks.transport != "stdio-jsonrpc" {
            return Err(PluginError::new(format!(
                "unsupported hook transport '{}' (expected stdio-jsonrpc)",
                hooks.transport
            )));
        }
        if hooks.command.trim().is_empty() {
            return Err(PluginError::new("hook command must not be empty"));
        }
        if hooks.timeout_ms == 0 {
            return Err(PluginError::new("hook timeoutMs must be positive"));
        }
    }

    Ok(warnings)
}

/// Check that concrete declared paths exist inside the plugin root.
pub fn check_paths(manifest: &PluginManifest, root: &Path) -> Result<(), PluginError> {
    let canonical_root = root
        .canonicalize()
        .map_err(|_| PluginError::new(format!("plugin root does not exist: {}", root.display())))?;
    let mut concrete: Vec<&str> = Vec::new();
    for stack in &manifest.stacks {
        concrete.push(stack.templates.as_str());
        if let Some(schema) = &stack.options_schema {
            concrete.push(schema.as_str());
        }
        if let Some(manual) = &stack.manual {
            concrete.push(manual.as_str());
        }
    }
    for migration in &manifest.migrations {
        concrete.push(migration.file.as_str());
    }
    for rel in concrete {
        let joined = canonical_root.join(rel);
        let canonical = joined
            .canonicalize()
            .map_err(|_| PluginError::new(format!("declared path does not exist: {rel}")))?;
        if !canonical.starts_with(&canonical_root) {
            return Err(PluginError::new(format!(
                "declared path escapes the plugin root: {rel}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"
// A small stack plugin.
{
  "schemaVersion": 1,
  "apiVersion": "1.0",
  "id": "dev.pscaf.stack.cargo",
  "name": "Cargo / Rust",
  "version": "2.0.0",
  "description": "Rust project scaffolding",
  "host": { "version": ">=2.0.0, <3.0.0" },
  "provides": [
    { "capability": "init", "version": "1.1" },
    { "capability": "future-capability", "version": "1.0" },
  ],
  "requires": {
    "tools": [{ "name": "cargo", "version": ">=1.75", "source": "mise" }],
  },
  "stacks": [
    {
      "name": "cargo",
      "summary": "mise + cargo",
      "marker": "Cargo.toml",
      "detect": [{ "file": "Cargo.toml", "priority": 100 }],
      "templates": "templates/cargo",
      "manual": "manuals/cargo.md",
    },
  ],
  "metadata": { "license": "MIT" },
}
"#;

    fn host() -> HostInfo {
        HostInfo {
            version: Version::parse("2.0.0").unwrap(),
            api_major: 1,
        }
    }

    fn load(text: &str) -> PluginManifest {
        serde_json::from_str(&crate::jsonc::strip(text)).unwrap()
    }

    #[test]
    fn valid_manifest_warns_about_unknown_capability() {
        let manifest = load(MANIFEST);
        let warnings = validate_manifest(&manifest, &host()).unwrap();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("future-capability"));
    }

    #[test]
    fn rejects_bad_schema_api_and_host() {
        let mut manifest = load(MANIFEST);
        manifest.schema_version = 2;
        assert!(validate_manifest(&manifest, &host()).is_err());

        let mut manifest = load(MANIFEST);
        manifest.api_version = "2.0".to_string();
        assert!(validate_manifest(&manifest, &host()).is_err());

        let mut manifest = load(MANIFEST);
        manifest.host.version = ">=3.0.0".to_string();
        assert!(validate_manifest(&manifest, &host()).is_err());
    }

    #[test]
    fn rejects_bad_ids_and_versions() {
        let mut manifest = load(MANIFEST);
        manifest.id = "Not.Reverse.DNS".to_string();
        assert!(validate_manifest(&manifest, &host()).is_err());

        let mut manifest = load(MANIFEST);
        manifest.version = "1.0".to_string();
        assert!(validate_manifest(&manifest, &host()).is_err());
    }

    #[test]
    fn rejects_path_traversal_and_duplicates() {
        let mut manifest = load(MANIFEST);
        manifest.stacks[0].templates = "../outside".to_string();
        assert!(validate_manifest(&manifest, &host()).is_err());

        let mut manifest = load(MANIFEST);
        manifest.stacks.push(manifest.stacks[0].clone());
        assert!(validate_manifest(&manifest, &host()).is_err());
    }

    #[test]
    fn rejects_unknown_top_level_fields() {
        let text = MANIFEST.replace(
            "\"name\": \"Cargo / Rust\",",
            "\"name\": \"Cargo\", \"bogus\": 1,",
        );
        let parsed: Result<PluginManifest, _> = serde_json::from_str(&crate::jsonc::strip(&text));
        assert!(parsed.is_err());
    }

    #[test]
    fn checks_declared_paths_inside_the_root() {
        let temp = std::env::temp_dir().join(format!(
            "pscaf-plugin-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(temp.join("templates/cargo")).unwrap();
        std::fs::create_dir_all(temp.join("manuals")).unwrap();
        std::fs::write(temp.join("manuals/cargo.md"), "# cargo\n").unwrap();
        let mut manifest = load(MANIFEST);
        check_paths(&manifest, &temp).unwrap();

        manifest.stacks[0].manual = Some("../escape.md".to_string());
        assert!(check_paths(&manifest, &temp).is_err());
        let _ = std::fs::remove_dir_all(&temp);
    }
}
