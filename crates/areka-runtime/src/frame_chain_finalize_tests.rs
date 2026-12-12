// =============================================================================
// 初期配置の確定（finalize_chain_once）の結線檻
//
// 判定そのものは areka_placement::chain_finalize の純関数檻が全網羅する。ここで固定するのは
// **結線の振る舞い**——いつ駆動し、いつ見送り、二度目に駆動しないこと。
//
// 偽装境界: resnap 檻と同じ headless World（`resnap_world`＝実 spawn_ghost_windows で
// 2 スコープの char/balloon 窓＋偽 WindowHandle＋MonitorSnapshot）に、scope ごとに寸を
// 作り分ける `PhysicalSizeSource` の fake を組み合わせる。
// =============================================================================

use super::test_support::{
    PerTargetSizes, SPAWN_SIZE_0, SPAWN_SIZE_1, capture_logs, count_level, pos_of, resnap_world,
    settled_sizes, size_of,
};
use super::*;
use areka_placement::seat::GhostSeatId;
use areka_placement::seat_windows::{SeatStateForTest as _, SeatWindowsForTest as _};

use crate::move_cue::{apply_move_directive, parse_move_directive};
use areka_placement::chain_finalize::{
    CHAIN_FINALIZE_STALL_FRAMES, ChainFinalizeStall, ChainFinalized,
};
use areka_placement::follow::Anchored;
use areka_placement::resolver::Anchor;
use areka_placement::sticky_group_ledger::{apply_set_sticky, seed_sticky_descript};

use areka_emo_compose::ScaleRatio;
use wintf::ecs::{Point, SizeI};

// -----------------------------------------------------------------------------
// 駆動して隣接を回復する
// -----------------------------------------------------------------------------

/// 実表示寸が確定したフレームで、記憶の無い既定のままの鎖の頭を出ている幅で主の作業領域の右端へ
/// 解き直し、後続スコープをその左に隙間 0 で付ける。
///
/// フィクスチャの spawn 位置は scope0 `[1483, 1917]`・scope1 `[1049, 1327]` で 156px 空いて
/// いる。主の作業領域の右端は 2574 なので、確定後は scope0 が `2574 − 434 = 2140`、scope1 が
/// `2140 − 278 = 1862`。
#[test]
fn finalize_puts_the_untouched_head_on_the_right_edge_and_joins_the_follower() {
    let mut world = super::shared_test_support::bare_world();
    let gw = world.first_seat_windows().clone();
    let char0 = gw.char_window(0).unwrap();
    let char1 = gw.char_window(1).unwrap();
    assert_eq!(
        pos_of(&world, char0).map(|p| p.x),
        Some(1483),
        "前提: scope0 の spawn 位置"
    );
    assert_eq!(
        pos_of(&world, char1).map(|p| p.x),
        Some(1049),
        "前提: scope1 の spawn 位置（隣接していない）"
    );
    let y0_before = pos_of(&world, char0).map(|p| p.y);
    let y1_before = pos_of(&world, char1).map(|p| p.y);

    finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);

    assert_eq!(
        pos_of(&world, char0).map(|p| p.x),
        Some(2140),
        "鎖の頭は出ている幅で主の作業領域の右端へ（2574 − 434）"
    );
    assert_eq!(
        pos_of(&world, char1).map(|p| p.x),
        Some(1862),
        "new_x = 2140 − 278（前スコープ左端 − 自スコープ幅）"
    );
    assert_eq!(
        (
            pos_of(&world, char0).map(|p| p.y),
            pos_of(&world, char1).map(|p| p.y)
        ),
        (y0_before, y1_before),
        "Y は動かさない（下端吸着は再アンカーが保つ）"
    );
    let origin_x = pos_of(&world, char0).map(|p| p.x).unwrap();
    let follower_x = pos_of(&world, char1).map(|p| p.x).unwrap();
    let follower_width = size_of(&world, char1).unwrap().width;
    assert_eq!(
        origin_x - (follower_x + follower_width),
        0,
        "確定後は隙間 0"
    );
    assert!(
        world.first_seat_state::<ChainFinalized>().is_some(),
        "確定標識が立つ"
    );
}

