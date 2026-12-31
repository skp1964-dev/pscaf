//! mise + go project stack (Go modules).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, summary_with, write, ArgSpec, InitRequest, Project,
    Result, Stack, Task, TomlValue,
};

use crate::manuals::GO_MANUAL;
use crate::render::{render, Context, RenderError};

fn go_tasks(name: &str, service: bool) -> String {
    let run = if service {
        format!("go run ./cmd/{name}")
    } else {
        "go run .".to_string()
    };
    let mut tasks = vec![
        ("install", Task::described("go mod tidy", "Resolve Go module dependencies")),
        ("build", Task::depending("go build ./...", "Build all Go packages", &["install"])),
        ("build-debug", Task::depending("go build ./...", "Build a debug variant of all packages", &["install"])),
        ("build-release", Task::depending("go build ./...", "Build a release variant of all packages", &["install"])),
        ("test", Task::depending("go test ./...", "Run Go tests", &["build"])),
        ("lint", Task::depending("golangci-lint run", "Lint Go sources with golangci-lint", &["install"])),
        ("fmt", Task::depending("gofmt -w .", "Format Go sources with gofmt", &["install"])),
        ("tidy", Task::described("go mod tidy", "Tidy Go module dependencies")),
        ("package", Task::depending("go build ./...", "Build all packages for packaging", &["build"])),
        ("clean", Task::described(
            "rm -rf build build-dir .flatpak-builder dist ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars",
            "Remove build, dist and packaging artifacts",
        )),
    ];
    let run_task = Task::depending(
        Box::leak(run.into_boxed_str()),
        "Build and run the Go program",
        &["build"],
    );
    // Insert the run task right after build-release to keep declaration order.
    tasks.insert(4, ("run", run_task));
    mise_tasks(&tasks)
}

fn go_args() -> Vec<ArgSpec> {
    vec![
        ArgSpec::value(
            "go",
            "go",
            None,
            "VER",
            Some("1.23"),
            "Go version to pin (default: 1.23)",
        ),
        ArgSpec::value(
            "module",
            "module",
            None,
            "PATH",
            None,
            "Go module path (default: example.com/<name>)",
        ),
        ArgSpec::flag(
            "service",
            "service",
            None,
            "Generate cmd/<name>/main.go + internal/ layout",
        ),
    ]
}

fn detect_go(root: &std::path::Path) -> bool {
    root.join("go.mod").is_file()
}

fn render_go(p: &Project) -> Result<()> {
    let go = p.go.clone();
    let module = p
        .go_module
        .clone()
        .unwrap_or_else(|| format!("example.com/{}", p.name));
    write_go(p, &go, &module, p.go_service)
}

fn generate_go(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "go.mod")? else {
        return Ok(1);
    };
    let go = request.text("go", "1.23");
    let module = request
        .optional_text("module")
        .unwrap_or_else(|| format!("example.com/{}", project.name));
    let service = request.flag("service");
    mark_project(
        &mut project,
        "go",
        &[
            ("go", Some(TomlValue::from(go.clone()))),
            ("go_module", Some(TomlValue::from(module.clone()))),
            ("go_service", Some(TomlValue::Bool(service))),
        ],
    );
    write_go(&project, &go, &module, service)?;
    let env_cmd: &[&str] = if project.create_env {
        &["go", "mod", "tidy"]
    } else {
        &["true"]
    };
    if !finish(&project, env_cmd)? {
        return Ok(1);
    }
    summary_go(&project, &go);
    Ok(0)
}

fn summary_go(project: &Project, go: &str) {
    summary_with(
        project,
        "mise + go",
        "Go",
        go,
        Some("mise trust && mise install"),
        true,
    );
}

const GO_MISE: &str = include_str!("../../../../plugins/stack-go/templates/go/mise.toml.tmpl");
const GO_MOD: &str = include_str!("../../../../plugins/stack-go/templates/go/go.mod.tmpl");
const GO_MAIN: &str = include_str!("../../../../plugins/stack-go/templates/go/main.go.tmpl");
const GO_SERVICE_MAIN: &str =
    include_str!("../../../../plugins/stack-go/templates/go/service-main.go.tmpl");
const GO_ENV_EXAMPLE: &str =
    include_str!("../../../../plugins/stack-go/templates/go/.env.example.tmpl");
const GO_GITIGNORE: &str =
    include_str!("../../../../plugins/stack-go/templates/go/.gitignore.tmpl");
const GO_ENVRC: &str = include_str!("../../../../plugins/stack-go/templates/go/.envrc.tmpl");
const GO_MAKEFILE: &str = include_str!("../../../../plugins/stack-go/templates/go/Makefile.tmpl");
const GO_GOLANGCI: &str =
    include_str!("../../../../plugins/stack-go/templates/go/.golangci.yml.tmpl");
const GO_README: &str = include_str!("../../../../plugins/stack-go/templates/go/README.md.tmpl");
const GO_HELLO: &str = include_str!("../../../../plugins/stack-go/templates/go/scripts/hello.tmpl");

fn go_context(p: &Project, go: &str, module: &str, service: bool) -> Context {
    Context::new()
        .with("name", p.name.clone())
        .with("today", p.today.clone())
        .with("go", go.to_string())
        .with("module", module.to_string())
        .with("service", service)
        .with("tasks", go_tasks(&p.name, service))
}

fn go_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("go template: {error}"))
}

fn write_go(p: &Project, go: &str, module: &str, service: bool) -> Result<()> {
    let context = go_context(p, go, module, service);
    let name = &p.name;
    let mut files: Vec<(String, &str)> = vec![
        ("mise.toml".to_string(), GO_MISE),
        ("go.mod".to_string(), GO_MOD),
        (".env.example".to_string(), GO_ENV_EXAMPLE),
        (".gitignore".to_string(), GO_GITIGNORE),
        ("Makefile".to_string(), GO_MAKEFILE),
        (".golangci.yml".to_string(), GO_GOLANGCI),
        ("README.md".to_string(), GO_README),
        ("scripts/hello".to_string(), GO_HELLO),
    ];
    if service {
        files.push((format!("cmd/{name}/main.go"), GO_SERVICE_MAIN));
        files.push(("internal/.gitkeep".to_string(), ""));
    } else {
        files.push(("main.go".to_string(), GO_MAIN));
    }
    for (rel, template) in &files {
        let content = render(template, &context).map_err(go_render_error)?;
        let mode = if rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    if p.envrc && !p.dir.join(".envrc").exists() {
        let content = render(GO_ENVRC, &context).map_err(go_render_error)?;
        write(p.dir.as_path(), ".envrc", &content, None)?;
    }
    Ok(())
}

/// mise + go (Go modules).
pub static GO: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "go".to_string(),
    summary: "mise + go (Go modules)".to_string(),
    manual: GO_MANUAL.to_string(),
    args: Box::new(go_args),
    generate: Box::new(generate_go),
    detect: Some(Box::new(detect_go)),
    render: Some(Box::new(render_go)),
});
