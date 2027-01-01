//! 背骨の足場 `SpineHarness` の上のテストの宣言と、子が `super` から受け取る `use`。足場へ emo2 の検体を渡す支えも持つ。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};

use crate::spine_harness_helpers_test_support as test_support;
use crate::spine_harness_test_support::{
    LoopDriver, SeatChoices, ShowGateKey, SpineKit, show_gate,
};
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
use areka_shiori_client::ExitKind;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use dola::cue::ActorKey;
use log_capture_kit::capture_logs;
use wintf::ecs::{Point, WindowPos};

use sample_ghost_kit::SampleRoot;
use sample_ghost_kit::emo2::acquire_emo2;

mod alloc_idle_tests;
mod append_choice_tests;
mod append_script_test_support;
mod append_script_tests;
mod gpu_release_tests;
mod parallel_script_tests;
mod parallel_seat_tests;
mod parallel_window_tests;
mod spine_boot_smoke_tests;
mod spine_close_wiring_tests;
mod spine_conformance_lap_tests;
mod spine_conformance_script;
mod spine_conformance_support;
mod spine_display_tests;
mod spine_many_scope_tests;
mod spine_move_cue_tests;
mod spine_seriko_loop_tests;
mod spine_talk_close_tests;
mod spine_text_scale_tests;
mod spine_third_scope_talk_tests;
mod timed_window_integration_tests;

/// 背骨の足場へ、emo2 の使い捨ての複製と記録の捕捉を渡す。
pub(crate) struct Emo2;

impl SpineKit for Emo2 {
    type Sample = SampleRoot;

    fn acquire() -> SampleRoot {
        acquire_emo2()
    }

    fn folder(sample: &SampleRoot) -> &Path {
        sample.folder()
    }

    fn balloon(sample: &SampleRoot) -> &Path {
        sample
            .balloon("emo2-kakukaku")
            .expect("emo2 の同梱バルーン")
    }

    fn capture_lines(f: impl FnOnce()) -> Vec<String> {
        log_capture_kit::capture_logs(f)
    }
}

/// emo2 の検体で組む背骨の足場。
pub(crate) type SpineHarness = crate::spine_harness_test_support::SpineHarness<Emo2>;
