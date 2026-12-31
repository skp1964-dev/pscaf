//! clap-based command line interface for pscaf.
//!
//! The parser only turns argv into an [`InitRequest`]; every mutation is
//! performed by the host and the stack generators in `pscaf-templates`.

use std::collections::BTreeMap;

use clap::{Arg, ArgAction, ArgMatches, ColorChoice, Command};
use pscaf_core::{ArgKind, ArgValue, InitRequest, Registry, Stack};
use pscaf_templates::manuals;
use pscaf_templates::stacks;

mod plugin;
mod update;

/// The version reported by `--version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where a `-h`/`--help` token appeared, for manual selection.
#[derive(Clone)]
enum HelpLevel {
    Top,
    Init,
    Stack(String),
    Doctor,
    Stacks,
    Help,
}

/// Run the CLI and return its exit code.
pub fn run() -> i32 {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let registry = stacks::registry();

    // `pscaf <command> <stack> ... -h` (and `pscaf help <command> <stack>
    // ... -h`) shows that stack's manual even when -h comes after the name.
    if let Some(stack_name) = argv.iter().find(|token| registry.contains(token)) {
        if !argv.is_empty()
            && (argv[0] == "init" || argv[0] == "help")
            && matches!(argv.last().map(String::as_str), Some("-h") | Some("--help"))
        {
            println!("{}", registry.get(stack_name).expect("stack exists").manual);
            return 0;
        }
    }

    let matches = match build_command(&registry)
        .try_get_matches_from(std::iter::once("pscaf".to_string()).chain(argv.iter().cloned()))
    {
        Ok(matches) => matches,
        Err(error) => {
            let code = error.exit_code();
            let _ = error.print();
            return code;
        }
    };

    if matches.get_flag("version") {
        println!("pscaf {VERSION}");
        return 0;
    }

    if let Some(level) = first_help_level(&argv, &registry) {
        print_manual(level, &registry);
        return 0;
    }

    dispatch(&matches, &registry)
}

fn dispatch(matches: &ArgMatches, registry: &Registry) -> i32 {
    match matches.subcommand() {
        None => {
            println!("{}", manuals::SYNOPSIS);
            0
        }
        Some(("stacks", _)) => {
            for stack in registry.sorted() {
                println!("  {:<10} {}", stack.name, stack.summary);
            }
            0
        }
        Some(("doctor", sub)) => pscaf_doctor::run_doctor(&pscaf_doctor::DoctorArgs {
            path: sub
                .get_one::<String>("path")
                .cloned()
                .unwrap_or_else(|| ".".to_string()),
            stack: sub.get_one::<String>("stack").cloned(),
            fix: sub.get_flag("fix"),
            yes: sub.get_flag("yes"),
        }),
        Some(("help", sub)) => {
            let topic: Vec<String> = sub
                .get_many::<String>("topic")
                .map(|values| values.cloned().collect())
                .unwrap_or_default();
            show_help(&topic, registry)
        }
        Some(("plugin", sub)) => match sub.subcommand() {
            Some(("check", check)) => plugin::run_check(
                check
                    .get_one::<String>("path")
                    .map(String::as_str)
                    .unwrap_or("."),
            ),
            Some(("list", list)) => {
                plugin::run_list(list.get_one::<String>("path").map(String::as_str))
            }
            Some(("lock", lock)) => {
                plugin::run_lock(lock.get_one::<String>("path").map(String::as_str))
            }
            Some(("scaffold", scaffold)) => plugin::run_scaffold(
                scaffold
                    .get_one::<String>("name")
                    .map(String::as_str)
                    .unwrap_or_default(),
                scaffold.get_one::<String>("path").map(String::as_str),
                scaffold.get_one::<String>("stack").map(String::as_str),
            ),
            Some(("info", info)) => plugin::run_info(
                info.get_one::<String>("id")
                    .map(String::as_str)
                    .unwrap_or_default(),
                info.get_one::<String>("path").map(String::as_str),
            ),
            _ => {
                println!("pscaf plugin - manage stack plugins\n\nusage:\n  pscaf plugin check <path>\n  pscaf plugin list [--path <project>]\n  pscaf plugin info <id> [--path <project>]\n  pscaf plugin lock [--path <project>]");
                0
            }
        },
        Some(("update", sub)) => update::run_update(&update::UpdateArgs {
            path: sub
                .get_one::<String>("path")
                .cloned()
                .unwrap_or_else(|| ".".to_string()),
            stack: sub.get_one::<String>("stack").cloned(),
            dry_run: sub.get_flag("dry_run"),
            force: sub.get_flag("force"),
            yes: sub.get_flag("yes"),
            prune: sub.get_flag("prune"),
            interactive: sub.get_flag("interactive"),
        }),
        Some(("undo", sub)) => update::run_undo(
            sub.get_one::<String>("path")
                .map(String::as_str)
                .unwrap_or("."),
        ),
        Some(("init", sub)) => match sub.subcommand() {
            None => {
                println!("{}", init_synopsis(registry));
                0
            }
            Some((name, stack_matches)) => match registry.get(name) {
                Some(stack) => match stack.run(&build_request(stack_matches, stack)) {
                    Ok(code) => code,
                    Err(error) => {
                        eprintln!("Error: {error}");
                        1
                    }
                },
                None => 2,
            },
        },
        Some(_) => 2,
    }
}

