//! `pscaf plugin`: validate stack plugin manifests.
//!
//! The plugin host (bundled discovery, lockfile, external plugins) lands in
//! later Phase 3 increments; this command exercises the manifest contract.

use std::path::{Path, PathBuf};

use pscaf_manifest::{check_paths, validate_manifest, HostInfo, PluginManifest};
use pscaf_plugin::{discover, HostContext, PluginSet, Severity};

fn host_context(path: Option<&str>) -> HostContext {
    let project_root = match path {
        Some(path) => {
            let path = PathBuf::from(path);
            if path.is_absolute() {
                Some(path)
            } else {
                Some(match std::env::current_dir() {
                    Ok(cwd) => cwd.join(&path),
                    Err(_) => path,
                })
            }
        }
        None => std::env::current_dir().ok(),
    };
    HostContext::current(project_root)
}

fn print_diagnostics(set: &PluginSet) {
    for diagnostic in &set.diagnostics {
        let label = match diagnostic.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        eprintln!("{label}: [{}] {}", diagnostic.code, diagnostic.message);
    }
}

fn has_errors(set: &PluginSet) -> bool {
    set.diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
}

/// Run `pscaf plugin list` and return the exit code.
pub fn run_list(path: Option<&str>) -> i32 {
    let set = discover(&host_context(path));
    print_diagnostics(&set);
    if set.order.is_empty() {
        println!("No plugins found");
    } else {
        for id in &set.order {
            if let Some(plugin) = set.get(id) {
                println!(
                    "  {:<28} {:<10} {}",
                    plugin.id(),
                    plugin.version(),
                    plugin.source.label()
                );
            }
        }
    }
    if has_errors(&set) {
        1
    } else {
        0
    }
}

/// Run `pscaf plugin info <id>` and return the exit code.
pub fn run_info(id: &str, path: Option<&str>) -> i32 {
    let set = discover(&host_context(path));
    let Some(plugin) = set.get(id) else {
        eprintln!("pscaf plugin info: plugin '{id}' not found");
        return 1;
    };
    let manifest = &plugin.manifest;
    println!("id: {}", manifest.id);
    println!("name: {}", manifest.name);
    println!("version: {}", manifest.version);
    println!("apiVersion: {}", manifest.api_version);
    println!("host: {}", manifest.host.version);
    println!(
        "source: {} ({})",
        plugin.source.label(),
        plugin.root.display()
    );
    let capabilities: Vec<String> = manifest
        .provides
        .iter()
        .map(|capability| format!("{} {}", capability.capability, capability.version))
        .collect();
    if !capabilities.is_empty() {
        println!("capabilities: {}", capabilities.join(", "));
    }
    if !manifest.stacks.is_empty() {
        let names: Vec<&str> = manifest
            .stacks
            .iter()
            .map(|stack| stack.name.as_str())
            .collect();
        println!("stacks: {}", names.join(", "));
    }
    0
}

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
