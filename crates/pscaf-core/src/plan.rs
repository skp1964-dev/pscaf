//! Typed, validated mutation plans applied atomically with a journal.
//!
//! Every host mutation (update, doctor repairs, lifecycle generators) is
//! expressed as a [`Plan`]: an ordered list of [`PlanOp`] values whose
//! destinations are normalized relative paths. [`Plan::apply`] validates
//! the whole plan first, classifies conflicts, and only then writes:
//! atomically per file, keeping pre-images in a journal so [`undo_last`]
//! can restore the last completed apply.

use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};

/// One mutation in a plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanOp {
    /// Create or replace a file.
    Write {
        path: PathBuf,
        content: String,
        mode: Option<u32>,
    },
    /// Delete a file.
    Remove { path: PathBuf },
    /// Change the permission bits of an existing file.
    Chmod { path: PathBuf, mode: u32 },
    /// Write a host-owned metadata file (for example the ownership
    /// manifest). Unlike [`PlanOp::Write`] it is never treated as a
    /// conflict: the host owns its content and keeps a journal backup.
    UpdateMetadata { path: PathBuf, content: String },
}

impl PlanOp {
    /// The relative destination of this operation.
    pub fn path(&self) -> &Path {
        match self {
            PlanOp::Write { path, .. }
            | PlanOp::Remove { path }
            | PlanOp::Chmod { path, .. }
            | PlanOp::UpdateMetadata { path, .. } => path,
        }
    }
}

/// An ordered list of operations applied as one unit.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub ops: Vec<PlanOp>,
}

impl Plan {
    pub fn new(ops: Vec<PlanOp>) -> Self {
        Self { ops }
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// Validate, classify and (unless dry-running) apply the plan.
    pub fn apply(&self, root: &Path, options: &ApplyOptions) -> Result<ApplyReport> {
        let mut seen = std::collections::HashSet::new();
        for op in &self.ops {
            validate_destination(root, op.path(), &mut seen)?;
        }

        let conflicts = self.conflicts(root);
        if !conflicts.is_empty() && !options.force {
            return Ok(ApplyReport {
                status: ApplyStatus::Refused,
                applied: Vec::new(),
                conflicts,
                journal: None,
                error: None,
            });
        }

        if options.dry_run {
            return Ok(ApplyReport {
                status: ApplyStatus::DryRun,
                applied: self.ops.iter().map(|op| op.path().to_path_buf()).collect(),
                conflicts,
                journal: None,
                error: None,
            });
        }

        let journal_root = options
            .journal_dir
            .clone()
            .unwrap_or_else(|| root.join(".pscaf/journal"));
        let entry = journal_root.join(journal_id());
        std::fs::create_dir_all(entry.join("backups"))?;
        let mut records: Vec<Record> = Vec::new();
        let mut ops_file = String::new();

        for op in &self.ops {
            match apply_one(root, &entry, op, &mut records) {
                Ok(line) => {
                    ops_file.push_str(&line);
                    ops_file.push('\n');
                }
                Err(error) => {
                    rollback(root, &records);
                    let _ = std::fs::remove_dir_all(&entry);
                    return Ok(ApplyReport {
                        status: ApplyStatus::RolledBack,
                        applied: Vec::new(),
                        conflicts,
                        journal: None,
                        error: Some(error.to_string()),
                    });
                }
            }
        }

        std::fs::write(entry.join("ops.txt"), ops_file)?;
        Ok(ApplyReport {
            status: ApplyStatus::Applied,
            applied: self.ops.iter().map(|op| op.path().to_path_buf()).collect(),
            conflicts,
            journal: Some(entry),
            error: None,
        })
    }

    /// Existing destinations whose content or mode a non-forced apply would
    /// change.
    pub fn conflicts(&self, root: &Path) -> Vec<Conflict> {
        let mut conflicts = Vec::new();
        for op in &self.ops {
            let path = root.join(op.path());
            match op {
                PlanOp::Write { content, .. } => {
                    if path.is_file() {
                        match std::fs::read_to_string(&path) {
                            Ok(existing) if existing == *content => {}
                            Ok(_) => conflicts.push(Conflict {
                                path: op.path().to_path_buf(),
                                reason: ConflictReason::Modified,
                            }),
                            Err(_) => conflicts.push(Conflict {
                                path: op.path().to_path_buf(),
                                reason: ConflictReason::Unreadable,
                            }),
                        }
                    }
                }
                PlanOp::Remove { .. } | PlanOp::Chmod { .. } => {
                    if !path.is_file() {
                        conflicts.push(Conflict {
                            path: op.path().to_path_buf(),
                            reason: ConflictReason::Missing,
                        });
                    }
                }
                PlanOp::UpdateMetadata { .. } => {}
            }
        }
        conflicts
    }
}

/// How the applier is configured.
#[derive(Clone, Debug, Default)]
pub struct ApplyOptions {
    /// Classify and validate without touching the filesystem.
    pub dry_run: bool,
    /// Overwrite modified files instead of refusing.
    pub force: bool,
    /// Ask before overwriting modified files (callers decide how).
    pub interactive: bool,
    /// Journal location; defaults to `<root>/.pscaf/journal`.
    pub journal_dir: Option<PathBuf>,
}

/// Outcome of a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyStatus {
    DryRun,
    Applied,
    Refused,
    RolledBack,
}

