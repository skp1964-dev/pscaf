//! Per-stack diagnostics, mirroring each stack's reference checks.

use serde_json::Value as Json;

use crate::checks::{
    check_contains, check_json, check_nonempty, check_toml, generic_diagnose, sanitize_module,
};
use crate::context::{DoctorContext, Issue};

/// Run the stack-specific diagnosis, falling back to generic checks.
pub fn diagnose(ctx: &DoctorContext) -> Vec<Issue> {
    match ctx.stack_name.as_str() {
        "uv" => diagnose_uv(ctx),
        "pixi" => diagnose_pixi(ctx),
        "node" => diagnose_node(ctx, false),
        "node-ts" => diagnose_node(ctx, true),
        "react" => diagnose_react(ctx),
        "react-native" => diagnose_react_native(ctx),
        "go" => diagnose_go(ctx),
        "linux-driver-c" => diagnose_linux_driver_c(ctx),
        "linux-driver-rust" => diagnose_linux_driver_rust(ctx),
        "c" => diagnose_c(ctx),
        "cpp" => diagnose_cpp(ctx),
        "python-c-ext" => diagnose_python_c_ext(ctx),
        "rust-ffi" => diagnose_rust_ffi(ctx),
        "cargo" => diagnose_cargo(ctx),
        _ => generic_diagnose(ctx),
    }
}

fn py_repr(value: Option<&Json>) -> String {
    match value {
        None => "None".to_string(),
        Some(Json::String(text)) => {
            format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
        }
        Some(Json::Null) => "None".to_string(),
        Some(Json::Bool(flag)) => (if *flag { "True" } else { "False" }).to_string(),
        Some(Json::Number(number)) => number.to_string(),
        Some(other) => other.to_string(),
    }
}

fn py_repr_str(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn diagnose_uv(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    let data = check_toml(ctx, &mut issues, "pyproject.toml", Some("project"));
    if let Some(data) = data {
        let has_uv = data
            .get("tool")
            .and_then(toml::Value::as_table)
            .map(|tool| tool.contains_key("uv"))
            .unwrap_or(false);
        if !has_uv {
            issues.push(
                Issue::warning("uv-config-missing", "pyproject.toml is missing [tool.uv]")
                    .at("pyproject.toml")
                    .repaired_by(crate::fixes::fix_append_text(
                        ctx.root.clone(),
                        "pyproject.toml".to_string(),
                        "[tool.uv]\ndev-dependencies = []\n".to_string(),
                    )),
            );
        }
    }
    check_nonempty(ctx, &mut issues, "src/main.py");
    issues
}

fn diagnose_pixi(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    let data = check_toml(ctx, &mut issues, "pixi.toml", Some("workspace"));
    if let Some(data) = data {
        if !matches!(data.get("dependencies"), Some(toml::Value::Table(_))) {
            issues.push(
                Issue::error("pixi-deps-missing", "pixi.toml is missing [dependencies]")
                    .at("pixi.toml"),
            );
        }
    }
    check_nonempty(ctx, &mut issues, "src/main.py");
    issues
}

fn diagnose_node(ctx: &DoctorContext, typescript: bool) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    let data = check_json(ctx, &mut issues, "package.json", Some("scripts"));
    if let Some(Json::Object(map)) = &data {
        let name = map.get("name");
        let expected = ctx.name();
        if name.and_then(Json::as_str) != Some(expected.as_str()) {
            issues.push(
                Issue::warning(
                    "package-name-mismatch",
                    format!(
                        "package.json name is {}, expected {}",
                        py_repr(name),
                        py_repr_str(&expected)
                    ),
                )
                .at("package.json"),
            );
        }
    }
    if typescript {
        check_json(ctx, &mut issues, "tsconfig.json", Some("compilerOptions"));
        check_nonempty(ctx, &mut issues, "src/index.ts");
    } else {
        check_nonempty(ctx, &mut issues, "src/index.js");
    }
    issues
}

fn diagnose_react(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    let data = check_json(ctx, &mut issues, "package.json", Some("dependencies"));
    if let Some(Json::Object(map)) = data {
        let missing = match map.get("dependencies") {
            None => true,
            Some(Json::Object(deps)) => !deps.contains_key("react"),
            _ => false,
        };
        if missing {
            issues.push(
                Issue::error(
                    "react-dep-missing",
                    "package.json is missing the react dependency",
                )
                .at("package.json"),
            );
        }
    }
    check_contains(ctx, &mut issues, "vite.config.ts", "defineConfig", None);
    check_nonempty(ctx, &mut issues, "src/main.tsx");
    check_nonempty(ctx, &mut issues, "index.html");
    issues
}

