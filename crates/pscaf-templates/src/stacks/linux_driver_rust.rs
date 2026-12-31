//! Out-of-tree Linux kernel module stack (Rust).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::LINUX_DRIVER_RUST_MANUAL;
use crate::render::{render, Context, RenderError};

fn tasks() -> String {
    mise_tasks(&[
        (
            "build",
            Task::described("make || true", "Build the Rust kernel module"),
        ),
        (
            "build-debug",
            Task::described(
                "make || true",
                "Build a debug variant of the Rust kernel module",
            ),
        ),
        (
            "build-release",
            Task::described(
                "make || true",
                "Build a release variant of the Rust kernel module",
            ),
        ),
        (
            "run",
            Task::depending(
                "echo 'load: sudo insmod app.ko'",
                "Show the module load hint",
                &["build"],
            ),
        ),
        (
            "load",
            Task::depending(
                "echo 'load: sudo insmod app.ko'",
                "Show the module load hint",
                &["build"],
            ),
        ),
        (
            "unload",
            Task::described(
                "echo 'unload: sudo rmmod app'",
                "Show the module unload hint",
            ),
        ),
        (
            "test",
            Task::depending(
                "true",
                "Placeholder test task (no host test harness)",
                &["build"],
            ),
        ),
        (
            "package",
            Task::depending(
                "make || true",
                "Build module artifacts for packaging",
                &["build"],
            ),
        ),
        (
            "install",
            Task::depending(
                "echo 'install not automated'",
                "Report manual installation instructions",
                &["build"],
            ),
        ),
        (
            "clean",
            Task::described("make clean || true", "Remove kernel module build artifacts"),
        ),
    ])
}

fn linux_driver_rust_args() -> Vec<ArgSpec> {
    vec![
        ArgSpec::value(
            "module_name",
            "name",
            None,
            "MODULE",
            None,
            "Kernel module name (default: project name)",
        ),
        ArgSpec::value(
            "kernel",
            "kernel",
            None,
            "PATH",
            None,
            "Kernel build tree (KDIR) override",
        ),
    ]
}

/// Replace everything that is not alphanumeric or an underscore with `_`.
fn sanitize_module(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Python-style `str.capitalize`: first character upper, the rest lower.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let mut out: String = first.to_uppercase().collect();
            out.push_str(&chars.as_str().to_lowercase());
            out
        }
    }
}

fn detect_linux_driver_rust(root: &std::path::Path) -> bool {
    root.join("Kbuild").is_file() && root.join("src/lib.rs").is_file()
}

fn render_linux_driver_rust(p: &Project) -> Result<()> {
    let module = p
        .module_name
        .clone()
        .unwrap_or_else(|| sanitize_module(&p.name));
    write_project(p, &module, p.kernel.as_deref())
}

fn generate_linux_driver_rust(request: &InitRequest) -> Result<i32> {
    let mut project = match prepare(request, "Makefile")? {
        Some(project) => project,
        None => return Ok(1),
    };
    let module_name = sanitize_module(
        &request
            .optional_text("module_name")
            .unwrap_or_else(|| project.name.clone()),
    );
    let kernel = request.optional_text("kernel");
    project.create_env = false;
    let mut options: Vec<(&str, Option<TomlValue>)> =
        vec![("module_name", Some(TomlValue::from(module_name.clone())))];
    if let Some(kernel) = kernel.clone() {
        options.push(("kernel", Some(TomlValue::from(kernel))));
    }
    mark_project(&mut project, "linux-driver-rust", &options);
    write_project(&project, &module_name, kernel.as_deref())?;
    if !finish(&project, &[])? {
        return Ok(1);
    }
    summary_project(&project, &module_name);
    Ok(0)
}

fn summary_project(project: &Project, module: &str) {
    println!();
    println!(
        "✅ Project '{}' initialized at {} (linux kernel module, Rust)",
        project.name,
        project.dir.display()
    );
    println!("   Module: {module}");
    println!();
}

const LDR_MAKEFILE: &str = include_str!(
    "../../../../plugins/stack-linux-driver-rust/templates/linux-driver-rust/Makefile.tmpl"
);
const LDR_KBUILD: &str = include_str!(
    "../../../../plugins/stack-linux-driver-rust/templates/linux-driver-rust/Kbuild.tmpl"
);
const LDR_LIB: &str = include_str!(
    "../../../../plugins/stack-linux-driver-rust/templates/linux-driver-rust/src/lib.rs.tmpl"
);
const LDR_CARGO: &str = include_str!(
    "../../../../plugins/stack-linux-driver-rust/templates/linux-driver-rust/Cargo.toml.tmpl"
);
const LDR_MISE: &str = include_str!(
    "../../../../plugins/stack-linux-driver-rust/templates/linux-driver-rust/mise.toml.tmpl"
);
const LDR_GITIGNORE: &str = include_str!(
    "../../../../plugins/stack-linux-driver-rust/templates/linux-driver-rust/.gitignore.tmpl"
);
const LDR_README: &str = include_str!(
    "../../../../plugins/stack-linux-driver-rust/templates/linux-driver-rust/README.md.tmpl"
);
const LDR_LOAD: &str = include_str!(
    "../../../../plugins/stack-linux-driver-rust/templates/linux-driver-rust/scripts/load.tmpl"
);
const LDR_UNLOAD: &str = include_str!(
    "../../../../plugins/stack-linux-driver-rust/templates/linux-driver-rust/scripts/unload.tmpl"
);

fn driver_context(p: &Project, module: &str, kernel: Option<&str>) -> Context {
    let kdir = kernel.unwrap_or("/lib/modules/$(shell uname -r)/build");
    Context::new()
        .with("name", p.name.clone())
        .with("today", p.today.clone())
        .with("mod", module.to_string())
        .with("type_name", capitalize(module))
        .with("kdir", kdir.to_string())
        .with("tasks", tasks())
}

fn driver_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("linux-driver-rust template: {error}"))
}

fn write_project(p: &Project, module: &str, kernel: Option<&str>) -> Result<()> {
    let context = driver_context(p, module, kernel);
    let files: Vec<(String, &str)> = vec![
        ("Makefile".to_string(), LDR_MAKEFILE),
        ("Kbuild".to_string(), LDR_KBUILD),
        ("src/lib.rs".to_string(), LDR_LIB),
        ("Cargo.toml".to_string(), LDR_CARGO),
        ("mise.toml".to_string(), LDR_MISE),
        (".gitignore".to_string(), LDR_GITIGNORE),
        ("README.md".to_string(), LDR_README),
        ("scripts/load".to_string(), LDR_LOAD),
        ("scripts/unload".to_string(), LDR_UNLOAD),
    ];
    for (rel, template) in &files {
        let content = render(template, &context).map_err(driver_render_error)?;
        let mode = if rel.starts_with("scripts/") {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    std::fs::create_dir_all(p.dir.join("src"))?;
    Ok(())
}

/// mise + linux-driver-rust (out-of-tree kernel module, Rust).
pub static LINUX_DRIVER_RUST: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "linux-driver-rust".to_string(),
    summary: "mise + linux-driver-rust (out-of-tree kernel module, Rust)".to_string(),
    manual: LINUX_DRIVER_RUST_MANUAL.to_string(),
    args: Box::new(linux_driver_rust_args),
    generate: Box::new(generate_linux_driver_rust),
    detect: Some(Box::new(detect_linux_driver_rust)),
    render: Some(Box::new(render_linux_driver_rust)),
});
