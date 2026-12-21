//! First-party stack plugins.
//!
//! Registration order mirrors the reference implementation; every lookup
//! that is user-visible sorts by stack name instead.

pub mod c;
pub mod cargo;
pub mod cpp;
pub mod go;
pub mod linux_driver_c;
pub mod linux_driver_rust;
pub mod node;
pub mod python;
pub mod python_c_ext;
pub mod react;
pub mod react_native;
pub mod rust_ffi;

use pscaf_core::{Registry, Stack};

/// All bundled stacks in registration order.
pub static STACKS: &[&Stack] = &[
    &python::UV,
    &python::PIXI,
    &node::NODE,
    &node::NODE_TS,
    &react::REACT,
    &react_native::REACT_NATIVE,
    &go::GO,
    &linux_driver_c::LINUX_DRIVER_C,
    &linux_driver_rust::LINUX_DRIVER_RUST,
    &c::C,
    &cpp::CPP,
    &python_c_ext::PYTHON_C_EXT,
    &rust_ffi::RUST_FFI,
    &cargo::CARGO,
];

/// The registry of bundled stacks.
pub fn registry() -> Registry {
    Registry::new(STACKS)
}

/// Compiled-in plugin manifests as (logical root, JSONC text).
///
/// Bundled plugins are part of the binary, so their template paths are
/// resolved by the host's compiled-in template table rather than the
/// filesystem.
pub fn bundled_plugins() -> &'static [(&'static str, &'static str)] {
    &[
        (
            "stack-cargo",
            include_str!("../../../../plugins/stack-cargo/plugin.jsonc"),
        ),
        (
            "stack-node",
            include_str!("../../../../plugins/stack-node/plugin.jsonc"),
        ),
        (
            "stack-react",
            include_str!("../../../../plugins/stack-react/plugin.jsonc"),
        ),
        (
            "stack-react-native",
            include_str!("../../../../plugins/stack-react-native/plugin.jsonc"),
        ),
        (
            "stack-c",
            include_str!("../../../../plugins/stack-c/plugin.jsonc"),
        ),
        (
            "stack-cpp",
            include_str!("../../../../plugins/stack-cpp/plugin.jsonc"),
        ),
        (
            "stack-python-c-ext",
            include_str!("../../../../plugins/stack-python-c-ext/plugin.jsonc"),
        ),
        (
            "stack-go",
            include_str!("../../../../plugins/stack-go/plugin.jsonc"),
        ),
        (
            "stack-linux-driver-c",
            include_str!("../../../../plugins/stack-linux-driver-c/plugin.jsonc"),
        ),
        (
            "stack-linux-driver-rust",
            include_str!("../../../../plugins/stack-linux-driver-rust/plugin.jsonc"),
        ),
        (
            "stack-rust-ffi",
            include_str!("../../../../plugins/stack-rust-ffi/plugin.jsonc"),
        ),
        (
            "stack-python",
            include_str!("../../../../plugins/stack-python/plugin.jsonc"),
        ),
    ]
}
