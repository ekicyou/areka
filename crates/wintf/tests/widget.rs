// tests/widget.rs — wintf widget domain test entry point
#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments
)]
#[path = "support/bindings.rs"]
mod bindings;
#[path = "widget/bitmap_source_integration_test.rs"]
mod bitmap_source_integration_test;
#[path = "com/common/mod.rs"]
mod common;
#[path = "widget/entity_name_format_test.rs"]
mod entity_name_format_test;
#[path = "widget/label_defaults_test.rs"]
mod label_defaults_test;
