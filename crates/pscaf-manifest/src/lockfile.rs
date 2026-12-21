//! Plugin lockfile (`.pscaf/plugins.lock.jsonc`), schema v1.
//!
//! Pins the id, version, source and manifest digest of every resolved
//! external plugin so a plugin cannot change under the project unnoticed.

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Project-relative location of the lockfile.
pub const LOCKFILE_PATH: &str = ".pscaf/plugins.lock.jsonc";

/// Where a locked plugin came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginSource {
    Bundled,
    LocalDir,
    ProjectLocal,
}

/// One locked plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockEntry {
    pub id: String,
    pub version: String,
    pub source: PluginSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    /// `sha256:<hex>` of the manifest file.
    pub digest: String,
}

/// The lockfile document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PluginLockfile {
    pub schema_version: u32,
    #[serde(default)]
    pub entries: Vec<LockEntry>,
}

/// A lockfile failure.
#[derive(Debug)]
pub struct LockfileError(String);

impl LockfileError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for LockfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LockfileError {}

impl From<std::io::Error> for LockfileError {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<serde_json::Error> for LockfileError {
    fn from(error: serde_json::Error) -> Self {
        Self(error.to_string())
    }
}

impl PluginLockfile {
    /// The current schema version.
    pub const SCHEMA: u32 = 1;

    /// An empty lockfile.
    pub fn new() -> Self {
        Self {
            schema_version: Self::SCHEMA,
            entries: Vec::new(),
        }
    }

    /// Load a lockfile, or `None` when it does not exist.
    pub fn load(path: &Path) -> Result<Option<Self>, LockfileError> {
        if !path.is_file() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(path)?;
        let stripped = crate::jsonc::strip(&text);
        let lockfile: PluginLockfile = serde_json::from_str(&stripped)?;
        if lockfile.schema_version != Self::SCHEMA {
            return Err(LockfileError::new(format!(
                "unsupported lockfile schemaVersion {} (expected {})",
                lockfile.schema_version,
                Self::SCHEMA
            )));
        }
        Ok(Some(lockfile))
    }

    /// Render as pretty JSON with a trailing newline.
    pub fn render(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("lockfile serializes");
        text.push('\n');
        text
    }

    /// The entry for a plugin id.
    pub fn get(&self, id: &str) -> Option<&LockEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }
}

impl Default for PluginLockfile {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let lockfile = PluginLockfile {
            schema_version: 1,
            entries: vec![LockEntry {
                id: "dev.pscaf.demo".to_string(),
                version: "1.0.0".to_string(),
                source: PluginSource::ProjectLocal,
                source_path: Some(".pscaf/plugins/demo".to_string()),
                digest: "sha256:abc".to_string(),
            }],
        };
        let parsed: PluginLockfile =
            serde_json::from_str(&crate::jsonc::strip(&lockfile.render())).unwrap();
        assert_eq!(parsed, lockfile);
        assert_eq!(parsed.get("dev.pscaf.demo").unwrap().version, "1.0.0");
    }

    #[test]
    fn rejects_unknown_schema() {
        let text = "{\"schemaVersion\": 2, \"entries\": []}\n";
        let path = std::env::temp_dir().join(format!(
            "pscaf-lock-{}.jsonc",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, text).unwrap();
        assert!(PluginLockfile::load(&path).is_err());
        let _ = std::fs::remove_file(&path);
    }
}
