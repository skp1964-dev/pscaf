//! Conformance helpers for pscaf plugins and plans.
//!
//! These helpers encode the parts of the plugin contract that can be
//! checked today: manifest schema and host compatibility, Plan path
//! safety and idempotence, and the stdio hook handshake. They are meant
//! for plugin authors' test suites as well as pscaf's own tests.
//!
//! Capability golden fixtures, migration matrices and the cross-version
//! host matrix from `PLAN.md` §5.4 arrive with the hook capability layer.

use std::path::{Component, Path, PathBuf};

use pscaf_core::{ApplyOptions, ApplyStatus, Plan};
use pscaf_manifest::{validate_manifest, HookSpec, HostInfo, PluginManifest};
use pscaf_plugin::hooks::HookClient;
use serde_json::Value;

/// A self-deleting temporary directory for conformance runs.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    /// Create a unique directory under the system temp dir.
    pub fn new(prefix: &str) -> std::io::Result<Self> {
        let path = std::env::temp_dir().join(format!(
            "{prefix}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// The host version used by conformance checks.
pub fn host(version: &str) -> HostInfo {
    HostInfo {
        version: version.parse().expect("valid semver"),
        api_major: 1,
    }
}

/// Assert a manifest parses and validates against the current host.
pub fn assert_manifest_valid(text: &str) -> PluginManifest {
    let manifest = PluginManifest::parse(text).expect("manifest parses");
    validate_manifest(&manifest, &HostInfo::current()).expect("manifest validates");
    manifest
}

/// Assert a manifest is rejected by the host, mentioning `expected`.
pub fn assert_manifest_rejected(text: &str, expected: &str) {
    let manifest = PluginManifest::parse(text).expect("manifest parses");
    match validate_manifest(&manifest, &HostInfo::current()) {
        Ok(_) => panic!("manifest unexpectedly accepted"),
        Err(error) => assert!(
            error.to_string().contains(expected),
            "expected error containing {expected:?}, got {error}"
        ),
    }
}

/// Assert a JSONC manifest fails to parse.
pub fn assert_manifest_invalid(text: &str) {
    assert!(
        PluginManifest::parse(text).is_err(),
        "manifest unexpectedly parses"
    );
}

/// Assert every plan destination is a safe relative path and unique.
pub fn assert_plan_paths_safe(plan: &Plan) {
    let mut seen = std::collections::HashSet::new();
    for op in &plan.ops {
        let path = op.path();
        assert!(path.is_relative(), "absolute path: {}", path.display());
        let mut normalized = PathBuf::new();
        for component in path.components() {
            match component {
                Component::Normal(part) => normalized.push(part),
                Component::CurDir => {}
                other => panic!("unsafe component {other:?} in {}", path.display()),
            }
        }
        assert_eq!(
            normalized.as_os_str(),
            path.as_os_str(),
            "path is not normalized: {}",
            path.display()
        );
        assert!(
            seen.insert(path.to_path_buf()),
            "duplicate destination: {}",
            path.display()
        );
    }
}

/// One tree entry: path plus content and mode for files.
type SnapshotEntry = (String, Option<(Vec<u8>, u32)>);

fn snapshot(root: &Path) -> Vec<SnapshotEntry> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<SnapshotEntry>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .collect();
        paths.sort();
        for path in paths {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned();
            // Journal entries are expected to accumulate; compare payloads only.
            if rel.starts_with(".pscaf/journal") {
                continue;
            }
            if path.is_dir() {
                out.push((rel, None));
                walk(&path, root, out);
            } else {
                let content = std::fs::read(&path).unwrap_or_default();
                let mode = mode_of(&path);
                out.push((rel, Some((content, mode))));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

fn mode_of(path: &Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|meta| meta.permissions().mode() & 0o777)
            .unwrap_or(0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        0
    }
}

/// Apply a plan to a fresh directory twice and assert the second apply
/// changes nothing (idempotent), then undo both applies.
pub fn assert_plan_applies_idempotently(plan: &Plan) {
    let temp = TempDir::new("pscaf-plan-conformance").expect("temp dir");
    let options = ApplyOptions::default();
    let first = plan.apply(temp.path(), &options).expect("plan applies");
    assert_eq!(first.status, ApplyStatus::Applied);
    let after_first = snapshot(temp.path());
    let second = plan.apply(temp.path(), &options).expect("plan re-applies");
    assert_eq!(second.status, ApplyStatus::Applied);
    assert_eq!(
        after_first,
        snapshot(temp.path()),
        "second apply changed the tree"
    );
    pscaf_core::undo_last(temp.path(), None).expect("undo second");
    pscaf_core::undo_last(temp.path(), None).expect("undo first");
}

/// Check a manifest against several host versions.
///
/// Returns `(version, result)` in the given order; the result is the
/// validation error message when incompatible.
pub fn manifest_host_matrix(text: &str, versions: &[&str]) -> Vec<(String, Result<(), String>)> {
    let manifest = PluginManifest::parse(text).expect("manifest parses");
    versions
        .iter()
        .map(|version| {
            let host = host(version);
            (
                version.to_string(),
                validate_manifest(&manifest, &host)
                    .map(|_| ())
                    .map_err(|error| error.to_string()),
            )
        })
        .collect()
}

/// Invoke a capability and compare the output with `expected`.
pub fn assert_capability_roundtrip(
    spec: &HookSpec,
    root: &Path,
    capability: &str,
    input: Value,
    expected: Value,
) {
    let mut client = HookClient::start(spec, root).expect("handshake succeeds");
    let output = client
        .invoke(capability, "1.0", input)
        .expect("capability succeeds");
    assert_eq!(output, expected);
    client.shutdown().expect("shutdown succeeds");
}

/// Invoke a capability and assert it fails, mentioning `expected`.
pub fn assert_capability_fails(spec: &HookSpec, root: &Path, capability: &str, expected: &str) {
    let mut client = HookClient::start(spec, root).expect("handshake succeeds");
    match client.invoke(capability, "1.0", Value::Null) {
        Ok(output) => panic!("capability unexpectedly succeeded: {output}"),
        Err(error) => assert!(
            error.to_string().contains(expected),
            "expected error containing {expected:?}, got {error}"
        ),
    }
}

/// Assert the hook handshake succeeds and the hook shuts down.
pub fn assert_handshake_ok(spec: &HookSpec, root: &Path) {
    let client = HookClient::start(spec, root).expect("handshake succeeds");
    client.shutdown().expect("shutdown succeeds");
}

/// Assert the hook handshake fails with a message containing `expected`.
pub fn assert_handshake_fails(spec: &HookSpec, root: &Path, expected: &str) {
    match HookClient::start(spec, root) {
        Ok(_) => panic!("handshake unexpectedly succeeded"),
        Err(error) => assert!(
            error.to_string().contains(expected),
            "expected error containing {expected:?}, got {error}"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pscaf_core::PlanOp;

    const MANIFEST: &str = r#"{
      "schemaVersion": 1,
      "apiVersion": "1.0",
      "id": "dev.pscaf.test",
      "name": "Test",
      "version": "1.0.0",
      "description": "test",
      "host": { "version": ">=2.0.0, <3.0.0" },
      "stacks": [
        { "name": "test", "summary": "s", "marker": "mise.toml", "templates": "templates" }
      ]
    }"#;

    #[test]
    fn manifest_assertions() {
        assert_manifest_valid(MANIFEST);
        assert_manifest_rejected(
            &MANIFEST.replace(">=2.0.0, <3.0.0", ">=9.0.0"),
            "does not satisfy",
        );
        assert_manifest_invalid("{ not json");
    }

    #[test]
    fn plan_assertions() {
        let plan = Plan::new(vec![
            PlanOp::Write {
                path: PathBuf::from("a.txt"),
                content: "a\n".to_string(),
                mode: Some(0o644),
            },
            PlanOp::UpdateMetadata {
                path: PathBuf::from(".pscaf/manifest.jsonc"),
                content: "{}\n".to_string(),
            },
        ]);
        assert_plan_paths_safe(&plan);
        assert_plan_applies_idempotently(&plan);
    }

    #[test]
    #[should_panic(expected = "duplicate destination")]
    fn plan_assertions_reject_duplicates() {
        let plan = Plan::new(vec![
            PlanOp::Write {
                path: PathBuf::from("a.txt"),
                content: "a\n".to_string(),
                mode: None,
            },
            PlanOp::Write {
                path: PathBuf::from("a.txt"),
                content: "b\n".to_string(),
                mode: None,
            },
        ]);
        assert_plan_paths_safe(&plan);
    }

    fn write_hook(dir: &Path, body: &str) -> PathBuf {
        let path = dir.join("hook.sh");
        std::fs::write(&path, body).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    fn spec(command: &Path, timeout_ms: u64) -> HookSpec {
        HookSpec {
            transport: "stdio-jsonrpc".to_string(),
            command: command.display().to_string(),
            protocol: "1.0".to_string(),
            timeout_ms,
        }
    }

    const CAPABILITY_HOOK: &str = r#"#!/bin/sh
read line
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocol":"1.0","pluginId":"dev.pscaf.test","capabilities":["doctor"]}}'
read line
read line
printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"ok":true,"output":{"echo":"hi"}}}'
read line
printf '%s\n' '{"jsonrpc":"2.0","id":3,"result":{}}'
"#;

    const FAILING_HOOK: &str = r#"#!/bin/sh
read line
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{"protocol":"1.0","pluginId":"dev.pscaf.test","capabilities":["doctor"]}}'
read line
read line
printf '%s\n' '{"jsonrpc":"2.0","id":2,"result":{"ok":false}}'
"#;

    #[test]
    fn capability_assertions() {
        let temp = TempDir::new("pscaf-capability-conformance").unwrap();
        let hook = write_hook(temp.path(), CAPABILITY_HOOK);
        assert_capability_roundtrip(
            &spec(&hook, 5000),
            temp.path(),
            "doctor",
            serde_json::json!({ "path": "." }),
            serde_json::json!({ "echo": "hi" }),
        );
        let failing = write_hook(temp.path(), FAILING_HOOK);
        assert_capability_fails(
            &spec(&failing, 5000),
            temp.path(),
            "doctor",
            "reported failure",
        );
    }

    #[test]
    fn host_matrix_checks_versions() {
        let results = manifest_host_matrix(MANIFEST, &["2.0.0", "2.5.0", "3.0.0"]);
        assert_eq!(results.len(), 3);
        assert!(results[0].1.is_ok());
        assert!(results[1].1.is_ok());
        assert!(results[2].1.is_err());
    }

    #[test]
    fn handshake_assertions() {
        let temp = TempDir::new("pscaf-handshake-conformance").unwrap();
        let hook = write_hook(
            temp.path(),
            "#!/bin/sh\nread line\nprintf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocol\":\"1.0\",\"pluginId\":\"dev.pscaf.test\",\"capabilities\":[]}}'\nread line\nread line\nprintf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{}}'\n",
        );
        assert_handshake_ok(&spec(&hook, 5000), temp.path());

        let bad = write_hook(
            temp.path(),
            "#!/bin/sh\nread line\nprintf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocol\":\"9.9\",\"pluginId\":\"dev.pscaf.test\"}}'\n",
        );
        assert_handshake_fails(&spec(&bad, 1000), temp.path(), "not supported");
    }
}
