//! 背骨の足場（areka-session の `SpineHarness`）を使う子のテストの宣言と、子が `super` から受け取る `use`。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

use areka_emo_compose::{BindSet, PatternState};
use areka_emo_present::{PresentCommand, TargetId};
use areka_ghost::TalkGate;
use areka_ghost::dispatcher::DispatcherMsg;
use areka_kanade::{CloseReason, ShioriBackend};
use areka_placement::test_support::give_fake_handles;
use areka_runtime::frame::test_support::count_level;
use areka_runtime::frame::{
    RuntimeWiring, all_shown, run_dpi_phase, run_move_drain_with, run_text_scale_phase,
};
use areka_runtime::shell_box_assets::ShellBoxAssets;
use areka_runtime::spine::*;
use areka_runtime::talk_clock::TalkClock;
use areka_runtime::talk_lifecycle::TalkLifecycleSignal;
use areka_runtime::target_map::{balloon_target, shell_target};
use areka_seriko::LoopRng;
use areka_session::spine_harness_helpers_test_support as test_support;
use areka_session::spine_harness_test_support::{LoopDriver, SeatChoices, ShowGateKey, show_gate};
use areka_shiori_client::ExitKind;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use dola::cue::ActorKey;
use log_capture_kit::capture_logs;
use wintf::ecs::{Point, WindowPos};

use crate::sample_test_support::SpineHarness;

#[path = "alloc_idle_tests.rs"]
mod alloc_idle_tests;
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
#[path = "append_choice_tests.rs"]
mod append_choice_tests;
#[path = "append_script_test_support.rs"]
mod append_script_test_support;
#[path = "append_script_tests.rs"]
mod append_script_tests;
#[path = "spine_boot_smoke_tests.rs"]
mod boot_smoke_tests;
#[path = "spine_close_wiring_tests.rs"]
mod close_wiring_tests;
#[path = "spine_conformance_lap_tests.rs"]
mod conformance_lap_tests;
#[path = "spine_conformance_script.rs"]
mod conformance_script;
#[path = "spine_conformance_support.rs"]
mod conformance_support;
#[path = "spine_display_tests.rs"]
mod display_tests;
#[path = "spine_many_scope_tests.rs"]
mod many_scope_tests;
#[path = "spine_move_cue_tests.rs"]
mod move_cue_tests;
#[path = "parallel_script_tests.rs"]
mod parallel_script_tests;
#[path = "parallel_seat_tests.rs"]
mod parallel_seat_tests;
#[path = "parallel_window_tests.rs"]
mod parallel_window_tests;
#[path = "spine_seriko_loop_tests.rs"]
mod seriko_loop_tests;
#[path = "spine_talk_close_tests.rs"]
mod talk_close_tests;
#[path = "spine_text_scale_tests.rs"]
mod text_scale_tests;
#[path = "spine_third_scope_talk_tests.rs"]
mod third_scope_talk_tests;
#[path = "timed_window_integration_tests.rs"]
mod timed_window_integration_tests;
