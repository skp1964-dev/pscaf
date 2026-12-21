//! Out-of-tree Linux kernel module stack (C).

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::LINUX_DRIVER_C_MANUAL;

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

fn write_project(p: &Project, mod_name: &str, kernel: Option<&str>) -> Result<()> {
    let name = &p.name;
    let today = &p.today;
    let mod_name = mod_name.to_string();
    let mod_name = mod_name.as_str();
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

load:
	sudo insmod {mod_name}.ko

unload:
	sudo rmmod {mod_name}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "Kbuild",
        &format!("obj-m := {mod_name}.o\n"),
        None,
    )?;

    let src_c = format!(
        r##"#include <linux/module.h>
#include <linux/kernel.h>
#include <linux/init.h>

static int __init {mod_name}_init(void)
{{
    pr_info("{mod_name}: loaded\n");
    return 0;
}}

static void __exit {mod_name}_exit(void)
{{
    pr_info("{mod_name}: unloaded\n");
}}

module_init({mod_name}_init);
module_exit({mod_name}_exit);

MODULE_LICENSE("GPL");
MODULE_AUTHOR("");
MODULE_DESCRIPTION("{mod_name} kernel module");
"##
    );
    write(p.dir.as_path(), &format!("src/{mod_name}.c"), &src_c, None)?;
    write(p.dir.as_path(), &format!("{mod_name}.c"), &src_c, None)?;

    write(
        p.dir.as_path(),
        &format!("src/{mod_name}.h"),
        &format!(
            "#ifndef {upper}_H\n#define {upper}_H\n\n#endif\n",
            upper = mod_name.to_uppercase()
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "mise.toml",
        &format!(
            r##"# mise configuration for {name}
# Generated by pscaf init linux-driver-c on {today}

{block}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        ".gitignore",
        "*.o\n*.ko\n*.mod.c\nModule.symvers\nmodules.order\n",
        None,
    )?;

    write(
        p.dir.as_path(),
        "README.md",
        &format!(
            r##"# {name}

Out-of-tree Linux kernel module ({mod_name}) in C.

## Build

```bash
make
sudo insmod {mod_name}.ko
sudo rmmod {mod_name}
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

/// mise + linux-driver-c (out-of-tree kernel module, C).
pub static LINUX_DRIVER_C: Stack = Stack {
    name: "linux-driver-c",
    summary: "mise + linux-driver-c (out-of-tree kernel module, C)",
    manual: LINUX_DRIVER_C_MANUAL,
    args: linux_driver_c_args,
    generate: generate_linux_driver_c,
    detect: Some(detect_linux_driver_c),
    render: Some(render_linux_driver_c),
};
