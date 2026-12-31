//! The stack plugin contract and its registry.

use std::path::Path;

use crate::arg::{ArgSpec, InitRequest};
use crate::error::Result;
use crate::project::Project;

/// A stack plugin: argument declarations plus a generator.
///
/// `detect` and `render` are the hooks the doctor uses to recognise a
/// project and to reconstruct its expected files; stacks without a renderer
/// fall back to generic checks only.
///
/// Stacks may be compiled-in (static closures) or built at runtime from a
/// [`PluginManifest`](crate::stack::StackDecl) via [`PluginStack`](crate::stack::PluginStack).
type ArgsFn = Box<dyn Fn() -> Vec<ArgSpec> + Send + Sync>;
type GenerateFn = Box<dyn Fn(&InitRequest) -> Result<i32> + Send + Sync>;
type DetectFn = Box<dyn Fn(&Path) -> bool + Send + Sync>;
type RenderFn = Box<dyn Fn(&Project) -> Result<()> + Send + Sync>;

pub struct Stack {
    pub name: String,
    pub summary: String,
    pub manual: String,
    /// Extra command-line arguments this stack accepts.
    pub args: ArgsFn,
    /// Generate the project; the exit code is returned to the CLI.
    pub generate: GenerateFn,
    /// Recognise a project of this stack from its files.
    pub detect: Option<DetectFn>,
    /// Write the stack's files for an already-populated project.
    pub render: Option<RenderFn>,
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
        self.detect.as_ref().map(|d| d(root)).unwrap_or(false)
    }

    /// Render the stack's expected files into `project.dir`.
    pub fn render(&self, project: &Project) -> Result<()> {
        self.render
            .as_ref()
            .map(|r| r(project))
            .unwrap_or_else(|| Err(crate::Error::new("stack has no template renderer")))
    }
}

/// A set of registered stacks, looked up by name.
pub struct Registry {
    stacks: Vec<&'static Stack>,
}

impl Registry {
    /// Wrap a vector of stack references.
    pub fn new(stacks: Vec<&'static Stack>) -> Self {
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
    pub fn iter(&self) -> Vec<&'static Stack> {
        self.stacks.clone()
    }

    /// All stacks sorted by name.
    pub fn sorted(&self) -> Vec<&'static Stack> {
        let mut stacks = self.stacks.to_vec();
        stacks.sort_by_key(|stack| stack.name.clone());
        stacks
    }
}
