//! `pscaf update` and `pscaf undo`: template refresh with an ownership
//! manifest, applied through the journaled Plan engine.
//!
//! `init` output stays byte-identical to the reference, so the manifest is
//! created lazily by the first `update` (an owner decision): files that match
//! the rendered template become `managed`, files that differ become
//! `seeded` and are never overwritten.

use std::path::PathBuf;

use pscaf_core::{undo_last, ApplyOptions, ApplyStatus, Plan, PlanOp};
use pscaf_doctor::checks::render_files;
use pscaf_doctor::detect::{build_context, detect_stack};
use pscaf_manifest::{
    sha256, FileKind, ManagedFile, OwnershipManifest, TemplateRef, MANIFEST_PATH,
};
use pscaf_templates::stacks;

use crate::VERSION;

/// Arguments of the `update` command.
pub struct UpdateArgs {
    pub path: String,
    pub stack: Option<String>,
    pub dry_run: bool,
    pub force: bool,
    pub yes: bool,
    /// Remove managed files that the template no longer produces.
    pub prune: bool,
    /// Ask per conflicting file instead of failing.
    pub interactive: bool,
}

/// What to do with one user-modified file during an interactive update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictDecision {
    Overwrite,
    Keep,
    Abort,
}

/// Source of conflict decisions; tests substitute a scripted one.
pub trait ConflictResolver {
    fn resolve(&mut self, path: &str) -> ConflictDecision;
}

/// Parse one answer; `None` asks again.
pub fn parse_decision(answer: &str) -> Option<ConflictDecision> {
    match answer.trim().to_lowercase().as_str() {
        "" | "k" | "keep" | "n" | "no" => Some(ConflictDecision::Keep),
        "o" | "overwrite" | "y" | "yes" => Some(ConflictDecision::Overwrite),
        "a" | "abort" => Some(ConflictDecision::Abort),
        _ => None,
    }
}

/// Ask on stdin; `--yes` or end of input keeps the file.
pub struct StdinResolver {
    pub yes: bool,
}

impl ConflictResolver for StdinResolver {
    fn resolve(&mut self, path: &str) -> ConflictDecision {
        if self.yes {
            return ConflictDecision::Keep;
        }
        loop {
            print!("  CONFLICT {path} [o]verwrite / [k]eep / [a]bort? ");
            let _ = std::io::Write::flush(&mut std::io::stdout());
            let mut answer = String::new();
            match std::io::BufRead::read_line(&mut std::io::stdin().lock(), &mut answer) {
                Ok(0) | Err(_) => return ConflictDecision::Keep,
                Ok(_) => {
                    if let Some(decision) = parse_decision(&answer) {
                        return decision;
                    }
                }
            }
        }
    }
}

fn resolve_root(path: &str) -> Result<PathBuf, String> {
    let mut root = PathBuf::from(if path.is_empty() { "." } else { path });
    if !root.is_absolute() {
        root = std::env::current_dir()
            .map_err(|error| error.to_string())?
            .join(root);
    }
    if !root.exists() || !root.is_dir() {
        return Err(format!("not a directory: {}", root.display()));
    }
    Ok(root.canonicalize().unwrap_or(root))
}

fn execute_bits(path: &std::path::Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|meta| meta.permissions().mode() & 0o111)
            .unwrap_or(0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        0
    }
}

/// Record intent rather than the umask-dependent mode of the render temp dir.
fn manifest_mode(mode: u32) -> String {
    if mode & 0o111 != 0 {
        "0755".to_string()
    } else {
        "0644".to_string()
    }
}

struct PendingConflict {
    rel: String,
    action: PendingAction,
}

enum PendingAction {
    Write {
        content: String,
        mode: u32,
        entry: ManagedFile,
    },
    Remove,
}

fn apply_plan(plan: &Plan, root: &std::path::Path, force: bool) -> Result<(), String> {
    match plan.apply(
        root,
        &ApplyOptions {
            force,
            ..ApplyOptions::default()
        },
    ) {
        Ok(report) => match report.status {
            ApplyStatus::Applied | ApplyStatus::DryRun => Ok(()),
            _ => Err(report
                .error
                .unwrap_or_else(|| format!("apply ended with {:?}", report.status))),
        },
        Err(error) => Err(error.to_string()),
    }
}

