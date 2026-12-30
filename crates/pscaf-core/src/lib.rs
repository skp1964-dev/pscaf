//! Core project model, stack contract and lifecycle helpers for pscaf.
//!
//! This crate is parser-agnostic: the CLI turns command-line input into an
//! [`InitRequest`], stack plugins declare their extra arguments as
//! [`ArgSpec`]s, and the host owns every mutation through [`Project`] and
//! the lifecycle helpers here.

pub mod arg;
pub mod error;
pub mod lifecycle;
pub mod metadata;
pub mod plan;
pub mod process;
pub mod project;
pub mod stack;
pub mod tasks;
pub mod toml_value;

pub use arg::{ArgKind, ArgSpec, ArgValue, InitRequest};
pub use error::{Error, Result};
pub use lifecycle::{finish, summary, summary_with, RELEASE_CHECK, SYNC_VERSION};
pub use metadata::{pscaf_metadata_block, write_pscaf_metadata};
pub use plan::{
    undo_last, ApplyOptions, ApplyReport, ApplyStatus, Conflict, ConflictReason, Plan, PlanOp,
    UndoReport,
};
pub use process::{run, run_devnull, which};
pub use project::{confirm, mark_project, prepare, split_channels, write, Project};
pub use stack::{Registry, Stack};
pub use tasks::{mise_tasks, Task};
pub use toml_value::TomlValue;