fn build_request(matches: &ArgMatches, stack: &Stack) -> InitRequest {
    let mut values = BTreeMap::new();
    for spec in stack.arg_specs() {
        let value = match spec.kind {
            ArgKind::Flag => ArgValue::Flag(matches.get_flag(spec.id)),
            ArgKind::Value => ArgValue::Text(
                matches
                    .get_one::<String>(spec.id)
                    .cloned()
                    .unwrap_or_default(),
            ),
        };
        values.insert(spec.id.to_string(), value);
    }
    InitRequest {
        name: matches.get_one::<String>("project_name").cloned(),
        no_venv: matches.get_flag("no_venv"),
        nogit: matches.get_flag("nogit"),
        envrc: matches.get_flag("envrc"),
        pkg: matches.get_one::<String>("pkg").cloned(),
        yes: matches.get_flag("yes"),
        lifecycle: matches.get_flag("lifecycle"),
        ci: matches.get_flag("ci"),
        desktop: matches.get_flag("desktop"),
        completions: matches.get_flag("completions"),
        autostart: matches.get_flag("autostart"),
        values,
    }
}

fn first_help_level(argv: &[String], registry: &Registry) -> Option<HelpLevel> {
    let mut level = HelpLevel::Top;
    for token in argv {
        match token.as_str() {
            "-h" | "--help" => return Some(level),
            "init" if matches!(level, HelpLevel::Top) => level = HelpLevel::Init,
            "doctor" if matches!(level, HelpLevel::Top) => level = HelpLevel::Doctor,
            "stacks" if matches!(level, HelpLevel::Top) => level = HelpLevel::Stacks,
            "help" if matches!(level, HelpLevel::Top) => level = HelpLevel::Help,
            name if matches!(level, HelpLevel::Init) && registry.contains(name) => {
                level = HelpLevel::Stack(registry.get(name).expect("stack exists").name.clone());
            }
            _ => {}
        }
    }
    None
}

fn print_manual(level: HelpLevel, registry: &Registry) {
    match level {
        HelpLevel::Top | HelpLevel::Help => println!("{}", manuals::MANUAL),
        HelpLevel::Init => println!("{}", init_manual(registry)),
        HelpLevel::Stack(name) => {
            let stack = registry.get(&name).expect("stack exists");
            println!("{}", stack.manual);
        }
        HelpLevel::Doctor => println!("{}", manuals::DOCTOR_MANUAL),
        HelpLevel::Stacks => println!("{}", manuals::MANUAL_STACKS),
    }
}

fn stack_table(registry: &Registry, indent: usize) -> String {
    let pad = " ".repeat(indent);
    registry
        .sorted()
        .iter()
        .map(|stack| format!("{pad}{:<10} {}", stack.name, stack.summary))
        .collect::<Vec<_>>()
        .join("\n")
}

fn init_synopsis(registry: &Registry) -> String {
    format!(
        "pscaf init - create a project from a stack\n\n\
         usage:\n\
         \x20 pscaf init <stack> [<name>] [options]\n\n\
         stacks:\n\
         {}\n\n\
         Warning: init in the current directory may overwrite files and\n\
         stage existing changes. Use a new directory or inspect files first;\n\
         use --nogit to skip staging.\n\n\
         Run 'pscaf init -h' for full help or 'pscaf init <stack> -h' for a stack.",
        stack_table(registry, 2)
    )
}

fn init_manual(registry: &Registry) -> String {
    manuals::MANUAL_INIT.replace("STACKS_TABLE", &stack_table(registry, 4))
}

