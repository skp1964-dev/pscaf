//! mise + cpp project stack (CMake/CTest/CPack).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::CPP_MANUAL;
use crate::render::{render, Context, RenderError};

fn cpp_tasks(name: &str) -> String {
    let run = format!("./build/{name}");
    let mut tasks = vec![
        ("configure", Task::described("cmake -S . -B build", "Configure the CMake build directory")),
        ("build", Task::depending("cmake -S . -B build && cmake --build build", "Configure and build the C++ executable", &["configure"])),
        ("build-debug", Task::depending("cmake -S . -B build -DCMAKE_BUILD_TYPE=Debug && cmake --build build", "Configure and build a debug build", &["configure"])),
        ("build-release", Task::depending("cmake -S . -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build", "Configure and build a release build", &["configure"])),
        ("test", Task::depending("ctest --test-dir build", "Run the CTest suite", &["build"])),
        ("package", Task::depending("cpack --config build/CPackConfig.cmake", "Create a package with CPack", &["build"])),
        ("install", Task::depending("cmake --install build --prefix ./install", "Install build artifacts into ./install", &["build"])),
        ("clean", Task::described("rm -rf build build-dir .flatpak-builder build install dist ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars", "Remove build, install and packaging artifacts")),
    ];
    let run_task = Task::depending(
        Box::leak(run.into_boxed_str()),
        "Run the built C++ executable",
        &["build"],
    );
    tasks.insert(4, ("run", run_task));
    mise_tasks(&tasks)
}

fn cpp_args() -> Vec<ArgSpec> {
    vec![ArgSpec::value(
        "cmake",
        "cmake",
        None,
        "VER",
        Some("3.28"),
        "CMake version (default: 3.28)",
    )]
}

fn detect_cpp(root: &std::path::Path) -> bool {
    root.join("CMakeLists.txt").is_file() && root.join("src/main.cpp").is_file()
}

fn render_cpp(p: &Project) -> Result<()> {
    write_project(p, &p.cmake)
}

fn generate_cpp(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "CMakeLists.txt")? else {
        return Ok(1);
    };
    let cmake = request.text("cmake", "3.28");
    mark_project(
        &mut project,
        "cpp",
        &[("cmake", Some(TomlValue::from(cmake.clone())))],
    );
    write_project(&project, &cmake)?;
    if !finish(&project, &["cmake", "-S", ".", "-B", "build"])? {
        return Ok(1);
    }
    summary_project(&project);
    Ok(0)
}

fn summary_project(project: &Project) {
    println!();
    println!(
        "✅ Project '{}' initialized at {} (C++ + CMake)",
        project.name,
        project.dir.display()
    );
    println!();
}

const CPP_CMAKE: &str =
    include_str!("../../../../plugins/stack-cpp/templates/cpp/CMakeLists.txt.tmpl");
const CPP_MAIN: &str =
    include_str!("../../../../plugins/stack-cpp/templates/cpp/src/main.cpp.tmpl");
const CPP_MISE: &str = include_str!("../../../../plugins/stack-cpp/templates/cpp/mise.toml.tmpl");
const CPP_GITIGNORE: &str =
    include_str!("../../../../plugins/stack-cpp/templates/cpp/.gitignore.tmpl");
const CPP_README: &str = include_str!("../../../../plugins/stack-cpp/templates/cpp/README.md.tmpl");
const CPP_HELLO: &str =
    include_str!("../../../../plugins/stack-cpp/templates/cpp/scripts/hello.tmpl");

fn cpp_context(p: &Project, cmake: &str) -> Context {
    Context::new()
        .with("name", p.name.clone())
        .with("cmake", cmake.to_string())
        .with("tasks", cpp_tasks(&p.name))
}

fn cpp_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("cpp template: {error}"))
}

fn write_project(p: &Project, cmake: &str) -> Result<()> {
    let context = cpp_context(p, cmake);
    let files: &[(&str, &str)] = &[
        ("CMakeLists.txt", CPP_CMAKE),
        ("src/main.cpp", CPP_MAIN),
        ("mise.toml", CPP_MISE),
        (".gitignore", CPP_GITIGNORE),
        ("README.md", CPP_README),
        ("scripts/hello", CPP_HELLO),
    ];
    for (rel, template) in files {
        let content = render(template, &context).map_err(cpp_render_error)?;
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

/// mise + cpp (CMake/CTest/CPack).
pub static CPP: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "cpp".to_string(),
    summary: "mise + cpp (CMake/CTest/CPack)".to_string(),
    manual: CPP_MANUAL.to_string(),
    args: Box::new(cpp_args),
    generate: Box::new(generate_cpp),
    detect: Some(Box::new(detect_cpp)),
    render: Some(Box::new(render_cpp)),
});
