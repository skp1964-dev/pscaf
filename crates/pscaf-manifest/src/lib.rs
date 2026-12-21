//! Ownership manifest (`.pscaf/manifest.jsonc`): model, JSONC loader and
//! renderer.
//!
//! The manifest records which files a stack template created, their kind
//! (managed, seeded, generated, user-owned), the digest of the content the
//! host last wrote, and the file mode. `update` uses it to tell an
//! unchanged managed file from one the user edited.

pub mod jsonc;
pub mod lockfile;
pub mod ownership;
pub mod plugin;

pub use lockfile::{LockEntry, LockfileError, PluginLockfile, PluginSource, LOCKFILE_PATH};
pub use ownership::{
    sha256, Error, FileKind, ManagedFile, OwnershipManifest, Result, TemplateRef, MANIFEST_PATH,
};
pub use plugin::{
    check_paths, validate_manifest, HookSpec, HostInfo, PluginError, PluginManifest,
    KNOWN_CAPABILITIES, MANIFEST_SCHEMA,
};
