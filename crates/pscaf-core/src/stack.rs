//! The stack plugin contract and its registry.

use std::path::Path;

use crate::arg::{ArgSpec, InitRequest};
use crate::error::Result;
use crate::project::Project;

/// A first-party stack plugin: argument declarations plus a generator.
///
/// `detect` and `render` are the hooks the doctor uses to recognise a
/// project and to reconstruct its expected files; stacks without a renderer
/// fall back to generic checks only.
pub struct Stack {
    pub name: &'static str,
    pub summary: &'static str,
    pub manual: &'static str,
    /// Extra command-line arguments this stack accepts.
    pub args: fn() -> Vec<ArgSpec>,
    /// Generate the project; the exit code is returned to the CLI.
    pub generate: fn(&InitRequest) -> Result<i32>,
    /// Recognise a project of this stack from its files.
    pub detect: Option<fn(&Path) -> bool>,
    /// Write the stack's files for an already-populated project.
    pub render: Option<fn(&Project) -> Result<()>>,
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

    /// Whether this stack recognises the project rooted at `root`.
    pub fn detects(&self, root: &Path) -> bool {
        match self.detect {
            Some(detect) => detect(root),
            None => false,
        }
    }

    /// Render the stack's expected files into `project.dir`.
    pub fn render(&self, project: &Project) -> Result<()> {
        match self.render {
            Some(render) => render(project),
            None => Err(crate::Error::new("stack has no template renderer")),
        }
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
