//! Build a [`Stack`] from a [`PluginManifest::StackDecl`](pscaf_manifest::StackDecl)
//! and a plugin root path.
//!
//! This enables manifest-driven stack generation: instead of compiled-in
//! `fn()` closures, a stack's templates live on disk and are rendered by
//! the host's template engine. External plugins and future bundled plugins
//! use this path; compiled-in stacks remain for byte-exact parity with the
//! Python reference.

use std::path::{Path, PathBuf};

use pscaf_core::{lifecycle, project, stack::Stack, InitRequest, Project, Result};
use pscaf_manifest::plugin::StackDecl;

/// Build a [`Stack`] from a manifest stack declaration and plugin root.
///
/// The generated `Stack` renders templates from `<root>/<templates>/`
/// into the project directory, using the host's template engine.
pub fn plugin_stack(decl: &StackDecl, root: &Path) -> Stack {
    let name = decl.name.clone();
    let summary = decl.summary.clone();
    let manual = decl.manual.clone().unwrap_or_default();
    let templates_dir = root.join(&decl.templates);
    let marker = decl.marker.clone();
    let marker_for_detect = marker.clone();
    let render_templates = templates_dir.clone();

    Stack {
        name: name.clone(),
        summary,
        manual,
        args: Box::new(Vec::new),
        generate: Box::new(move |request| {
            run_plugin_stack(request, &name, &templates_dir, &marker)
        }),
        detect: Some(Box::new(move |root| {
            detect_marker(root, &marker_for_detect)
        })),
        render: Some(Box::new(move |project| {
            render_plugin_templates(project, &render_templates)
        })),
    }
}

/// Detect a project of this stack by checking for the marker file.
fn detect_marker(root: &Path, marker: &str) -> bool {
    root.join(marker).exists()
}

/// Run the manifest-driven stack generator.
fn run_plugin_stack(
    request: &InitRequest,
    stack_name: &str,
    templates_dir: &Path,
    marker: &str,
) -> Result<i32> {
    let Some(mut project) = project::prepare(request, marker)? else {
        return Ok(1);
    };

    project::mark_project(&mut project, stack_name, &[]);

    render_plugin_templates(&project, templates_dir)?;

    // `true` is a no-op environment command; manifest-driven stacks do not
    // declare a stack-specific environment command yet.
    if !lifecycle::finish(&project, &["true"])? {
        return Ok(1);
    }

    println!();
    println!(
        "✅ Project '{}' initialized at {} ({stack_name})",
        project.name,
        project.dir.display()
    );
    println!();

    Ok(0)
}

/// Render all templates from `templates_dir` into `project.dir`.
///
/// Files ending in `.tmpl` are rendered through the host's template engine
/// and written with the `.tmpl` suffix stripped. All other files are copied
/// verbatim. File permissions (executable bit) are preserved.
fn render_plugin_templates(project: &Project, templates_dir: &Path) -> Result<()> {
    if !templates_dir.is_dir() {
        return Ok(());
    }

    let context = build_context(project);

    for entry in walk_dir(templates_dir)? {
        let rel = entry
            .strip_prefix(templates_dir)
            .map_err(|e| pscaf_core::Error::new(format!("{e}")))?;

        let target_rel = if rel.extension().is_some_and(|ext| ext == "tmpl") {
            rel.with_extension("")
        } else {
            rel.to_path_buf()
        };

        let target_path = project.dir.join(&target_rel);
        if let Some(parent) = target_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let metadata = std::fs::metadata(&entry)
            .map_err(|e| pscaf_core::Error::new(format!("cannot read {entry:?}: {e}")))?;

        if rel.extension().is_some_and(|ext| ext == "tmpl") {
            let template = std::fs::read_to_string(&entry)
                .map_err(|e| pscaf_core::Error::new(format!("cannot read {entry:?}: {e}")))?;
            let content = crate::render::render(&template, &context)
                .map_err(|e| pscaf_core::Error::new(format!("template error for {rel:?}: {e}")))?;
            std::fs::write(&target_path, content).map_err(|e| {
                pscaf_core::Error::new(format!("cannot write {target_path:?}: {e}"))
            })?;
        } else {
            std::fs::copy(&entry, &target_path).map_err(|e| {
                pscaf_core::Error::new(format!("cannot copy {entry:?} to {target_path:?}: {e}"))
            })?;
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = metadata.permissions().mode();
            if mode & 0o111 != 0 {
                std::fs::set_permissions(&target_path, std::fs::Permissions::from_mode(mode))?;
            }
        }
    }

    Ok(())
}

/// Recursively collect all files under `dir`, sorted for determinism.
fn walk_dir(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = Vec::new();
    collect_files(dir, &mut files)?;
    files.sort();
    Ok(files)
}

fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<std::fs::DirEntry> = std::fs::read_dir(dir)
        .map_err(|e| pscaf_core::Error::new(format!("cannot read {dir:?}: {e}")))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let metadata = entry
            .metadata()
            .map_err(|e| pscaf_core::Error::new(format!("cannot stat {path:?}: {e}")))?;
        if metadata.is_dir() {
            collect_files(&path, files)?;
        } else {
            files.push(path);
        }
    }
    Ok(())
}

/// Build the template render context from a [`Project`].
fn build_context(project: &Project) -> crate::render::Context {
    let mut ctx = crate::render::Context::new();
    ctx = ctx.with("name", project.name.as_str());
    ctx = ctx.with("today", project.today.as_str());
    ctx = ctx.with("rust", project.rust.as_str());
    ctx = ctx.with("python", project.python.as_str());
    ctx = ctx.with("node", project.node.as_str());
    ctx = ctx.with("create_env", project.create_env);
    ctx = ctx.with("expo", project.expo);
    ctx = ctx.with("typescript", false);
    ctx = ctx.with("tasks", "");
    ctx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_stack_has_declared_fields() {
        let decl = StackDecl {
            name: "test-stack".to_string(),
            summary: "a test stack".to_string(),
            marker: "mise.toml".to_string(),
            options_schema: None,
            detect: vec![],
            templates: "templates".to_string(),
            manual: None,
        };
        let stack = plugin_stack(&decl, Path::new("."));
        assert_eq!(stack.name, "test-stack");
        assert_eq!(stack.summary, "a test stack");
        assert!(!stack.detects(Path::new("/tmp/nonexistent")));
    }

    #[test]
    fn detect_marker_works() {
        // /tmp/foo/Cargo.toml does not exist, so marker check returns false
        assert!(!detect_marker(Path::new("/tmp/foo"), "Cargo.toml"));
        // Path doesn't exist at all
        assert!(!detect_marker(
            Path::new("/tmp/does_not_exist_xyz"),
            "Cargo.toml"
        ));
    }
}
