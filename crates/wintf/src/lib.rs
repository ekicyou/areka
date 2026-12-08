mod api;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
mod bindings;
#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
#[allow(
    dead_code,
    reason = "windows-bindgen は bitfield の構造体に読み書きの関数を全部出す"
)]
mod bindings_display_config;
pub mod com;
pub mod ecs;
pub mod numerics;
mod runtime;
#[cfg(test)]
mod test_crash_report;
mod win_style;

pub use wintf_winmsg_executor as executor;

pub use runtime::*;
pub use win_style::*;

#[cfg(test)]
#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();
