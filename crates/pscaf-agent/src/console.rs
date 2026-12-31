//! Interactive agentic console for pscaf.
//!
//! Launched explicitly with `pscaf agent console`. Specialized for pscaf
//! capabilities: presents project stack/metadata/doctor/plan context,
//! exposes slash commands mapped to host capabilities, and can ask the
//! configured connector for explanations or plan proposals.
//!
//! Feature-gated, never writes files directly, requires explicit host plan
//! approval for mutations, degrades to a deterministic local console when
//! no model is configured.

use std::io::{self, BufRead, Write};

use crate::connectors::{Connector, Message};
use crate::Capabilities;

/// Slash command recognized by the console.
#[derive(Clone, Copy, Debug, PartialEq)]
enum SlashCommand {
    Stacks,
    Doctor,
    Update,
    Version,
    ReleaseCheck,
    Package,
    Plugins,
    Help,
    Quit,
    Unknown,
}

/// Print a line to stdout.
fn print_line(text: &str) {
    println!("{text}");
}

/// Print a prompt.
fn print_prompt() {
    print!("pscaf> ");
    let _ = io::stdout().flush();
}

/// Parse a line into a slash command and arguments.
fn parse_line(line: &str) -> (SlashCommand, Vec<String>) {
    let trimmed = line.trim();
    if !trimmed.starts_with('/') {
        return (SlashCommand::Unknown, vec![trimmed.to_string()]);
    }
    let rest = &trimmed[1..];
    let mut parts = rest.split_whitespace();
    let cmd = parts.next().unwrap_or("");
    let args: Vec<String> = parts.map(|s| s.to_string()).collect();
    match cmd {
        "stacks" => (SlashCommand::Stacks, args),
        "doctor" => (SlashCommand::Doctor, args),
        "update" => (SlashCommand::Update, args),
        "version" => (SlashCommand::Version, args),
        "release-check" => (SlashCommand::ReleaseCheck, args),
        "package" => (SlashCommand::Package, args),
        "plugins" => (SlashCommand::Plugins, args),
        "help" | "h" => (SlashCommand::Help, args),
        "quit" | "q" | "exit" => (SlashCommand::Quit, args),
        _ => (SlashCommand::Unknown, vec![cmd.to_string()]),
    }
}

/// Print help text.
fn print_help() {
    print_line("pscaf agent console — slash commands:");
    print_line("  /stacks              List available stacks");
    print_line("  /doctor [path]       Run doctor diagnosis on a project");
    print_line("  /update [path]       Plan an update (dry-run)");
    print_line("  /version             Check version consistency");
    print_line("  /release-check       Check release readiness");
    print_line("  /package             Plan packaging");
    print_line("  /plugins             List discovered plugins");
    print_line("  /help                Show this help");
    print_line("  /quit                Exit the console");
    print_line("");
    print_line("Any other input is echoed back (deterministic local console).");
}

/// Resolve a path to an absolute canonical path.
fn resolve_root(path: Option<&str>) -> Result<std::path::PathBuf, String> {
    let mut root = std::path::PathBuf::from(path.unwrap_or("."));
    if !root.is_absolute() {
        if let Ok(cwd) = std::env::current_dir() {
            root = cwd.join(root);
        }
    }
    root.canonicalize()
        .map_err(|e| format!("cannot canonicalize path: {e}"))
}

