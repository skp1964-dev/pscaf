//! mise + react-native project stack (CLI or Expo).

use std::sync::LazyLock;

use pscaf_core::{
    finish, mark_project, mise_tasks, prepare, summary_with, write, ArgSpec, InitRequest, Project,
    Result, Stack, Task, TomlValue,
};

use crate::manuals::REACT_NATIVE_MANUAL;
use crate::render::{render, Context, RenderError};

fn rn_tasks() -> String {
    mise_tasks(&[
        ("install", Task::described("npm install", "Install React Native dependencies with npm")),
        ("build", Task::depending("npx tsc --noEmit", "Type-check the React Native project", &["install"])),
        ("build-debug", Task::depending("npx tsc --noEmit", "Type-check a debug variant", &["install"])),
        ("build-release", Task::depending("npx tsc --noEmit", "Type-check a release variant", &["install"])),
        ("run", Task::depending("npx tsc --noEmit", "Type-check the app before running", &["build"])),
        ("start", Task::depending("npm start", "Start Metro or the Expo dev server", &["install"])),
        ("android", Task::depending("npm run android", "Build and run on Android", &["install"])),
        ("ios", Task::depending("npm run ios", "Build and run on iOS", &["install"])),
        ("test", Task::depending("npm test", "Run the Jest test suite", &["build"])),
        ("lint", Task::depending("npm run lint", "Lint sources with ESLint", &["install"])),
        ("package", Task::depending("npm pack", "Create an npm package tarball", &["build"])),
        ("clean", Task::described(
            "rm -rf build build-dir .flatpak-builder node_modules *.tgz ../*.deb ../*.changes ../*.buildinfo debian/.debhelper debian/files debian/*.substvars",
            "Remove node_modules and packaging artifacts",
        )),
    ])
}

fn react_native_args() -> Vec<ArgSpec> {
    vec![
        ArgSpec::value(
            "node",
            "node",
            Some('n'),
            "VER",
            Some("22"),
            "Node.js version to pin (default: 22)",
        ),
        ArgSpec::flag("expo", "expo", None, "Use the Expo template"),
        ArgSpec::value("sdk", "sdk", None, "VER", None, "Expo SDK version"),
    ]
}

fn detect_react_native(root: &std::path::Path) -> bool {
    if !root.join("package.json").is_file() {
        return false;
    }
    root.join("app.json").exists() || root.join("metro.config.js").exists()
}

fn render_react_native(p: &Project) -> Result<()> {
    write_react_native(p, p.expo, p.sdk.as_deref())
}

fn generate_react_native(request: &InitRequest) -> Result<i32> {
    let Some(mut project) = prepare(request, "package.json")? else {
        return Ok(1);
    };
    let node = project.node.clone();
    let expo = request.flag("expo");
    let sdk = request.optional_text("sdk");
    let mut options: Vec<(&str, Option<TomlValue>)> = vec![
        ("node", Some(TomlValue::from(node))),
        ("expo", Some(TomlValue::Bool(expo))),
    ];
    if let Some(sdk) = sdk.clone() {
        options.push(("sdk", Some(TomlValue::from(sdk))));
    }
    mark_project(&mut project, "react-native", &options);
    write_react_native(&project, expo, sdk.as_deref())?;
    if !finish(&project, &["npm", "install"])? {
        return Ok(1);
    }
    summary_react_native(&project, expo);
    Ok(0)
}

fn summary_react_native(project: &Project, expo: bool) {
    let flavour = if expo {
        "mise + react-native (Expo)"
    } else {
        "mise + react-native (CLI)"
    };
    summary_with(
        project,
        flavour,
        "Node",
        &project.node.clone(),
        Some("mise trust && mise install"),
        true,
    );
}

const RN_MISE: &str =
    include_str!("../../../../plugins/stack-react-native/templates/react-native/mise.toml.tmpl");
const RN_APP_EXPO: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/app-expo.json.tmpl"
);
const RN_PACKAGE_EXPO: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/package-expo.json.tmpl"
);
const RN_TSCONFIG_EXPO: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/tsconfig-expo.json.tmpl"
);
const RN_BABEL_EXPO: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/babel-expo.config.js.tmpl"
);
const RN_GITIGNORE_EXPO: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/gitignore-expo.tmpl"
);
const RN_PACKAGE_CLI: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/package-cli.json.tmpl"
);
const RN_TSCONFIG_CLI: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/tsconfig-cli.json.tmpl"
);
const RN_BABEL_CLI: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/babel-cli.config.js.tmpl"
);
const RN_METRO: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/metro.config.js.tmpl"
);
const RN_INDEX_JS: &str =
    include_str!("../../../../plugins/stack-react-native/templates/react-native/index.js.tmpl");
