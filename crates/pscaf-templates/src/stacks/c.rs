//! mise + c project stack (CMake/CTest/CPack).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::C_MANUAL;
use crate::render::{render, Context, RenderError};

fn c_tasks(name: &str) -> String {
    let run = format!("./build/{name}");
    let mut tasks = vec![
        ("configure", Task::described("cmake -S . -B build", "Configure the CMake build directory")),
        ("build", Task::depending("cmake -S . -B build && cmake --build build", "Configure and build the C executable", &["configure"])),
        ("build-debug", Task::depending("cmake -S . -B build -DCMAKE_BUILD_TYPE=Debug && cmake --build build", "Configure and build a debug build", &["configure"])),
        ("build-release", Task::depending("cmake -S . -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build", "Configure and build a release build", &["configure"])),
        ("test", Task::depending("ctest --test-dir build", "Run the CTest suite", &["build"])),
        ("package", Task::depending("cpack --config build/CPackConfig.cmake", "Create a package with CPack", &["build"])),
        ("install", Task::depending("cmake --install build --prefix ./install", "Install build artifacts into ./install", &["build"])),
        ("clean", Task::described("rm -rf build build-dir .flatpak-builder build install dist ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars", "Remove build, install and packaging artifacts")),
    ];
    let run_task = Task::depending(
        Box::leak(run.into_boxed_str()),
        "Run the built C executable",
        &["build"],
    );
    tasks.insert(4, ("run", run_task));
    mise_tasks(&tasks)
}

fn c_args() -> Vec<ArgSpec> {
    vec![ArgSpec::value(
        "cmake",
        "cmake",
        None,
        "VER",
        Some("3.28"),
        "CMake version (default: 3.28)",
    )]
}

fn detect_c(root: &std::path::Path) -> bool {
    root.join("CMakeLists.txt").is_file() && root.join("src/main.c").is_file()
}

fn generate_c(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "CMakeLists.txt")? else {
        return Ok(1);
    };
    let cmake = request.text("cmake", "3.28");
    mark_project(
        &mut project,
        "c",
        &[("cmake", Some(TomlValue::from(cmake.clone())))],
    );
    write_project(&project, &cmake)?;
    if !finish(&project, &["cmake", "-S", ".", "-B", "build"])? {
        return Ok(1);
    }
    summary_project(&project);
    Ok(0)
}

fn render_c(p: &Project) -> Result<()> {
    write_project(p, &p.cmake)
}

fn summary_project(project: &Project) {
    println!();
    println!(
        "✅ Project '{}' initialized at {} (C + CMake)",
        project.name,
        project.dir.display()
    );
    println!();
}

const C_CMAKE: &str = include_str!("../../../../plugins/stack-c/templates/c/CMakeLists.txt.tmpl");
const C_MAIN: &str = include_str!("../../../../plugins/stack-c/templates/c/src/main.c.tmpl");
const C_MISE: &str = include_str!("../../../../plugins/stack-c/templates/c/mise.toml.tmpl");
const C_GITIGNORE: &str = include_str!("../../../../plugins/stack-c/templates/c/.gitignore.tmpl");
const C_README: &str = include_str!("../../../../plugins/stack-c/templates/c/README.md.tmpl");
const C_HELLO: &str = include_str!("../../../../plugins/stack-c/templates/c/scripts/hello.tmpl");

fn c_context(p: &Project, cmake: &str) -> Context {
    Context::new()
        .with("name", p.name.clone())
        .with("cmake", cmake.to_string())
        .with("tasks", c_tasks(&p.name))
}

fn c_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("c template: {error}"))
}

fn write_project(p: &Project, cmake: &str) -> Result<()> {
    let context = c_context(p, cmake);
    let files: &[(&str, &str)] = &[
        ("CMakeLists.txt", C_CMAKE),
        ("src/main.c", C_MAIN),
        ("mise.toml", C_MISE),
        (".gitignore", C_GITIGNORE),
        ("README.md", C_README),
        ("scripts/hello", C_HELLO),
    ];
    for (rel, template) in files {
        let content = render(template, &context).map_err(c_render_error)?;
        let mode = if *rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    std::fs::create_dir_all(p.dir.join("src"))?;
    Ok(())
}

/// mise + c (CMake/CTest/CPack).
pub static C: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "c".to_string(),
    summary: "mise + c (CMake/CTest/CPack)".to_string(),
    manual: C_MANUAL.to_string(),
    args: Box::new(c_args),
    generate: Box::new(generate_c),
    detect: Some(Box::new(detect_c)),
    render: Some(Box::new(render_c)),
});
