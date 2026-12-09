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
#[path = "com/boundary_refcount_test.rs"]
mod boundary_refcount_test;
#[path = "com/common/mod.rs"]
mod common;
#[path = "com/d2d_ext_test.rs"]
mod d2d_ext_test;
#[path = "com/d3d11_test.rs"]
mod d3d11_test;
