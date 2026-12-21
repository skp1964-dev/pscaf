//! mise + cpp project stack (CMake/CTest/CPack).

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::CPP_MANUAL;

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

fn write_project(p: &Project, cmake: &str) -> Result<()> {
    let name = p.name.clone();
    let block = cpp_tasks(&name);

    write(
        p.dir.as_path(),
        "CMakeLists.txt",
        &format!(
            r##"cmake_minimum_required(VERSION 3.16)
project({name} CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

add_executable({name} src/main.cpp)

enable_testing()
add_test(NAME basic COMMAND {name})

install(TARGETS {name} RUNTIME DESTINATION bin)

set(CPACK_PACKAGE_NAME "{name}")
set(CPACK_PACKAGE_VERSION "0.1.0")
include(CPack)
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "src/main.cpp",
        &format!(
            r##"#include <iostream>

int main() {{
    std::cout << "Hello from {name}" << std::endl;
    return 0;
}}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        "mise.toml",
        &format!(
            r##"# mise configuration for {name}
[tools]
cmake = "{cmake}"

{block}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        ".gitignore",
        "build/\ninstall/\ndist/\n",
        None,
    )?;
    write(
        p.dir.as_path(),
        "README.md",
        &format!("# {name}\n\nC++ project with CMake/CTest/CPack.\n"),
        None,
    )?;
    write(
        p.dir.as_path(),
        "scripts/hello",
        "#!/usr/bin/env bash\necho hello\n",
        Some(0o755),
    )?;
    std::fs::create_dir_all(p.dir.join("src"))?;
    Ok(())
}

/// mise + cpp (CMake/CTest/CPack).
pub static CPP: Stack = Stack {
    name: "cpp",
    summary: "mise + cpp (CMake/CTest/CPack)",
    manual: CPP_MANUAL,
    args: cpp_args,
    generate: generate_cpp,
    detect: Some(detect_cpp),
    render: Some(render_cpp),
};