/// 寸は変えない（確定は位置だけを直す）。
#[test]
fn finalize_does_not_touch_window_sizes() {
    let (mut world, gw) = resnap_world();
    let char1 = gw.char_window(1).unwrap();

    finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);

    assert_eq!(
        size_of(&world, char1),
        Some(SizeI::new(278, 357)),
        "寸は resnap の領分ゆえ確定は触らない"
    );
}

// -----------------------------------------------------------------------------
// 一度きり
// -----------------------------------------------------------------------------

/// 二度目以降は駆動しない。確定後にサーフェス寸が変わっても位置は動かない
/// （会話中の表情差替でキャラが横滑りしない）。
#[test]
fn finalize_runs_only_once_even_if_sizes_change_again() {
    let (mut world, gw) = resnap_world();
    let char1 = gw.char_window(1).unwrap();

    finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);
    let after_first = pos_of(&world, char1);
    assert_eq!(after_first.map(|p| p.x), Some(1205), "一度目は動く");

    // 二度目: 同じ入力でも動かない（べき等以前に駆動自体がない）。
    finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);
    assert_eq!(pos_of(&world, char1), after_first, "二度目は駆動しない");

    // 確定後に scope0 の窓を別寸へ変えても連鎖は解き直されない。
    resnap_from_sizes(
        &mut world,
        areka_placement::seat::GhostSeatId::FIRST,
        [(0usize, areka_placement::resolver::SizePx { w: 500, h: 687 })].into_iter(),
    );
    let moved_origin_x = pos_of(&world, gw.char_window(0).unwrap()).map(|p| p.x);
    finalize_chain_once_with(
        &PerTargetSizes::new([(0, Some((500, 687))), (1, Some(SPAWN_SIZE_1))]),
        GhostSeatId::FIRST,
        &mut world,
    );
    assert_eq!(
        pos_of(&world, char1),
        after_first,
        "確定後のサーフェス切替では後続スコープを動かさない（7.4）"
    );
    assert_ne!(
        moved_origin_x,
        Some(1483),
        "前提: 起点スコープ側は resnap で再アンカーされている（観測の退化防止）"
    );
}

// -----------------------------------------------------------------------------
// 見送り条件（部分適用しない）
// -----------------------------------------------------------------------------

/// 表示未成立のスコープが 1 つでもあれば確定しない（次フレームへ送る）。
#[test]
fn finalize_defers_while_any_scope_has_not_shown_yet() {
    let (mut world, gw) = resnap_world();
    let char1 = gw.char_window(1).unwrap();
    let before = pos_of(&world, char1);

    finalize_chain_once_with(
        &PerTargetSizes::new([(0, Some(SPAWN_SIZE_0)), (1, None)]),
        GhostSeatId::FIRST,
        &mut world,
    );

    assert_eq!(pos_of(&world, char1), before, "未表示があれば動かさない");
    assert!(
        world.first_seat_state::<ChainFinalized>().is_none(),
        "確定させない（次フレームで再挑戦する）"
    );

    // 表示が成立したら確定する。
    finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);
    assert_eq!(
        pos_of(&world, char1).map(|p| p.x),
        Some(1205),
        "全スコープが揃った時点で確定する"
    );
}

/// areka 自身の理由で見送る間は、報告までの有界の間だけ次のフレームを起こす。
#[test]
fn a_deferred_finalize_wakes_the_next_frame_until_the_report() {
    use wintf::ecs::world::tick_waker::testing;
    let _wake = super::test_support::tick_wake_lock();
    let (mut world, _gw) = resnap_world();
    let stuck = PerTargetSizes::new([(0, Some((500, 687))), (1, Some(SPAWN_SIZE_1))]);
    testing::clear();
    finalize_chain_once_with(&stuck, GhostSeatId::FIRST, &mut world);
    assert!(testing::woken(), "見送りの間に次のフレームを起こしていない");
    assert!(
        !world
            .first_seat_state::<areka_placement::chain_finalize::ChainFinalizeStall>()
            .expect("見送りを数える")
            .reported,
        "前提: まだ報告していない"
    );
}

