//! Finishing a scaffolded project: tool install, packaging and summary.

use crate::error::Result;
use crate::metadata::write_pscaf_metadata;
use crate::process::{run, run_devnull, which};
use crate::project::{write, Project};

/// Install mise tools, create the environment and approve `.envrc`.
///
/// Missing mise/direnv is reported but not fatal: the files are already
/// written and the user can install the tools later.
pub fn finish(project: &Project, env_cmd: &[&str]) -> Result<bool> {
    let mut ok = true;
    write_pscaf_metadata(project)?;

    if which("mise").is_some() {
        run_devnull(&["mise", "trust"], &project.dir)?;
        println!("Installing tools...");
        let result = run(&["mise", "install"], &project.dir, false)?;
        ok = result && ok;
    } else {
        println!("ℹ️  mise not installed — skipping tool install");
    }

    if project.create_env {
        println!("Creating environment ({})...", env_cmd[0]);
        let result = run(env_cmd, &project.dir, false)?;
        ok = result && ok;
    }

    if which("direnv").is_some() {
        if run(&["direnv", "allow"], &project.dir, true)? {
            println!("✅ direnv: .envrc allowed");
        } else {
            eprintln!(
                "⚠️  direnv allow failed — run 'direnv allow' in {}",
                project.dir.display()
            );
        }
    } else {
        println!("ℹ️  direnv not installed — the environment won't auto-load on cd");
    }

    // Debian packaging is written by default; appimage/flatpak add on top.
    let pkg = match project.pkg.as_deref() {
        Some("none") => None,
        other => other.or(Some("deb")),
    };
    if pkg.is_some() {
        write_debian(project)?;
    }
    match project.pkg.as_deref() {
        Some("appimage") => write_appimage(project)?,
        Some("flatpak") => write_flatpak(project)?,
        _ => {}
    }

    update_package_task(project, pkg)?;
    write_lifecycle(project)?;

    if project.git {
        if which("git").is_some() {
            if !project.dir.join(".git").exists() {
                run(&["git", "init"], &project.dir, true)?;
            }
            if run(&["git", "add", "-A"], &project.dir, true)? {
                println!("✅ git: repository initialized");
            } else {
                eprintln!("⚠️  git add failed — run 'git add .' manually");
            }
        } else {
            println!("ℹ️  git not installed — skipping git init");
        }
    }

    Ok(ok)
}

/// Print the common project summary.
pub fn summary(project: &Project, flavour: &str) {
    summary_with(
        project,
        flavour,
        "Python",
        &project.python.clone(),
        None,
        false,
    );
}

/// Print a project summary with a stack-specific label, next-step line
/// and optional trailing blank line, mirroring the per-stack variants in
/// the reference implementation.
///
/// When `next` is `None` the line depends on whether mise is installed.
pub fn summary_with(
    project: &Project,
    flavour: &str,
    label: &str,
    value: &str,
    next: Option<&str>,
    trailing_blank: bool,
) {
    println!();
    println!(
        "✅ Project '{}' initialized at {} ({flavour})",
        project.name,
        project.dir.display()
    );
    println!("   {label}: {value}");
    println!(
        "   Environment: {}",
        if project.create_env {
            "created"
        } else {
            "skipped"
        }
    );
    println!();
    println!("Next steps:");
    println!("  cd {}", project.dir.display());
    match next {
        Some(line) => println!("  {line}"),
        None => {
            if which("mise").is_some() {
                println!("  mise run test");
            } else {
                println!("  mise trust && mise install");
            }
        }
    }
    if trailing_blank {
        println!();
    }
}