/// Why an operation was held back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConflictReason {
    /// Existing content differs from the planned content.
    Modified,
    /// An existing file could not be read.
    Unreadable,
    /// A remove/chmod target does not exist.
    Missing,
}

/// One refused operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub path: PathBuf,
    pub reason: ConflictReason,
}

/// What an apply did (or would do).
#[derive(Clone, Debug)]
pub struct ApplyReport {
    pub status: ApplyStatus,
    pub applied: Vec<PathBuf>,
    pub conflicts: Vec<Conflict>,
    pub journal: Option<PathBuf>,
    pub error: Option<String>,
}

/// What an undo restored.
#[derive(Clone, Debug, Default)]
pub struct UndoReport {
    pub restored: Vec<PathBuf>,
    pub journal: Option<PathBuf>,
}

enum Record {
    Write {
        path: PathBuf,
        backup: Option<PathBuf>,
        mode: Option<u32>,
    },
    Remove {
        path: PathBuf,
        backup: PathBuf,
        mode: u32,
    },
    Chmod {
        path: PathBuf,
        old_mode: u32,
    },
}

fn validate_destination(
    root: &Path,
    rel: &Path,
    seen: &mut std::collections::HashSet<PathBuf>,
) -> Result<()> {
    if rel.is_absolute() {
        return Err(Error::new(format!(
            "plan path must be relative: {}",
            rel.display()
        )));
    }
    let mut normalized = PathBuf::new();
    for component in rel.components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(Error::new(format!(
                    "plan path escapes the project: {}",
                    rel.display()
                )))
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(Error::new(format!(
                    "plan path must be relative: {}",
                    rel.display()
                )))
            }
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(Error::new("plan path is empty"));
    }
    if normalized.as_os_str() != rel.as_os_str() {
        return Err(Error::new(format!(
            "plan path is not normalized: {}",
            rel.display()
        )));
    }
    if !seen.insert(normalized.clone()) {
        return Err(Error::new(format!(
            "duplicate destination in plan: {}",
            rel.display()
        )));
    }
    // Refuse symlinked components and non-regular targets.
    let mut current = root.to_path_buf();
    for component in normalized.components() {
        current.push(component);
        if let Ok(meta) = std::fs::symlink_metadata(&current) {
            if meta.file_type().is_symlink() {
                return Err(Error::new(format!(
                    "plan path traverses a symlink: {}",
                    rel.display()
                )));
            }
            if !meta.is_dir() && current != root.join(&normalized) {
                return Err(Error::new(format!(
                    "plan path traverses a non-directory: {}",
                    rel.display()
                )));
            }
            if current == root.join(&normalized) && !meta.is_file() {
                return Err(Error::new(format!(
                    "plan target is not a regular file: {}",
                    rel.display()
                )));
            }
        }
    }
    Ok(())
}

