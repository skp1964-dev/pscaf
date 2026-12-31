//! Optional agent/MCP layer for pscaf.
//!
//! This crate is feature-gated: with the `agent` feature off it compiles to
//! a small stub with no rmcp dependency, keeping the baseline fully offline.
//! With `agent` on, it exposes `pscaf mcp serve` (rmcp over stdio/HTTP) and
//! `pscaf agent ...` commands that talk to OpenAI/Anthropic-compatible
//! model APIs through structured, plan-based tools.
//!
//! Every agent action produces the same typed `Plan` as a human command;
//! the host applies it only after policy checks and (by default) an
//! explicit confirmation. Mutating tools require a plan token or confirmation.

#![cfg_attr(not(feature = "agent"), allow(dead_code))]

use std::path::{Path, PathBuf};

use pscaf_core::{ApplyOptions, ApplyStatus, Plan, PlanOp, Registry};
use pscaf_templates::stacks;

#[cfg(feature = "agent")]
pub mod connectors;
#[cfg(feature = "agent")]
pub mod console;
#[cfg(feature = "agent")]
pub mod mcp_server;

/// Information about a registered stack.
#[derive(Clone, Debug, serde::Serialize)]
pub struct StackInfo {
    pub name: String,
    pub summary: String,
    pub manual: Option<String>,
}

/// Read-only report from `pscaf doctor`.
#[derive(Clone, Debug, serde::Serialize)]
pub struct DoctorReport {
    pub root: String,
    pub stack: String,
    pub source: String,
    pub issues: Vec<DoctorIssue>,
    pub has_errors: bool,
}

/// One diagnostic issue.
#[derive(Clone, Debug, serde::Serialize)]
pub struct DoctorIssue {
    pub severity: String,
    pub code: String,
    pub message: String,
    pub path: Option<String>,
    pub fixable: bool,
}

/// Result of `pscaf doctor --fix`.
#[derive(Clone, Debug, serde::Serialize)]
pub struct FixReport {
    pub fixed: usize,
    pub failed: usize,
    pub remaining: Vec<DoctorIssue>,
    pub ok: bool,
}

/// Plan for `pscaf update`.
#[derive(Clone, Debug, serde::Serialize)]
pub struct UpdatePlan {
    pub root: String,
    pub stack: String,
    pub via: String,
    pub changed: Vec<String>,
    pub conflicts: Vec<String>,
    pub manifest_changed: bool,
    pub dry_run: bool,
}

/// Result of `pscaf update` apply.
#[derive(Clone, Debug, serde::Serialize)]
pub struct UpdateResult {
    pub status: String,
    pub applied: Vec<String>,
    pub conflicts: Vec<String>,
    pub error: Option<String>,
}

/// Version information.
#[derive(Clone, Debug, serde::Serialize)]
pub struct VersionInfo {
    pub cargo_toml: String,
    pub cargo_lock: String,
    pub debian_changelog: String,
    pub consistent: bool,
}

/// Plugin information.
#[derive(Clone, Debug, serde::Serialize)]
pub struct PluginInfo {
    pub id: String,
    pub version: String,
    pub source: String,
}

/// Result of a plan apply.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ApplyReport {
    pub status: String,
    pub applied: Vec<String>,
    pub conflicts: Vec<String>,
    pub journal: Option<String>,
    pub error: Option<String>,
}

/// Capability surface exposed to agents and the MCP server.
pub struct Capabilities {
    registry: Registry,
}

impl Capabilities {
    /// Build the capability surface from the bundled registry.
    pub fn new() -> Self {
        Self {
            registry: stacks::registry(),
        }
    }

    /// List all registered stacks (read-only).
    pub fn list_stacks(&self) -> Vec<StackInfo> {
        self.registry
            .sorted()
            .iter()
            .map(|stack| StackInfo {
                name: stack.name.clone(),
                summary: stack.summary.clone(),
                manual: Some(stack.manual.clone()),
            })
            .collect()
    }

    /// Diagnose a project with `pscaf doctor` (read-only).
    pub fn doctor_diagnose(&self, path: &Path, stack: Option<&str>) -> DoctorReport {
        let root = resolve_root(path);
        let registry = stacks::registry();
        let detected = pscaf_doctor::detect::detect_stack(&registry, &root, stack);
        let Some(stack_ref) = detected.stack else {
            return DoctorReport {
                root: root.display().to_string(),
                stack: String::new(),
                source: detected.source,
                issues: vec![],
                has_errors: true,
            };
        };

        let ctx = pscaf_doctor::detect::build_context(
            &root,
            &stack_ref.name,
            &detected.source,
            stack.is_some(),
        );
        let issues = pscaf_doctor::stacks::diagnose(&ctx);
        let has_errors = issues
            .iter()
            .any(|i| i.severity == pscaf_doctor::context::Severity::Error);

        DoctorReport {
            root: root.display().to_string(),
            stack: stack_ref.name.clone(),
            source: detected.source,
            issues: issues
                .into_iter()
                .map(|i| DoctorIssue {
                    severity: i.severity.label().to_string(),
                    code: i.code,
                    message: i.message,
                    path: i.path,
                    fixable: i.fixable,
                })
                .collect(),
            has_errors,
        }
    }

