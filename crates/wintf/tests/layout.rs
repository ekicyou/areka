// wintf layout 領域のテストの入口
#[path = "layout/arrangement_bounds_test/mod.rs"]
mod arrangement_bounds_test;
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
#[path = "layout/box_style_consolidation_test.rs"]
mod box_style_consolidation_test;
#[path = "layout/boxstyle_coordinate_separation_test/mod.rs"]
mod boxstyle_coordinate_separation_test;
#[path = "layout/client_area_positioning_test.rs"]
mod client_area_positioning_test;
#[path = "layout/component_conversion_test.rs"]
mod component_conversion_test;
#[path = "layout/component_hooks_test.rs"]
mod component_hooks_test;
#[path = "layout/dimension_conversion_test.rs"]
mod dimension_conversion_test;
#[path = "layout/feedback_loop_convergence_test.rs"]
mod feedback_loop_convergence_test;
#[path = "layout/graphics_sync_test.rs"]
mod graphics_sync_test;
#[path = "layout/hierarchical_bounds_test.rs"]
mod hierarchical_bounds_test;
#[path = "layout/metrics_test.rs"]
mod metrics_test;
#[path = "layout/taffy_advanced_test/mod.rs"]
mod taffy_advanced_test;
#[path = "layout/taffy_child_order_test.rs"]
mod taffy_child_order_test;
#[path = "layout/taffy_flex_layout_pure_test.rs"]
mod taffy_flex_layout_pure_test;
#[path = "layout/taffy_layout_integration_test/mod.rs"]
mod taffy_layout_integration_test;