/// Run `pscaf update` and return the exit code.
pub fn run_update(args: &UpdateArgs) -> i32 {
    let mut resolver = StdinResolver { yes: args.yes };
    run_update_with(args, &mut resolver)
}

/// Run `pscaf update` with a caller-supplied conflict resolver.
pub fn run_update_with(args: &UpdateArgs, resolver: &mut dyn ConflictResolver) -> i32 {
    let root = match resolve_root(&args.path) {
        Ok(root) => root,
        Err(error) => {
            eprintln!("pscaf update: {error}");
            return 1;
        }
    };
    let registry = stacks::registry();
    let detected = detect_stack(&registry, &root, args.stack.as_deref());
    let Some(stack) = detected.stack else {
        if !detected.candidates.is_empty() {
            eprintln!(
                "pscaf update: ambiguous stack in {}: {} (use --stack <name>)",
                root.display(),
                detected.candidates.join(", ")
            );
        } else {
            eprintln!(
                "pscaf update: could not detect a project stack in {} (use --stack <name>)",
                root.display()
            );
        }
        return 1;
    };
    let ctx = build_context(&root, &stack.name, &detected.source, args.stack.is_some());
    let (expected, _options, render_error) = render_files(&ctx);
    if let Some(error) = render_error {
        eprintln!(
            "pscaf update: could not render {} templates: {error}",
            stack.name
        );
        return 1;
    }

    let via = match ctx.source.as_str() {
        "metadata" => "from [_.pscaf] metadata",
        "detected" => "detected from files",
        "option" => "from --stack",
        other => other,
    };
    println!(
        "pscaf update: {} (stack: {}, {via})",
        root.display(),
        stack.name
    );

    let manifest_path = root.join(MANIFEST_PATH);
    let previous = match OwnershipManifest::load(&manifest_path) {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("pscaf update: {error}");
            return 1;
        }
    };

    let Some(previous) = previous else {
        // Bootstrap: record the current state, change no project files.
        let mut manifest = OwnershipManifest::new(TemplateRef {
            plugin_id: format!("stack-{}", stack.name),
            version: VERSION.to_string(),
            template_path: format!("stacks/{}", stack.name),
        });
        for (rel, (content, mode)) in &expected {
            let path = root.join(rel);
            let (kind, digest) = match std::fs::read(&path) {
                Ok(current) if current == content.as_bytes() => {
                    (FileKind::Managed, sha256(&current))
                }
                Ok(current) => (FileKind::Seeded, sha256(&current)),
                Err(_) => (FileKind::Managed, sha256(content.as_bytes())),
            };
            manifest.files.insert(
                rel.clone(),
                ManagedFile {
                    kind,
                    sha256: digest,
                    mode: manifest_mode(*mode),
                    source: None,
                },
            );
        }
        let seeded = manifest
            .files
            .values()
            .filter(|file| file.kind == FileKind::Seeded)
            .count();
        if args.dry_run {
            println!(
                "Would create {MANIFEST_PATH} tracking {} file(s) ({seeded} left untouched)",
                manifest.files.len()
            );
            return 0;
        }
        let plan = Plan::new(vec![PlanOp::UpdateMetadata {
            path: PathBuf::from(MANIFEST_PATH),
            content: manifest.render(),
        }]);
        if let Err(error) = apply_plan(&plan, &root, false) {
            eprintln!("pscaf update: {error}");
            return 1;
        }
        println!(
            "Created {MANIFEST_PATH} tracking {} file(s) ({seeded} left untouched)",
            manifest.files.len()
        );
        return 0;
    };

    let mut manifest = previous.clone();
    let mut plan = Plan::default();
    let mut conflicts: Vec<PendingConflict> = Vec::new();
    let mut changed = Vec::new();

    for (rel, (content, mode)) in &expected {
        let rendered = sha256(content.as_bytes());
        let Some(entry) = manifest.files.get(rel).cloned() else {
            plan.ops.push(PlanOp::Write {
                path: PathBuf::from(rel),
                content: content.clone(),
                mode: Some(*mode),
            });
            changed.push(rel.clone());
            manifest.files.insert(
                rel.clone(),
                ManagedFile {
                    kind: FileKind::Managed,
                    sha256: rendered,
                    mode: manifest_mode(*mode),
                    source: None,
                },
            );
            continue;
        };
        if matches!(entry.kind, FileKind::Seeded | FileKind::UserOwned) {
            continue;
        }
        let current = std::fs::read(root.join(rel))
            .ok()
            .map(|bytes| sha256(&bytes));
        match current {
            None => {
                plan.ops.push(PlanOp::Write {
                    path: PathBuf::from(rel),
                    content: content.clone(),
                    mode: Some(*mode),
                });
                changed.push(rel.clone());
                manifest.files.insert(
                    rel.clone(),
                    ManagedFile {
                        sha256: rendered,
                        mode: manifest_mode(*mode),
                        ..entry
                    },
                );
            }
            Some(current) if current == entry.sha256 => {
                if current != rendered {
                    plan.ops.push(PlanOp::Write {
                        path: PathBuf::from(rel),
                        content: content.clone(),
                        mode: Some(*mode),
                    });
                    changed.push(rel.clone());
                } else if *mode & 0o111 != 0 && execute_bits(&root.join(rel)) == 0 {
                    plan.ops.push(PlanOp::Chmod {
                        path: PathBuf::from(rel),
                        mode: *mode,
                    });
                    changed.push(rel.clone());
                }
                manifest.files.insert(
                    rel.clone(),
                    ManagedFile {
                        sha256: rendered,
                        mode: manifest_mode(*mode),
                        ..entry
                    },
                );
            }
            Some(_) if args.force => {
                plan.ops.push(PlanOp::Write {
                    path: PathBuf::from(rel),
                    content: content.clone(),
                    mode: Some(*mode),
                });
                changed.push(rel.clone());
                manifest.files.insert(
                    rel.clone(),
                    ManagedFile {
                        sha256: rendered,
                        mode: manifest_mode(*mode),
                        ..entry
                    },
                );
            }
            Some(_) => conflicts.push(PendingConflict {
                rel: rel.clone(),
                action: PendingAction::Write {
                    content: content.clone(),
                    mode: *mode,
                    entry: entry.clone(),
                },
            }),
        }
    }

    if args.prune {
        let stale: Vec<String> = manifest
            .files
            .keys()
            .filter(|rel| !expected.contains_key(*rel))
            .cloned()
            .collect();
        for rel in stale {
            let entry = manifest.files.get(&rel).cloned().expect("from manifest");
            if matches!(entry.kind, FileKind::Seeded | FileKind::UserOwned) {
                continue;
            }
            let path = root.join(&rel);
            if !path.exists() {
                manifest.files.remove(&rel);
                continue;
            }
            let digest = std::fs::read(&path).ok().map(|bytes| sha256(&bytes));
            if digest.as_deref() == Some(entry.sha256.as_str()) || args.force {
                plan.ops.push(PlanOp::Remove {
                    path: PathBuf::from(&rel),
                });
                manifest.files.remove(&rel);
                changed.push(rel);
            } else {
                conflicts.push(PendingConflict {
                    rel: rel.clone(),
                    action: PendingAction::Remove,
                });
            }
        }
    }

    let mut unresolved: Vec<String> = Vec::new();
    if !conflicts.is_empty() {
        if args.interactive {
            for conflict in conflicts {
                match resolver.resolve(&conflict.rel) {
                    ConflictDecision::Overwrite => match conflict.action {
                        PendingAction::Write {
                            content,
                            mode,
                            entry,
                        } => {
                            plan.ops.push(PlanOp::Write {
                                path: PathBuf::from(&conflict.rel),
                                content: content.clone(),
                                mode: Some(mode),
                            });
                            changed.push(conflict.rel.clone());
                            manifest.files.insert(
                                conflict.rel,
                                ManagedFile {
                                    sha256: sha256(content.as_bytes()),
                                    mode: manifest_mode(mode),
                                    ..entry
                                },
                            );
                        }
                        PendingAction::Remove => {
                            plan.ops.push(PlanOp::Remove {
                                path: PathBuf::from(&conflict.rel),
                            });
                            changed.push(conflict.rel.clone());
                            manifest.files.remove(&conflict.rel);
                        }
                    },
                    ConflictDecision::Keep => {}
                    ConflictDecision::Abort => {
                        println!("Aborted.");
                        return 1;
                    }
                }
            }
        } else {
            unresolved = conflicts
                .iter()
                .map(|conflict| conflict.rel.clone())
                .collect();
        }
    }
    if !unresolved.is_empty() {
        for rel in &unresolved {
            println!("  CONFLICT {rel} (modified; use --force to overwrite)");
        }
        println!("No files were changed.");
        return 1;
    }

    let manifest_changed = manifest != previous;
    if manifest_changed {
        plan.ops.push(PlanOp::UpdateMetadata {
            path: PathBuf::from(MANIFEST_PATH),
            content: manifest.render(),
        });
    }

    if plan.is_empty() {
        println!("Project is up to date");
        return 0;
    }

    if args.dry_run {
        if !changed.is_empty() {
            println!(
                "Would update {} file(s): {}",
                changed.len(),
                changed.join(", ")
            );
        }
        if manifest_changed {
            println!("Would update {MANIFEST_PATH}");
        }
        return 0;
    }

    if let Err(error) = apply_plan(&plan, &root, true) {
        eprintln!("pscaf update: {error}");
        return 1;
    }
    if !changed.is_empty() {
        println!("Updated {} file(s): {}", changed.len(), changed.join(", "));
    }
    if manifest_changed {
        println!("Updated {MANIFEST_PATH}");
    }
    0
}