    /// Run `pscaf doctor --fix` (mutating).
    pub fn doctor_fix(&self, path: &Path, stack: Option<&str>, _yes: bool) -> FixReport {
        let root = resolve_root(path);
        let registry = stacks::registry();
        let detected = pscaf_doctor::detect::detect_stack(&registry, &root, stack);
        let Some(stack_ref) = detected.stack else {
            return FixReport {
                fixed: 0,
                failed: 0,
                remaining: vec![],
                ok: false,
            };
        };

        let ctx = pscaf_doctor::detect::build_context(
            &root,
            &stack_ref.name,
            &detected.source,
            stack.is_some(),
        );
        let diagnose =
            |ctx: &pscaf_doctor::context::DoctorContext| -> Vec<pscaf_doctor::context::Issue> {
                pscaf_doctor::stacks::diagnose(ctx)
            };
        let issues = diagnose(&ctx);

        let mut fixed = 0;
        let mut failed = 0;
        for issue in &issues {
            if issue.fixable {
                if let Some(fixer) = &issue.fixer {
                    if fixer() {
                        fixed += 1;
                    } else {
                        failed += 1;
                    }
                } else {
                    failed += 1;
                }
            }
        }

        let ctx = pscaf_doctor::detect::build_context(
            &root,
            &stack_ref.name,
            &detected.source,
            stack.is_some(),
        );
        let remaining = diagnose(&ctx);
        let remaining_ok = remaining.is_empty();

        FixReport {
            fixed,
            failed,
            remaining: remaining
                .into_iter()
                .map(|i| DoctorIssue {
                    severity: i.severity.label().to_string(),
                    code: i.code,
                    message: i.message,
                    path: i.path,
                    fixable: i.fixable,
                })
                .collect(),
            ok: remaining_ok && failed == 0,
        }
    }

    /// Plan an `pscaf update` (read-only, dry-run).
    pub fn update_plan(&self, path: &Path, stack: Option<&str>) -> UpdatePlan {
        let root = resolve_root(path);
        let registry = stacks::registry();
        let detected = pscaf_doctor::detect::detect_stack(&registry, &root, stack);
        let Some(stack_ref) = detected.stack else {
            return UpdatePlan {
                root: root.display().to_string(),
                stack: String::new(),
                via: String::new(),
                changed: vec![],
                conflicts: vec![],
                manifest_changed: false,
                dry_run: true,
            };
        };

        let ctx = pscaf_doctor::detect::build_context(
            &root,
            &stack_ref.name,
            &detected.source,
            stack.is_some(),
        );
        let (expected, _options, render_error) = pscaf_doctor::checks::render_files(&ctx);
        if render_error.is_some() {
            return UpdatePlan {
                root: root.display().to_string(),
                stack: stack_ref.name.clone(),
                via: detected.source,
                changed: vec![],
                conflicts: vec![],
                manifest_changed: false,
                dry_run: true,
            };
        }

        let via = match ctx.source.as_str() {
            "metadata" => "from [_.pscaf] metadata",
            "detected" => "detected from files",
            "option" => "from --stack",
            other => other,
        };

        let mut changed = Vec::new();
        let conflicts = Vec::new();
        for (rel, (content, _mode)) in &expected {
            let path = root.join(rel);
            match std::fs::read(&path) {
                Ok(current) if current == content.as_bytes() => {}
                Ok(_) => changed.push(rel.clone()),
                Err(_) => changed.push(rel.clone()),
            }
        }

        UpdatePlan {
            root: root.display().to_string(),
            stack: stack_ref.name.clone(),
            via: via.to_string(),
            changed,
            conflicts,
            manifest_changed: false,
            dry_run: true,
        }
    }