/// 実表示寸と窓の寸が食い違う間は確定しない（再アンカーが未 landing＝位置が未確定）。
#[test]
fn finalize_defers_until_resnap_has_landed() {
    let (mut world, gw) = resnap_world();
    let char1 = gw.char_window(1).unwrap();
    let before = pos_of(&world, char1);

    // scope0 の実表示寸だけが窓の寸（434x687）と食い違う状態。
    finalize_chain_once_with(
        &PerTargetSizes::new([(0, Some((500, 687))), (1, Some(SPAWN_SIZE_1))]),
        GhostSeatId::FIRST,
        &mut world,
    );

    assert_eq!(pos_of(&world, char1), before, "寸が揃うまで動かさない");
    assert!(
        world.first_seat_state::<ChainFinalized>().is_none(),
        "確定させない（古い位置で連鎖を解く取り違えを構造的に避ける）"
    );
}

// -----------------------------------------------------------------------------
// 明示的な再配置の尊重
// -----------------------------------------------------------------------------

/// 台本の移動指令などで既定位置から動かされたスコープは引き戻さない。
#[test]
fn finalize_does_not_pull_back_an_explicitly_moved_scope() {
    let (mut world, gw) = resnap_world();
    let char1 = gw.char_window(1).unwrap();

    // 明示的な再配置（台本の移動と同じ口（`move_window_to`）で動かす）。以後 current_x != default_x になる。
    areka_placement::follow::move_window_to(&mut world, char1, 800, 1087);
    assert_eq!(pos_of(&world, char1), Some(Point { x: 800, y: 1087 }));

    finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);

    assert_eq!(
        pos_of(&world, char1).map(|p| p.x),
        Some(800),
        "明示的に動かされたスコープは引き戻さない（7.3）"
    );
}

/// `\![move]` を `ScaleRatio::ONE` で当てる。
fn apply_move(world: &mut World, scope: u32, tokens: &[&str]) {
    let tokens: Vec<String> = tokens.iter().map(|t| t.to_string()).collect();
    assert!(
        apply_move_directive(
            world,
            areka_placement::seat::GhostSeatId::FIRST,
            &parse_move_directive(scope, &tokens).directive,
            ScaleRatio::ONE
        ),
        "前提: 移動の指示が窓へ届く"
    );
}

/// `\![move]` がちょうど既定の x・y へ置いたスコープも、台本が置いた窓なので引き戻さない
/// （位置を比べるだけでは見分けられない）。
#[test]
fn finalize_does_not_pull_back_a_scope_moved_onto_its_default_position() {
    let (mut world, gw) = resnap_world();
    let char1 = gw.char_window(1).unwrap();
    let before = pos_of(&world, char1);

    apply_move(&mut world, 1, &["--base=me", "--X=0", "--Y=0"]);
    assert_eq!(pos_of(&world, char1), before, "前提: 既定の位置のまま");

    finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);

    assert_eq!(
        pos_of(&world, char1),
        before,
        "台本が置いたスコープは引き戻さない（7.3）"
    );
}

/// 組の相手の `\![move]` に x を動かさずに連れ動かされたスコープも、台本が置いた窓なので
/// 引き戻さない。
#[test]
fn finalize_does_not_pull_back_a_scope_followed_by_a_sticky_move() {
    let (mut world, gw) = resnap_world();
    let (char0, char1) = (gw.char_window(0).unwrap(), gw.char_window(1).unwrap());
    seed_sticky_descript(&mut world, GhostSeatId::FIRST, None);
    assert!(apply_set_sticky(
        &mut world,
        GhostSeatId::FIRST,
        &["0".to_string(), "1".to_string()]
    ));
    // 下端の吸い付きは縦の量を捨てるので、吸い付きなしにして縦にだけ連れ動かす。
    for e in [char0, char1] {
        world.entity_mut(e).insert(Anchored(Anchor::Free));
    }
    let before = pos_of(&world, char1).unwrap();

    apply_move(&mut world, 0, &["--base=me", "--X=0", "--Y=-40"]);
    assert_eq!(
        pos_of(&world, char1),
        Some(Point {
            x: before.x,
            y: before.y - 40
        }),
        "前提: x は既定のまま縦にだけ連れ動く"
    );

    finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);

    assert_eq!(
        pos_of(&world, char1).map(|p| p.x),
        Some(before.x),
        "連れ動かされたスコープは引き戻さない（7.3）"
    );
}