fn journal_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("{}-{}", nanos, std::process::id())
}

fn apply_one(root: &Path, entry: &Path, op: &PlanOp, records: &mut Vec<Record>) -> Result<String> {
    let path = root.join(op.path());
    match op {
        PlanOp::Write { content, mode, .. } => {
            let backup = backup_of(root, entry, &path, records.len())?;
            let old_mode = backup.as_ref().and_then(|_| mode_of(&path));
            atomic_write(&path, content, *mode)?;
            records.push(Record::Write {
                path: op.path().to_path_buf(),
                backup,
                mode: old_mode,
            });
            Ok(format!(
                "write\t{}\t{}\t{}",
                op.path().display(),
                records
                    .last()
                    .and_then(|record| match record {
                        Record::Write { backup, .. } =>
                            backup.as_ref().map(|path| backup_name(entry, path)),
                        _ => None,
                    })
                    .unwrap_or_else(|| "-".to_string()),
                old_mode
                    .map(|mode| format!("{mode:o}"))
                    .unwrap_or_else(|| "-".to_string())
            ))
        }
        PlanOp::Remove { .. } => {
            let backup = backup_of(root, entry, &path, records.len())?.ok_or_else(|| {
                Error::new(format!("cannot remove missing {}", op.path().display()))
            })?;
            let mode = mode_of(&path).unwrap_or(0o644);
            std::fs::remove_file(&path)?;
            records.push(Record::Remove {
                path: op.path().to_path_buf(),
                backup: backup.clone(),
                mode,
            });
            Ok(format!(
                "remove\t{}\t{}\t{mode:o}",
                op.path().display(),
                backup_name(entry, &backup)
            ))
        }
        PlanOp::UpdateMetadata { content, .. } => {
            let backup = backup_of(root, entry, &path, records.len())?;
            let old_mode = backup.as_ref().and_then(|_| mode_of(&path));
            atomic_write(&path, content, Some(0o644))?;
            records.push(Record::Write {
                path: op.path().to_path_buf(),
                backup,
                mode: old_mode,
            });
            Ok(format!(
                "write\t{}\t{}\t{}",
                op.path().display(),
                records
                    .last()
                    .and_then(|record| match record {
                        Record::Write { backup, .. } =>
                            backup.as_ref().map(|path| backup_name(entry, path)),
                        _ => None,
                    })
                    .unwrap_or_else(|| "-".to_string()),
                old_mode
                    .map(|mode| format!("{mode:o}"))
                    .unwrap_or_else(|| "-".to_string())
            ))
        }
        PlanOp::Chmod { mode, .. } => {
            let old_mode = mode_of(&path).ok_or_else(|| {
                Error::new(format!("cannot chmod missing {}", op.path().display()))
            })?;
            set_mode(&path, *mode)?;
            records.push(Record::Chmod {
                path: op.path().to_path_buf(),
                old_mode,
            });
            Ok(format!("chmod\t{}\t{old_mode:o}", op.path().display()))
        }
    }
}

fn backup_name(entry: &Path, backup: &Path) -> String {
    backup
        .strip_prefix(entry)
        .unwrap_or(backup)
        .to_string_lossy()
        .into_owned()
}

