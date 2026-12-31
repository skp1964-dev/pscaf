//! Out-of-tree Linux kernel module stack (C).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::LINUX_DRIVER_C_MANUAL;
use crate::render::{render, Context, RenderError};

fn tasks() -> String {
    mise_tasks(&[
        (
            "build",
            Task::described("make", "Build the out-of-tree kernel module"),
        ),
        (
            "build-debug",
            Task::described("make", "Build a debug variant of the kernel module"),
        ),
        (
            "build-release",
            Task::described("make", "Build a release variant of the kernel module"),
        ),
        (
            "run",
            Task::depending("make load", "Build and load the kernel module", &["build"]),
        ),
        (
            "load",
            Task::depending("make load", "Build and load the kernel module", &["build"]),
        ),
        (
            "unload",
            Task::described("make unload", "Unload the kernel module"),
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
            Task::depending("make", "Build module artifacts for packaging", &["build"]),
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
            Task::described("make clean", "Remove kernel module build artifacts"),
        ),
    ])
}

fn linux_driver_c_args() -> Vec<ArgSpec> {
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

fn detect_linux_driver_c(root: &std::path::Path) -> bool {
    if !root.join("Kbuild").is_file() {
        return false;
    }
    !root.join("src/lib.rs").exists()
}

fn render_linux_driver_c(p: &Project) -> Result<()> {
    let module = p
        .module_name
        .clone()
        .unwrap_or_else(|| sanitize_module(&p.name));
    write_project(p, &module, p.kernel.as_deref())
}

fn generate_linux_driver_c(request: &InitRequest) -> Result<i32> {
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
    mark_project(&mut project, "linux-driver-c", &options);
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
        "✅ Project '{}' initialized at {} (linux kernel module, C)",
        project.name,
        project.dir.display()
    );
    println!("   Module: {module}");
    println!();
    println!("Next steps:");
    println!("  cd {}", project.dir.display());
    println!("  make");
    println!();
}

const LDC_MAKEFILE: &str =
    include_str!("../../../../plugins/stack-linux-driver-c/templates/linux-driver-c/Makefile.tmpl");
const LDC_KBUILD: &str =
    include_str!("../../../../plugins/stack-linux-driver-c/templates/linux-driver-c/Kbuild.tmpl");
const LDC_MODULE_C: &str = include_str!(
    "../../../../plugins/stack-linux-driver-c/templates/linux-driver-c/src/module.c.tmpl"
);
const LDC_MODULE_H: &str = include_str!(
    "../../../../plugins/stack-linux-driver-c/templates/linux-driver-c/src/module.h.tmpl"
);
const LDC_MISE: &str = include_str!(
    "../../../../plugins/stack-linux-driver-c/templates/linux-driver-c/mise.toml.tmpl"
);
const LDC_GITIGNORE: &str = include_str!(
    "../../../../plugins/stack-linux-driver-c/templates/linux-driver-c/.gitignore.tmpl"
);
const LDC_README: &str = include_str!(
    "../../../../plugins/stack-linux-driver-c/templates/linux-driver-c/README.md.tmpl"
);
const LDC_LOAD: &str = include_str!(
    "../../../../plugins/stack-linux-driver-c/templates/linux-driver-c/scripts/load.tmpl"
);
const LDC_UNLOAD: &str = include_str!(
    "../../../../plugins/stack-linux-driver-c/templates/linux-driver-c/scripts/unload.tmpl"
);

fn driver_context(p: &Project, module: &str, kernel: Option<&str>) -> Context {
    let kdir = kernel.unwrap_or("/lib/modules/$(shell uname -r)/build");
    Context::new()
        .with("name", p.name.clone())
        .with("today", p.today.clone())
        .with("mod", module.to_string())
        .with("upper", module.to_uppercase())
        .with("kdir", kdir.to_string())
        .with("tasks", tasks())
}

fn driver_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("linux-driver-c template: {error}"))
}

fn write_project(p: &Project, module: &str, kernel: Option<&str>) -> Result<()> {
    let context = driver_context(p, module, kernel);
    let files: Vec<(String, &str)> = vec![
        ("Makefile".to_string(), LDC_MAKEFILE),
        ("Kbuild".to_string(), LDC_KBUILD),
        (format!("src/{module}.c"), LDC_MODULE_C),
        (format!("{module}.c"), LDC_MODULE_C),
        (format!("src/{module}.h"), LDC_MODULE_H),
        ("mise.toml".to_string(), LDC_MISE),
        (".gitignore".to_string(), LDC_GITIGNORE),
        ("README.md".to_string(), LDC_README),
        ("scripts/load".to_string(), LDC_LOAD),
        ("scripts/unload".to_string(), LDC_UNLOAD),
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

/// mise + linux-driver-c (out-of-tree kernel module, C).
pub static LINUX_DRIVER_C: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "linux-driver-c".to_string(),
    summary: "mise + linux-driver-c (out-of-tree kernel module, C)".to_string(),
    manual: LINUX_DRIVER_C_MANUAL.to_string(),
    args: Box::new(linux_driver_c_args),
    generate: Box::new(generate_linux_driver_c),
    detect: Some(Box::new(detect_linux_driver_c)),
    render: Some(Box::new(render_linux_driver_c)),
});
