//! `pscaf plugin`: validate stack plugin manifests.
//!
//! The plugin host (bundled discovery, lockfile, external plugins) lands in
//! later Phase 3 increments; this command exercises the manifest contract.

use std::path::{Path, PathBuf};

use pscaf_core::{write, ApplyOptions, ApplyStatus, Plan, PlanOp};
use pscaf_manifest::{
    check_paths, validate_manifest, HostInfo, LockEntry, PluginLockfile, PluginManifest,
    LOCKFILE_PATH,
};
use pscaf_plugin::{
    discover, discover_unlocked, DiscoverySource, HostContext, PluginSet, Severity,
};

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

fn display_path(root: &Path, path: &Path) -> String {
    match path.strip_prefix(root) {
        Ok(rel) => rel.to_string_lossy().into_owned(),
        Err(_) => path.display().to_string(),
    }
}

/// Run `pscaf plugin lock` and return the exit code.
pub fn run_lock(path: Option<&str>) -> i32 {
    let ctx = host_context(path);
    let set = discover_unlocked(&ctx);
    print_diagnostics(&set);
    if has_errors(&set) {
        eprintln!("pscaf plugin lock: refusing to lock while plugin errors remain");
        return 1;
    }
    let Some(project_root) = ctx.project_root.clone() else {
        eprintln!("pscaf plugin lock: no project directory");
        return 1;
    };
    // The lockfile pins external plugins; bundled ones ship with the binary.
    let mut entries: Vec<LockEntry> = set
        .plugins
        .iter()
        .filter(|plugin| plugin.source != DiscoverySource::Bundled)
        .map(|plugin| LockEntry {
            id: plugin.id().to_string(),
            version: plugin.version().to_string(),
            source: pscaf_plugin::lock_source(plugin.source),
            source_path: Some(display_path(&project_root, &plugin.root)),
            digest: pscaf_plugin::manifest_digest(&plugin.root).unwrap_or_default(),
        })
        .collect();
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    let lockfile = PluginLockfile {
        schema_version: PluginLockfile::SCHEMA,
        entries,
    };
    let plan = Plan::new(vec![PlanOp::UpdateMetadata {
        path: PathBuf::from(LOCKFILE_PATH),
        content: lockfile.render(),
    }]);
    match plan.apply(&project_root, &ApplyOptions::default()) {
        Ok(report) => match report.status {
            ApplyStatus::Applied => {
                println!("Wrote {LOCKFILE_PATH} ({} entries)", lockfile.entries.len());
                0
            }
            _ => {
                eprintln!("pscaf plugin lock: {}", report.error.unwrap_or_default());
                1
            }
        },
        Err(error) => {
            eprintln!("pscaf plugin lock: {error}");
            1
        }
    }
}

/// Run `pscaf plugin scaffold <name>` and return the exit code.
pub fn run_scaffold(name: &str, path: Option<&str>, stack_name: Option<&str>) -> i32 {
    let parent = path
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let target = parent.join(name);
    if target.exists() {
        eprintln!("Directory {} already exists — aborting", target.display());
        return 1;
    }
    let stack = stack_name.unwrap_or(name);
    let id = format!("dev.example.{name}");
    let result = (|| -> pscaf_core::Result<()> {
        std::fs::create_dir_all(target.join(format!("templates/{stack}")))?;
        std::fs::create_dir_all(target.join("manuals"))?;
        write(
            target.as_path(),
            "plugin.jsonc",
            &format!(
                r##"// Stack plugin scaffolded by pscaf.
{{
  "schemaVersion": 1,
  "apiVersion": "1.0",
  "id": "{id}",
  "name": "{name}",
  "version": "0.1.0",
  "description": "A pscaf stack plugin",
  "host": {{ "version": ">=2.0.0, <3.0.0" }},
  "provides": [
    {{ "capability": "init", "version": "1.0" }},
    {{ "capability": "detect", "version": "1.0" }},
    {{ "capability": "doctor", "version": "1.0" }}
  ],
  "requires": {{ "plugins": [], "tools": [] }},
  "stacks": [
    {{
      "name": "{stack}",
      "summary": "mise + {stack}",
      "marker": "mise.toml",
      "detect": [{{ "file": "mise.toml", "priority": 10 }}],
      "templates": "templates/{stack}",
      "manual": "manuals/{stack}.md"
    }}
  ],
  "contributions": {{
    "files": [],
    "tasks": [],
    "workflows": [],
    "packaging": [],
    "agentTools": []
  }},
  "metadata": {{ "license": "MIT", "maintainers": [] }}
}}
"##
            ),
            None,
        )?;
        write(
            target.as_path(),
            &format!("manuals/{stack}.md"),
            &format!(
                r##"PSCAF-INIT-{upper}(1)  User Commands  PSCAF-INIT-{upper}(1)

NAME
    pscaf init {stack} - mise + {stack}

DESCRIPTION
    Stack plugin scaffolded by pscaf. Keep this manual at most 80 columns.
"##,
                upper = stack.to_uppercase()
            ),
            None,
        )?;
        write(target.as_path(), "templates/.gitkeep", "", None)?;
        write(
            target.as_path(),
            "README.md",
            &format!(
                r##"# {name}

A pscaf stack plugin providing the {stack} stack.

## Layout

- plugin.jsonc - manifest (id, capabilities, stacks, contributions)
- templates/{stack}/ - files rendered into generated projects
- manuals/{stack}.md - embedded manual, at most 80 columns

## Validate

    pscafng plugin check .

## Use it in a project

Copy this directory to <project>/.pscaf/plugins/{name}, then:

    pscafng plugin list
    pscafng plugin lock
"##
            ),
            None,
        )
    })();
    match result {
        Ok(()) => {
            println!("✅ Plugin scaffolded at {}", target.display());
            println!("   Validate: pscafng plugin check {}", target.display());
            0
        }
        Err(error) => {
            eprintln!("pscaf plugin scaffold: {error}");
            1
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaffolded_plugin_passes_conformance() {
        let temp = pscaf_plugin_testkit::TempDir::new("pscaf-scaffold-conformance").unwrap();
        let parent = temp.path().display().to_string();
        assert_eq!(run_scaffold("hello", Some(&parent), Some("uv")), 0);

        let root = temp.path().join("hello");
        let text = std::fs::read_to_string(root.join("plugin.jsonc")).unwrap();
        let manifest = pscaf_plugin_testkit::assert_manifest_valid(&text);
        assert_eq!(manifest.stacks[0].name, "uv");
        check_paths(&manifest, &root).expect("declared paths exist inside the plugin");

        // A second scaffold into the same place aborts.
        assert_eq!(run_scaffold("hello", Some(&parent), Some("uv")), 1);
    }
}
