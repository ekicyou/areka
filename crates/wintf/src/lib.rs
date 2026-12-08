mod api;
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