// -----------------------------------------------------------------------------
// 確定が見送られ続けたときの一発診断
//
// 定石は `move_cue_move_severity_log_tests.rs` と同じ——硬化機構の唯一の定義元
// `log-capture-kit` の捕捉窓へ委譲する。判定そのものの回数は純関数檻が固定しており、ここで
// 確かめるのは**本番経路が実際に 1 行だけ出す／正常起動では 1 行も出さない**こと。
// -----------------------------------------------------------------------------

/// 捕捉行のうち指定 level の行だけを抜く。
fn lines_of_level(logs: &[String], level: &str) -> Vec<String> {
    let needle = format!("level={level}");
    logs.iter()
        .filter(|l| l.contains(&needle))
        .cloned()
        .collect()
}

/// 失敗時に貼る要約（退行注入では数千行出るため、件数＋先頭 1 行に畳む）。
fn digest(lines: &[String]) -> String {
    format!(
        "{} 行・先頭: {}",
        lines.len(),
        lines.first().map(String::as_str).unwrap_or("(無し)")
    )
}

/// 相方のシェルが一度も表示されない間はゴースト待ちであり、見送りとして数えない。
///
/// ゴーストが scope 1 へ最初の `\s` を出すまでの時間はゴースト側の都合で、areka の停滞では
/// ない。何巡待っても WARN は出ず、見送りの数の記録も作らない。巡ごとの記録は trace の 1 行
/// だけで、既定の level（info）では 1 行も増えない。表示が揃えば確定は
/// 初回の起動と同じく 1 回だけ行われ、相方は初回と同じ位置へ並ぶ。
///
/// TRACE の件数は、この経路にゴースト待ちの記録以外の記録が無いことに依る。別の `trace!` が
/// 足されて件数で赤になったら、判定を緩めずに増えた記録を確かめる。
#[test]
fn never_shown_scope_is_a_ghost_wait_and_is_not_counted() {
    let (mut world, gw) = resnap_world();
    // scope 0 は窓の寸どおりに表示済み・scope 1 だけがまだ一度も表示されていない。
    let unshown = PerTargetSizes::new([(0, Some(SPAWN_SIZE_0)), (1, None)]);
    let frames = CHAIN_FINALIZE_STALL_FRAMES * 2;

    // 本体の既定位置の解き直しは最初の巡の一度だけ。その記録は待ちの記録に数えない。
    finalize_chain_once_with(&unshown, GhostSeatId::FIRST, &mut world);

    let waiting = capture_logs(|| {
        for _ in 0..frames {
            finalize_chain_once_with(&unshown, GhostSeatId::FIRST, &mut world);
        }
    });
    assert_eq!(
        (
            count_level(&waiting, "WARN"),
            count_level(&waiting, "INFO"),
            count_level(&waiting, "DEBUG"),
            count_level(&waiting, "TRACE"),
            world
                .first_seat_state::<ChainFinalizeStall>()
                .map(|s| (s.deferrals, s.reported)),
        ),
        (0, 0, 0, frames as usize, None),
        "(相方が未表示のまま {frames} 巡回した間の WARN・INFO・DEBUG・TRACE の件数, \
         見送りの数の記録 (数, 報告済み))・WARN: {}",
        digest(&lines_of_level(&waiting, "WARN"))
    );

    // 表示が揃った寸で 2 巡回す。確定は 1 回だけで、2 巡目は駆動しない。
    let settled = capture_logs(|| {
        for _ in 0..2 {
            finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);
        }
    });
    let count = |needle: &str| settled.iter().filter(|l| l.contains(needle)).count();
    assert_eq!(
        (
            count("chain_finalize: 実表示寸で連鎖を再解決"),
            count("chain_finalize: 初期配置を確定"),
            world.first_seat_state::<ChainFinalized>().is_some(),
            pos_of(&world, gw.char_window(1).unwrap()).map(|p| p.x),
        ),
        (1, 1, true, Some(1205)),
        "(表示が揃ってから 2 巡回した間の「実表示寸で連鎖を再解決」の件数, \
         「初期配置を確定」の件数, 確定の印, scope 1 の x)・捕捉: {}",
        digest(&settled)
    );
}

