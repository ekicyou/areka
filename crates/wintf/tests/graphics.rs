#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    reason = "テストごとに使う名が違い、束縛を共有するため"
)]
#[path = "support/bindings.rs"]
mod bindings;
#[path = "graphics/brushes_system_test.rs"]
mod brushes_system_test;
#[path = "graphics/clip_sync_system_test.rs"]
mod clip_sync_system_test;
#[path = "graphics/command_list_test.rs"]
mod command_list_test;
#[path = "graphics/common/mod.rs"]
mod common;
#[path = "graphics/components_test.rs"]
mod components_test;
#[path = "graphics/composite_systems_test.rs"]
mod composite_systems_test;
#[path = "graphics/core_accessor_test.rs"]
mod core_accessor_test;
#[path = "graphics/core_ecs_test.rs"]
mod core_ecs_test;
#[path = "graphics/core_test.rs"]
mod core_test;
#[path = "graphics/dcomp_integration_test.rs"]
mod dcomp_integration_test;
#[path = "graphics/device_lost_recovery_test.rs"]
mod device_lost_recovery_test;
#[path = "support/diag_channels_off.rs"]
mod diag_channels_off;
#[path = "graphics/draw_tree_alloc_test.rs"]
mod draw_tree_alloc_test;
#[path = "graphics/draw_tree_systems_test.rs"]
mod draw_tree_systems_test;
#[path = "graphics/id_target_test.rs"]
mod id_target_test;
#[path = "graphics/init_window_graphics_test.rs"]
mod init_window_graphics_test;
#[path = "graphics/readback_test.rs"]
mod readback_test;
#[path = "graphics/surface_embedding_test.rs"]
mod surface_embedding_test;
#[path = "graphics/surface_optimization_test.rs"]
mod surface_optimization_test;
#[path = "graphics/surface_systems_test.rs"]
mod surface_systems_test;
#[path = "graphics/window_pos_systems_test.rs"]
mod window_pos_systems_test;
#[path = "graphics/wuc_restart_regression_test.rs"]
mod wuc_restart_regression_test;

#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();
