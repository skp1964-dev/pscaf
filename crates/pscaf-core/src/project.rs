//! The project being scaffolded, and the filesystem helpers around it.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use crate::arg::InitRequest;
use crate::error::Result;
use crate::toml_value::TomlValue;

/// A project being scaffolded.
#[derive(Debug)]
pub struct Project {
    pub name: String,
    pub dir: PathBuf,
    pub python: String,
    pub node: String,
    pub channels: Vec<String>,
    pub create_env: bool,
    pub yes: bool,
    pub git: bool,
    pub envrc: bool,
    pub pkg: Option<String>,
    pub stack: Option<String>,
    /// Metadata options in declaration order.
    pub options: Vec<(String, TomlValue)>,
    /// Local date, `YYYY-MM-DD`.
    pub today: String,
}

impl Project {
    /// Build the project for an already-resolved target directory.
    pub fn new(dir: PathBuf, request: &InitRequest) -> Self {
        let name = dir
            .file_name()
            .map(|part| part.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self {
            name,
            dir,
            python: request.text("python", "3.12"),
            node: request.text("node", "22"),
            channels: split_channels(&request.text("channels", "conda-forge")),
            create_env: !request.no_venv,
            yes: request.yes,
            git: !request.nogit,
            envrc: request.envrc,
            pkg: request.pkg.clone(),
            stack: None,
            options: Vec::new(),
            today: chrono::Local::now().format("%Y-%m-%d").to_string(),
        }
    }
}

/// Record the stack and generation options for the metadata block.
pub fn mark_project(project: &mut Project, stack: &str, options: &[(&str, Option<TomlValue>)]) {
    project.stack = Some(stack.to_string());
    project.options = options
        .iter()
        .filter_map(|(key, value)| value.clone().map(|value| (key.to_string(), value)))
        .collect();
}

/// Resolve the target directory and create it.
///
/// `marker` is the stack's config file; its presence means the directory is
/// already a project. Returns `None` when the run was aborted.
pub fn prepare(request: &InitRequest, marker: &str) -> Result<Option<Project>> {
    let cwd = std::env::current_dir()?;
    let name = request.name();
    let target = if name == "." {
        cwd.clone()
    } else {
        let path = PathBuf::from(name);
        if path.is_absolute() {
            path
        } else {
            cwd.join(path)
        }
    };

    if target.join(marker).exists() {
        eprintln!("{marker} already exists in {} — aborting", target.display());
        return Ok(None);
    }

    if target != cwd {
        if target.exists() {
            eprintln!("Directory {} already exists — aborting", target.display());
            return Ok(None);
        }
        if !request.yes
            && !confirm(&format!(
                "Create and initialize {}? [Y/n] ",
                target.display()
            ))
        {
            println!("Aborted");
            return Ok(None);
        }
        std::fs::create_dir_all(&target)?;
    }

    Ok(Some(Project::new(target, request)))
}

/// Ask a yes/no question; end of input means yes, like the reference.
pub fn confirm(prompt: &str) -> bool {
    print!("{prompt}");
    let _ = io::stdout().flush();
    let mut answer = String::new();
    match io::stdin().lock().read_line(&mut answer) {
        Ok(0) => true,
        Ok(_) => {
            let answer = answer.trim().to_lowercase();
            answer != "n" && answer != "no"
        }
        Err(_) => true,
    }
}

/// Split a comma-separated channel list, dropping empty entries.
pub fn split_channels(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|channel| !channel.is_empty())
        .map(str::to_string)
        .collect()
}

/// Write a project file, creating parents and applying an optional mode.
pub fn write(root: &Path, rel: &str, content: &str, mode: Option<u32>) -> Result<()> {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, content)?;
    if let Some(mode) = mode {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))?;
        }
        #[cfg(not(unix))]
        {
            let _ = mode;
        }
    }
    Ok(())
}

#[cfg(test)]
mod split_tests {
    use super::split_channels;

    #[test]
    fn splits_trims_and_drops_empty() {
        assert_eq!(split_channels("a, b ,,c"), ["a", "b", "c"]);
        assert_eq!(split_channels(""), Vec::<String>::new());
    }
}
