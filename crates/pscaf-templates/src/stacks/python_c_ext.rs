//! mise + python-c-ext project stack (CMake Python C extension).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::PYTHON_C_EXT_MANUAL;
use crate::render::{render, Context, RenderError};

fn ext_tasks(name: &str) -> String {
    let run = format!(
        "python3 -c \"import sys; sys.path.insert(0,'build'); import {name}; print({name}.hello())\""
    );
    let mut tasks = vec![
        ("configure", Task::described("cmake -S . -B build", "Configure the CMake build directory")),
        ("build", Task::depending("cmake -S . -B build && cmake --build build", "Configure and build the C extension", &["configure"])),
        ("build-debug", Task::depending("cmake -S . -B build -DCMAKE_BUILD_TYPE=Debug && cmake --build build", "Configure and build a debug build of the extension", &["configure"])),
        ("build-release", Task::depending("cmake -S . -B build -DCMAKE_BUILD_TYPE=Release && cmake --build build", "Configure and build a release build of the extension", &["configure"])),
        ("test", Task::depending("ctest --test-dir build", "Run the CTest suite (imports the extension)", &["build"])),
        ("package", Task::depending("cpack --config build/CPackConfig.cmake", "Create a package with CPack", &["build"])),
        ("install", Task::depending("cmake --install build --prefix ./install", "Install build artifacts into ./install", &["build"])),
        ("clean", Task::described("rm -rf build build-dir .flatpak-builder build install dist ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars", "Remove build, install and packaging artifacts")),
    ];
    let run_task = Task::depending(
        Box::leak(run.into_boxed_str()),
        "Import and exercise the built extension",
        &["build"],
    );
    tasks.insert(4, ("run", run_task));
    mise_tasks(&tasks)
}

fn python_c_ext_args() -> Vec<ArgSpec> {
    vec![ArgSpec::value(
        "cmake",
        "cmake",
        None,
        "VER",
        Some("3.28"),
        "CMake version (default: 3.28)",
    )]
}

fn detect_python_c_ext(root: &std::path::Path) -> bool {
    let cmake = root.join("CMakeLists.txt");
    if !cmake.is_file() {
        return false;
    }
    match std::fs::read_to_string(&cmake) {
        Ok(text) => text.contains("Python3") || text.contains("Python.h"),
        Err(_) => false,
    }
}

fn render_python_c_ext(p: &Project) -> Result<()> {
    write_project(p, &p.cmake)
}

fn generate_python_c_ext(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "CMakeLists.txt")? else {
        return Ok(1);
    };
    let cmake = request.text("cmake", "3.28");
    mark_project(
        &mut project,
        "python-c-ext",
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
        "✅ Project '{}' initialized at {} (Python C extension + CMake)",
        project.name,
        project.dir.display()
    );
    println!();
}

const EXT_CMAKE: &str = include_str!(
    "../../../../plugins/stack-python-c-ext/templates/python-c-ext/CMakeLists.txt.tmpl"
);
const EXT_SOURCE: &str =
    include_str!("../../../../plugins/stack-python-c-ext/templates/python-c-ext/src/ext.c.tmpl");
const EXT_MISE: &str =
    include_str!("../../../../plugins/stack-python-c-ext/templates/python-c-ext/mise.toml.tmpl");
const EXT_GITIGNORE: &str =
    include_str!("../../../../plugins/stack-python-c-ext/templates/python-c-ext/.gitignore.tmpl");
const EXT_README: &str =
    include_str!("../../../../plugins/stack-python-c-ext/templates/python-c-ext/README.md.tmpl");
const EXT_HELLO: &str = include_str!(
    "../../../../plugins/stack-python-c-ext/templates/python-c-ext/scripts/hello.tmpl"
);

fn ext_context(p: &Project, cmake: &str) -> Context {
    Context::new()
        .with("name", p.name.clone())
        .with("cmake", cmake.to_string())
        .with("tasks", ext_tasks(&p.name))
}

fn ext_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("python-c-ext template: {error}"))
}

fn write_project(p: &Project, cmake: &str) -> Result<()> {
    let context = ext_context(p, cmake);
    let name = &p.name;
    let files: Vec<(String, &str)> = vec![
        ("CMakeLists.txt".to_string(), EXT_CMAKE),
        (format!("src/{name}.c"), EXT_SOURCE),
        ("mise.toml".to_string(), EXT_MISE),
        (".gitignore".to_string(), EXT_GITIGNORE),
        ("README.md".to_string(), EXT_README),
        ("scripts/hello".to_string(), EXT_HELLO),
    ];
    for (rel, template) in &files {
        let content = render(template, &context).map_err(ext_render_error)?;
        let mode = if rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    std::fs::create_dir_all(p.dir.join("src"))?;
    Ok(())
}

/// mise + python-c-ext (CMake Python C extension).
pub static PYTHON_C_EXT: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "python-c-ext".to_string(),
    summary: "mise + python-c-ext (CMake Python C extension)".to_string(),
    manual: PYTHON_C_EXT_MANUAL.to_string(),
    args: Box::new(python_c_ext_args),
    generate: Box::new(generate_python_c_ext),
    detect: Some(Box::new(detect_python_c_ext)),
    render: Some(Box::new(render_python_c_ext)),
});
