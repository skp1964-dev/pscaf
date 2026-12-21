//! Ownership manifest (`.pscaf/manifest.jsonc`): model, JSONC loader and
//! renderer.
//!
//! The manifest records which files a stack template created, their kind
//! (managed, seeded, generated, user-owned), the digest of the content the
//! host last wrote, and the file mode. `update` uses it to tell an
//! unchanged managed file from one the user edited.

pub mod jsonc;
pub mod ownership;

pub use ownership::{
    sha256, Error, FileKind, ManagedFile, OwnershipManifest, Result, TemplateRef, MANIFEST_PATH,
};
