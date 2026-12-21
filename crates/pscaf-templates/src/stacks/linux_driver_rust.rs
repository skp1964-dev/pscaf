//! Out-of-tree Linux kernel module stack (Rust).

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::LINUX_DRIVER_RUST_MANUAL;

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

fn write_project(p: &Project, mod_name: &str, kernel: Option<&str>) -> Result<()> {
    let name = &p.name;
    let today = &p.today;
    let mod_name = mod_name.to_string();
    let mod_name = mod_name.as_str();
    let type_name = capitalize(mod_name);
    let kdir = kernel.unwrap_or("/lib/modules/$(shell uname -r)/build");
    let block = tasks();

    write(
        p.dir.as_path(),
        "Makefile",
        &format!(
            r##"obj-m := {mod_name}.o

KDIR ?= {kdir}
PWD := $(shell pwd)

all:
	$(MAKE) -C $(KDIR) M=$(PWD) modules

clean:
	$(MAKE) -C $(KDIR) M=$(PWD) clean
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "Kbuild",
        &format!(
            r##"obj-m := {mod_name}.o
{mod_name}-y := src/lib.o

# Rust module support requires CONFIG_RUST=y in the kernel
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "src/lib.rs",
        &format!(
            r##"// SPDX-License-Identifier: GPL-2.0

//! {mod_name} kernel module.

use kernel::prelude::*;

module! {{
    type: {type_name}Module,
    name: "{mod_name}",
    author: "",
    description: "{mod_name} kernel module",
    license: "GPL",
}}

struct {type_name}Module;

impl kernel::Module for {type_name}Module {{
    fn init(_module: &'static ThisModule) -> Result<Self> {{
        pr_info!("{mod_name}: loaded\n");
        Ok(Self)
    }}
}}

impl Drop for {type_name}Module {{
    fn drop(&mut self) {{
        pr_info!("{mod_name}: unloaded\n");
    }}
}}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "Cargo.toml",
        &format!(
            r##"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"

[dependencies]
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "mise.toml",
        &format!(
            r##"# mise configuration for {name}
# Generated by pscaf init linux-driver-rust on {today}

[tools]
rust = "latest"

{block}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        ".gitignore",
        "target/\n*.o\n*.ko\n*.mod.c\nModule.symvers\nmodules.order\n",
        None,
    )?;

    write(
        p.dir.as_path(),
        "README.md",
        &format!(
            r##"# {name}

Out-of-tree Linux kernel module ({mod_name}) in Rust.

Requires a kernel built with CONFIG_RUST=y.

## Build

```bash
make
```
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "scripts/load",
        &format!("#!/usr/bin/env bash\nsudo insmod {mod_name}.ko\n"),
        Some(0o755),
    )?;
    write(
        p.dir.as_path(),
        "scripts/unload",
        &format!("#!/usr/bin/env bash\nsudo rmmod {mod_name}\n"),
        Some(0o755),
    )?;
    std::fs::create_dir_all(p.dir.join("src"))?;
    Ok(())
}

/// mise + linux-driver-rust (out-of-tree kernel module, Rust).
pub static LINUX_DRIVER_RUST: Stack = Stack {
    name: "linux-driver-rust",
    summary: "mise + linux-driver-rust (out-of-tree kernel module, Rust)",
    manual: LINUX_DRIVER_RUST_MANUAL,
    args: linux_driver_rust_args,
    generate: generate_linux_driver_rust,
    detect: Some(detect_linux_driver_rust),
    render: Some(render_linux_driver_rust),
};