/// Write the lifecycle scaffolding.
///
/// The version bookkeeping files and helper scripts are part of the
/// default init output; `--lifecycle` adds the agent and CI extras on
/// top.
fn write_lifecycle(project: &Project) -> Result<()> {
    write(project.dir.as_path(), "VERSION", "0.1.0\n", None)?;
    write(
        project.dir.as_path(),
        "scripts/sync-version",
        SYNC_VERSION,
        Some(0o755),
    )?;
    write(
        project.dir.as_path(),
        "scripts/release-check",
        RELEASE_CHECK,
        Some(0o755),
    )?;
    if project.lifecycle {
        write_agents(project)?;
        write_makefile(project)?;
        write_ci(project)?;
    }
    if project.ci {
        write_ci(project)?;
    }
    if project.desktop {
        write_desktop(project)?;
    }
    if project.completions {
        write_completions(project)?;
    }
    if project.autostart {
        write_autostart(project)?;
    }
    Ok(())
}

fn write_agents(project: &Project) -> Result<()> {
    let stack = project.stack.as_deref().unwrap_or("custom");
    write(
        project.dir.as_path(),
        "AGENTS.md",
        &format!(
            r##"# AGENTS.md

Project notes for contributors and AI agents.

## Stack

Generated by pscaf from the `{stack}` stack.

## Commands

| Task | Command |
|------|---------|
| Build | `mise run build` |
| Test | `mise run test` |
| Run | `mise run run` |
| Package | `mise run package` |
| Clean | `mise run clean` |
| Sync version | `mise run version` |
| Release check | `mise run release-check` |

## Conventions

- `VERSION` is the single source of truth; run `mise run version` after
  changing it.
- Do not commit build artifacts.
"##
        ),
        None,
    )
}

fn write_makefile(project: &Project) -> Result<()> {
    write(
        project.dir.as_path(),
        "Makefile",
        r##"# Convenience façade over mise tasks.
.PHONY: build test run package clean install version release-check

build:
	mise run build

test:
	mise run test

run:
	mise run run

package:
	mise run package

clean:
	mise run clean

install:
	mise run install

version:
	mise run version

release-check:
	mise run release-check
"##,
        None,
    )
}

fn write_ci(project: &Project) -> Result<()> {
    write(
        project.dir.as_path(),
        ".github/workflows/ci.yml",
        r##"name: CI

on:
  push:
    branches: [master, main]
  pull_request:

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: jdx/mise-action@v2
      - name: Install tools
        run: mise run install
      - name: Test
        run: mise run test
"##,
        None,
    )
}

fn write_desktop(project: &Project) -> Result<()> {
    let name = &project.name;
    let initial = name
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default();
    write(
        project.dir.as_path(),
        &format!("packaging/desktop/{name}.desktop"),
        &format!(
            r##"[Desktop Entry]
Name={name}
Comment=Generated by pscaf
Exec={name}
Icon={name}
Type=Application
Terminal=false
Categories=Utility;
"##
        ),
        None,
    )?;
    write(
        project.dir.as_path(),
        &format!("packaging/desktop/{name}.svg"),
        &format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
  <rect width="64" height="64" rx="12" fill="#2b579a"/>
  <text x="32" y="40" font-family="sans-serif" font-size="24" fill="#ffffff" text-anchor="middle">{initial}</text>
</svg>
"##
        ),
        None,
    )
}

fn write_completions(project: &Project) -> Result<()> {
    let name = &project.name;
    let function = name.replace('-', "_");
    write(
        project.dir.as_path(),
        &format!("completions/{name}.bash"),
        &format!(
            r##"# bash completion for {name}
_{function}_completions() {{
    local words="help version"
    COMPREPLY=( $(compgen -W "$words" -- "$2") )
}}
complete -F _{function}_completions {name}
"##
        ),
        None,
    )
}

fn write_autostart(project: &Project) -> Result<()> {
    let name = &project.name;
    write(
        project.dir.as_path(),
        &format!("packaging/autostart/{name}.desktop"),
        &format!(
            r##"[Desktop Entry]
Type=Application
Name={name}
Exec={name}
X-GNOME-Autostart-enabled=true
"##
        ),
        None,
    )?;
    write(
        project.dir.as_path(),
        &format!("packaging/systemd/{name}.service"),
        &format!(
            r##"[Unit]
Description={name}

[Service]
ExecStart=%h/.local/bin/{name}
Restart=on-failure

[Install]
WantedBy=default.target
"##
        ),
        None,
    )
}

