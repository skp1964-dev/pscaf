//! mise + rust-ffi project stack (Rust cdylib + C header).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::RUST_FFI_MANUAL;
use crate::render::{render, Context, RenderError};

fn ffi_tasks() -> String {
    mise_tasks(&[
        ("build", Task::described("cargo build", "Build the Rust FFI library")),
        ("build-debug", Task::described("cargo build", "Build a debug build of the FFI library")),
        ("build-release", Task::described("cargo build --release", "Build a release build of the FFI library")),
        ("run", Task::depending("cargo run --example demo", "Build and run the demo example", &["build"])),
        ("test", Task::depending("cargo test", "Run the FFI library tests", &["build"])),
        ("package", Task::depending("cargo package --allow-dirty", "Create a Cargo package", &["build"])),
        ("install", Task::depending("cargo build --release", "Build release artifacts for installation", &["build-release"])),
        ("clean", Task::described("cargo clean && rm -rf build build-dir .flatpak-builder install ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars", "Remove Cargo build and packaging artifacts")),
    ])
}

fn rust_ffi_args() -> Vec<ArgSpec> {
    vec![ArgSpec::value(
        "rust",
        "rust",
        None,
        "VER",
        Some("latest"),
        "Rust version (default: latest)",
    )]
}

fn detect_rust_ffi(root: &std::path::Path) -> bool {
    let cargo = root.join("Cargo.toml");
    if !cargo.is_file() || root.join("Kbuild").exists() {
        return false;
    }
    if root.join("src/lib.rs").is_file() {
        return true;
    }
    std::fs::read_to_string(&cargo)
        .map(|text| text.contains("crate-type"))
        .unwrap_or(false)
}

fn generate_rust_ffi(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "Cargo.toml")? else {
        return Ok(1);
    };
    let rust = request.text("rust", "latest");
    mark_project(
        &mut project,
        "rust-ffi",
        &[("rust", Some(TomlValue::from(rust.clone())))],
    );
    write_project(&project, &rust)?;
    if !finish(&project, &["cargo", "build"])? {
        return Ok(1);
    }
    summary_project(&project);
    Ok(0)
}

fn render_rust_ffi(p: &Project) -> Result<()> {
    write_project(p, &p.rust)
}

fn summary_project(project: &Project) {
    println!();
    println!(
        "✅ Project '{}' initialized at {} (Rust FFI)",
        project.name,
        project.dir.display()
    );
    println!();
}

const FFI_CARGO: &str =
    include_str!("../../../../plugins/stack-rust-ffi/templates/rust-ffi/Cargo.toml.tmpl");
const FFI_LIB: &str =
    include_str!("../../../../plugins/stack-rust-ffi/templates/rust-ffi/src/lib.rs.tmpl");
const FFI_HEADER: &str =
    include_str!("../../../../plugins/stack-rust-ffi/templates/rust-ffi/include/header.h.tmpl");
const FFI_DEMO: &str =
    include_str!("../../../../plugins/stack-rust-ffi/templates/rust-ffi/examples/demo.rs.tmpl");
const FFI_MISE: &str =
    include_str!("../../../../plugins/stack-rust-ffi/templates/rust-ffi/mise.toml.tmpl");
const FFI_GITIGNORE: &str =
    include_str!("../../../../plugins/stack-rust-ffi/templates/rust-ffi/.gitignore.tmpl");
const FFI_README: &str =
    include_str!("../../../../plugins/stack-rust-ffi/templates/rust-ffi/README.md.tmpl");
const FFI_HELLO: &str =
    include_str!("../../../../plugins/stack-rust-ffi/templates/rust-ffi/scripts/hello.tmpl");

fn ffi_context(p: &Project, rust: &str) -> Context {
    let crate_name = p.name.replace('-', "_");
    let guard = crate_name.to_uppercase();
    Context::new()
        .with("name", p.name.clone())
        .with("crate", crate_name)
        .with("guard", guard)
        .with("rust", rust.to_string())
        .with("tasks", ffi_tasks())
}

fn ffi_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("rust-ffi template: {error}"))
}

fn write_project(p: &Project, rust: &str) -> Result<()> {
    let context = ffi_context(p, rust);
    let name = &p.name;
    let files: Vec<(String, &str)> = vec![
        ("Cargo.toml".to_string(), FFI_CARGO),
        ("src/lib.rs".to_string(), FFI_LIB),
        (format!("include/{name}.h"), FFI_HEADER),
        ("examples/demo.rs".to_string(), FFI_DEMO),
        ("mise.toml".to_string(), FFI_MISE),
        (".gitignore".to_string(), FFI_GITIGNORE),
        ("README.md".to_string(), FFI_README),
        ("scripts/hello".to_string(), FFI_HELLO),
    ];
    for (rel, template) in &files {
        let content = render(template, &context).map_err(ffi_render_error)?;
        let mode = if rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    std::fs::create_dir_all(p.dir.join("src"))?;
    std::fs::create_dir_all(p.dir.join("include"))?;
    std::fs::create_dir_all(p.dir.join("examples"))?;
    Ok(())
}

/// mise + rust-ffi (Rust cdylib + C header).
pub static RUST_FFI: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "rust-ffi".to_string(),
    summary: "mise + rust-ffi (Rust cdylib + C header)".to_string(),
    manual: RUST_FFI_MANUAL.to_string(),
    args: Box::new(rust_ffi_args),
    generate: Box::new(generate_rust_ffi),
    detect: Some(Box::new(detect_rust_ffi)),
    render: Some(Box::new(render_rust_ffi)),
});