fn help_topics(registry: &Registry) -> BTreeMap<String, String> {
    let mut topics = BTreeMap::new();
    topics.insert("init".to_string(), init_manual(registry));
    for name in ["uv", "pixi", "node", "node-ts"] {
        if let Some(stack) = registry.get(name) {
            topics.insert(format!("init {name}"), stack.manual.to_string());
        }
    }
    topics.insert("doctor".to_string(), manuals::DOCTOR_MANUAL.to_string());
    topics.insert("stacks".to_string(), manuals::MANUAL_STACKS.to_string());
    topics.insert("help".to_string(), manuals::MANUAL.to_string());
    for stack in registry.iter() {
        topics.insert(stack.name.to_string(), stack.manual.to_string());
        topics.insert(format!("init {}", stack.name), stack.manual.to_string());
        topics.insert(format!("stacks {}", stack.name), stack.manual.to_string());
        topics.insert(format!("help {}", stack.name), stack.manual.to_string());
    }
    topics
}

fn show_help(topic: &[String], registry: &Registry) -> i32 {
    if topic.is_empty() {
        println!("{}", manuals::MANUAL);
        return 0;
    }
    let topics = help_topics(registry);
    let key = topic.join(" ");
    if let Some(text) = topics.get(&key) {
        println!("{text}");
        return 0;
    }
    eprintln!("no manual for '{key}'. topics:");
    for name in topics.keys() {
        eprintln!("  {name}");
    }
    2
}

fn help_arg() -> Arg {
    Arg::new("help")
        .short('h')
        .long("help")
        .action(ArgAction::SetTrue)
        .help("show this manual")
}

fn to_clap(spec: &pscaf_core::ArgSpec) -> Arg {
    let mut arg = Arg::new(spec.id).long(spec.long).help(spec.help);
    if let Some(short) = spec.short {
        arg = arg.short(short);
    }
    for alias in spec.longs {
        arg = arg.visible_alias(*alias);
    }
    for alias in spec.shorts {
        arg = arg.short_alias(*alias);
    }
    match spec.kind {
        ArgKind::Flag => arg.action(ArgAction::SetTrue),
        ArgKind::Value => {
            arg = arg.value_name(spec.value_name).num_args(1);
            if let Some(default) = spec.default {
                arg = arg.default_value(default);
            }
            if !spec.choices.is_empty() {
                arg = arg.value_parser(clap::builder::PossibleValuesParser::new(spec.choices));
            }
            arg
        }
    }
}

