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
use std::sync::LazyLock;

/// All bundled stacks in registration order (referenced by their `LazyLock`).
pub static STACKS: LazyLock<Vec<&'static Stack>> = LazyLock::new(|| {
    vec![
        &*python::UV,
        &*python::PIXI,
        &*node::NODE,
        &*node::NODE_TS,
        &*react::REACT,
        &*react_native::REACT_NATIVE,
        &*go::GO,
        &*linux_driver_c::LINUX_DRIVER_C,
        &*linux_driver_rust::LINUX_DRIVER_RUST,
        &*c::C,
        &*cpp::CPP,
        &*python_c_ext::PYTHON_C_EXT,
        &*rust_ffi::RUST_FFI,
        &*cargo::CARGO,
    ]
});

/// The registry of bundled stacks.
pub fn registry() -> Registry {
    // `&'static Stack` is `Copy`, so cloning the vec just copies references.
    Registry::new((*STACKS).clone())
}

/// Compiled-in plugin manifests as (logical root, JSONC text).
///
/// Bundled plugins are part of the binary, so their template paths are
/// resolved by the host's compiled-in template table rather than the
/// filesystem.
#[allow(clippy::items_after_test_module)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_stack_is_declared_by_a_bundled_plugin() {
        let host = pscaf_manifest::HostInfo::current();
        let mut declared: BTreeSet<String> = BTreeSet::new();
        for (root, text) in bundled_plugins() {
            let manifest = pscaf_manifest::PluginManifest::parse(text)
                .unwrap_or_else(|error| panic!("{root}: {error}"));
            pscaf_manifest::validate_manifest(&manifest, &host)
                .unwrap_or_else(|error| panic!("{root}: {error}"));
            for stack in &manifest.stacks {
                assert!(
                    declared.insert(stack.name.clone()),
                    "stack {} is declared twice",
                    stack.name
                );
                let known = (&*STACKS)
                    .iter()
                    .find(|candidate| candidate.name == stack.name)
                    .unwrap_or_else(|| panic!("manifest declares unknown stack {}", stack.name));
                assert_eq!(known.summary, stack.summary, "{} summary", stack.name);
            }
        }
        for stack in &*STACKS {
            assert!(
                declared.contains(&stack.name),
                "stack {} has no bundled plugin manifest",
                stack.name
            );
            assert!(
                stack.detect.is_some(),
                "stack {} has no detect hook",
                stack.name
            );
            assert!(
                stack.render.is_some(),
                "stack {} has no render hook",
                stack.name
            );
        }
    }
}
