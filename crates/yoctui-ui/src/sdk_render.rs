//! Sdk render.
use super::*;

include!("sdk_render/workspace.rs");

include!("sdk_render/sdk_dialogs.rs");

include!("sdk_render/qemu_dialogs.rs");

include!("sdk_render/wic_create.rs");

include!("sdk_render/wic_device.rs");

include!("sdk_render/platform_workspace.rs");
#[path = "sdk_render/tree_browser.rs"]
mod tree_browser;

#[cfg(test)]
#[path = "tests/platform_inspection_progress.rs"]
mod platform_inspection_progress_tests;
