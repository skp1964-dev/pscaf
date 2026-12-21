//! Stack argument declarations, independent of the CLI parser.

use std::collections::BTreeMap;

/// Whether a stack argument is a boolean flag or takes a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgKind {
    Flag,
    Value,
}

/// One command-line argument contributed by a stack plugin.
///
/// The host translates this into its own parser so stacks never depend on the
/// parser crate.
#[derive(Clone, Debug)]
pub struct ArgSpec {
    /// Stable identifier, also the key in [`InitRequest::values`].
    pub id: &'static str,
    /// Primary long option without the leading `--`.
    pub long: &'static str,
    /// Extra long aliases.
    pub longs: &'static [&'static str],
    /// Primary short option.
    pub short: Option<char>,
    /// Extra short aliases.
    pub shorts: &'static [char],
    /// Metavariable shown for value arguments.
    pub value_name: &'static str,
    /// Parser default, if any.
    pub default: Option<&'static str>,
    /// Help text.
    pub help: &'static str,
    /// Allowed values for a value argument; empty means any value.
    pub choices: &'static [&'static str],
    /// Flag or value argument.
    pub kind: ArgKind,
}

impl ArgSpec {
    /// A value-taking argument.
    pub const fn value(
        id: &'static str,
        long: &'static str,
        short: Option<char>,
        value_name: &'static str,
        default: Option<&'static str>,
        help: &'static str,
    ) -> Self {
        Self {
            id,
            long,
            longs: &[],
            short,
            shorts: &[],
            value_name,
            default,
            help,
            choices: &[],
            kind: ArgKind::Value,
        }
    }

    /// A boolean flag.
    pub const fn flag(
        id: &'static str,
        long: &'static str,
        short: Option<char>,
        help: &'static str,
    ) -> Self {
        Self {
            id,
            long,
            longs: &[],
            short,
            shorts: &[],
            value_name: "",
            default: None,
            help,
            choices: &[],
            kind: ArgKind::Flag,
        }
    }
}

/// A parsed stack argument value.
#[derive(Clone, Debug, PartialEq)]
pub enum ArgValue {
    Flag(bool),
    Text(String),
}

/// Everything the host parsed for one `init` invocation.
#[derive(Clone, Debug, Default)]
pub struct InitRequest {
    /// Positional project name; `None` or `"."` means the current directory.
    pub name: Option<String>,
    /// Skip environment creation.
    pub no_venv: bool,
    /// Skip git initialisation.
    pub nogit: bool,
    /// Generate a direnv `.envrc`.
    pub envrc: bool,
    /// Packaging flavour requested with `--pkg`.
    pub pkg: Option<String>,
    /// Non-interactive mode.
    pub yes: bool,
    /// Generate the lifecycle set (AGENTS.md, Makefile, CI, VERSION, scripts).
    pub lifecycle: bool,
    /// Generate a CI workflow.
    pub ci: bool,
    /// Generate desktop integration files.
    pub desktop: bool,
    /// Generate shell completions.
    pub completions: bool,
    /// Generate autostart/systemd files.
    pub autostart: bool,
    /// Stack-specific values keyed by [`ArgSpec::id`].
    pub values: BTreeMap<String, ArgValue>,
}

impl InitRequest {
    /// The positional name with the reference default.
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(".")
    }

    /// A stack value, falling back to `default` when absent.
    pub fn text(&self, id: &str, default: &str) -> String {
        match self.values.get(id) {
            Some(ArgValue::Text(text)) => text.clone(),
            _ => default.to_string(),
        }
    }

    /// A stack flag value.
    pub fn flag(&self, id: &str) -> bool {
        matches!(self.values.get(id), Some(ArgValue::Flag(true)))
    }

    /// An optional stack value.
    pub fn optional_text(&self, id: &str) -> Option<String> {
        match self.values.get(id) {
            Some(ArgValue::Text(text)) if !text.is_empty() => Some(text.clone()),
            _ => None,
        }
    }
}
