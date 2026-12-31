//! mise + react project stack (Vite + React + TypeScript).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, summary_with, write, ArgSpec, InitRequest, Project,
    Result, Stack, Task, TomlValue,
};

use crate::manuals::REACT_MANUAL;
use crate::render::{render, Context, RenderError};

fn react_tasks() -> String {
    mise_tasks(&[
        ("install", Task::described("npm install", "Install React and build dependencies with npm")),
        ("build", Task::depending("npm run build", "Type-check and build the Vite app", &["install"])),
        ("build-debug", Task::depending("npm run build", "Build a debug-friendly Vite app", &["install"])),
        ("build-release", Task::depending("npm run build", "Build a release Vite app", &["install"])),
        ("run", Task::depending("npm run build", "Build the app for running", &["build"])),
        ("dev", Task::depending("npm run dev", "Start the Vite development server", &["install"])),
        ("preview", Task::depending("npm run preview", "Preview the built Vite app", &["build"])),
        ("test", Task::depending("npx vitest run", "Run the Vitest test suite", &["build"])),
        ("lint", Task::depending("npm run lint", "Lint sources with ESLint", &["install"])),
        ("fmt", Task::depending("npm run format", "Format sources with Prettier", &["install"])),
        ("package", Task::depending("npm pack", "Create an npm package tarball", &["build"])),
        ("clean", Task::described(
            "rm -rf build build-dir .flatpak-builder node_modules dist coverage *.tgz ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars",
            "Remove node_modules, dist and packaging artifacts",
        )),
    ])
}

fn react_args() -> Vec<ArgSpec> {
    vec![
        ArgSpec::value(
            "node",
            "node",
            Some('n'),
            "VER",
            Some("22"),
            "Node.js version to pin (default: 22)",
        ),
        ArgSpec {
            choices: &["npm", "pnpm", "yarn"],
            ..ArgSpec::value(
                "pm",
                "pm",
                None,
                "PM",
                Some("npm"),
                "Package manager (default: npm)",
            )
        },
    ]
}

fn detect_react(root: &std::path::Path) -> bool {
    root.join("vite.config.ts").is_file()
}

fn generate_react(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "vite.config.ts")? else {
        return Ok(1);
    };
    let node = project.node.clone();
    let pm = request.text("pm", "npm");
    mark_project(
        &mut project,
        "react",
        &[
            ("node", Some(TomlValue::from(node))),
            ("pm", Some(TomlValue::from(pm))),
        ],
    );
    write_react(&project)?;
    if !finish(&project, &["npm", "install"])? {
        return Ok(1);
    }
    summary_react(&project);
    Ok(0)
}

fn summary_react(project: &Project) {
    summary_with(
        project,
        "mise + react",
        "Node",
        &project.node.clone(),
        Some("mise trust && mise install"),
        true,
    );
}

const REACT_MISE: &str =
    include_str!("../../../../plugins/stack-react/templates/react/mise.toml.tmpl");
const REACT_PACKAGE_JSON: &str =
    include_str!("../../../../plugins/stack-react/templates/react/package.json.tmpl");
const REACT_TSCONFIG: &str =
    include_str!("../../../../plugins/stack-react/templates/react/tsconfig.json.tmpl");
const REACT_TSCONFIG_NODE: &str =
    include_str!("../../../../plugins/stack-react/templates/react/tsconfig.node.json.tmpl");
const REACT_VITE_CONFIG: &str =
    include_str!("../../../../plugins/stack-react/templates/react/vite.config.ts.tmpl");
const REACT_INDEX_HTML: &str =
    include_str!("../../../../plugins/stack-react/templates/react/index.html.tmpl");
const REACT_MAIN_TSX: &str =
    include_str!("../../../../plugins/stack-react/templates/react/src/main.tsx.tmpl");
const REACT_APP_TSX: &str =
    include_str!("../../../../plugins/stack-react/templates/react/src/App.tsx.tmpl");
const REACT_APP_CSS: &str =
    include_str!("../../../../plugins/stack-react/templates/react/src/App.css.tmpl");
const REACT_INDEX_CSS: &str =
    include_str!("../../../../plugins/stack-react/templates/react/src/index.css.tmpl");
const REACT_VITE_ENV: &str =
    include_str!("../../../../plugins/stack-react/templates/react/src/vite-env.d.ts.tmpl");
const REACT_APP_TEST: &str =
    include_str!("../../../../plugins/stack-react/templates/react/src/App.test.tsx.tmpl");
const REACT_ENV_EXAMPLE: &str =
    include_str!("../../../../plugins/stack-react/templates/react/.env.example.tmpl");
const REACT_GITIGNORE: &str =
    include_str!("../../../../plugins/stack-react/templates/react/.gitignore.tmpl");
const REACT_ENVRC: &str =
    include_str!("../../../../plugins/stack-react/templates/react/.envrc.tmpl");
const REACT_README: &str =
    include_str!("../../../../plugins/stack-react/templates/react/README.md.tmpl");
const REACT_HELLO: &str =
    include_str!("../../../../plugins/stack-react/templates/react/scripts/hello.tmpl");

fn react_context(p: &Project) -> Context {
    Context::new()
        .with("name", p.name.clone())
        .with("today", p.today.clone())
        .with("node", p.node.clone())
        .with("tasks", react_tasks())
}

fn react_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("react template: {error}"))
}

fn write_react(p: &Project) -> Result<()> {
    let context = react_context(p);
    let files: &[(&str, &str)] = &[
        ("mise.toml", REACT_MISE),
        ("package.json", REACT_PACKAGE_JSON),
        ("tsconfig.json", REACT_TSCONFIG),
        ("tsconfig.node.json", REACT_TSCONFIG_NODE),
        ("vite.config.ts", REACT_VITE_CONFIG),
        ("index.html", REACT_INDEX_HTML),
        ("src/main.tsx", REACT_MAIN_TSX),
        ("src/App.tsx", REACT_APP_TSX),
        ("src/App.css", REACT_APP_CSS),
        ("src/index.css", REACT_INDEX_CSS),
        ("src/vite-env.d.ts", REACT_VITE_ENV),
        ("src/App.test.tsx", REACT_APP_TEST),
        (".env.example", REACT_ENV_EXAMPLE),
        (".gitignore", REACT_GITIGNORE),
        ("README.md", REACT_README),
        ("scripts/hello", REACT_HELLO),
    ];
    for (rel, template) in files {
        let content = render(template, &context).map_err(react_render_error)?;
        let mode = if *rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    if p.envrc && !p.dir.join(".envrc").exists() {
        let content = render(REACT_ENVRC, &context).map_err(react_render_error)?;
        write(p.dir.as_path(), ".envrc", &content, None)?;
    }
    std::fs::create_dir_all(p.dir.join("src"))?;
    Ok(())
}

/// mise + react (Vite + React + TypeScript).
pub static REACT: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "react".to_string(),
    summary: "mise + react (Vite + React + TypeScript)".to_string(),
    manual: REACT_MANUAL.to_string(),
    args: Box::new(react_args),
    generate: Box::new(generate_react),
    detect: Some(Box::new(detect_react)),
    render: Some(Box::new(write_react)),
});
