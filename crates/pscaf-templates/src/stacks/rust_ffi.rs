//! mise + rust-ffi project stack (Rust cdylib + C header).

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::RUST_FFI_MANUAL;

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

fn write_project(p: &Project, rust: &str) -> Result<()> {
    let name = p.name.clone();
    // Rust crate names cannot use hyphens in identifiers; use underscores.
    let crate_name = name.replace('-', "_");
    let guard = crate_name.to_uppercase();
    let block = ffi_tasks();

    write(
        p.dir.as_path(),
        "Cargo.toml",
        &format!(
            r##"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"

[lib]
name = "{crate_name}"
crate-type = ["cdylib", "staticlib"]

[dependencies]
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "src/lib.rs",
        &format!(
            r##"#[no_mangle]
pub extern "C" fn {crate_name}_add(a: i32, b: i32) -> i32 {{
    a + b
}}

#[cfg(test)]
mod tests {{
    use super::*;
    #[test]
    fn it_adds() {{
        assert_eq!({crate_name}_add(2, 3), 5);
    }}
}}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        &format!("include/{name}.h"),
        &format!(
            r##"#ifndef {guard}_H
#define {guard}_H

#include <stdint.h>

int32_t {crate_name}_add(int32_t a, int32_t b);

#endif
"##
        ),
        None,
    )?;

    // The first demo would import the crate by name; overwrite it with the
    // simpler version, like the reference does.
    write(
        p.dir.as_path(),
        "examples/demo.rs",
        &format!(
            r##"fn main() {{
    println!("2 + 3 = {{}}", {crate_name}_add(2, 3));
}}

use {crate_name}::{crate_name}_add;
"##
        ),
        None,
    )?;
    write(
        p.dir.as_path(),
        "examples/demo.rs",
        "fn main() {
    println!(\"Rust FFI demo\");
}
",
        None,
    )?;

    write(
        p.dir.as_path(),
        "mise.toml",
        &format!(
            r##"# mise configuration for {name}
[tools]
rust = "{rust}"

{block}
"##
        ),
        None,
    )?;

    write(p.dir.as_path(), ".gitignore", "target/\ninstall/\n", None)?;
    write(
        p.dir.as_path(),
        "README.md",
        &format!("# {name}\n\nRust FFI crate.\n"),
        None,
    )?;
    write(
        p.dir.as_path(),
        "scripts/hello",
        "#!/usr/bin/env bash\necho hello\n",
        Some(0o755),
    )?;
    std::fs::create_dir_all(p.dir.join("src"))?;
    std::fs::create_dir_all(p.dir.join("include"))?;
    std::fs::create_dir_all(p.dir.join("examples"))?;
    Ok(())
}

/// mise + rust-ffi (Rust cdylib + C header).
pub static RUST_FFI: Stack = Stack {
    name: "rust-ffi",
    summary: "mise + rust-ffi (Rust cdylib + C header)",
    manual: RUST_FFI_MANUAL,
    args: rust_ffi_args,
    generate: generate_rust_ffi,
    detect: Some(detect_rust_ffi),
    render: Some(render_rust_ffi),
};
