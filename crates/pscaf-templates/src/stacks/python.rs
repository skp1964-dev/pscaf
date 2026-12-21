//! mise + uv and mise + pixi Python project stacks.

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, summary, write, ArgSpec, InitRequest, Project,
    Result, Stack, Task, TomlValue,
};

use crate::manuals::{PIXI_MANUAL, UV_MANUAL};

fn uv_tasks() -> String {
    mise_tasks(&[
        ("install", Task::described("uv sync", "Install Python dependencies with uv")),
        ("build", Task::depending("uv build", "Build the Python package with uv", &["install"])),
        ("build-debug", Task::depending("uv build", "Build a debug-friendly Python package", &["install"])),
        ("build-release", Task::depending("uv build", "Build a release Python package", &["install"])),
        ("run", Task::depending("uv run python -m src.main", "Run the project entry point", &["build"])),
        ("test", Task::depending("pytest", "Run the pytest suite", &["build"])),
        ("lint", Task::depending("ruff check src tests", "Lint sources with ruff", &["install"])),
        ("fmt", Task::depending("ruff format src tests", "Format sources with ruff", &["install"])),
        ("typecheck", Task::depending("mypy src", "Type-check sources with mypy", &["install"])),
        ("package", Task::depending("uv build", "Build distribution packages with uv", &["build"])),
        ("add", Task::described("uv add", "Add a runtime dependency with uv")),
        ("add-dev", Task::described("uv add --dev", "Add a development dependency with uv")),
        ("clean", Task::described(
            "rm -rf build build-dir .flatpak-builder dist build *.egg-info ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars",
            "Remove build, dist and packaging artifacts",
        )),
    ])
}

fn pixi_tasks() -> String {
    mise_tasks(&[
        (
            "install",
            Task::described(
                "pixi install",
                "Create the pixi environment and install dependencies",
            ),
        ),
        (
            "build",
            Task::depending("pixi run build", "Compile the Python sources", &["install"]),
        ),
        (
            "build-debug",
            Task::depending(
                "pixi run build",
                "Compile the Python sources (debug)",
                &["install"],
            ),
        ),
        (
            "build-release",
            Task::depending(
                "pixi run build",
                "Compile the Python sources (release)",
                &["install"],
            ),
        ),
        (
            "run",
            Task::depending("pixi run run", "Run the project entry point", &["build"]),
        ),
        (
            "test",
            Task::depending("pixi run test", "Run the pytest suite", &["build"]),
        ),
        (
            "lint",
            Task::depending("pixi run lint", "Lint sources with ruff", &["install"]),
        ),
        (
            "fmt",
            Task::depending("pixi run fmt", "Format sources with ruff", &["install"]),
        ),
        (
            "package",
            Task::depending(
                "pixi run package",
                "Create a distribution package",
                &["build"],
            ),
        ),
        (
            "clean",
            Task::described("pixi run clean", "Remove build and packaging artifacts"),
        ),
    ])
}

fn python_args() -> Vec<ArgSpec> {
    vec![ArgSpec::value(
        "python",
        "python",
        Some('p'),
        "VER",
        Some("3.12"),
        "Python version to pin (default: 3.12)",
    )]
}

fn pixi_args() -> Vec<ArgSpec> {
    let mut args = python_args();
    args.push(ArgSpec::value(
        "channels",
        "channels",
        Some('c'),
        "LIST",
        Some("conda-forge"),
        "Comma-separated conda channels (default: conda-forge)",
    ));
    args
}

/// Glob a minor-only pin the way pixi wants it: 3.12 -> 3.12.*
fn pixi_python_spec(version: &str) -> String {
    let parts: Vec<&str> = version.split('.').collect();
    if parts.len() == 2
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    {
        format!("{version}.*")
    } else {
        version.to_string()
    }
}

fn detect_uv(root: &std::path::Path) -> bool {
    root.join("pyproject.toml").is_file()
}

fn detect_pixi(root: &std::path::Path) -> bool {
    root.join("pixi.toml").is_file()
}

