//! The stack plugin contract and its registry.

use crate::arg::{ArgSpec, InitRequest};
use crate::error::Result;

/// A first-party stack plugin: argument declarations plus a generator.
pub struct Stack {
    pub name: &'static str,
    pub summary: &'static str,
    pub manual: &'static str,
    /// Extra command-line arguments this stack accepts.
    pub args: fn() -> Vec<ArgSpec>,
    /// Generate the project; the exit code is returned to the CLI.
    pub generate: fn(&InitRequest) -> Result<i32>,
}

impl Stack {
    /// The stack's argument declarations.
    pub fn arg_specs(&self) -> Vec<ArgSpec> {
        (self.args)()
    }

    /// Run the stack generator.
    pub fn run(&self, request: &InitRequest) -> Result<i32> {
        (self.generate)(request)
    }
}

/// A set of registered stacks, looked up by name.
#[derive(Clone, Copy)]
pub struct Registry {
    stacks: &'static [&'static Stack],
}

impl Registry {
    /// Wrap a static stack table.
    pub const fn new(stacks: &'static [&'static Stack]) -> Self {
        Self { stacks }
    }

    /// Find a stack by name.
    pub fn get(&self, name: &str) -> Option<&'static Stack> {
        self.stacks.iter().copied().find(|stack| stack.name == name)
    }

    /// Whether a stack with this name exists.
    pub fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// All stacks in registration order.
    pub fn iter(&self) -> impl Iterator<Item = &'static Stack> {
        self.stacks.iter().copied()
    }

    /// All stacks sorted by name.
    pub fn sorted(&self) -> Vec<&'static Stack> {
        let mut stacks = self.stacks.to_vec();
        stacks.sort_by_key(|stack| stack.name);
        stacks
    }
}
