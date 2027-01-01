//! 切替の足場を本体の系の登録で組む支えと、背骨の足場へ emo2 の検体を渡す支え。
//!
//! emo2 検体の取得は `sample_ghost_kit::emo2` が持つ。

use std::path::Path;

use sample_ghost_kit::SampleRoot;
use sample_ghost_kit::emo2::acquire_emo2;

use areka_session::ghost_switch_test_support::{BALLOON, FakeShiori, RigSample, SwitchRig};
use areka_session::spine_harness_test_support::SpineKit;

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
pub(crate) type SpineHarness = areka_session::spine_harness_test_support::SpineHarness<Emo2>;

/// emo2 の使い捨ての複製と本体の系の登録で、切替の足場を組む。
pub(crate) fn switch_rig(scripts: Vec<(&str, FakeShiori)>) -> SwitchRig {
    let sample = acquire_emo2();
    let sample = RigSample {
        root: sample.root().to_path_buf(),
        ghost: sample.folder().to_path_buf(),
        bundled_balloon: sample
            .balloon(BALLOON)
            .expect("emo2 の同梱バルーン")
            .to_path_buf(),
        keep: Box::new(sample),
    };
    switch_rig_of(sample, scripts)
}

/// 与えた検体と本体の系の登録で、切替の足場を組む。
pub(crate) fn switch_rig_of(sample: RigSample, scripts: Vec<(&str, FakeShiori)>) -> SwitchRig {
    let mut rig = SwitchRig::with(sample, scripts);
    crate::body_register::register_body(&mut rig.world);
    rig
}