/// Run `pscaf undo` and return the exit code.
pub fn run_undo(path: &str) -> i32 {
    run_undo_inner(path)
}

fn run_undo_inner(path: &str) -> i32 {
    let root = match resolve_root(path) {
        Ok(root) => root,
        Err(error) => {
            eprintln!("pscaf undo: {error}");
            return 1;
        }
    };
    match undo_last(&root, None) {
        Ok(report) => {
            let restored: Vec<String> = report
                .restored
                .iter()
                .map(|path| path.display().to_string())
                .collect();
            println!(
                "Undid the last apply ({} path(s)): {}",
                restored.len(),
                restored.join(", ")
            );
            0
        }
        Err(error) => {
            eprintln!("pscaf undo: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "pscaf-update-test-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn args(path: &std::path::Path) -> UpdateArgs {
        UpdateArgs {
            path: path.display().to_string(),
            stack: None,
            dry_run: false,
            force: false,
            yes: true,
            prune: false,
            interactive: false,
        }
    }

    struct ScriptedResolver {
        decisions: std::collections::VecDeque<ConflictDecision>,
    }

    impl ConflictResolver for ScriptedResolver {
        fn resolve(&mut self, _path: &str) -> ConflictDecision {
            self.decisions.pop_front().unwrap_or(ConflictDecision::Keep)
        }
    }

    #[test]
    fn bootstraps_updates_conflicts_and_undoes() {
        let temp = Temp::new();
        let root = temp.path().join("demo");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("mise.toml"),
            "# custom\n[_.pscaf]\nstack = \"uv\"\nschema = 1\ncreated = \"2026-01-01\"\n",
        )
        .unwrap();

        // First run only records the manifest.
        assert_eq!(run_update(&args(&root)), 0);
        let manifest_path = root.join(MANIFEST_PATH);
        assert!(manifest_path.is_file());
        assert!(!root.join("README.md").exists());

        // Missing managed files are recreated.
        assert_eq!(run_update(&args(&root)), 0);
        let readme = root.join("README.md");
        assert!(readme.is_file());
        assert_eq!(run_update(&args(&root)), 0);

        // A user edit is a conflict without --force.
        std::fs::write(&readme, "user edit\n").unwrap();
        assert_eq!(run_update(&args(&root)), 1);
        assert_eq!(std::fs::read_to_string(&readme).unwrap(), "user edit\n");

        // --force overwrites, undo restores the edit.
        let mut forced = args(&root);
        forced.force = true;
        assert_eq!(run_update(&forced), 0);
        assert_ne!(std::fs::read_to_string(&readme).unwrap(), "user edit\n");
        assert_eq!(run_undo(&root.display().to_string()), 0);
        assert_eq!(std::fs::read_to_string(&readme).unwrap(), "user edit\n");
    }

    #[test]
    fn restores_exec_bits_and_prunes_stale_files() {
        let temp = Temp::new();
        let root = temp.path().join("demo");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("mise.toml"),
            "[_.pscaf]\nstack = \"uv\"\nschema = 1\n",
        )
        .unwrap();

        // Bootstrap, then materialize the managed tree.
        assert_eq!(run_update(&args(&root)), 0);
        assert_eq!(run_update(&args(&root)), 0);
        let hello = root.join("scripts/hello");
        assert!(hello.is_file());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&hello, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert_eq!(run_update(&args(&root)), 0);
            let mode = std::fs::metadata(&hello).unwrap().permissions().mode();
            assert_ne!(mode & 0o111, 0, "exec bit restored");
        }

        // A stale managed entry is pruned on request.
        let manifest_path = root.join(MANIFEST_PATH);
        let mut manifest = OwnershipManifest::load(&manifest_path).unwrap().unwrap();
        std::fs::write(root.join("extra.txt"), "extra\n").unwrap();
        manifest.files.insert(
            "extra.txt".to_string(),
            ManagedFile {
                kind: FileKind::Managed,
                sha256: sha256(b"extra\n"),
                mode: "0644".to_string(),
                source: None,
            },
        );
        std::fs::write(&manifest_path, manifest.render()).unwrap();
        let mut prune = args(&root);
        prune.prune = true;
        assert_eq!(run_update(&prune), 0);
        assert!(!root.join("extra.txt").exists());
        assert!(!OwnershipManifest::load(&manifest_path)
            .unwrap()
            .unwrap()
            .files
            .contains_key("extra.txt"));
    }

    #[test]
    fn parses_conflict_answers() {
        assert_eq!(parse_decision("o"), Some(ConflictDecision::Overwrite));
        assert_eq!(parse_decision("KEEP"), Some(ConflictDecision::Keep));
        assert_eq!(parse_decision("a"), Some(ConflictDecision::Abort));
        assert_eq!(parse_decision(""), Some(ConflictDecision::Keep));
        assert_eq!(parse_decision("nope"), None);
    }

    #[test]
    fn interactive_resolution_overwrites_keeps_or_aborts() {
        let temp = Temp::new();
        let root = temp.path().join("demo");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("mise.toml"),
            "[_.pscaf]\nstack = \"uv\"\nschema = 1\n",
        )
        .unwrap();
        assert_eq!(run_update(&args(&root)), 0);
        assert_eq!(run_update(&args(&root)), 0);
        let readme = root.join("README.md");
        let mut interactive = args(&root);
        interactive.interactive = true;

        std::fs::write(&readme, "user edit\n").unwrap();
        let mut resolver = ScriptedResolver {
            decisions: [ConflictDecision::Overwrite].into(),
        };
        assert_eq!(run_update_with(&interactive, &mut resolver), 0);
        assert_ne!(std::fs::read_to_string(&readme).unwrap(), "user edit\n");

        std::fs::write(&readme, "another edit\n").unwrap();
        let mut resolver = ScriptedResolver {
            decisions: [ConflictDecision::Keep].into(),
        };
        assert_eq!(run_update_with(&interactive, &mut resolver), 0);
        assert_eq!(std::fs::read_to_string(&readme).unwrap(), "another edit\n");

        let mut resolver = ScriptedResolver {
            decisions: [ConflictDecision::Abort].into(),
        };
        assert_eq!(run_update_with(&interactive, &mut resolver), 1);
        assert_eq!(std::fs::read_to_string(&readme).unwrap(), "another edit\n");
    }
}