fn diagnose_react_native(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    let data = check_json(ctx, &mut issues, "package.json", Some("dependencies"));
    if let Some(Json::Object(map)) = data {
        let deps = match map.get("dependencies") {
            None => Some(serde_json::Map::new()),
            Some(Json::Object(deps)) => Some(deps.clone()),
            _ => None,
        };
        if let Some(deps) = deps {
            if !deps.contains_key("react-native") {
                issues.push(
                    Issue::error(
                        "rn-dep-missing",
                        "package.json is missing the react-native dependency",
                    )
                    .at("package.json"),
                );
            }
            if ctx.option_truthy("expo") && !deps.contains_key("expo") {
                issues.push(
                    Issue::error(
                        "expo-dep-missing",
                        "package.json is missing the expo dependency",
                    )
                    .at("package.json"),
                );
            }
        }
    }

    let app_json = ctx.root.join("app.json");
    if app_json.is_file() {
        let mut app_data: Option<Json> = None;
        match std::fs::read_to_string(&app_json) {
            Ok(text) => match serde_json::from_str::<Json>(&text) {
                Ok(value) => app_data = Some(value),
                Err(error) => issues.push(
                    Issue::error(
                        "invalid-json",
                        format!("app.json is not valid JSON: {error}"),
                    )
                    .at("app.json"),
                ),
            },
            Err(error) => issues.push(
                Issue::error(
                    "invalid-json",
                    format!("app.json is not valid JSON: {error}"),
                )
                .at("app.json"),
            ),
        }
        match &app_data {
            Some(Json::Object(map)) => {
                let required = if ctx.option_truthy("expo") {
                    "expo"
                } else {
                    "name"
                };
                let present = if required == "expo" {
                    map.get(required).map(Json::is_object).unwrap_or(false)
                } else {
                    map.get(required).map(Json::is_string).unwrap_or(false)
                };
                if !present {
                    issues.push(
                        Issue::error("missing-key", format!("app.json is missing \"{required}\""))
                            .at("app.json"),
                    );
                }
            }
            Some(_) => issues.push(
                Issue::error("missing-key", "app.json must contain a JSON object").at("app.json"),
            ),
            None => {}
        }
    }
    issues
}

fn diagnose_go(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    check_contains(
        ctx,
        &mut issues,
        "go.mod",
        "module ",
        Some("missing module directive"),
    );
    check_toml(ctx, &mut issues, "mise.toml", Some("tasks"));
    if ctx.option_truthy("go_service") {
        check_contains(
            ctx,
            &mut issues,
            &format!("cmd/{}/main.go", ctx.name()),
            "func main",
            Some("missing func main"),
        );
    } else {
        check_contains(
            ctx,
            &mut issues,
            "main.go",
            "func main",
            Some("missing func main"),
        );
    }
    issues
}

fn diagnose_linux_driver_c(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    check_contains(ctx, &mut issues, "Kbuild", "obj-m", None);
    check_contains(ctx, &mut issues, "Makefile", "KDIR", Some("missing KDIR"));
    let module = ctx
        .option_str("module_name")
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| sanitize_module(&ctx.name()));
    check_contains(
        ctx,
        &mut issues,
        &format!("src/{module}.c"),
        "module_init",
        None,
    );
    issues
}

fn diagnose_linux_driver_rust(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    check_contains(ctx, &mut issues, "Kbuild", "obj-m", None);
    check_toml(ctx, &mut issues, "Cargo.toml", Some("package"));
    check_contains(ctx, &mut issues, "src/lib.rs", "module!", None);
    issues
}

fn diagnose_c(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    check_contains(ctx, &mut issues, "CMakeLists.txt", "project(", None);
    check_contains(ctx, &mut issues, "CMakeLists.txt", "add_executable", None);
    check_contains(ctx, &mut issues, "src/main.c", "int main", None);
    issues
}

fn diagnose_cpp(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    check_contains(ctx, &mut issues, "CMakeLists.txt", "project(", None);
    check_contains(ctx, &mut issues, "CMakeLists.txt", "add_executable", None);
    check_contains(ctx, &mut issues, "src/main.cpp", "int main", None);
    issues
}

fn diagnose_python_c_ext(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    check_contains(
        ctx,
        &mut issues,
        "CMakeLists.txt",
        "find_package(Python3",
        None,
    );
    check_contains(
        ctx,
        &mut issues,
        &format!("src/{}.c", ctx.name()),
        "PyMODINIT_FUNC",
        None,
    );
    issues
}

fn diagnose_rust_ffi(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    let data = check_toml(ctx, &mut issues, "Cargo.toml", Some("lib"));
    if let Some(data) = data {
        if let Some(toml::Value::Table(lib)) = data.get("lib") {
            let has_cdylib = match lib.get("crate-type") {
                Some(toml::Value::Array(items)) => {
                    items.iter().any(|item| item.as_str() == Some("cdylib"))
                }
                Some(toml::Value::String(text)) => text.contains("cdylib"),
                _ => false,
            };
            if !has_cdylib {
                issues.push(
                    Issue::error(
                        "ffi-crate-type",
                        "Cargo.toml [lib] is missing cdylib crate-type",
                    )
                    .at("Cargo.toml"),
                );
            }
        }
    }
    let name = ctx.name();
    check_contains(
        ctx,
        &mut issues,
        &format!("include/{name}.h"),
        &format!("{}_add", name.replace('-', "_")),
        None,
    );
    check_contains(ctx, &mut issues, "src/lib.rs", "#[no_mangle]", None);
    issues
}

fn diagnose_cargo(ctx: &DoctorContext) -> Vec<Issue> {
    let mut issues = generic_diagnose(ctx);
    let data = check_toml(ctx, &mut issues, "Cargo.toml", None);
    let virtual_workspace = data
        .as_ref()
        .map(|table| {
            !table.contains_key("package")
                && matches!(table.get("workspace"), Some(toml::Value::Table(_)))
        })
        .unwrap_or(false);
    if virtual_workspace {
        issues.retain(|issue| {
            issue.path.as_deref() != Some("src/main.rs")
                && issue.path.as_deref() != Some("scripts/hello")
        });
    } else {
        if let Some(data) = &data {
            if !matches!(data.get("package"), Some(toml::Value::Table(_))) {
                issues.push(
                    Issue::error("missing-table", "Cargo.toml is missing [package]")
                        .at("Cargo.toml"),
                );
            }
        }
        check_contains(
            ctx,
            &mut issues,
            "src/main.rs",
            "fn main",
            Some("missing fn main"),
        );
        check_nonempty(ctx, &mut issues, "src/main.rs");
    }
    issues
}
