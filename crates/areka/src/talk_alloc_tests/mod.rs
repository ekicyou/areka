//! 確保を数える 3 組の置き場と、子が `super` から受け取る `use`。

use areka_runtime::spine::*;
use areka_runtime::target_map::shell_target;
use areka_session::spine_harness_test_support::{LoopDriver, SeatChoices};

use crate::sample_test_support::SpineHarness;

mod alloc_talk_shiori_tests;
mod alloc_talk_test_support;
mod alloc_talk_test_support_shiori;
mod alloc_talk_tests;
mod alloc_talk_ways_tests;
