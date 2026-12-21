//! mise + python-c-ext project stack (CMake Python C extension).

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, write, ArgSpec, InitRequest, Project, Result, Stack,
    Task, TomlValue,
};

use crate::manuals::PYTHON_C_EXT_MANUAL;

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

fn write_project(p: &Project, cmake: &str) -> Result<()> {
    let name = p.name.clone();
    let block = ext_tasks(&name);

    write(
        p.dir.as_path(),
        "CMakeLists.txt",
        &format!(
            r##"cmake_minimum_required(VERSION 3.16)
project({name} C)

find_package(Python3 REQUIRED COMPONENTS Interpreter Development)

execute_process(
    COMMAND "${{Python3_EXECUTABLE}}" -c "import sysconfig; print(sysconfig.get_config_var('EXT_SUFFIX'))"
    OUTPUT_VARIABLE PY_EXT_SUFFIX
    OUTPUT_STRIP_TRAILING_WHITESPACE
)

add_library({name} MODULE src/{name}.c)
target_include_directories({name} PRIVATE ${{Python3_INCLUDE_DIRS}})
set_target_properties({name} PROPERTIES PREFIX "" SUFFIX "${{PY_EXT_SUFFIX}}")

enable_testing()
add_test(NAME import COMMAND ${{Python3_EXECUTABLE}} -c "import sys; sys.path.insert(0, 'build'); import {name}; assert {name}.hello() == 42")

install(TARGETS {name} LIBRARY DESTINATION .)

set(CPACK_PACKAGE_NAME "{name}")
set(CPACK_PACKAGE_VERSION "0.1.0")
include(CPack)
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        &format!("src/{name}.c"),
        &format!(
            r##"#include <Python.h>

static PyObject *py_hello(PyObject *self, PyObject *args) {{
    return PyLong_FromLong(42);
}}

static PyMethodDef methods[] = {{
    {{"hello", py_hello, METH_NOARGS, "Return 42"}},
    {{NULL, NULL, 0, NULL}}
}};

static struct PyModuleDef module = {{
    PyModuleDef_HEAD_INIT,
    "{name}",
    NULL,
    -1,
    methods
}};

PyMODINIT_FUNC PyInit_{name}(void) {{
    return PyModule_Create(&module);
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
python = "3.15"

{block}
"##
        ),
        None,
    )?;

    write(
        p.dir.as_path(),
        ".gitignore",
        "build/\ninstall/\ndist/\n*.so\n",
        None,
    )?;
    write(
        p.dir.as_path(),
        "README.md",
        &format!("# {name}\n\nPython C extension with CMake.\n"),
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

/// mise + python-c-ext (CMake Python C extension).
pub static PYTHON_C_EXT: Stack = Stack {
    name: "python-c-ext",
    summary: "mise + python-c-ext (CMake Python C extension)",
    manual: PYTHON_C_EXT_MANUAL,
    args: python_c_ext_args,
    generate: generate_python_c_ext,
    detect: Some(detect_python_c_ext),
    render: Some(render_python_c_ext),
};