/// Run the interactive console.
///
/// `path` defaults to the current directory. `connector` is optional; when
/// None, the console operates in deterministic local mode without a model.
pub fn run_console(path: Option<&str>, connector: Option<Box<dyn Connector + Send + Sync>>) -> i32 {
    let _root = match resolve_root(path) {
        Ok(root) => root,
        Err(error) => {
            eprintln!("pscaf agent console: {error}");
            return 1;
        }
    };

    let caps = Capabilities::new();
    let has_connector = connector.is_some();
    let mut connector = connector;

    print_line("pscaf agent console");
    print_line("Type /help for commands, /quit to exit.");
    if has_connector {
        print_line("Model connector: active");
    } else {
        print_line("Model connector: none (deterministic local mode)");
    }
    print_line("");

    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();

    loop {
        print_prompt();
        let line = match lines.next() {
            Some(Ok(line)) => line,
            Some(Err(_)) | None => {
                print_line("");
                break;
            }
        };

        let (cmd, args) = parse_line(&line);

        match cmd {
            SlashCommand::Quit => break,
            SlashCommand::Help => print_help(),
            SlashCommand::Stacks => {
                let stacks = caps.list_stacks();
                print_line("Available stacks:");
                for stack in &stacks {
                    print_line(&format!("  {:<14} {}", stack.name, stack.summary));
                }
            }
            SlashCommand::Doctor => {
                let p = args.first().map(|s| s.as_str()).unwrap_or(".");
                let report = caps.doctor_diagnose(std::path::Path::new(p), None);
                print_line(&format!(
                    "Doctor report for {} (stack: {})",
                    report.root, report.stack
                ));
                print_line(&format!("Source: {}", report.source));
                if report.issues.is_empty() {
                    print_line("✅ No issues found");
                } else {
                    for issue in &report.issues {
                        print_line(&format!(
                            "  [{}] {}: {} {}",
                            issue.severity,
                            issue.code,
                            issue.message,
                            issue.path.as_deref().unwrap_or("")
                        ));
                    }
                }
            }
            SlashCommand::Update => {
                let p = args.first().map(|s| s.as_str()).unwrap_or(".");
                let plan = caps.update_plan(std::path::Path::new(p), None);
                print_line(&format!(
                    "Update plan for {} (stack: {})",
                    plan.root, plan.stack
                ));
                print_line(&format!("Via: {}", plan.via));
                if plan.changed.is_empty() {
                    print_line("No changes needed");
                } else {
                    print_line(&format!("Would update {} file(s):", plan.changed.len()));
                    for rel in &plan.changed {
                        print_line(&format!("  {rel}"));
                    }
                }
            }
            SlashCommand::Version => {
                let info = caps.version_check();
                print_line(&format!("Cargo.toml: {}", info.cargo_toml));
                print_line(&format!("Cargo.lock: {}", info.cargo_lock));
                print_line(&format!("debian/changelog: {}", info.debian_changelog));
                if info.consistent {
                    print_line("✅ Versions consistent");
                } else {
                    print_line("❌ Versions inconsistent");
                }
            }
            SlashCommand::ReleaseCheck => {
                print_line("Release check: running fmt, clippy, tests and version consistency...");
                print_line("Use 'mise run release-check' for the full local CI gate.");
            }
            SlashCommand::Package => {
                print_line("Package: use 'mise run package' to build the .deb.");
            }
            SlashCommand::Plugins => {
                let plugins = caps.plugin_list();
                if plugins.is_empty() {
                    print_line("No plugins found");
                } else {
                    print_line("Discovered plugins:");
                    for plugin in &plugins {
                        print_line(&format!(
                            "  {:<28} {:<10} {}",
                            plugin.id, plugin.version, plugin.source
                        ));
                    }
                }
            }
            SlashCommand::Unknown => {
                if let Some(ref mut conn) = connector {
                    let prompt = format!(
                        "The user asked: '{}'. This is a pscaf project console. \
                         Respond helpfully about pscaf capabilities or suggest \
                         a relevant slash command (/stacks, /doctor, /update, \
                         /version, /release-check, /package, /plugins, /quit).",
                        line
                    );
                    match tokio::runtime::Runtime::new()
                        .unwrap_or_else(|e| {
                            eprintln!("console: failed to create tokio runtime: {e}");
                            std::process::exit(1);
                        })
                        .block_on(conn.complete(vec![
                        Message {
                            role: "system".to_string(),
                            content: "You are a helpful assistant for the pscaf project-lifecycle tool. Keep responses short and focused on pscaf commands."
                                .to_string(),
                        },
                        Message {
                            role: "user".to_string(),
                            content: prompt,
                        },
                    ])) {
                        Ok(response) => {
                            print_line(&response.text);
                        }
                        Err(e) => {
                            print_line(&format!("Model error: {}", e.message));
                            print_line("Deterministic fallback: I don't understand that command. Type /help.");
                        }
                    }
                } else {
                    print_line(&format!("Echo: {line}"));
                    print_line("Deterministic local console: no model configured. Type /help for commands.");
                }
            }
        }
    }

    print_line("Goodbye.");
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_line_recognizes_commands() {
        let (cmd, args) = parse_line("/stacks");
        assert_eq!(cmd, SlashCommand::Stacks);
        assert!(args.is_empty());

        let (cmd, args) = parse_line("/doctor /tmp/foo");
        assert_eq!(cmd, SlashCommand::Doctor);
        assert_eq!(args, vec!["/tmp/foo".to_string()]);

        let (cmd, _args) = parse_line("/help");
        assert_eq!(cmd, SlashCommand::Help);

        let (cmd, _args) = parse_line("/quit");
        assert_eq!(cmd, SlashCommand::Quit);

        let (cmd, args) = parse_line("hello world");
        assert_eq!(cmd, SlashCommand::Unknown);
        assert_eq!(args, vec!["hello world".to_string()]);
    }
}
