//! Diagnostics and safe repair (`pscaf doctor`) for generated projects.
//!
//! The doctor is driven by the stack registry: each stack may provide its
//! own detect/render hooks, and the doctor owns the checks. Projects record
//! their stack in `mise.toml` under `[_.pscaf]`, a table mise never reads.
//! Legacy `[_.prj]` metadata is still accepted for detection.

pub mod checks;
pub mod context;
pub mod detect;
pub mod engine;
pub mod fixes;
pub mod stacks;

pub use context::{DoctorArgs, DoctorContext, Issue, Severity};
pub use engine::run_doctor;
