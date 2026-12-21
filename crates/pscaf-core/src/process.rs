//! Process execution helpers used by the project lifecycle.

use std::path::{Path, PathBuf};

use crate::error::Result;

/// Find an executable on `PATH`, like `shutil.which`.
pub fn which(command: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(command);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Run a command in `cwd`, reporting a failure on stderr.
///
/// With `quiet` the output is captured; otherwise the child inherits the
/// terminal. Returns whether the command exited successfully.
pub fn run(command: &[&str], cwd: &Path, quiet: bool) -> Result<bool> {
    let (program, args) = command
        .split_first()
        .ok_or_else(|| crate::Error::new("empty command"))?;
    let mut child = std::process::Command::new(program);
    child.args(args).current_dir(cwd);
    let success = if quiet {
        child.output()?.status.success()
    } else {
        child.status()?.success()
    };
    if !success {
        eprintln!("⚠️  failed: {}", command.join(" "));
    }
    Ok(success)
}

/// Run a command with both streams discarded, ignoring its exit status.
pub fn run_devnull(command: &[&str], cwd: &Path) -> Result<()> {
    let (program, args) = command
        .split_first()
        .ok_or_else(|| crate::Error::new("empty command"))?;
    std::process::Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    Ok(())
}