pub const SYNC_VERSION: &str = r##"#!/usr/bin/env bash
# Sync VERSION into the project manifests.
set -euo pipefail
cd "$(dirname "$0")/.."
version="$(cat VERSION)"

if [ -f pyproject.toml ]; then
    sed -i -E "s/^version = \".*\"/version = \"$version\"/" pyproject.toml
fi
if [ -f pixi.toml ]; then
    sed -i -E "s/^version = \".*\"/version = \"$version\"/" pixi.toml
fi
if [ -f package.json ]; then
    sed -i -E "s/\"version\": \"[^\"]*\"/\"version\": \"$version\"/" package.json
fi
if [ -f Cargo.toml ]; then
    sed -i -E "s/^version = \".*\"/version = \"$version\"/" Cargo.toml
fi
if [ -f CMakeLists.txt ]; then
    sed -i -E "s/set\(CPACK_PACKAGE_VERSION \".*\"\)/set(CPACK_PACKAGE_VERSION \"$version\")/" CMakeLists.txt
fi

echo "version $version synced"
"##;

pub const RELEASE_CHECK: &str = r##"#!/usr/bin/env bash
# Check that the tree is ready for a release.
set -euo pipefail
cd "$(dirname "$0")/.."
version="$(cat VERSION)"

if command -v git > /dev/null && git rev-parse --git-dir > /dev/null 2>&1; then
    if ! git diff --quiet || ! git diff --cached --quiet; then
        echo "release-check: working tree is dirty" >&2
        exit 1
    fi
    if git rev-parse -q --verify "refs/tags/v$version" > /dev/null; then
        echo "release-check: tag v$version already exists" >&2
        exit 1
    fi
fi

echo "release $version looks ready"
"##;

fn write_debian(project: &Project) -> Result<()> {
    let name = &project.name;
    write(
        project.dir.as_path(),
        "debian/control",
        &format!(
            r##"Source: {name}
Section: utils
Priority: optional
Maintainer: Unknown <unknown@example.com>
Build-Depends: debhelper (>= 12)
Standards-Version: 4.6.0

Package: {name}
Architecture: any
Depends: ${{shlibs:Depends}}, ${{misc:Depends}}
Description: {name}
 {name} packaged with pscaf.
"##
        ),
        None,
    )?;
    write(
        project.dir.as_path(),
        "debian/rules",
        "#!/usr/bin/make -f\n\n%:\n\tdh $@\n",
        None,
    )?;
    let timestamp = chrono::Utc::now()
        .format("%a, %d %b %Y %H:%M:%S %z")
        .to_string();
    write(
        project.dir.as_path(),
        "debian/changelog",
        &format!(
            r##"{name} (0.1.0-1) unstable; urgency=medium

  * Initial release.

 -- Unknown <unknown@example.com>  {timestamp}
"##
        ),
        None,
    )?;
    write(project.dir.as_path(), "debian/compat", "13\n", None)?;
    write(
        project.dir.as_path(),
        "debian/copyright",
        &format!(
            r##"Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: {name}

Files: *
Copyright: {today} Unknown
License: MIT
"##,
            today = project.today
        ),
        None,
    )?;
    write(
        project.dir.as_path(),
        "debian/source/format",
        "3.0 (quilt)\n",
        None,
    )?;
    Ok(())
}