/// areka 自身の理由（再アンカーが未 landing）で確定が見送られ続けると、しきい値を超えた時点で
/// 診断が**ちょうど 1 回**出る。
///
/// しきい値の手前は 1 行も出ない（毎フレームの見送りは無音）ことも同じテストで押さえる——ここが
/// 緩むと「起動中の正常な待ち」で毎フレーム警告が出る形へ後退する。相方が表示されない形は
/// ゴースト待ちで数えないので、停滞は scope 0 の実表示寸（500x687）と窓の寸（434x687）の
/// 食い違いで作る（`finalize_defers_until_resnap_has_landed` と同じ fake）。
#[test]
fn stalled_finalize_reports_the_reason_exactly_once() {
    let (mut world, _gw) = resnap_world();
    let stuck = PerTargetSizes::new([(0, Some((500, 687))), (1, Some(SPAWN_SIZE_1))]);

    // しきい値の手前まで: 無音。
    let quiet = capture_logs(|| {
        for _ in 0..(CHAIN_FINALIZE_STALL_FRAMES - 1) {
            finalize_chain_once_with(&stuck, GhostSeatId::FIRST, &mut world);
        }
    });
    assert!(
        quiet.is_empty(),
        "しきい値の手前の見送りは無音であるべき（実際: {}）",
        digest(&quiet)
    );

    // しきい値の到達以降を大きく超えて回しても、診断は 1 行だけ。
    let logs = capture_logs(|| {
        for _ in 0..(CHAIN_FINALIZE_STALL_FRAMES * 2) {
            finalize_chain_once_with(&stuck, GhostSeatId::FIRST, &mut world);
        }
    });
    let warns = lines_of_level(&logs, "WARN");
    assert_eq!(
        warns.len(),
        1,
        "診断はちょうど 1 回（実際: {}）",
        digest(&warns)
    );
    let diag = &warns[0];
    assert!(
        diag.contains("scope 0"),
        "見送られたスコープを名指しする: {diag}"
    );
    assert!(
        diag.contains("再アンカーが未 landing"),
        "見送りの条件を名指しする: {diag}"
    );
    assert!(
        world.first_seat_state::<ChainFinalized>().is_none(),
        "診断は確定させない（条件が揃えば通常どおり確定できる）"
    );
}

/// しきい値の内に確定した起動では診断を出さない（正常系のログ量を増やさない）。
///
/// 確定後は駆動自体が打ち切られるため、そのまま長時間回しても警告へ転じない。待たせる理由は
/// areka 自身の理由（再アンカーが未 landing）で、数えられる側の待ちでも内側なら無音であることを見る。
#[test]
fn finalize_within_the_bounded_wait_emits_no_diagnostic() {
    // 正常な起動は並べ直しの材料と主のモニタを持つ（無ければ確定が警告を 1 行出す）。
    let mut world = super::shared_test_support::bare_world();
    let gw = world.first_seat_windows().clone();
    let stuck = PerTargetSizes::new([(0, Some((500, 687))), (1, Some(SPAWN_SIZE_1))]);

    let logs = capture_logs(|| {
        // しきい値の手前まで待たされてから寸が揃う（＝遅い起動）。
        for _ in 0..(CHAIN_FINALIZE_STALL_FRAMES - 1) {
            finalize_chain_once_with(&stuck, GhostSeatId::FIRST, &mut world);
        }
        finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);
        // 確定後は何フレーム回しても駆動しない。停滞の診断へ転じないことの確認。
        for _ in 0..(CHAIN_FINALIZE_STALL_FRAMES * 2) {
            finalize_chain_once_with(&settled_sizes(), GhostSeatId::FIRST, &mut world);
        }
    });

    let warns = lines_of_level(&logs, "WARN");
    assert!(
        warns.is_empty(),
        "確定した起動では診断を出さない（実際: {}）",
        digest(&warns)
    );
    assert!(
        world.first_seat_state::<ChainFinalized>().is_some(),
        "前提: 閾値内に確定している（観測の退化防止）"
    );
    assert_eq!(
        pos_of(&world, gw.char_window(1).unwrap()).map(|p| p.x),
        Some(2574 - 434 - 278),
        "前提: 確定は通常どおり鎖の頭を作業領域の右端へ解き直し、隣接を回復している"
    );
}

