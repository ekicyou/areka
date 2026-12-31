// =============================================================================
// 倍率の変わりの相の同じフレームの檻のうち、席のゴーストを据える 2 つ
//
// 実 emo2 fixture ＋ 実 GPU で本番の `frame_system` を回し、知らせの送り先が継ぎ目でないときも
// 表が書かれることを見る。継ぎ目（`ScaleEventSeam`）へ送る場面は `areka-runtime` の
// 同じ名前のファイルにある。
//
// 場面:
//   ⑷ 起動の途中（定常の前）は継ぎ目でなく本物の kanade へ届き、`raise_event_not_steady` で捨てられ、
//      表は書かれている。
//   ⑸ 継ぎ目も置き場のゴーストも無いときは送れず、表は書かれたまま警告が 1 件残る。
// =============================================================================

use areka_kanade::{KanadeConfig, KanadeMsg};
use areka_session::ghost_seats_test_support::{seat_for_test, seat_slot_for_test};
use log_capture_kit::events_named;

use super::super::scale_notice_cage_test_support::Cage;
use super::*;

/// 検体の置き場を渡して檻を作る口。
trait Emo2Cage {
    fn new(dpi: u16) -> Self;
}

impl Emo2Cage for Cage {
    fn new(dpi: u16) -> Self {
        Self::with_samples(&emo2_root(), &emo2_balloon_root(), dpi)
    }
}

/// ⑷ 起動の途中（kanade が定常の前）の倍率の変わりは、継ぎ目が無ければ置き場のゴーストの本物の
/// kanade へ届き、`raise_event_not_steady` で捨てられる。表は書かれている。
#[test]
fn notice_before_steady_reaches_the_real_kanade_and_is_dropped_but_the_table_is_written() {
    let mut cage = Cage::new(144);
    let ((), events) = capture(|| {
        // 捕捉の窓の中で起こすと、kanade のスレッドの記録も同じ窓に入る。
        let (kanade, handle) = areka_kanade::spawn_kanade(
            KanadeConfig::new("", ""),
            mpsc::channel().0,
            mpsc::channel().0,
            Box::new(|_, _| {}),
        );
        seat_for_test(
            &mut cage.world,
            areka_session::ghost_session::GhostSession::for_test(
                Some(kanade.clone()),
                std::path::PathBuf::from("ghost/test"),
            ),
        );
        cage.boot_and_show_shell();
        cage.set_shell_dpi(192);
        cage.frame();
        // 受け箱は順に処理するので、Close で止まったら上のイベントは処理済み。
        kanade.send(KanadeMsg::Close).expect("kanade は生きている");
        areka_runtime::spine::join_bounded("kanade が受け箱を処理して止まる", handle)
            .expect("kanade の body は panic しない");
    });
    assert_eq!(
        cage.shell_scaling().as_deref(),
        Some("200,200"),
        "送ったイベントが捨てられても表は書かれている"
    );
    assert_eq!(
        events_named(&events, "scale_event_raised").len(),
        1,
        "相は本物の kanade へ 1 件送った: {events:?}"
    );
    assert_eq!(
        events_named(&events, "raise_event_not_steady").len(),
        1,
        "kanade は定常の前なので捨てた: {events:?}"
    );
    assert_eq!(events_named(&events, "scale_event_not_sent").len(), 0);
}

/// ⑸ 継ぎ目も置き場のゴーストも無いときは送れず、表は書いたままイベントごとに警告を 1 件残す
/// （`scale_event_not_sent`）。
#[test]
fn notice_without_kanade_warns_once_and_keeps_the_table_written() {
    let mut cage = Cage::new(144);
    seat_slot_for_test(&mut cage.world, None);
    cage.boot_and_show_shell();
    cage.set_shell_dpi(192);
    let ((), events) = capture(|| cage.frame());
    assert_eq!(
        cage.shell_scaling().as_deref(),
        Some("200,200"),
        "送れなくても表は書かれている"
    );
    assert_eq!(
        events_named(&events, "scale_event_not_sent").len(),
        1,
        "1 件のイベントに警告が 1 件: {events:?}"
    );
    assert!(
        events_named(&events, "scale_event_not_sent")
            .iter()
            .all(|e| e.level == tracing::Level::WARN),
        "送れない記録は警告の段"
    );
    assert_eq!(events_named(&events, "scale_event_raised").len(), 0);
}
