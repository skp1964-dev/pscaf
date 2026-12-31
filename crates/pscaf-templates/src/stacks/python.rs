//! mise + uv and mise + pixi Python project stacks.

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, summary, write, ArgSpec, InitRequest, Project,
    Result, Stack, Task, TomlValue,
};

use crate::manuals::{PIXI_MANUAL, UV_MANUAL};
use crate::render::{render, Context, RenderError};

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

const UV_MISE: &str = include_str!("../../../../plugins/stack-python/templates/uv/mise.toml.tmpl");
const UV_PYPROJECT: &str =
    include_str!("../../../../plugins/stack-python/templates/uv/pyproject.toml.tmpl");
const UV_ENV_EXAMPLE: &str =
    include_str!("../../../../plugins/stack-python/templates/uv/.env.example.tmpl");
const UV_GITIGNORE: &str =
    include_str!("../../../../plugins/stack-python/templates/uv/.gitignore.tmpl");
const UV_ENVRC: &str = include_str!("../../../../plugins/stack-python/templates/uv/.envrc.tmpl");
const UV_README: &str =
    include_str!("../../../../plugins/stack-python/templates/uv/README.md.tmpl");
const UV_INIT: &str =
    include_str!("../../../../plugins/stack-python/templates/uv/src/__init__.py.tmpl");
const UV_MAIN: &str =
    include_str!("../../../../plugins/stack-python/templates/uv/src/main.py.tmpl");
const UV_TEST: &str =
    include_str!("../../../../plugins/stack-python/templates/uv/tests/test_basic.py.tmpl");
const UV_HELLO: &str =
    include_str!("../../../../plugins/stack-python/templates/uv/scripts/hello.tmpl");
const UV_PYTHON_VERSION: &str =
    include_str!("../../../../plugins/stack-python/templates/uv/.python-version.tmpl");

fn uv_context(p: &Project) -> Context {
    Context::new()
        .with("name", p.name.clone())
        .with("today", p.today.clone())
        .with("python", p.python.clone())
        .with("python_target", p.python.replace('.', ""))
        .with("create_env", p.create_env)
        .with("tasks", uv_tasks())
}

fn uv_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("uv template: {error}"))
}

fn write_uv(p: &Project) -> Result<()> {
    let context = uv_context(p);
    let files: &[(&str, &str)] = &[
        ("mise.toml", UV_MISE),
        ("pyproject.toml", UV_PYPROJECT),
        (".env.example", UV_ENV_EXAMPLE),
        (".gitignore", UV_GITIGNORE),
        ("README.md", UV_README),
        ("src/__init__.py", UV_INIT),
        ("src/main.py", UV_MAIN),
        ("tests/test_basic.py", UV_TEST),
        ("scripts/hello", UV_HELLO),
        (".python-version", UV_PYTHON_VERSION),
    ];
    for (rel, template) in files {
        let content = render(template, &context).map_err(uv_render_error)?;
        let mode = if *rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    if p.envrc && !p.dir.join(".envrc").exists() {
        let content = render(UV_ENVRC, &context).map_err(uv_render_error)?;
        write(p.dir.as_path(), ".envrc", &content, None)?;
    }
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

const PX_MISE: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/mise.toml.tmpl");
const PX_PIXI: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/pixi.toml.tmpl");
const PX_GITIGNORE: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/.gitignore.tmpl");
const PX_ENV_EXAMPLE: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/.env.example.tmpl");
const PX_ENVRC: &str = include_str!("../../../../plugins/stack-python/templates/pixi/.envrc.tmpl");
const PX_README: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/README.md.tmpl");
const PX_INIT: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/src/__init__.py.tmpl");
const PX_MAIN: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/src/main.py.tmpl");
const PX_TEST: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/tests/test_basic.py.tmpl");
const PX_HELLO: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/scripts/hello.tmpl");
const PX_PYTHON_VERSION: &str =
    include_str!("../../../../plugins/stack-python/templates/pixi/.python-version.tmpl");

fn pixi_context(p: &Project) -> Context {
    let channels = p
        .channels
        .iter()
        .map(|channel| format!("\"{channel}\""))
        .collect::<Vec<_>>()
        .join(", ");
    Context::new()
        .with("name", p.name.clone())
        .with("today", p.today.clone())
        .with("python", p.python.clone())
        .with("python_spec", pixi_python_spec(&p.python))
        .with("channels", channels)
        .with("channels_joined", p.channels.join(", "))
        .with("tasks", pixi_tasks())
}

fn pixi_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("pixi template: {error}"))
}

fn write_pixi(p: &Project) -> Result<()> {
    let context = pixi_context(p);
    let files: &[(&str, &str)] = &[
        ("mise.toml", PX_MISE),
        ("pixi.toml", PX_PIXI),
        (".gitignore", PX_GITIGNORE),
        (".env.example", PX_ENV_EXAMPLE),
        ("README.md", PX_README),
        ("src/__init__.py", PX_INIT),
        ("src/main.py", PX_MAIN),
        ("tests/test_basic.py", PX_TEST),
        ("scripts/hello", PX_HELLO),
        (".python-version", PX_PYTHON_VERSION),
    ];
    for (rel, template) in files {
        let content = render(template, &context).map_err(pixi_render_error)?;
        let mode = if *rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    if p.envrc && !p.dir.join(".envrc").exists() {
        let content = render(PX_ENVRC, &context).map_err(pixi_render_error)?;
        write(p.dir.as_path(), ".envrc", &content, None)?;
    }
    Ok(())
}

/// mise + uv (PyPI packages, standard Python).
pub static UV: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "uv".to_string(),
    summary: "mise + uv (PyPI packages, standard Python)".to_string(),
    manual: UV_MANUAL.to_string(),
    args: Box::new(python_args),
    generate: Box::new(generate_uv),
    detect: Some(Box::new(detect_uv)),
    render: Some(Box::new(write_uv)),
});

/// mise + pixi (conda-forge packages, ML stacks).
pub static PIXI: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "pixi".to_string(),
    summary: "mise + pixi (conda-forge packages, ML stacks)".to_string(),
    manual: PIXI_MANUAL.to_string(),
    args: Box::new(pixi_args),
    generate: Box::new(generate_pixi),
    detect: Some(Box::new(detect_pixi)),
    render: Some(Box::new(write_pixi)),
});