fn build_command(registry: &Registry) -> Command {
    let mut init = Command::new("init")
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        .arg(help_arg());

    let mut stack_commands = Vec::new();
    for stack in registry.sorted() {
        let mut command = Command::new(stack.name.as_str())
            .disable_help_flag(true)
            .disable_help_subcommand(true)
            .arg(help_arg());
        for spec in stack.arg_specs() {
            command = command.arg(to_clap(&spec));
        }
        command = command
            .arg(
                Arg::new("project_name")
                    .value_name("name")
                    .num_args(0..=1)
                    .default_value(".")
                    .help("Project name / directory (default: current directory)"),
            )
            .arg(
                Arg::new("no_venv")
                    .long("no-venv")
                    .action(ArgAction::SetTrue)
                    .help("Skip environment creation"),
            )
            .arg(
                Arg::new("nogit")
                    .long("nogit")
                    .visible_alias("no-git")
                    .action(ArgAction::SetTrue)
                    .help("Skip git initialisation"),
            )
            .arg(
                Arg::new("envrc")
                    .long("envrc")
                    .action(ArgAction::SetTrue)
                    .help("Generate a .envrc (direnv hook) for the project"),
            )
            .arg(
                Arg::new("pkg")
                    .long("pkg")
                    .value_name("PKG")
                    .num_args(1)
                    .help("Packaging flavour (default: deb): deb, appimage, flatpak, none"),
            )
            .arg(
                Arg::new("lifecycle")
                    .long("lifecycle")
                    .action(ArgAction::SetTrue)
                    .help("Generate lifecycle files (AGENTS.md, Makefile, CI, VERSION, version/release scripts)"),
            )
            .arg(
                Arg::new("ci")
                    .long("ci")
                    .action(ArgAction::SetTrue)
                    .help("Generate a GitHub Actions CI workflow"),
            )
            .arg(
                Arg::new("desktop")
                    .long("desktop")
                    .action(ArgAction::SetTrue)
                    .help("Generate desktop integration files"),
            )
            .arg(
                Arg::new("completions")
                    .long("completions")
                    .action(ArgAction::SetTrue)
                    .help("Generate bash completions"),
            )
            .arg(
                Arg::new("autostart")
                    .long("autostart")
                    .action(ArgAction::SetTrue)
                    .help("Generate autostart and systemd user unit files"),
            )
            .arg(
                Arg::new("yes")
                    .short('y')
                    .long("yes")
                    .action(ArgAction::SetTrue)
                    .help("Non-interactive (skip prompts)"),
            );
        stack_commands.push(command);
    }
    init = init.subcommands(stack_commands);

    let stack_names = registry
        .sorted()
        .iter()
        .map(|stack| stack.name.as_str())
        .collect::<Vec<&str>>();
    let doctor = Command::new("doctor")
        .disable_help_flag(true)
        .disable_help_subcommand(true)
        .arg(help_arg())
        .arg(
            Arg::new("path")
                .value_name("path")
                .num_args(0..=1)
                .default_value("."),
        )
        .arg(
            Arg::new("stack")
                .long("stack")
                .value_name("<name>")
                .value_parser(clap::builder::PossibleValuesParser::new(
                    stack_names.clone(),
                )),
        )
        .arg(Arg::new("fix").long("fix").action(ArgAction::SetTrue))
        .arg(
            Arg::new("yes")
                .short('y')
                .long("yes")
                .action(ArgAction::SetTrue),
        );

    Command::new("pscaf")
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .subcommand_required(false)
        .arg_required_else_help(false)
        .color(ColorChoice::Never)
        .arg(help_arg())
        .arg(
            Arg::new("version")
                .long("version")
                .short('v')
                .action(ArgAction::SetTrue),
        )
        .subcommand(init)
        .subcommand(doctor)
        .subcommand(
            Command::new("stacks")
                .disable_help_flag(true)
                .arg(help_arg()),
        )
        .subcommand(
            Command::new("help")
                .disable_help_flag(true)
                .arg(help_arg())
                .arg(
                    Arg::new("topic")
                        .value_name("<topic>")
                        .num_args(0..)
                        .action(ArgAction::Append),
                ),
        )
        .subcommand(
            Command::new("update")
                .disable_help_flag(true)
                .arg(help_arg())
                .arg(
                    Arg::new("path")
                        .value_name("path")
                        .num_args(0..=1)
                        .default_value("."),
                )
                .arg(
                    Arg::new("stack")
                        .long("stack")
                        .value_name("<name>")
                        .value_parser(clap::builder::PossibleValuesParser::new(
                            stack_names.clone(),
                        )),
                )
                .arg(
                    Arg::new("dry_run")
                        .long("dry-run")
                        .action(ArgAction::SetTrue),
                )
                .arg(Arg::new("force").long("force").action(ArgAction::SetTrue))
                .arg(Arg::new("prune").long("prune").action(ArgAction::SetTrue))
                .arg(
                    Arg::new("interactive")
                        .short('i')
                        .long("interactive")
                        .action(ArgAction::SetTrue),
                )
                .arg(
                    Arg::new("yes")
                        .short('y')
                        .long("yes")
                        .action(ArgAction::SetTrue),
                ),
        )
        .subcommand(
            Command::new("plugin")
                .disable_help_flag(true)
                .arg(help_arg())
                .subcommand(
                    Command::new("check")
                        .disable_help_flag(true)
                        .arg(help_arg())
                        .arg(Arg::new("path").value_name("path").required(true)),
                )
                .subcommand(
                    Command::new("list")
                        .disable_help_flag(true)
                        .arg(help_arg())
                        .arg(Arg::new("path").long("path").value_name("path").num_args(1)),
                )
                .subcommand(
                    Command::new("lock")
                        .disable_help_flag(true)
                        .arg(help_arg())
                        .arg(Arg::new("path").long("path").value_name("path").num_args(1)),
                )
                .subcommand(
                    Command::new("scaffold")
                        .disable_help_flag(true)
                        .arg(help_arg())
                        .arg(Arg::new("name").value_name("name").required(true))
                        .arg(
                            Arg::new("path")
                                .long("path")
                                .value_name("parent")
                                .num_args(1),
                        )
                        .arg(
                            Arg::new("stack")
                                .long("stack")
                                .value_name("stack")
                                .num_args(1),
                        ),
                )
                .subcommand(
                    Command::new("info")
                        .disable_help_flag(true)
                        .arg(help_arg())
                        .arg(Arg::new("id").value_name("id").required(true))
                        .arg(Arg::new("path").long("path").value_name("path").num_args(1)),
                ),
        )
        .subcommand(
            Command::new("undo")
                .disable_help_flag(true)
                .arg(help_arg())
                .arg(
                    Arg::new("path")
                        .value_name("path")
                        .num_args(0..=1)
                        .default_value("."),
                ),
        )
}