fn generate_uv(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "mise.toml")? else {
        return Ok(1);
    };
    let python = project.python.clone();
    mark_project(
        &mut project,
        "uv",
        &[("python", Some(TomlValue::from(python)))],
    );
    write_uv(&project)?;
    if !finish(&project, &["uv", "sync"])? {
        return Ok(1);
    }
    summary(&project, "mise + uv");
    Ok(0)
}

fn write_uv(project: &Project) -> Result<()> {
    let p = project;
    let name = &p.name;
    let today = &p.today;
    let python = &p.python;
    let create_env = if p.create_env { "true" } else { "false" };
    let tasks = uv_tasks();
    let python_target = python.replace('.', "");

    write(
        p.dir.as_path(),
        "mise.toml",
        &format!(
            r##"# mise configuration for {name}
# Generated by pscaf init uv on {today}

[tools]
python = "{python}"
uv = "latest"
ruff = "latest"

[env]
# Load .env if present (missing file is ignored)
_.file = ".env"

# Python virtualenv managed by mise + uv
_.python.venv = {{ path = ".venv", create = {create_env} }}

# Project-specific PATH additions
_.path = ["scripts", "bin"]

{tasks}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "pyproject.toml",
        &format!(
            r##"[project]
name = "{name}"
version = "0.1.0"
description = ""
readme = "README.md"
requires-python = ">={python}"
dependencies = []

[build-system]
requires = ["setuptools>=61.0"]
build-backend = "setuptools.build_meta"

[tool.uv]
dev-dependencies = []

[tool.ruff]
target-version = "py{python_target}"
line-length = 100
select = ["E", "F", "I", "UP", "B", "C4", "W", "T20"]
ignore = []

[tool.ruff.lint.isort]
known-first-party = ["src"]

[tool.pytest.ini_options]
addopts = "-q"
testpaths = ["tests"]
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        ".env.example",
        &format!(
            r##"# Environment variables for {name}
# Copy to .env and customize

# APP_ENV=development
# DEBUG=true
# DATABASE_URL=
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        ".gitignore",
        r##"# Python
__pycache__/
*.py[cod]
*.so
.venv/
.pytest_cache/
.coverage
htmlcov/
.mypy_cache/
.ruff_cache/

# Environment
.env
.direnv/
*.env.local

# IDE
.vscode/
.idea/
*.swp
*.swo

# Distribution
dist/
build/
*.egg-info/

# OS
.DS_Store
Thumbs.db
"##,
        None,
    )?;

    if p.envrc && !p.dir.join(".envrc").exists() {
        write(
            p.dir.as_path(),
            ".envrc",
            &format!(
                r##"# direnv configuration for {name}
# Loads the mise environment (tools, .env, .venv) when entering this folder.
if command -v mise &> /dev/null; then
    eval "$(mise hook-env)"
fi
"##
            ),
            None,
        )?;
    }

    write(
        p.dir.as_path(),
        "README.md",
        &format!(
            r##"# {name}

Python {python} project initialized with mise + uv.

## Quick start

```bash
mise trust     # allow mise.toml to run (once)
mise install   # install python, uv, ruff
mise run install  # install dependencies from pyproject.toml
```

## Structure

- `mise.toml` — tool versions, environment, tasks
- `pyproject.toml` — project metadata, dependencies (uv)
- `.env` — local environment variables (copy from .env.example)
- `.envrc` — direnv: loads the environment on cd
- `src/` — source code (add your package here)
- `tests/` — tests (pytest)
- `scripts/` — executable scripts (on PATH when in project)

## Commands

| Task | Command |
|------|---------|
| Install deps | `mise run install` |
| Run tests | `mise run test` |
| Lint | `mise run lint` |
| Format | `mise run fmt` |
| Shell with env | `mise shell` |
| Run arbitrary cmd | `mise exec -- <cmd>` |

## Adding dependencies

```bash
mise run add pandas        # runtime dep (uv add)
mise run add-dev pytest    # dev dep (uv add --dev)
```
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "src/__init__.py",
        &format!(
            r##""""{name} package."""
__version__ = "0.1.0"
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "src/main.py",
        &format!(
            r##""""Entry point for {name}."""


def main() -> None:
    print("Hello from {name}")


if __name__ == "__main__":
    main()
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "tests/test_basic.py",
        r##"import sys

"""Basic test to verify setup."""

def test_python_version():
    """Verify we're running a Python 3.x version."""
    major, minor = sys.version_info[:2]
    assert major >= 3, f"Expected Python 3+, got {major}.{minor}"
"##,
        None,
    )?;

    write(
        p.dir.as_path(),
        "scripts/hello",
        r##"#!/usr/bin/env python3
"""Sample executable script."""
import sys

def main():
    print(f"Hello from {sys.executable}")
    print(f"Python {sys.version}")

if __name__ == "__main__":
    main()
"##,
        Some(0o755),
    )?;

    write(
        p.dir.as_path(),
        ".python-version",
        &format!("{python}\n"),
        None,
    )?;
    Ok(())
}

fn generate_pixi(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "pixi.toml")? else {
        return Ok(1);
    };
    let python = project.python.clone();
    let channels = project.channels.clone();
    mark_project(
        &mut project,
        "pixi",
        &[
            ("python", Some(TomlValue::from(python))),
            ("channels", Some(TomlValue::from(channels))),
        ],
    );
    write_pixi(&project)?;
    if !finish(&project, &["pixi", "install"])? {
        return Ok(1);
    }
    summary(&project, "mise + pixi");
    Ok(0)
}

fn write_pixi(project: &Project) -> Result<()> {
    let p = project;
    let name = &p.name;
    let today = &p.today;
    let python = &p.python;
    let tasks = pixi_tasks();

    write(
        p.dir.as_path(),
        "mise.toml",
        &format!(
            r##"# mise configuration for {name} (pixi project)
# Generated by pscaf init pixi on {today}

[tools]
pixi = "latest"
ruff = "latest"

[env]
# Load .env if present
_.file = ".env"

# Project PATH additions
_.path = ["scripts", "bin"]

{tasks}
"##
        ),
        None,
    )?;

    let channels = p
        .channels
        .iter()
        .map(|channel| format!("\"{channel}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let channels_joined = p.channels.join(", ");
    let python_spec = pixi_python_spec(python);
    write(
        p.dir.as_path(),
        "pixi.toml",
        &format!(
            r##"[workspace]
name = "{name}"
version = "0.1.0"
description = ""
channels = [{channels}]
platforms = ["linux-64", "osx-64", "osx-arm64", "win-64"]

[dependencies]
python = "{python_spec}"
pip = "*"
pytest = "*"
ruff = "*"
mypy = "*"

[tasks]
build = "python -m compileall src"
build-debug = "python -m compileall src"
build-release = "python -m compileall src"
run = "python -m src.main"
test = "pytest"
lint = "ruff check src tests"
fmt = "ruff format src tests"
typecheck = "mypy src"
package = "python -m compileall src"
clean = "rm -rf build build-dir .flatpak-builder dist ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars"

[feature]
# Example optional features (uncomment and customize)
# jupyter = {{ dependencies = {{ "jupyterlab" = "*" }} }}
# ml = {{ dependencies = {{ "numpy" = "*", "pandas" = "*", "scikit-learn" = "*" }} }}
# cuda = {{ dependencies = {{ "cudatoolkit" = "12", "cudnn" = "9" }}, platforms = ["linux-64"] }}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        ".gitignore",
        r##"# Pixi
.pixi/

# Python
__pycache__/
*.py[cod]
*.so
.pytest_cache/
.coverage
htmlcov/
.mypy_cache/
.ruff_cache/

# Environment
.env
.direnv/
*.env.local

# IDE
.vscode/
.idea/
*.swp
*.swo

# Distribution
dist/
build/
*.egg-info/

# OS
.DS_Store
Thumbs.db
"##,
        None,
    )?;

    write(
        p.dir.as_path(),
        ".env.example",
        &format!(
            r##"# Environment variables for {name}
# Copy to .env and customize

# APP_ENV=development
# DEBUG=true
"##
        ),
        None,
    )?;

    if p.envrc && !p.dir.join(".envrc").exists() {
        write(
            p.dir.as_path(),
            ".envrc",
            &format!(
                r##"# direnv configuration for {name}
# Loads the mise tools and the pixi environment when entering this folder.
if command -v mise &> /dev/null; then
    eval "$(mise hook-env)"
fi
if command -v pixi &> /dev/null; then
    eval "$(pixi shell-hook 2>/dev/null)"
fi
"##
            ),
            None,
        )?;
    }

    write(
        p.dir.as_path(),
        "README.md",
        &format!(
            r##"# {name}

Pixi + mise project with Python {python} on {channels_joined}.

## Quick start

```bash
mise trust     # allow mise.toml to run (once)
mise install   # install pixi, ruff
pixi install   # create conda env and install deps
```

## Structure

- `mise.toml` — mise tools (pixi, ruff), env, PATH
- `pixi.toml` — conda packages, tasks, features
- `pixi.lock` — locked dependencies (commit this)
- `.env` — local environment variables (copy from .env.example)
- `.envrc` — direnv: loads the environment on cd
- `src/` — source code
- `tests/` — tests (pytest)
- `scripts/` — executable scripts (on PATH when in project)

## Commands

| Action | Command |
|--------|---------|
| Install deps | `pixi install` |
| Run tests | `pixi run test` or `mise run test` |
| Lint | `pixi run lint` or `mise run lint` |
| Format | `pixi run fmt` or `mise run fmt` |
| Type-check | `pixi run typecheck` or `mise run typecheck` |
| Add dep | `pixi add numpy` |
| Add dev dep | `pixi add --feature dev pytest` |
| Shell with env | `pixi shell` |

## Features

Optional feature sets (enable with `pixi install -f <name>`):

| Feature | Description |
|---------|-------------|
| `jupyter` | JupyterLab + notebooks |
| `ml` | numpy, pandas, scikit-learn |
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "src/__init__.py",
        &format!(
            r##""""{name} package."""
__version__ = "0.1.0"
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "src/main.py",
        &format!(
            r##""""Entry point for {name}."""


def main() -> None:
    print("Hello from {name}")


if __name__ == "__main__":
    main()
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "tests/test_basic.py",
        r##"import os
import sys

"""Basic test to verify pixi environment."""

def test_python_version():
    """Verify we're running a Python 3.x version."""
    major, minor = sys.version_info[:2]
    assert major >= 3, f"Expected Python 3+, got {major}.{minor}"

def test_conda_env():
    """Verify we're in a conda/pixi environment."""
    # pixi sets CONDA_PREFIX
    assert "CONDA_PREFIX" in os.environ
"##,
        None,
    )?;

    write(
        p.dir.as_path(),
        "scripts/hello",
        r##"#!/usr/bin/env python3
"""Sample executable script."""
import sys
import platform

def main():
    print("Hello from pixi environment")
    print(f"Python: {sys.version}")
    print(f"Platform: {platform.platform()}")
    print(f"CONDA_PREFIX: {__import__('os').environ.get('CONDA_PREFIX', 'not set')}")

if __name__ == "__main__":
    main()
"##,
        Some(0o755),
    )?;

    write(
        p.dir.as_path(),
        ".python-version",
        &format!("{python}\n"),
        None,
    )?;
    Ok(())
}

/// mise + uv (PyPI packages, standard Python).
pub static UV: Stack = Stack {
    name: "uv",
    summary: "mise + uv (PyPI packages, standard Python)",
    manual: UV_MANUAL,
    args: python_args,
    generate: generate_uv,
    detect: Some(detect_uv),
    render: Some(write_uv),
};

/// mise + pixi (conda-forge packages, ML stacks).
pub static PIXI: Stack = Stack {
    name: "pixi",
    summary: "mise + pixi (conda-forge packages, ML stacks)",
    manual: PIXI_MANUAL,
    args: pixi_args,
    generate: generate_pixi,
    detect: Some(detect_pixi),
    render: Some(write_pixi),
};
