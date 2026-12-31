//! mise + node project stacks (JavaScript and TypeScript).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, summary_with, write, ArgSpec, InitRequest, Project,
    Result, Stack, Task, TomlValue,
};

use crate::manuals::{NODE_MANUAL, NODE_TS_MANUAL};
use crate::render::{render, Context, RenderError};

fn node_tasks() -> String {
    mise_tasks(&[
        ("install", Task::described("npm install", "Install Node.js dependencies with npm")),
        ("build", Task::depending("npm run build", "Build or check the project sources", &["install"])),
        ("build-debug", Task::depending("npm run build", "Build a debug-friendly variant", &["install"])),
        ("build-release", Task::depending("npm run build", "Build a release variant", &["install"])),
        ("run", Task::depending("npm start", "Run the project", &["build"])),
        ("test", Task::depending("npm test", "Run the test suite", &["build"])),
        ("lint", Task::depending("npm run lint", "Lint sources with ESLint", &["install"])),
        ("fmt", Task::depending("npm run format", "Format sources with Prettier", &["install"])),
        ("package", Task::depending("npm pack", "Create an npm package tarball", &["build"])),
        ("clean", Task::described(
            "rm -rf build build-dir .flatpak-builder node_modules dist coverage *.tgz ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars",
            "Remove node_modules, dist and packaging artifacts",
        )),
    ])
}

fn node_args() -> Vec<ArgSpec> {
    vec![ArgSpec {
        longs: &["python", "node-version"],
        shorts: &['p'],
        ..ArgSpec::value(
            "node",
            "node",
            Some('n'),
            "VER",
            Some("22"),
            "Node.js version to pin (default: 22)",
        )
    }]
}

fn detect_node(root: &std::path::Path) -> bool {
    if !root.join("package.json").is_file() {
        return false;
    }
    if root.join("vite.config.ts").exists() || root.join("app.json").exists() {
        return false;
    }
    if root.join("metro.config.js").exists() {
        return false;
    }
    !root.join("tsconfig.json").exists()
}

fn detect_node_ts(root: &std::path::Path) -> bool {
    if !root.join("package.json").is_file() {
        return false;
    }
    if root.join("vite.config.ts").exists() || root.join("app.json").exists() {
        return false;
    }
    if root.join("metro.config.js").exists() {
        return false;
    }
    root.join("tsconfig.json").exists()
}

fn render_node(p: &Project) -> Result<()> {
    write_node(p, false)
}

fn render_node_ts(p: &Project) -> Result<()> {
    write_node(p, true)
}

fn generate_node(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "mise.toml")? else {
        return Ok(1);
    };
    let node = project.node.clone();
    mark_project(
        &mut project,
        "node",
        &[("node", Some(TomlValue::from(node)))],
    );
    write_node(&project, false)?;
    if !finish(&project, &["npm", "install"])? {
        return Ok(1);
    }
    summary_node(&project, "mise + node (JavaScript)");
    Ok(0)
}

fn generate_node_ts(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "mise.toml")? else {
        return Ok(1);
    };
    let node = project.node.clone();
    mark_project(
        &mut project,
        "node-ts",
        &[("node", Some(TomlValue::from(node)))],
    );
    write_node(&project, true)?;
    if !finish(&project, &["npm", "install"])? {
        return Ok(1);
    }
    summary_node(&project, "mise + node (TypeScript)");
    Ok(0)
}

fn summary_node(project: &Project, flavour: &str) {
    summary_with(project, flavour, "Node", &project.node.clone(), None, true);
}

/// Files rendered for every node project.
const MISE_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/mise.toml.tmpl");
const PACKAGE_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/package.json.tmpl");
const TSCONFIG_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/tsconfig.json.tmpl");
const INDEX_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/index.tmpl");
const TEST_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/test_basic.tmpl");
const ENV_EXAMPLE_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/.env.example.tmpl");
const GITIGNORE_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/.gitignore.tmpl");
const ENVRC_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/.envrc.tmpl");
const README_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/README.md.tmpl");
const HELLO_TEMPLATE: &str =
    include_str!("../../../../plugins/stack-node/templates/node/scripts/hello.tmpl");

fn node_context(p: &Project, typescript: bool) -> Context {
    Context::new()
        .with("name", p.name.clone())
        .with("today", p.today.clone())
        .with("node", p.node.clone())
        .with("typescript", typescript)
        .with("tasks", node_tasks())
}

fn render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("node template: {error}"))
}

fn write_node(p: &Project, typescript: bool) -> Result<()> {
    let context = node_context(p, typescript);
    let extension = if typescript { "ts" } else { "js" };
    let mut files: Vec<(String, &str)> = vec![
        ("mise.toml".to_string(), MISE_TEMPLATE),
        ("package.json".to_string(), PACKAGE_TEMPLATE),
        (format!("src/index.{extension}"), INDEX_TEMPLATE),
        (format!("tests/test_basic.{extension}"), TEST_TEMPLATE),
        (".env.example".to_string(), ENV_EXAMPLE_TEMPLATE),
        (".gitignore".to_string(), GITIGNORE_TEMPLATE),
        ("README.md".to_string(), README_TEMPLATE),
        ("scripts/hello".to_string(), HELLO_TEMPLATE),
    ];
    if typescript {
        files.push(("tsconfig.json".to_string(), TSCONFIG_TEMPLATE));
        files.push(("tests/test_basic.js".to_string(), TEST_TEMPLATE));
    }
    for (rel, template) in files {
        let content = render(template, &context).map_err(render_error)?;
        let mode = if rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), &rel, &content, mode)?;
    }
    if p.envrc && !p.dir.join(".envrc").exists() {
        let content = render(ENVRC_TEMPLATE, &context).map_err(render_error)?;
        write(p.dir.as_path(), ".envrc", &content, None)?;
    }
    std::fs::create_dir_all(p.dir.join("src"))?;
    Ok(())
}

/// mise + node (JavaScript).
pub static NODE: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "node".to_string(),
    summary: "mise + node (JavaScript)".to_string(),
    manual: NODE_MANUAL.to_string(),
    args: Box::new(node_args),
    generate: Box::new(generate_node),
    detect: Some(Box::new(detect_node)),
    render: Some(Box::new(render_node)),
});

/// mise + node (TypeScript).
pub static NODE_TS: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "node-ts".to_string(),
    summary: "mise + node (TypeScript)".to_string(),
    manual: NODE_TS_MANUAL.to_string(),
    args: Box::new(node_args),
    generate: Box::new(generate_node_ts),
    detect: Some(Box::new(detect_node_ts)),
    render: Some(Box::new(render_node_ts)),
});
