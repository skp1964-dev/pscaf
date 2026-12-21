//! Plugin discovery and resolution for pscaf.
//!
//! Discovery order follows `DESIGN.md` §5.2: compiled-in bundled plugins
//! first (none yet), then `$PSCAF_PLUGIN_PATH`, then
//! `~/.config/pscaf/plugins`, then project-local `.pscaf/plugins`.
//! Duplicate ids are rejected: a project-local plugin cannot silently
//! shadow an earlier one.

pub mod hooks;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use pscaf_manifest::{
    check_paths, validate_manifest, HostInfo, PluginLockfile, PluginManifest, PluginSource,
    LOCKFILE_PATH,
};
use semver::{Version, VersionReq};

/// `sha256:<hex>` digest of a plugin's manifest file, for the lockfile.
pub fn manifest_digest(root: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(root.join("plugin.jsonc"))?;
    Ok(format!("sha256:{}", pscaf_manifest::sha256(&bytes)))
}

/// Map a discovery source to the lockfile source enum.
pub fn lock_source(source: DiscoverySource) -> PluginSource {
    match source {
        DiscoverySource::Bundled => PluginSource::Bundled,
        DiscoverySource::EnvPath | DiscoverySource::UserDir => PluginSource::LocalDir,
        DiscoverySource::ProjectLocal => PluginSource::ProjectLocal,
    }
}

/// Where a plugin was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscoverySource {
    Bundled,
    EnvPath,
    UserDir,
    ProjectLocal,
}

impl DiscoverySource {
    /// Human-readable label used in listings and diagnostics.
    pub fn label(self) -> &'static str {
        match self {
            DiscoverySource::Bundled => "bundled",
            DiscoverySource::EnvPath => "PSCAF_PLUGIN_PATH",
            DiscoverySource::UserDir => "user",
            DiscoverySource::ProjectLocal => "project",
        }
    }
}

/// Severity of a plugin diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A non-fatal (or recovery) plugin problem.
#[derive(Clone, Debug)]
pub struct PluginDiagnostic {
    pub plugin_id: Option<String>,
    pub severity: Severity,
    pub code: String,
    pub message: String,
}

/// What the host knows when discovering plugins.
#[derive(Clone, Debug)]
pub struct HostContext {
    pub host: HostInfo,
    pub project_root: Option<PathBuf>,
    /// Directories from `$PSCAF_PLUGIN_PATH`.
    pub env_paths: Vec<PathBuf>,
    /// `~/.config/pscaf/plugins`.
    pub user_dir: Option<PathBuf>,
    /// Compiled-in plugin manifests as (logical root, JSONC text).
    pub bundled: &'static [(&'static str, &'static str)],
}

impl HostContext {
    /// Build a context from the environment.
    pub fn current(project_root: Option<PathBuf>) -> Self {
        let env_paths = std::env::var_os("PSCAF_PLUGIN_PATH")
            .map(|value| std::env::split_paths(&value).collect())
            .unwrap_or_default();
        let user_dir =
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config/pscaf/plugins"));
        Self {
            host: HostInfo::current(),
            project_root,
            env_paths,
            user_dir,
            bundled: pscaf_templates::stacks::bundled_plugins(),
        }
    }
}

/// A plugin found on disk and validated.
#[derive(Clone, Debug)]
pub struct PluginCandidate {
    pub root: PathBuf,
    pub source: DiscoverySource,
    pub manifest: PluginManifest,
}

impl PluginCandidate {
    pub fn id(&self) -> &str {
        &self.manifest.id
    }

    pub fn version(&self) -> &str {
        &self.manifest.version
    }
}

/// The result of discovery: every accepted plugin, the diagnostics, and
/// the activation order (dependency-first).
#[derive(Clone, Debug, Default)]
pub struct PluginSet {
    pub plugins: Vec<PluginCandidate>,
    pub diagnostics: Vec<PluginDiagnostic>,
    pub order: Vec<String>,
}

impl PluginSet {
    pub fn get(&self, id: &str) -> Option<&PluginCandidate> {
        self.plugins.iter().find(|plugin| plugin.id() == id)
    }

