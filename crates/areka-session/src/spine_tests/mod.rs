//! 背骨の足場 `SpineHarness` の上のテストの宣言と、子が `super` から受け取る `use`。足場へ emo2 の検体を渡す支えも持つ。

use std::path::Path;

use areka_runtime::spine::*;
use areka_runtime::target_map::shell_target;
use dola::cue::ActorKey;
use sample_ghost_kit::SampleRoot;
use sample_ghost_kit::emo2::acquire_emo2;

use crate::spine_harness_test_support::{LoopDriver, SpineKit};

mod alloc_idle_tests;
mod spine_boot_smoke_tests;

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
