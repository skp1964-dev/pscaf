//! `pscaf plugin`: validate stack plugin manifests.
//!
//! The plugin host (bundled discovery, lockfile, external plugins) lands in
//! later Phase 3 increments; this command exercises the manifest contract.

use std::path::{Path, PathBuf};

use pscaf_manifest::{check_paths, validate_manifest, HostInfo, PluginManifest};

/// Run `pscaf plugin check <path>` and return the exit code.
pub fn run_check(input: &str) -> i32 {
    let path = PathBuf::from(input);
    let manifest_path = if path.is_dir() {
        path.join("plugin.jsonc")
    } else {
        path
    };
    let manifest = match PluginManifest::load(&manifest_path) {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("pscaf plugin check: {error}");
            return 1;
        }
    };
    let host = HostInfo::current();
    match validate_manifest(&manifest, &host) {
        Ok(warnings) => {
            for warning in &warnings {
                println!("warning: {warning}");
            }
            let root = manifest_path.parent().unwrap_or_else(|| Path::new("."));
            if let Err(error) = check_paths(&manifest, root) {
                println!("❌ {} {}: {error}", manifest.id, manifest.version);
                return 1;
            }
            println!("✅ {} {} is valid", manifest.id, manifest.version);
            0
        }
        Err(error) => {
            println!("❌ {}: {error}", manifest.id);
            1
        }
    }
}