fn backup_of(root: &Path, entry: &Path, path: &Path, index: usize) -> Result<Option<PathBuf>> {
    if !path.exists() {
        return Ok(None);
    }
    let rel = path.strip_prefix(root).unwrap_or(path);
    let mut target = entry.join("backups").join(rel);
    if index > 0 {
        target = entry.join("backups").join(format!(
            "{index}-{}",
            rel.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(path, &target)?;
    Ok(Some(target))
}

fn atomic_write(path: &Path, content: &str, mode: Option<u32>) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temp = path.with_file_name(format!(
        ".pscaf-tmp-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::write(&temp, content)?;
    if let Some(mode) = mode {
        set_mode(&temp, mode)?;
    }
    std::fs::rename(&temp, path)?;
    Ok(())
}

fn rollback(root: &Path, records: &[Record]) {
    for record in records.iter().rev() {
        match record {
            Record::Write { path, backup, mode } => {
                let target = root.join(path);
                match backup {
                    Some(backup) => {
                        let _ = std::fs::copy(backup, &target);
                        if let Some(mode) = mode {
                            let _ = set_mode(&target, *mode);
                        }
                    }
                    None => {
                        let _ = std::fs::remove_file(&target);
                    }
                }
            }
            Record::Remove { path, backup, mode } => {
                let target = root.join(path);
                let _ = std::fs::copy(backup, &target);
                let _ = set_mode(&target, *mode);
            }
            Record::Chmod { path, old_mode } => {
                let _ = set_mode(&root.join(path), *old_mode);
            }
        }
    }
}

/// Restore the last completed apply and remove its journal entry.
pub fn undo_last(root: &Path, journal_dir: Option<&Path>) -> Result<UndoReport> {
    let journal_root = journal_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| root.join(".pscaf/journal"));
    let mut entries: Vec<PathBuf> = match std::fs::read_dir(&journal_root) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.is_dir())
            .collect(),
        Err(_) => return Err(Error::new("nothing to undo: no journal found")),
    };
    entries.sort();
    let entry = entries
        .pop()
        .ok_or_else(|| Error::new("nothing to undo: no journal found"))?;
    let ops_text = std::fs::read_to_string(entry.join("ops.txt"))?;
    let mut restored = Vec::new();

    for line in ops_text.lines().rev() {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["write", path, backup, mode] => {
                let target = root.join(path);
                if *backup == "-" {
                    let _ = std::fs::remove_file(&target);
                } else {
                    std::fs::copy(entry.join(backup), &target)?;
                    if let Ok(mode) = u32::from_str_radix(mode, 8) {
                        set_mode(&target, mode)?;
                    }
                }
                restored.push(PathBuf::from(path));
            }
            ["remove", path, backup, mode] => {
                let target = root.join(path);
                std::fs::copy(entry.join(backup), &target)?;
                if let Ok(mode) = u32::from_str_radix(mode, 8) {
                    set_mode(&target, mode)?;
                }
                restored.push(PathBuf::from(path));
            }
            ["chmod", path, old_mode] => {
                if let Ok(mode) = u32::from_str_radix(old_mode, 8) {
                    set_mode(&root.join(path), mode)?;
                }
                restored.push(PathBuf::from(path));
            }
            _ => {}
        }
    }

    std::fs::remove_dir_all(&entry)?;
    Ok(UndoReport {
        restored,
        journal: Some(entry),
    })
}

fn mode_of(path: &Path) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .ok()
            .map(|meta| meta.permissions().mode() & 0o777)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

