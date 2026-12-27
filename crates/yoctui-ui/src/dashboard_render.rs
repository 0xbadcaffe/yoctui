//! Dashboard render.
use super::*;

mod horizon;
include!("dashboard_render/build_and_tasks.rs");

include!("dashboard_render/actions_and_history.rs");

include!("dashboard_render/command_center.rs");