fn update_package_task(project: &Project, pkg: Option<&str>) -> Result<()> {
    let Some(pkg) = pkg else {
        return Ok(());
    };
    let cmd = match pkg {
        "appimage" => "bash packaging/appimage/build.sh".to_string(),
        "flatpak" => format!(
            "flatpak-builder --force-clean build-dir packaging/flatpak/{}.json",
            project.name
        ),
        "deb" => "dpkg-buildpackage -us -uc -b".to_string(),
        _ => return Ok(()),
    };
    let path = project.dir.join("mise.toml");
    if !path.exists() {
        return Ok(());
    }
    let text = std::fs::read_to_string(&path)?;
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut new_text: Option<String> = None;

    for i in 0..lines.len() {
        if lines[i].trim() != "[tasks.package]" {
            continue;
        }
        let mut end = lines.len();
        for (j, line) in lines.iter().enumerate().skip(i + 1) {
            if line.trim_start().starts_with('[') {
                end = j;
                break;
            }
        }
        let mut replaced = false;
        let mut j = i + 1;
        while j < end {
            if let Some(indent) = run_line_indent(&lines[j]) {
                lines[j] = format!("{indent}run = \"{cmd}\"");
                new_text = Some(lines.join("\n") + "\n");
                replaced = true;
                break;
            }
            j += 1;
        }
        if !replaced {
            lines.insert(i + 1, format!("run = \"{cmd}\""));
            new_text = Some(lines.join("\n") + "\n");
        }
        break;
    }

    if new_text.is_none() {
        let mut replaced = false;
        for line in lines.iter_mut() {
            if line_is_package_assign(line) {
                *line = format!("package = \"{cmd}\"");
                replaced = true;
                break;
            }
        }
        let mut text = if replaced {
            lines.join("\n") + "\n"
        } else {
            text
        };
        if !replaced {
            text.push_str(&format!(
                "\n[tasks.package]\nrun = \"{cmd}\"\ndescription = \"Create a distribution package\"\n"
            ));
        }
        new_text = Some(text);
    }

    std::fs::write(path, new_text.unwrap_or_default())?;
    Ok(())
}

/// The leading whitespace of a `run = ...` line, if it is one.
fn run_line_indent(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    let indent = &line[..line.len() - rest.len()];
    let after = rest.strip_prefix("run")?;
    if after.trim_start().starts_with('=') {
        Some(indent)
    } else {
        None
    }
}

/// Whether a line is a legacy `package = "..."` assignment.
fn line_is_package_assign(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("package") else {
        return false;
    };
    let rest = rest.trim_start();
    let Some(rest) = rest.strip_prefix('=') else {
        return false;
    };
    let rest = rest.trim_start();
    rest.len() >= 2 && rest.starts_with('"') && rest.ends_with('"')
}

fn write_appimage(project: &Project) -> Result<()> {
    let name = &project.name;
    let dir = project.dir.as_path();
    write(
        dir,
        "packaging/appimage/AppRun",
        "#!/bin/sh\nexec \"$APPDIR/usr/bin/app\" \"$@\"\n",
        Some(0o755),
    )?;
    write(
        dir,
        &format!("packaging/appimage/{name}.desktop"),
        &format!(
            r##"[Desktop Entry]
Name={name}
Exec={name}
Icon={name}
Type=Application
Categories=Utility;
"##
        ),
        None,
    )?;
    write(
        dir,
        "packaging/appimage/app",
        "#!/bin/sh\necho \"Hello from AppImage\"\n",
        Some(0o755),
    )?;
    write(
        dir,
        "packaging/appimage/build.sh",
        &format!(
            r##"#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
APPDIR="$ROOT/build/AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$ROOT/dist"
cp "$ROOT/packaging/appimage/AppRun" "$APPDIR/AppRun"
chmod +x "$APPDIR/AppRun"
cp "$ROOT/packaging/appimage/app" "$APPDIR/usr/bin/app"
chmod +x "$APPDIR/usr/bin/app"
cp "$ROOT/packaging/appimage/{name}.desktop" "$APPDIR/{name}.desktop"
python3 - "$APPDIR/{name}.png" <<'PY'
import struct, zlib, sys
path = sys.argv[1]
w = h = 1
raw = b"\x00" + b"\xff\xff\xff\xff"
def chunk(t, d):
    return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
open(path, "wb").write(png)
PY
export ARCH="${{ARCH:-x86_64}}"
appimagetool "$APPDIR" "$ROOT/dist/{name}.AppImage"
"##
        ),
        None,
    )?;
    std::fs::create_dir_all(dir.join("packaging/appimage"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            dir.join("packaging/appimage/build.sh"),
            std::fs::Permissions::from_mode(0o755),
        )?;
    }
    Ok(())
}

