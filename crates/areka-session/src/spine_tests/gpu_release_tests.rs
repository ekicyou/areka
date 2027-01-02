//! 足場の片付けが GPU の装置を放すことのテスト。

use super::*;

/// 字を描いた足場を片付けると、D2D の装置の参照はこのテストが持つ 1 件だけになる。
///
/// 起動と装着だけでも片付けの前の数は 1 を超えるので、字を描いたことは文字の面で確かめる。
#[test]
fn shutting_down_after_drawing_text_releases_the_d2d_device() {
    let mut harness = SpineHarness::boot(r"\s[0]こんにちは\e");
    let refs = D2dRefs::of(&harness.world);
    harness.attach_all();

    let text_actor = ActorKey::from("0");
    let handle = harness.shiori_handle.clone();
    let calls = || handle.call_count();
    let mut now = 1;
    wait_until_paced(
        "スコープ 0 の文字の面",
        Progress::Count(&calls),
        || {
            harness.inject_dispatcher_tick(now);
            harness.pump_text();
            harness.present_text(dola::time::testing::at_ms(10_000));
            now += 10;
            harness.runtime.borrow().surface(&text_actor).is_some()
        },
    )
    .unwrap_or_else(|failure| panic!("{failure}"));

    let before = refs.count();
    assert!(
        before > 1,
        "片付けの前に D2D の装置を握る物が無い: 参照の数 {before}"
    );

    harness.shutdown_bounded();

    let after = refs.count();
    assert_eq!(
        after, 1,
        "片付けの後も D2D の装置が残っている: 参照の数は片付けの前 {before}・後 {after}"
    );
}