const RN_APP_CLI: &str =
    include_str!("../../../../plugins/stack-react-native/templates/react-native/app-cli.json.tmpl");
const RN_APP_TSX: &str =
    include_str!("../../../../plugins/stack-react-native/templates/react-native/App.tsx.tmpl");
const RN_GITIGNORE_CLI: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/gitignore-cli.tmpl"
);
const RN_ENV_EXAMPLE: &str =
    include_str!("../../../../plugins/stack-react-native/templates/react-native/.env.example.tmpl");
const RN_ENVRC: &str =
    include_str!("../../../../plugins/stack-react-native/templates/react-native/.envrc.tmpl");
const RN_README: &str =
    include_str!("../../../../plugins/stack-react-native/templates/react-native/README.md.tmpl");
const RN_HELLO: &str = include_str!(
    "../../../../plugins/stack-react-native/templates/react-native/scripts/hello.tmpl"
);

fn react_native_context(p: &Project, expo: bool, sdk: Option<&str>) -> Context {
    let expo_dep = match sdk {
        Some(sdk) if sdk != "latest" => format!("~{sdk}"),
        _ => "latest".to_string(),
    };
    Context::new()
        .with("name", p.name.clone())
        .with("today", p.today.clone())
        .with("node", p.node.clone())
        .with("expo", expo)
        .with("expo_dep", expo_dep)
        .with("tasks", rn_tasks())
}

fn react_native_render_error(error: RenderError) -> pscaf_core::Error {
    pscaf_core::Error::new(format!("react-native template: {error}"))
}

fn write_react_native(p: &Project, expo: bool, sdk: Option<&str>) -> Result<()> {
    let context = react_native_context(p, expo, sdk);
    let mut files: Vec<(&str, &str)> = vec![
        ("mise.toml", RN_MISE),
        (".env.example", RN_ENV_EXAMPLE),
        ("README.md", RN_README),
        ("scripts/hello", RN_HELLO),
    ];
    if expo {
        files.extend([
            ("app.json", RN_APP_EXPO),
            ("package.json", RN_PACKAGE_EXPO),
            ("tsconfig.json", RN_TSCONFIG_EXPO),
            ("babel.config.js", RN_BABEL_EXPO),
            (".gitignore", RN_GITIGNORE_EXPO),
        ]);
    } else {
        files.extend([
            ("package.json", RN_PACKAGE_CLI),
            ("tsconfig.json", RN_TSCONFIG_CLI),
            ("babel.config.js", RN_BABEL_CLI),
            ("metro.config.js", RN_METRO),
            ("index.js", RN_INDEX_JS),
            ("app.json", RN_APP_CLI),
            ("App.tsx", RN_APP_TSX),
            (".gitignore", RN_GITIGNORE_CLI),
        ]);
    }
    for (rel, template) in files {
        let content = render(template, &context).map_err(react_native_render_error)?;
        let mode = if rel == "scripts/hello" {
            Some(0o755)
        } else {
            None
        };
        write(p.dir.as_path(), rel, &content, mode)?;
    }
    if p.envrc && !p.dir.join(".envrc").exists() {
        let content = render(RN_ENVRC, &context).map_err(react_native_render_error)?;
        write(p.dir.as_path(), ".envrc", &content, None)?;
    }
    std::fs::create_dir_all(p.dir.join("src"))?;
    Ok(())
}

/// mise + react-native (CLI by default, Expo via --expo).
pub static REACT_NATIVE: LazyLock<Stack> = LazyLock::new(|| Stack {
    name: "react-native".to_string(),
    summary: "mise + react-native (CLI by default, Expo via --expo)".to_string(),
    manual: REACT_NATIVE_MANUAL.to_string(),
    args: Box::new(react_native_args),
    generate: Box::new(generate_react_native),
    detect: Some(Box::new(detect_react_native)),
    render: Some(Box::new(render_react_native)),
});
