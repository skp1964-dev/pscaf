// SPDX-License-Identifier: GPL-2.0

//! my_mod kernel module.

use kernel::prelude::*;

module! {
    type: My_modModule,
    name: "my_mod",
    author: "",
    description: "my_mod kernel module",
    license: "GPL",
}

struct My_modModule;

impl kernel::Module for My_modModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        pr_info!("my_mod: loaded\n");
        Ok(Self)
    }
}

impl Drop for My_modModule {
    fn drop(&mut self) {
        pr_info!("my_mod: unloaded\n");
    }
}
