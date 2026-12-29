//! emo2 検体を本体のテストへ配る共有の受け口。
//!
//! 検体は窓口 `sample-ghost-kit` から取得する。取得のたびに**起動記録の無い新品の複製**が
//! 配られ、得た値を捨てた時点でその複製は消える。配り方は用途で 2 通りある。
//!
//! - **ゴーストを起動する**テストは [`acquire_emo2`] を呼び、得た値を起動したものと同じ
//!   寿命で保持する。共有の複製を使い回すと、同じプロセスの 2 回目の起動が 1 回目の
//!   `[boot] count` を読んで「2 回目起動」と判定し、`OnFirstBoot` を発行しなくなる。
//! - **読むだけ**のテストは [`emo2_root`]／[`emo2_balloon_root`] を使う。こちらは
//!   プロセス寿命の複製 1 つを共有するので、テストバイナリあたり木は 1 つで済む
//!   （各ファイルが自前で取得すると、その数だけ木が複製される）。
//!
//! 使い捨ての複製は `SampleRoot` の `Drop` で消え、共有の複製はプロセスが終わった後で次の取得の
//! 掃除が拾う。関数内の一時値にすると借用の元がその場で消える。

use std::path::PathBuf;
use std::sync::LazyLock;

use sample_ghost_kit::SampleRoot;

use areka_session::ghost_switch_test_support::{BALLOON, FakeShiori, RigSample, SwitchRig};

static EMO2: LazyLock<SampleRoot> = LazyLock::new(acquire_emo2);

/// emo2 検体の**使い捨ての複製**を 1 つ取得する（起動を伴うテスト向け）。
pub(crate) fn acquire_emo2() -> SampleRoot {
    SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体")
}

/// emo2 検体のゴーストフォルダ（読むだけのテスト向けの共有複製）。
pub(crate) fn emo2_root() -> PathBuf {
    EMO2.folder().to_path_buf()
}

/// emo2 検体が同時にインストールするバルーンのフォルダ（自分でパスを継ぎ足さない）。
pub(crate) fn emo2_balloon_root() -> PathBuf {
    EMO2.balloon("emo2-kakukaku")
        .expect("emo2 の同梱バルーン")
        .to_path_buf()
}

/// emo2 の使い捨ての複製と本体の系の登録の組で、切替の足場を組む。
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

/// 与えた検体と本体の系の登録の組で、切替の足場を組む。
pub(crate) fn switch_rig_of(sample: RigSample, scripts: Vec<(&str, FakeShiori)>) -> SwitchRig {
    let mut rig = SwitchRig::with(sample, crate::BODY_SYSTEMS, scripts);
    crate::body_register::register_body(&mut rig.world);
    rig
}