fn write_flatpak(project: &Project) -> Result<()> {
    let name = &project.name;
    let dir = project.dir.as_path();
    let app_id = format!("io.example.{}", capitalize(&name.replace('-', "")));
    write(
        dir,
        &format!("packaging/flatpak/{name}.sh"),
        "#!/bin/sh\necho \"Hello from Flatpak\"\n",
        Some(0o755),
    )?;
    write(
        dir,
        &format!("packaging/flatpak/{name}.json"),
        &format!(
            r##"{{
  "app-id": "{app_id}",
  "runtime": "org.freedesktop.Platform",
  "runtime-version": "25.08",
  "sdk": "org.freedesktop.Sdk",
  "command": "{name}",
  "modules": [
    {{
      "name": "{name}",
      "buildsystem": "simple",
      "build-commands": [
        "install -Dm755 {name}.sh /app/bin/{name}",
        "install -Dm644 {name}.desktop /app/share/applications/{app_id}.desktop"
      ],
      "sources": [
        {{
          "type": "file",
          "path": "{name}.sh"
        }},
        {{
          "type": "file",
          "path": "{name}.desktop",
          "dest-filename": "{name}.desktop"
        }}
      ]
    }}
  ]
}}
"##
        ),
        None,
    )?;
    write(
        dir,
        &format!("packaging/flatpak/{name}.desktop"),
        &format!(
            r##"[Desktop Entry]
Name={name}
Exec={name}
Type=Application
"##
        ),
        None,
    )?;
    Ok(())
}

/// Python-style `str.capitalize`: first character upper, the rest lower.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => {
            let mut out: String = first.to_uppercase().collect();
            out.push_str(&chars.as_str().to_lowercase());
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arg::InitRequest;

    struct Temp(std::path::PathBuf);

    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "pscaf-lifecycle-test-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn project(dir: &std::path::Path) -> Project {
        let mut project = Project::new(dir.to_path_buf(), &InitRequest::default());
        project.name = "demo".to_string();
        project.stack = Some("uv".to_string());
        project.lifecycle = true;
        project.ci = true;
        project.desktop = true;
        project.completions = true;
        project.autostart = true;
        project
    }

    #[test]
    fn writes_lifecycle_files() {
        let temp = Temp::new();
        std::fs::write(
            temp.path().join("mise.toml"),
            "[tasks.build]\nrun = \"true\"\n\n[_.pscaf]\nstack = \"uv\"\n",
        )
        .unwrap();
        write_lifecycle(&project(temp.path())).unwrap();

        for rel in [
            "AGENTS.md",
            "Makefile",
            "VERSION",
            "scripts/sync-version",
            "scripts/release-check",
            ".github/workflows/ci.yml",
            "packaging/desktop/demo.desktop",
            "packaging/desktop/demo.svg",
            "completions/demo.bash",
            "packaging/autostart/demo.desktop",
            "packaging/systemd/demo.service",
        ] {
            assert!(temp.path().join(rel).is_file(), "{rel}");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(temp.path().join("scripts/sync-version"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111);
        }
    }

    #[test]
    fn writes_version_files_by_default() {
        let temp = Temp::new();
        let mut project = Project::new(temp.path().to_path_buf(), &InitRequest::default());
        project.stack = Some("uv".to_string());
        write_lifecycle(&project).unwrap();
        for rel in ["VERSION", "scripts/sync-version", "scripts/release-check"] {
            assert!(temp.path().join(rel).is_file(), "{rel}");
        }
        assert!(!temp.path().join("AGENTS.md").exists());
        assert!(!temp.path().join("Makefile").exists());
        assert!(!temp.path().join(".github/workflows/ci.yml").exists());
    }
}