    pub fn active(&self) -> impl Iterator<Item = &PluginCandidate> {
        self.order.iter().filter_map(|id| self.get(id))
    }
}

fn diagnostic(
    plugin_id: Option<&str>,
    severity: Severity,
    code: &str,
    message: impl Into<String>,
) -> PluginDiagnostic {
    PluginDiagnostic {
        plugin_id: plugin_id.map(str::to_string),
        severity,
        code: code.to_string(),
        message: message.into(),
    }
}

/// Discover and resolve plugins, verifying the lockfile when present.
pub fn discover(ctx: &HostContext) -> PluginSet {
    discover_with(ctx, true)
}

/// Discover and resolve plugins without lockfile verification, for
/// refreshing the lockfile itself.
pub fn discover_unlocked(ctx: &HostContext) -> PluginSet {
    discover_with(ctx, false)
}

fn discover_with(ctx: &HostContext, verify_lock: bool) -> PluginSet {
    let mut plugins: Vec<PluginCandidate> = Vec::new();
    let mut diagnostics: Vec<PluginDiagnostic> = Vec::new();

    // Compiled-in bundled plugins come first and cannot be shadowed.
    for (logical_root, text) in ctx.bundled {
        let manifest = match PluginManifest::parse(text) {
            Ok(manifest) => manifest,
            Err(error) => {
                diagnostics.push(diagnostic(
                    None,
                    Severity::Error,
                    "bundled-manifest-invalid",
                    format!("{logical_root}: {error}"),
                ));
                continue;
            }
        };
        let id = manifest.id.clone();
        match validate_manifest(&manifest, &ctx.host) {
            Err(error) => {
                diagnostics.push(diagnostic(
                    Some(&id),
                    Severity::Error,
                    "manifest-invalid",
                    error.to_string(),
                ));
                continue;
            }
            Ok(warnings) => {
                for warning in warnings {
                    diagnostics.push(diagnostic(
                        Some(&id),
                        Severity::Warning,
                        "capability-unknown",
                        warning,
                    ));
                }
            }
        }
        plugins.push(PluginCandidate {
            root: PathBuf::from(format!("<bundled>/{logical_root}")),
            source: DiscoverySource::Bundled,
            manifest,
        });
    }

    let mut sources: Vec<(DiscoverySource, PathBuf)> = Vec::new();
    for dir in &ctx.env_paths {
        sources.push((DiscoverySource::EnvPath, dir.clone()));
    }
    if let Some(dir) = &ctx.user_dir {
        sources.push((DiscoverySource::UserDir, dir.clone()));
    }
    if let Some(root) = &ctx.project_root {
        sources.push((DiscoverySource::ProjectLocal, root.join(".pscaf/plugins")));
    }

    for (source, dir) in sources {
        if !dir.is_dir() {
            continue;
        }
        let mut entries: Vec<PathBuf> = match std::fs::read_dir(&dir) {
            Ok(entries) => entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect(),
            Err(error) => {
                diagnostics.push(diagnostic(
                    None,
                    Severity::Error,
                    "plugin-dir-unreadable",
                    format!("{}: {error}", dir.display()),
                ));
                continue;
            }
        };
        entries.sort();
        for root in entries {
            let manifest_path = root.join("plugin.jsonc");
            if !manifest_path.is_file() {
                continue;
            }
            let manifest = match PluginManifest::load(&manifest_path) {
                Ok(manifest) => manifest,
                Err(error) => {
                    diagnostics.push(diagnostic(
                        None,
                        Severity::Error,
                        "manifest-invalid",
                        format!("{}: {error}", manifest_path.display()),
                    ));
                    continue;
                }
            };
            let id = manifest.id.clone();
            match validate_manifest(&manifest, &ctx.host) {
                Err(error) => {
                    diagnostics.push(diagnostic(
                        Some(&id),
                        Severity::Error,
                        "manifest-invalid",
                        error.to_string(),
                    ));
                    continue;
                }
                Ok(warnings) => {
                    for warning in warnings {
                        diagnostics.push(diagnostic(
                            Some(&id),
                            Severity::Warning,
                            "capability-unknown",
                            warning,
                        ));
                    }
                }
            }
            if let Err(error) = check_paths(&manifest, &root) {
                diagnostics.push(diagnostic(
                    Some(&id),
                    Severity::Error,
                    "path-invalid",
                    error.to_string(),
                ));
                continue;
            }
            if let Some(existing) = plugins.iter().find(|plugin| plugin.id() == id) {
                diagnostics.push(diagnostic(
                    Some(&id),
                    Severity::Error,
                    "duplicate-id",
                    format!(
                        "already provided by {} ({})",
                        existing.source.label(),
                        existing.root.display()
                    ),
                ));
                continue;
            }
            plugins.push(PluginCandidate {
                root,
                source,
                manifest,
            });
        }
    }

    // A lockfile pins each plugin's manifest digest.
    let lockfile = match ctx
        .project_root
        .as_ref()
        .map(|root| PluginLockfile::load(&root.join(LOCKFILE_PATH)))
        .filter(|_| verify_lock)
    {
        Some(Ok(lockfile)) => lockfile,
        Some(Err(error)) => {
            diagnostics.push(diagnostic(
                None,
                Severity::Error,
                "lockfile-invalid",
                error.to_string(),
            ));
            None
        }
        None => None,
    };
    if let Some(lockfile) = &lockfile {
        let mut mismatched: BTreeSet<String> = BTreeSet::new();
        for entry in &lockfile.entries {
            match plugins.iter().find(|plugin| plugin.id() == entry.id) {
                None => diagnostics.push(diagnostic(
                    Some(&entry.id),
                    Severity::Warning,
                    "lockfile-missing",
                    format!("locked plugin '{}' is not installed", entry.id),
                )),
                Some(plugin) => {
                    let digest = manifest_digest(&plugin.root).unwrap_or_default();
                    if digest != entry.digest {
                        diagnostics.push(diagnostic(
                            Some(plugin.id()),
                            Severity::Error,
                            "lockfile-mismatch",
                            format!(
                                "{} changed since the lockfile (locked {}, found {}); run 'pscaf plugin lock' after reviewing",
                                plugin.id(),
                                entry.digest,
                                digest
                            ),
                        ));
                        mismatched.insert(plugin.id().to_string());
                    }
                }
            }
        }
        plugins.retain(|plugin| !mismatched.contains(plugin.id()));
    }

    let order = resolve(&plugins, &mut diagnostics);
    PluginSet {
        plugins,
        diagnostics,
        order,
    }
}