    /// Apply an `pscaf update` (mutating).
    pub fn update_apply(
        &self,
        path: &Path,
        stack: Option<&str>,
        force: bool,
        dry_run: bool,
    ) -> ApplyReport {
        let root = resolve_root(path);
        let registry = stacks::registry();
        let detected = pscaf_doctor::detect::detect_stack(&registry, &root, stack);
        let Some(stack_ref) = detected.stack else {
            return ApplyReport {
                status: "error".to_string(),
                applied: vec![],
                conflicts: vec![],
                journal: None,
                error: Some("could not detect stack".to_string()),
            };
        };

        let ctx = pscaf_doctor::detect::build_context(
            &root,
            &stack_ref.name,
            &detected.source,
            stack.is_some(),
        );
        let (expected, _options, render_error) = pscaf_doctor::checks::render_files(&ctx);
        if let Some(error) = render_error {
            return ApplyReport {
                status: "error".to_string(),
                applied: vec![],
                conflicts: vec![],
                journal: None,
                error: Some(error),
            };
        }

        let mut plan = Plan::default();
        let mut changed = Vec::new();
        let mut conflicts = Vec::new();

        for (rel, (content, mode)) in &expected {
            let rendered = pscaf_manifest::sha256(content.as_bytes());
            let path_buf = PathBuf::from(rel);
            let current = std::fs::read(root.join(rel))
                .ok()
                .map(|bytes| pscaf_manifest::sha256(&bytes));
            match current {
                None => {
                    plan.ops.push(PlanOp::Write {
                        path: path_buf,
                        content: content.clone(),
                        mode: Some(*mode),
                    });
                    changed.push(rel.clone());
                }
                Some(current) if current == rendered => {}
                Some(_) if force => {
                    plan.ops.push(PlanOp::Write {
                        path: path_buf,
                        content: content.clone(),
                        mode: Some(*mode),
                    });
                    changed.push(rel.clone());
                }
                Some(_) => {
                    conflicts.push(rel.clone());
                }
            }
        }

        if plan.is_empty() {
            return ApplyReport {
                status: "up_to_date".to_string(),
                applied: vec![],
                conflicts: vec![],
                journal: None,
                error: None,
            };
        }

        if dry_run {
            return ApplyReport {
                status: "dry_run".to_string(),
                applied: changed.clone(),
                conflicts: vec![],
                journal: None,
                error: None,
            };
        }

        match plan.apply(
            &root,
            &ApplyOptions {
                force,
                ..ApplyOptions::default()
            },
        ) {
            Ok(report) => ApplyReport {
                status: match report.status {
                    ApplyStatus::Applied => "applied".to_string(),
                    ApplyStatus::DryRun => "dry_run".to_string(),
                    ApplyStatus::Refused => "refused".to_string(),
                    ApplyStatus::RolledBack => "rolled_back".to_string(),
                },
                applied: report
                    .applied
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect(),
                conflicts: report
                    .conflicts
                    .iter()
                    .map(|c| c.path.display().to_string())
                    .collect(),
                journal: report.journal.map(|j| j.display().to_string()),
                error: report.error,
            },
            Err(error) => ApplyReport {
                status: "error".to_string(),
                applied: changed.clone(),
                conflicts: vec![],
                journal: None,
                error: Some(error.to_string()),
            },
        }
    }

    /// Check version consistency (read-only).
    pub fn version_check(&self) -> VersionInfo {
        let cargo_toml = std::fs::read_to_string("Cargo.toml")
            .ok()
            .and_then(|t| {
                t.lines()
                    .find(|l| l.trim_start().starts_with("version ="))
                    .and_then(|l| l.split('"').nth(1))
                    .map(String::from)
            })
            .unwrap_or_default();

        let cargo_lock = std::fs::read_to_string("Cargo.lock")
            .ok()
            .and_then(|t| {
                let mut found = false;
                for line in t.lines() {
                    if line.trim() == "name = \"pscaf\"" {
                        found = true;
                        continue;
                    }
                    if found {
                        return line.split('"').nth(1).map(String::from);
                    }
                }
                None
            })
            .unwrap_or_default();

        let debian_changelog = std::process::Command::new("dpkg-parsechangelog")
            .arg("-SVersion")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        let consistent =
            !cargo_toml.is_empty() && cargo_toml == cargo_lock && cargo_toml == debian_changelog;

        VersionInfo {
            cargo_toml,
            cargo_lock,
            debian_changelog,
            consistent,
        }
    }

    /// List discovered plugins (read-only).
    pub fn plugin_list(&self) -> Vec<PluginInfo> {
        let set = pscaf_plugin::discover(&pscaf_plugin::HostContext::current(None));
        set.order
            .iter()
            .filter_map(|id| set.get(id))
            .map(|plugin| PluginInfo {
                id: plugin.id().to_string(),
                version: plugin.version().to_string(),
                source: plugin.source.label().to_string(),
            })
            .collect()
    }
}

impl Default for Capabilities {
    fn default() -> Self {
        Self::new()
    }
}

fn resolve_root(path: &Path) -> PathBuf {
    let mut root = if path.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        path.to_path_buf()
    };
    if !root.is_absolute() {
        if let Ok(cwd) = std::env::current_dir() {
            root = cwd.join(root);
        }
    }
    root.canonicalize().unwrap_or(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_stacks_returns_all_14() {
        let caps = Capabilities::new();
        let stacks = caps.list_stacks();
        assert_eq!(stacks.len(), 14);
        let names: Vec<&str> = stacks.iter().map(|s| s.name.as_str()).collect();
        assert!(names.contains(&"cargo"));
        assert!(names.contains(&"uv"));
        assert!(names.contains(&"pixi"));
        assert!(names.contains(&"node"));
        assert!(names.contains(&"node-ts"));
        assert!(names.contains(&"react"));
        assert!(names.contains(&"react-native"));
        assert!(names.contains(&"go"));
        assert!(names.contains(&"c"));
        assert!(names.contains(&"cpp"));
        assert!(names.contains(&"rust-ffi"));
        assert!(names.contains(&"python-c-ext"));
        assert!(names.contains(&"linux-driver-c"));
        assert!(names.contains(&"linux-driver-rust"));
    }
}