fn set_mode(path: &Path, mode: u32) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "pscaf-plan-test-{}-{}",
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

    fn write_op(path: &str, content: &str) -> PlanOp {
        PlanOp::Write {
            path: PathBuf::from(path),
            content: content.to_string(),
            mode: Some(0o644),
        }
    }

    #[test]
    fn metadata_writes_ignore_existing_content_and_undo() {
        let temp = Temp::new();
        std::fs::write(temp.path().join("manifest.jsonc"), "old").unwrap();
        let plan = Plan::new(vec![PlanOp::UpdateMetadata {
            path: PathBuf::from("manifest.jsonc"),
            content: "new\n".to_string(),
        }]);
        let report = plan.apply(temp.path(), &ApplyOptions::default()).unwrap();
        assert_eq!(report.status, ApplyStatus::Applied);
        assert_eq!(
            std::fs::read_to_string(temp.path().join("manifest.jsonc")).unwrap(),
            "new\n"
        );
        undo_last(temp.path(), None).unwrap();
        assert_eq!(
            std::fs::read_to_string(temp.path().join("manifest.jsonc")).unwrap(),
            "old"
        );
    }

    #[test]
    fn applies_and_undoes_a_write() {
        let temp = Temp::new();
        let plan = Plan::new(vec![write_op("a/b.txt", "hello\n")]);
        let report = plan.apply(temp.path(), &ApplyOptions::default()).unwrap();
        assert_eq!(report.status, ApplyStatus::Applied);
        assert_eq!(
            std::fs::read_to_string(temp.path().join("a/b.txt")).unwrap(),
            "hello\n"
        );

        let undo = undo_last(temp.path(), None).unwrap();
        assert_eq!(undo.restored, vec![PathBuf::from("a/b.txt")]);
        assert!(!temp.path().join("a/b.txt").exists());
    }

    #[test]
    fn refuses_modified_targets_without_force() {
        let temp = Temp::new();
        std::fs::write(temp.path().join("file.txt"), "old\n").unwrap();
        let plan = Plan::new(vec![write_op("file.txt", "new\n")]);
        let report = plan.apply(temp.path(), &ApplyOptions::default()).unwrap();
        assert_eq!(report.status, ApplyStatus::Refused);
        assert_eq!(report.conflicts.len(), 1);
        assert_eq!(
            std::fs::read_to_string(temp.path().join("file.txt")).unwrap(),
            "old\n"
        );
    }

    #[test]
    fn force_overwrites_and_undo_restores() {
        let temp = Temp::new();
        std::fs::write(temp.path().join("file.txt"), "old\n").unwrap();
        let plan = Plan::new(vec![write_op("file.txt", "new\n")]);
        let options = ApplyOptions {
            force: true,
            ..ApplyOptions::default()
        };
        let report = plan.apply(temp.path(), &options).unwrap();
        assert_eq!(report.status, ApplyStatus::Applied);
        assert_eq!(
            std::fs::read_to_string(temp.path().join("file.txt")).unwrap(),
            "new\n"
        );
        undo_last(temp.path(), None).unwrap();
        assert_eq!(
            std::fs::read_to_string(temp.path().join("file.txt")).unwrap(),
            "old\n"
        );
    }

    #[test]
    fn dry_run_writes_nothing() {
        let temp = Temp::new();
        let plan = Plan::new(vec![write_op("file.txt", "x\n")]);
        let options = ApplyOptions {
            dry_run: true,
            ..ApplyOptions::default()
        };
        let report = plan.apply(temp.path(), &options).unwrap();
        assert_eq!(report.status, ApplyStatus::DryRun);
        assert!(!temp.path().join("file.txt").exists());
        assert!(!temp.path().join(".pscaf").exists());
    }

    #[test]
    fn rejects_traversal_absolute_and_duplicates() {
        let temp = Temp::new();
        for path in ["../escape.txt", "/abs.txt", "a/./b.txt"] {
            let plan = Plan::new(vec![write_op(path, "x")]);
            assert!(
                plan.apply(temp.path(), &ApplyOptions::default()).is_err(),
                "{path}"
            );
        }
        let plan = Plan::new(vec![write_op("same.txt", "x"), write_op("same.txt", "y")]);
        assert!(plan.apply(temp.path(), &ApplyOptions::default()).is_err());
    }

    #[test]
    fn removes_and_restores() {
        let temp = Temp::new();
        std::fs::write(temp.path().join("gone.txt"), "keep\n").unwrap();
        let plan = Plan::new(vec![PlanOp::Remove {
            path: PathBuf::from("gone.txt"),
        }]);
        let report = plan.apply(temp.path(), &ApplyOptions::default()).unwrap();
        assert_eq!(report.status, ApplyStatus::Applied);
        assert!(!temp.path().join("gone.txt").exists());
        undo_last(temp.path(), None).unwrap();
        assert_eq!(
            std::fs::read_to_string(temp.path().join("gone.txt")).unwrap(),
            "keep\n"
        );
    }

    #[test]
    fn rolls_back_when_a_later_op_fails() {
        let temp = Temp::new();
        // The first op creates a file where the second op needs a directory,
        // so the second write fails after the first one landed.
        let plan = Plan::new(vec![
            write_op("a", "file\n"),
            write_op("a/b.txt", "nested\n"),
        ]);
        let report = plan.apply(temp.path(), &ApplyOptions::default()).unwrap();
        assert_eq!(report.status, ApplyStatus::RolledBack);
        assert!(!temp.path().join("a").exists());
        assert!(report.error.is_some());
    }
}
