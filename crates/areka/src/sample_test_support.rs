//! 切替の足場を本体の系の登録で組む支え。
//!
//! emo2 検体の取得は `sample_ghost_kit::emo2` が持つ。

use sample_ghost_kit::emo2::acquire_emo2;

use areka_session::ghost_switch_test_support::{BALLOON, FakeShiori, RigSample, SwitchRig};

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
