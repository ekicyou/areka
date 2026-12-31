//! 背骨の足場（areka-session の `SpineHarness`）を使う確保のテストの宣言と、子が `super` から受け取る `use`。

use areka_runtime::spine::*;
use areka_runtime::target_map::shell_target;
use areka_session::spine_harness_test_support::{LoopDriver, SeatChoices};

use crate::sample_test_support::SpineHarness;

#[path = "alloc_talk_shiori_tests.rs"]
mod alloc_talk_shiori_tests;
#[path = "alloc_talk_test_support.rs"]
mod alloc_talk_test_support;
#[path = "alloc_talk_test_support_shiori.rs"]
mod alloc_talk_test_support_shiori;
#[path = "alloc_talk_tests.rs"]
mod alloc_talk_tests;
#[path = "alloc_talk_ways_tests.rs"]
mod alloc_talk_ways_tests;