/// 相方は本体の右の隣へ並べ替えられ、本体は動かない。相方のバルーンはずらしどおりに立ち、
/// `[balloon-limit] Clamp` は出ない。寄せの行（場面・並べ替え）が 1 つ出る。
#[test]
fn partner_flips_to_right_of_body_on_left_edge() {
    use super::persist_test_support::left_edge::{
        OFFSET, PRIMARY, SIZES, placements, shown, world,
    };
    use super::persist_test_support::spawn_shown;
    use log_capture_kit::{LineFormat, capture_lines};
    use wintf::ecs::window::drain_window_pos_commands;

    let mut world = world();
    let gw = spawn_shown(&mut world, &placements(), &shown());
    let _resnap = drain_window_pos_commands();
    let body_before = pos_of(&world, gw.char_window(0).unwrap()).unwrap();
    assert_eq!(body_before.x, PRIMARY.left, "前提: 本体は主の画面の左端");

    let logs = capture_lines(LineFormat::LevelTargetFields, || {
        finalize_chain_once_with(&shown(), GhostSeatId::FIRST, &mut world)
    })
    .1;
    assert!(
        world.first_seat_state::<ChainFinalized>().is_some(),
        "前提: 並べ終えた"
    );

    let body = pos_of(&world, gw.char_window(0).unwrap()).unwrap();
    let partner = pos_of(&world, gw.char_window(1).unwrap()).unwrap();
    assert_eq!(body, body_before, "本体は動かない");
    assert_eq!(
        (partner.x, partner.y),
        (
            body.x + SIZES[0].0 as i32,
            PRIMARY.bottom - SIZES[1].1 as i32
        ),
        "相方は本体の右の隣（左へ並べると x=−1108 で主の画面の外）"
    );
    let balloon = pos_of(&world, gw.balloon_window(1).unwrap()).unwrap();
    assert_eq!(
        (balloon.x, balloon.y),
        (partner.x + OFFSET.x, partner.y + OFFSET.y),
        "相方のバルーンはずらしどおり"
    );
    let clamp: Vec<&String> = logs
        .iter()
        .filter(|l| l.contains("[work-area-clamp] Clamp"))
        .collect();
    assert_eq!(clamp.len(), 1, "寄せの行は 1 つ: {logs:?}");
    for field in ["scene=\"boot-repack\"", "how=\"flipped\"", "scope=1"] {
        assert!(clamp[0].contains(field), "{field} が無い: {}", clamp[0]);
    }
    assert!(
        !logs.iter().any(|l| l.contains("[balloon-limit] Clamp")),
        "バルーンだけの寄せは起きない: {logs:?}"
    );
    let _residue = drain_window_pos_commands();
}

/// 並べ終えた時点の保存に、相方の寄せた後の位置（下端中央の x・上端の y）が書かれる。
#[test]
fn save_at_finalize_writes_clamped_partner_position() {
    use super::persist_test_support::left_edge::{SIZES, placements, shown, world};
    use super::persist_test_support::{PersistStore, spawn_shown};
    use areka_sylphya::{Axis, PersistKey};
    use wintf::ecs::window::drain_window_pos_commands;

    let mut world = world();
    let store = PersistStore::fake();
    store.wire(&mut world);
    let gw = spawn_shown(&mut world, &placements(), &shown());

    finalize_chain_once_with(&shown(), GhostSeatId::FIRST, &mut world);

    let partner = pos_of(&world, gw.char_window(1).unwrap()).unwrap();
    assert_eq!(
        partner.x, SIZES[0].0 as i32,
        "前提: 相方は右の隣へ寄せられた"
    );
    let saved = store.load();
    let get = |axis| {
        saved
            .get(&PersistKey::WindowPos { scope: 1, axis })
            .cloned()
    };
    assert_eq!(
        (get(Axis::X), get(Axis::Y)),
        (
            Some((partner.x + SIZES[1].0 as i32 / 2).to_string()),
            Some(partner.y.to_string())
        ),
        "寄せた後の位置が書かれる: {saved:?}"
    );
    let _residue = drain_window_pos_commands();
}
