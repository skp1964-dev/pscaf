// SPDX-License-Identifier: GPL-2.0

//! demo kernel module.

use kernel::prelude::*;

module! {
    type: DemoModule,
    name: "demo",
    author: "",
    description: "demo kernel module",
    license: "GPL",
}

struct DemoModule;

impl kernel::Module for DemoModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        pr_info!("demo: loaded\n");
        Ok(Self)
    }
}

impl Drop for DemoModule {
    fn drop(&mut self) {
        pr_info!("demo: unloaded\n");
    }
}
