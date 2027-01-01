// =============================================================================
// 倍率の変わりの相の同じフレームの檻
//
// `scale_notice_cage_test_support` の檻（実 emo2 fixture ＋ 実 GPU・本番の `frame_system`）で、窓の DPI の替わりから
// 表の書き込みとイベントの送出までが**同じ 1 回**の中で起きることを見る。相を後ろへ動かすと
// （次のフレームへ遅らせると）この檻が落ちる。
//
// 場面:
//   ⑴ 窓の DPI を 144 → 192 に替えて 1 回回すと、表が `200,200` になり `OnShellScaling` が 1 件届く。
//   ⑵ 装着の最初のフレーム（初めて決まった倍率）は知らせ 0 件。
//   ⑶ 作者 DPI の違うシェルの差し替えの巡は知らせ 0 件（起点を引き継がない）。
//   ⑹ 席へのイベントを止めているときは知らせ 0 件で記録が 1 件残り、表は書かれる。
//
// 送り先はどれも継ぎ目（`ScaleEventSeam`）。⑷ と ⑸ は席のゴーストを据えるので、ここには無い。
// =============================================================================

use std::sync::mpsc;

use areka_emo_compose::BindSet;
use areka_interface::swap_board::SwapBoard;
use areka_kanade::KanadeMsg;
use log_capture_kit::{capture, events_named};

use super::scale_notice_cage_test_support::Cage;
use super::*;
use crate::assets::build_boot_assets;
use crate::sample_test_support::{emo2_balloon_root, emo2_root};

/// 検体の置き場を渡して檻を作る口。
trait Emo2Cage {
    fn new(dpi: u16) -> Self;
}

impl Emo2Cage for Cage {
    fn new(dpi: u16) -> Self {
        Self::with_samples(&emo2_root(), &emo2_balloon_root(), dpi)
    }
}

/// 受信端に溜まったイベントを（名前・Reference）の列で取り出す（GET の返信なし以外は失敗）。
fn notices(rx: &mpsc::Receiver<KanadeMsg>) -> Vec<(String, Vec<String>)> {
    rx.try_iter()
        .map(|msg| match msg {
            KanadeMsg::RaiseEvent {
                id,
                references,
                method: areka_kanade::ShioriMethod::Get,
                reply: None,
            } => (id, references),
            _ => panic!("GET の返信なしの RaiseEvent 以外が届いた"),
        })
        .collect()
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// ⑴ 窓の DPI を 144 → 192 に替えて 1 回回すと、その 1 回の中で表が `200,200` になり、
/// `OnShellScaling` が 1 件届く。
#[test]
fn dpi_change_writes_the_table_and_raises_one_notice_within_the_same_frame() {
    let mut cage = Cage::new(144);
    let rx = cage.seam();
    cage.boot_and_show_shell();
    assert_eq!(
        cage.shell_scaling().as_deref(),
        Some("150,150"),
        "前提: 144 の画面で倍率が初めて決まっている"
    );
    assert_eq!(notices(&rx), vec![], "前提: 初めて決まった倍率は知らせない");

    cage.set_shell_dpi(192);
    cage.frame();
    assert_eq!(
        cage.shell_scaling().as_deref(),
        Some("200,200"),
        "DPI を替えた 1 回の中で表が新しい値になる"
    );
    assert_eq!(
        notices(&rx),
        vec![(
            "OnShellScaling".to_string(),
            strings(&["200", "150", "200", "150", "0"])
        )],
        "同じ 1 回の中で知らせがちょうど 1 件届く"
    );
}

/// ⑵ 装着の最初のフレームは、倍率が初めて決まるだけなので知らせ 0 件。
#[test]
fn attach_frame_raises_no_notice() {
    let mut cage = Cage::new(144);
    let rx = cage.seam();
    cage.frame();
    assert_eq!(notices(&rx), vec![], "装着の最初のフレームは知らせない");
    cage.show_shell();
    cage.frame();
    assert_eq!(
        cage.shell_scaling().as_deref(),
        Some("150,150"),
        "シェルの最初の表示で表は書かれる"
    );
    assert_eq!(notices(&rx), vec![], "シェルの最初の表示も知らせない");
}

/// ⑶ 作者 DPI の違うシェルへの差し替えの巡は、起点を引き継がないので知らせ 0 件。
#[test]
fn shell_replacement_with_another_author_dpi_raises_no_notice() {
    let mut cage = Cage::new(144);
    let rx = cage.seam();
    cage.boot_and_show_shell();
    assert_eq!(notices(&rx), vec![], "前提: ここまで知らせは無い");

    let assets = build_boot_assets(&emo2_root(), &emo2_balloon_root(), &[0, 1], 96, 96)
        .expect("emo2 fixture の BootAssets 組立は成功する");
    let shell = assets
        .shells
        .into_iter()
        .find(|s| s.scope == 0)
        .expect("scope 0 のシェル資産");
    cage.present_tx
        .send(PresentCommand::ReplaceTarget {
            target: shell_target(0),
            emo_world: Box::new(shell.emo_world),
            atlas: shell.atlas,
            author_dpi: 192,
            show: Some((0, BindSet::default())),
            reply: None,
        })
        .expect("受信端は結線資源が保持している");
    cage.frame();
    assert_eq!(
        cage.shell_scaling().as_deref(),
        Some("75,75"),
        "差し替えの巡で表は新しい作者 DPI の倍率になる（144 ÷ 192）"
    );
    assert_eq!(notices(&rx), vec![], "差し替えの巡は知らせない");
}

/// ⑹ 席へのイベントを止めているときは、送らずに記録を 1 件残し、表は書く。
#[test]
fn withheld_seat_gets_no_notice_but_the_table_is_written() {
    let mut cage = Cage::new(144);
    let rx = cage.seam();
    cage.boot_and_show_shell();
    cage.world.insert_resource(SwapBoard::withholding_for_test(
        areka_placement::seat::GhostSeatId::FIRST,
    ));
    cage.set_shell_dpi(192);
    let ((), events) = capture(|| cage.frame());
    assert_eq!(
        cage.shell_scaling().as_deref(),
        Some("200,200"),
        "送らなくても表は書かれている"
    );
    assert_eq!(notices(&rx), vec![], "止めている席へは知らせない");
    assert_eq!(
        events_named(&events, "ghost_swap_event_withheld").len(),
        1,
        "送らなかった記録が 1 件: {events:?}"
    );
    assert_eq!(events_named(&events, "scale_event_not_sent").len(), 0);
}