/// Resolve dependencies and return the activation order.
///
/// Plugins with missing or unsatisfiable dependencies and plugins in a
/// dependency cycle are reported and left out of the order.
fn resolve(plugins: &[PluginCandidate], diagnostics: &mut Vec<PluginDiagnostic>) -> Vec<String> {
    let mut rejected: BTreeSet<String> = BTreeSet::new();

    for plugin in plugins {
        for dep in &plugin.manifest.requires.plugins {
            match plugins.iter().find(|candidate| candidate.id() == dep.id) {
                None => {
                    diagnostics.push(diagnostic(
                        Some(plugin.id()),
                        Severity::Error,
                        "missing-dependency",
                        format!("{} requires {} which is not installed", plugin.id(), dep.id),
                    ));
                    rejected.insert(plugin.id().to_string());
                }
                Some(found) => {
                    let version = Version::parse(found.version()).ok();
                    let requirement = VersionReq::parse(&dep.version).ok();
                    let satisfied = match (version, requirement) {
                        (Some(version), Some(requirement)) => requirement.matches(&version),
                        _ => false,
                    };
                    if !satisfied {
                        diagnostics.push(diagnostic(
                            Some(plugin.id()),
                            Severity::Error,
                            "dependency-version",
                            format!(
                                "{} requires {} {}, found {}",
                                plugin.id(),
                                dep.id,
                                dep.version,
                                found.version()
                            ),
                        ));
                        rejected.insert(plugin.id().to_string());
                    }
                }
            }
        }
    }

    // A plugin whose dependency was rejected cannot activate either.
    loop {
        let mut changed = false;
        for plugin in plugins {
            if rejected.contains(plugin.id()) {
                continue;
            }
            if let Some(bad) = plugin
                .manifest
                .requires
                .plugins
                .iter()
                .find(|dep| rejected.contains(&dep.id))
            {
                diagnostics.push(diagnostic(
                    Some(plugin.id()),
                    Severity::Error,
                    "dependency-unavailable",
                    format!(
                        "{} requires {} which cannot be activated",
                        plugin.id(),
                        bad.id
                    ),
                ));
                rejected.insert(plugin.id().to_string());
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let accepted: Vec<&PluginCandidate> = plugins
        .iter()
        .filter(|plugin| !rejected.contains(plugin.id()))
        .collect();
    let ids: BTreeSet<&str> = accepted.iter().map(|plugin| plugin.id()).collect();

    // Kahn topological sort: dependencies come before their dependents.
    let mut indegree: BTreeMap<&str, usize> = ids.iter().map(|id| (*id, 0usize)).collect();
    let mut dependents: HashMap<&str, Vec<&str>> = HashMap::new();
    for plugin in &accepted {
        for dep in &plugin.manifest.requires.plugins {
            if ids.contains(dep.id.as_str()) {
                *indegree.get_mut(plugin.id()).expect("known id") += 1;
                dependents
                    .entry(dep.id.as_str())
                    .or_default()
                    .push(plugin.id());
            }
        }
    }

    let mut ready: BTreeSet<&str> = indegree
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(id, _)| *id)
        .collect();
    let mut order = Vec::new();
    while let Some(id) = ready.iter().next().copied() {
        ready.remove(id);
        order.push(id.to_string());
        if let Some(children) = dependents.get(id) {
            for child in children {
                let count = indegree.get_mut(child).expect("known id");
                *count -= 1;
                if *count == 0 {
                    ready.insert(child);
                }
            }
        }
    }

    let remaining: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !order.iter().any(|done| done == id))
        .collect();
    if !remaining.is_empty() {
        diagnostics.push(diagnostic(
            None,
            Severity::Error,
            "dependency-cycle",
            format!("dependency cycle between: {}", remaining.join(", ")),
        ));
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "pscaf-plugin-host-test-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write_plugin(root: &Path, folder: &str, id: &str, version: &str, requires: &[(&str, &str)]) {
        let dir = root.join(folder);
        std::fs::create_dir_all(dir.join("templates")).unwrap();
        let deps: Vec<String> = requires
            .iter()
            .map(|(id, range)| format!("{{ \"id\": \"{id}\", \"version\": \"{range}\" }}"))
            .collect();
        let manifest = format!(
            r#"{{
  "schemaVersion": 1,
  "apiVersion": "1.0",
  "id": "{id}",
  "name": "{folder}",
  "version": "{version}",
  "description": "test plugin",
  "host": {{ "version": ">=2.0.0" }},
  "requires": {{ "plugins": [{}] }},
  "stacks": [
    {{ "name": "{folder}", "summary": "s", "marker": "mise.toml", "templates": "templates" }}
  ]
}}"#,
            deps.join(", ")
        );
        std::fs::write(dir.join("plugin.jsonc"), manifest).unwrap();
    }

    fn context(project: &Path) -> HostContext {
        HostContext {
            host: HostInfo {
                version: Version::parse("2.0.0").unwrap(),
                api_major: 1,
            },
            project_root: Some(project.to_path_buf()),
            env_paths: Vec::new(),
            user_dir: None,
            bundled: &[],
        }
    }

    fn codes(set: &PluginSet) -> Vec<&str> {
        set.diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code.as_str())
            .collect()
    }

    #[test]
    fn orders_dependencies_before_dependents() {
        let temp = Temp::new();
        let project = temp.path().join("project");
        let plugins = project.join(".pscaf/plugins");
        write_plugin(
            &plugins,
            "app",
            "dev.pscaf.app",
            "1.0.0",
            &[("dev.pscaf.core", "^1.0")],
        );
        write_plugin(&plugins, "core", "dev.pscaf.core", "1.2.0", &[]);
        let set = discover(&context(&project));
        assert!(set.diagnostics.is_empty(), "{:?}", set.diagnostics);
        assert_eq!(set.order, vec!["dev.pscaf.core", "dev.pscaf.app"]);
    }

    #[test]
    fn rejects_duplicate_ids_across_sources() {
        let temp = Temp::new();
        let project = temp.path().join("project");
        let env = temp.path().join("env");
        write_plugin(&env, "dup", "dev.pscaf.dup", "1.0.0", &[]);
        write_plugin(
            &project.join(".pscaf/plugins"),
            "dup",
            "dev.pscaf.dup",
            "1.0.0",
            &[],
        );
        let mut ctx = context(&project);
        ctx.env_paths = vec![env];
        let set = discover(&ctx);
        assert_eq!(set.plugins.len(), 1);
        assert!(codes(&set).contains(&"duplicate-id"));
    }

    #[test]
    fn reports_missing_and_unavailable_dependencies() {
        let temp = Temp::new();
        let project = temp.path().join("project");
        let plugins = project.join(".pscaf/plugins");
        write_plugin(
            &plugins,
            "app",
            "dev.pscaf.app",
            "1.0.0",
            &[("dev.pscaf.missing", "^1.0")],
        );
        write_plugin(
            &plugins,
            "leaf",
            "dev.pscaf.leaf",
            "1.0.0",
            &[("dev.pscaf.app", "^1.0")],
        );
        let set = discover(&context(&project));
        let codes = codes(&set);
        assert!(codes.contains(&"missing-dependency"));
        assert!(codes.contains(&"dependency-unavailable"));
        assert!(set.order.is_empty());
    }

    #[test]
    fn reports_dependency_cycles() {
        let temp = Temp::new();
        let project = temp.path().join("project");
        let plugins = project.join(".pscaf/plugins");
        write_plugin(
            &plugins,
            "alpha",
            "dev.pscaf.alpha",
            "1.0.0",
            &[("dev.pscaf.beta", "^1.0")],
        );
        write_plugin(
            &plugins,
            "beta",
            "dev.pscaf.beta",
            "1.0.0",
            &[("dev.pscaf.alpha", "^1.0")],
        );
        let set = discover(&context(&project));
        assert!(codes(&set).contains(&"dependency-cycle"));
        assert!(set.order.is_empty());
    }

    #[test]
    fn rejects_plugins_that_changed_since_the_lockfile() {
        use pscaf_manifest::LockEntry;

        let temp = Temp::new();
        let project = temp.path().join("project");
        let plugins = project.join(".pscaf/plugins");
        write_plugin(&plugins, "demo", "dev.pscaf.demo", "1.0.0", &[]);
        let digest = manifest_digest(&plugins.join("demo")).unwrap();
        let lockfile = PluginLockfile {
            schema_version: 1,
            entries: vec![LockEntry {
                id: "dev.pscaf.demo".to_string(),
                version: "1.0.0".to_string(),
                source: PluginSource::ProjectLocal,
                source_path: Some(".pscaf/plugins/demo".to_string()),
                digest,
            }],
        };
        std::fs::write(project.join(LOCKFILE_PATH), lockfile.render()).unwrap();
        assert_eq!(discover(&context(&project)).plugins.len(), 1);

        let manifest_path = plugins.join("demo/plugin.jsonc");
        let text = std::fs::read_to_string(&manifest_path)
            .unwrap()
            .replace("test plugin", "changed plugin");
        std::fs::write(&manifest_path, text).unwrap();
        let set = discover(&context(&project));
        assert!(set.plugins.is_empty());
        assert!(codes(&set).contains(&"lockfile-mismatch"));
        // Refreshing the lockfile ignores the old pin.
        assert_eq!(discover_unlocked(&context(&project)).plugins.len(), 1);
    }

    #[test]
    fn reports_invalid_manifests() {
        let temp = Temp::new();
        let project = temp.path().join("project");
        let plugins = project.join(".pscaf/plugins");
        write_plugin(&plugins, "bad", "not-reverse-dns", "1.0.0", &[]);
        let set = discover(&context(&project));
        assert!(set.plugins.is_empty());
        assert!(codes(&set).contains(&"manifest-invalid"));
    }
}
