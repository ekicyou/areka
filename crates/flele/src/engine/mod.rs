//! エンジンのスレッドの入口。

mod core;
#[cfg(test)]
mod core_test_support;
mod duck;
mod finish;
mod gain;
mod limits;
mod output_state;
mod routing;
mod sound;
