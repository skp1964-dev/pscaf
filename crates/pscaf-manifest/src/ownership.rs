//! The ownership manifest model.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Project-relative location of the manifest.
pub const MANIFEST_PATH: &str = ".pscaf/manifest.jsonc";

/// A manifest or IO failure.
#[derive(Debug)]
pub struct Error(String);

impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self(error.to_string())
    }
}

/// Result type for the manifest crate.
pub type Result<T> = std::result::Result<T, Error>;

/// How a file is owned by the template.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FileKind {
    /// Re-rendered on update; user edits become conflicts.
    Managed,
    /// Written once; never overwritten afterwards.
    Seeded,
    /// Regenerated deterministically by the host.
    Generated,
    /// Recorded for awareness only; never written.
    UserOwned,
}

/// Which template produced the files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateRef {
    pub plugin_id: String,
    pub version: String,
    pub template_path: String,
}

/// One tracked file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedFile {
    pub kind: FileKind,
    pub sha256: String,
    /// Octal mode string, for example `"0644"`.
    pub mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// The `.pscaf/manifest.jsonc` document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnershipManifest {
    pub schema_version: u32,
    pub template: TemplateRef,
    pub files: BTreeMap<String, ManagedFile>,
}

impl OwnershipManifest {
    /// An empty v1 manifest for a template.
    pub fn new(template: TemplateRef) -> Self {
        Self {
            schema_version: 1,
            template,
            files: BTreeMap::new(),
        }
    }

    /// Load a manifest, or `None` when the file does not exist.
    pub fn load(path: &Path) -> Result<Option<Self>> {
        if !path.is_file() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(path)?;
        let stripped = crate::jsonc::strip(&text);
        Ok(Some(serde_json::from_str(&stripped)?))
    }

    /// Render as pretty JSON with a trailing newline.
    pub fn render(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("manifest serializes");
        text.push('\n');
        text
    }
}

/// Hex SHA-256 of file content, used for change detection.
pub fn sha256(content: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content);
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> OwnershipManifest {
        let mut manifest = OwnershipManifest::new(TemplateRef {
            plugin_id: "stack-uv".to_string(),
            version: "2.0.0".to_string(),
            template_path: "stacks/uv".to_string(),
        });
        manifest.files.insert(
            "mise.toml".to_string(),
            ManagedFile {
                kind: FileKind::Managed,
                sha256: sha256(b"hello"),
                mode: "0644".to_string(),
                source: None,
            },
        );
        manifest
    }

    #[test]
    fn round_trips_through_jsonc() {
        let manifest = sample();
        let text = manifest.render();
        let loaded: OwnershipManifest = serde_json::from_str(&crate::jsonc::strip(&text)).unwrap();
        assert_eq!(loaded, manifest);
    }

    #[test]
    fn digest_is_stable() {
        assert_eq!(
            sha256(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn missing_file_loads_as_none() {
        let path = std::env::temp_dir().join("pscaf-manifest-does-not-exist.jsonc");
        assert!(OwnershipManifest::load(&path).unwrap().is_none());
    }
}
