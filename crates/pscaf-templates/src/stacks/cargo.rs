//! mise + cargo project stack (basic Rust binary).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::CARGO_MANUAL;
use crate::render::{render, Context, RenderError};

fn cargo_tasks() -> String {
    mise_tasks(&[
        ("install", Task::described("cargo fetch", "Fetch Cargo dependencies")),
        ("build", Task::depending("cargo build", "Build the crate", &["install"])),
        ("build-debug", Task::depending("cargo build", "Build a debug build of the crate", &["install"])),
        ("build-release", Task::depending("cargo build --release", "Build a release build of the crate", &["install"])),
        ("run", Task::depending("cargo run", "Build and run the binary", &["build"])),
        ("test", Task::depending("cargo test", "Run the Cargo test suite", &["build"])),
        ("lint", Task::depending("cargo clippy --all-targets", "Lint the crate with Clippy", &["build"])),
        ("fmt", Task::depending("cargo fmt", "Format Rust sources with rustfmt", &["install"])),
        ("check", Task::depending("cargo check", "Type-check the crate without building binaries", &["install"])),
        ("package", Task::depending("cargo package --allow-dirty", "Create a Cargo package", &["build"])),
        ("add", Task::described("cargo add", "Add a dependency to Cargo.toml")),
        ("clean", Task::described("cargo clean && rm -rf build build-dir .flatpak-builder install dist ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars", "Remove Cargo build and packaging artifacts")),
    ])
}

fn cargo_args() -> Vec<ArgSpec> {
    vec![ArgSpec::value(
        "rust",
        "rust",
        None,
        "VER",
        Some("latest"),
        "Rust version pinned in mise.toml (default: latest)",
    )]
}

fn detect_cargo(root: &std::path::Path) -> bool {
    let cargo = root.join("Cargo.toml");
    if !cargo.is_file() || root.join("Kbuild").exists() {
        return false;
    }
    if root.join("src/main.rs").is_file() {
        return true;
    }
    !root.join("src/lib.rs").is_file()
}

fn render_cargo(p: &Project) -> Result<()> {
    write_project(p, &p.rust)
}

fn generate_cargo(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "Cargo.toml")? else {
        return Ok(1);
    };
    let rust = request.text("rust", "latest");
    mark_project(
        &mut project,
        "cargo",
        &[("rust", Some(TomlValue::from(rust.clone())))],
    );
    write_project(&project, &rust)?;
    if !finish(&project, &["cargo", "build"])? {
        return Ok(1);
    }
    summary_project(&project, &rust);
    Ok(0)
}

fn summary_project(project: &Project, rust: &str) {
    println!();
    println!(
        "✅ Project '{}' initialized at {} (mise + cargo)",
        project.name,
        project.dir.display()
    );
    println!("   Rust: {rust}");
    println!(
        "   Environment: {}",
        if project.create_env {
            "created"
        } else {
            "skipped"
        }
    );
    println!();
    println!("Next steps:");
    println!("  cd {}", project.dir.display());
    println!("  mise trust && mise install");
    println!("  mise run build");
    println!();
}

/// Files rendered from the bundled plugin templates.
const TEMPLATES: &[(&str, &str)] = &[
    (
        "mise.toml",
        include_str!("../../../../plugins/stack-cargo/templates/cargo/mise.toml.tmpl"),
    ),
    (
        "Cargo.toml",
        include_str!("../../../../plugins/stack-cargo/templates/cargo/Cargo.toml.tmpl"),
    ),
    (
        "src/main.rs",
        include_str!("../../../../plugins/stack-cargo/templates/cargo/src/main.rs.tmpl"),
    ),
    (
        ".env.example",
        include_str!("../../../../plugins/stack-cargo/templates/cargo/.env.example.tmpl"),
    ),
    (
        ".gitignore",
        include_str!("../../../../plugins/stack-cargo/templates/cargo/.gitignore.tmpl"),
    ),
    (
        "README.md",
        include_str!("../../../../plugins/stack-cargo/templates/cargo/README.md.tmpl"),
    ),
    (
        "scripts/hello",
        include_str!("../../../../plugins/stack-cargo/templates/cargo/scripts/hello.tmpl"),
    ),
];

const ENVRC_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-cargo/templates/cargo/.envrc.tmpl");

fn cargo_context(p: &Project, rust: &str) -> Context {
    Context::new()
        .with("name", p.name.clone())
        .with("today", p.today.clone())
        .with("rust", rust.to_string())
        .with("tasks", cargo_tasks())
}

fn render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("cargo template: {error}"))
}

fn write_project(p: &Project, rust: &str) -> Result<()> {
    let context = cargo_context(p, rust);
    for (rel, template) in TEMPLATES {
        let content = render(template, &context).map_err(render_error)?;
        let mode = if *rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    if p.envrc && !p.dir.join(".envrc").exists() {
        let content = render(ENVRC_TEMPLATE, &context).map_err(render_error)?;
        write(p.dir.as_path(), ".envrc", &content, None)?;
    }
    std::fs::create_dir_all(p.dir.join("src"))?;
    Ok(())
}

/// mise + cargo (basic Rust project).
pub static CARGO: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "cargo".to_string(),
    summary: "mise + cargo (basic Rust project)".to_string(),
    manual: CARGO_MANUAL.to_string(),
    args: Box::new(cargo_args),
    generate: Box::new(generate_cargo),
    detect: Some(Box::new(detect_cargo)),
    render: Some(Box::new(render_cargo)),
});
