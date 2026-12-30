//! Rendering of mise task tables.

use crate::toml_value::TomlValue;

/// One mise task rendered as a `[tasks.<name>]` table.
#[derive(Clone, Debug)]
pub struct Task {
    pub run: &'static str,
    pub description: Option<&'static str>,
    pub depends: &'static [&'static str],
}

impl Task {
    /// A run-only task.
    pub const fn new(run: &'static str) -> Self {
        Self {
            run,
            description: None,
            depends: &[],
        }
    }

    /// A task with a description.
    pub const fn described(run: &'static str, description: &'static str) -> Self {
        Self {
            run,
            description: Some(description),
            depends: &[],
        }
    }

    /// A task that depends on other tasks.
    pub const fn depending(
        run: &'static str,
        description: &'static str,
        depends: &'static [&'static str],
    ) -> Self {
        Self {
            run,
            description: Some(description),
            depends,
        }
    }
}

/// The default lifecycle tasks appended to every stack's task list.
pub const LIFECYCLE_TASKS: &[(&str, Task)] = &[
    (
        "git-init",
        Task::described("git init", "Initialize a new git repository"),
    ),
    (
        "github-release",
        Task::described(
            "gh release create $VERSION --notes \"Release $VERSION\"",
            "Create a GitHub release",
        ),
    ),
    (
        "version",
        Task::described(
            "bash scripts/sync-version",
            "Sync VERSION into project manifests",
        ),
    ),
    (
        "release-check",
        Task::described(
            "bash scripts/release-check",
            "Check that the tree is ready for a release",
        ),
    ),
];

/// Render ordered mise task tables with descriptions and dependencies.
///
/// The default lifecycle tasks are appended unless the stack already
/// defines tasks of the same name.
pub fn mise_tasks(tasks: &[(&str, Task)]) -> String {
    let mut all: Vec<(&str, Task)> = tasks.to_vec();
    for (name, task) in LIFECYCLE_TASKS {
        if !all.iter().any(|(existing, _)| *existing == *name) {
            all.push((*name, task.clone()));
        }
    }
    let mut blocks = Vec::new();
    for (name, task) in &all {
        let mut lines = vec![format!("[tasks.{name}]")];
        lines.push(format!("run = {}", TomlValue::from(task.run).render()));
        if let Some(description) = task.description {
            lines.push(format!(
                "description = {}",
                TomlValue::from(description).render()
            ));
        }
        if !task.depends.is_empty() {
            let depends: Vec<TomlValue> = task
                .depends
                .iter()
                .map(|dep| TomlValue::from(*dep))
                .collect();
            lines.push(format!("depends = {}", TomlValue::List(depends).render()));
        }
        blocks.push(lines.join("\n"));
    }
    blocks.join("\n\n")
}
