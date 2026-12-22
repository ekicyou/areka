//! 鎖の適用系を本番の結線（[`wire_zorder_pair`](super::wire_zorder_pair)）へ載せたこと
//! を、**本番の経路そのもの**で固定するテスト。
//!
//! # 本ファイルが受け持つ主題——確定段の決まった位置に鎖の適用系が居るか
//!
//! 本番の確定段（`FrameFinalize`）には 6 本が**この順で**載る。
//!
//! 1. 所有関係の確立（[`establish_owner_links`](wintf::ecs::window::establish_owner_links)）
//! 2. 帯の系（[`apply_window_band`](wintf::ecs::window::apply_window_band)）
//! 3. 相手の窓の隣（[`apply_window_beside`](wintf::ecs::window::apply_window_beside)）
//! 4. スコープ内ペアの維持（[`apply_zorder_pair_maintenance`](wintf::ecs::window::apply_zorder_pair_maintenance)）
//! 5. **鎖の適用**（[`apply_zorder_chain`](wintf::ecs::window::apply_zorder_chain)）
//! 6. 相手の隣の確かめ直し（[`recheck_window_beside`](wintf::ecs::window::recheck_window_beside)）
//!
//! 鎖の適用が組の維持より後なのは、同じ巡のうちに⑴確立系が張った owner と⑵ペア機構が直したスコープ
//! 内の隣接の**両方が済んだ姿**を前提に、スコープをまたぐ繋ぎだけを書きたいからである。
//! 順序を落とすと鎖の適用がペア機構より前へ回りうるが、その差は**実窓を持たない檻には
//! 原理的に映らない**——両者は書込先（スコープ内ペアの owner ／スコープをまたぐ owner）が
//! 交わらないので、判断だけを測っているテストは全部緑のままである。
//!
//! よってここは判断ではなく**結線**を測る。
//!
//! - 本番の `wire_zorder_pair` が組んだ確定段を実際に回すと、鎖の適用系が**その巡のうちに**
//!   受け口を読むこと（[`the_wired_route_runs_the_chain_apply_in_the_same_pass`]・前提つき）
//! - グループ指定が一つも無い走行では、既存のペア機構の記録が従来どおりの語彙で出て、
//!   重なり系の新しい記録は 1 行も出ないこと
//! - 相手の隣の 2 本が、帯の後と鎖の後に実際に直すこと（[`the_wired_route_puts_the_beside_systems_around_the_chain`]）
//! - 6 本の並び順そのもの（[`the_wiring_chains_the_six_systems_with_a_sync_point`]）
//!
//! # 決定論の担保——測るのは「積まれた指令」「受け口の印」「記録」だけ
//!
//! 本ファイルは画面上の重なりの順を 1 つも検査しない。作る窓はすべて不可視なので、実測層
//! （可視の窓しか通さない）から見ればペアは隣接しておらず、ペア機構は「是正が要る」と判断
//! する側で確定する。他プロセスの窓が何枚あっても、この判断は変わらない。指令キューは
//! スレッドローカルなので、並行に走る他テストの指令が混ざることもない。
//!
//! 指令は**流さない**（`flush` を呼ばない）。相手の隣の 2 本のテストのほかは、積まれた列を
//! 引き取って読むだけであり、実際の `SetWindowPos` は 1 度も走らない。
//!
//! 相手の隣の 2 本のテスト（[`the_wired_route_puts_the_beside_systems_around_the_chain`]）だけは、
//! 帯の系と相手の隣の系が `SetWindowPos` で窓の順を書く。書く相手は自分で作った、一度も表示しない
//! 窓 1 枚で、アクティブにはしない。検査するのは直した記録の本数だけである。

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{IntoScheduleConfigs, Schedules};
use windows_core::w;
use wintf::ecs::window::{
    BandOp, Beside, BesideSide, WindowBandQueue, WindowBesidePlan, WindowId, ZOrderChainKey,
    ZOrderChainPlan, apply_window_band, apply_zorder_chain, drain_window_pos_commands,
    recheck_window_beside,
};
use wintf::ecs::{FrameFinalize, KeepDirectlyAbove};

use super::test_support::{create_test_window, spawn_window};
use super::wire_zorder_pair;
use crate::test_support::zorder_pair_deferred::code_only;
use crate::zorder_test_support::teardown;
use log_capture_kit::capture;

// -------------------------------------------------------------------------
// 必須の檻——鎖の適用系が本番の結線の上を走っている
// -------------------------------------------------------------------------

/// 本番の結線を回すと、鎖の適用系が**その巡のうちに**受け口を読む。
///
/// # 何を観測しているのか
///
/// 受け口（[`ZOrderChainPlan`]）の `dirty` は「内容が変わった」の印であり、**適用系だけが**
/// 降ろす。よって印が降りていることは、確定段に鎖の適用系が実在して走ったことと同義で
/// ある。望む鎖は空（`chain: None`）にしてあるので、実行環境への書込は 1 度も起きない
/// ——測っているのは配線の実在であって、鎖の中身の正しさではない（そちらは wintf 側の
/// 兄弟テストが受け持つ）。
///
/// # 何が壊れると赤くなるか
///
/// 確定段の鎖の適用系を落とす、退役した維持系へ戻す、別のスケジュールへ載せ替える——いずれも
/// 印が立ったまま残る。挙動としての差は「重なりが組み替わらない」だけであり、判断だけを
/// 測っている wintf 側の決定論テストは 1 本も赤くならない。
///
/// # 前提
///
/// 結線の後、回す前に印が立ったままであることを先に確かめる。結線が受け口を入れ直して
/// 印を降ろしてしまう形では、適用系が居なくても下の主張が緑になるからである。
#[test]
fn the_wired_route_runs_the_chain_apply_in_the_same_pass() {
    let mut wired = World::new();
    wired.init_resource::<Schedules>();
    wired.insert_resource(ZOrderChainPlan {
        dirty: true,
        ..ZOrderChainPlan::default()
    });
    wire_zorder_pair(&mut wired);
    assert!(
        wired.resource::<ZOrderChainPlan>().dirty,
        "前提: 結線の後、回す前は受け口の印が立っている（結線が受け口を入れ直していない）"
    );

    wired.run_schedule(FrameFinalize);

    assert!(
        !wired.resource::<ZOrderChainPlan>().dirty,
        "本番の結線を回しても受け口の印が降りていない（確定段に鎖の適用系が載っていない）"
    );
}

// -------------------------------------------------------------------------
// 相手の隣の 2 本が本番の結線の上を走っている
// -------------------------------------------------------------------------

/// 本番の結線を 1 巡回すと、帯の後に相手の隣の系が直し、鎖の適用の後にもう一度確かめ直す。
///
/// 相手の窓が無い項目は「最前面に残った窓を戻す」だけをする。帯の系が同じ巡に最前面へ上げた
/// 窓を戻した記録が 1 本目、鎖の適用の後に差し込んだ系がもう一度上げた窓を戻した記録が 2 本目。
#[test]
fn the_wired_route_puts_the_beside_systems_around_the_chain() {
    let hwnd = create_test_window(w!("areka window beside wiring"));
    let mut world = World::new();
    world.init_resource::<Schedules>();
    let window = spawn_window(&mut world, hwnd);
    world.insert_resource(ZOrderChainPlan {
        dirty: true,
        ..ZOrderChainPlan::default()
    });
    wire_zorder_pair(&mut world);
    world.resource_mut::<WindowBesidePlan>().publish(
        ZOrderChainKey(0),
        Beside {
            windows: vec![window],
            target: Some((WindowId(0), BesideSide::Front)),
        },
    );
    world
        .resource_mut::<WindowBandQueue>()
        .push(BandOp::Enter, vec![window]);
    let raise_after_the_chain = move |world: &mut World| {
        assert!(
            !world.resource::<ZOrderChainPlan>().dirty,
            "確かめ直しより前に鎖の適用系が走っていない"
        );
        world
            .resource_mut::<WindowBandQueue>()
            .push(BandOp::Enter, vec![window]);
        world
            .run_system_cached(apply_window_band)
            .expect("帯の系は回せる");
    };
    world.resource_mut::<Schedules>().add_systems(
        FrameFinalize,
        raise_after_the_chain
            .after(apply_zorder_chain)
            .before(recheck_window_beside),
    );

    let (_, events) = capture(|| world.run_schedule(FrameFinalize));

    teardown(&[hwnd]);
    let _residue = drain_window_pos_commands();

    let applied = events
        .iter()
        .filter(|e| e.message() == "[window_beside] applied")
        .count();
    assert_eq!(
        applied, 2,
        "帯の後と鎖の後の 2 回とも直していない（相手の隣の系が結線に無いか、順が違う）: {events:?}"
    );
}

// -------------------------------------------------------------------------
// 既定状態（グループ指定が一つも無い走行）
// -------------------------------------------------------------------------

/// グループ指定が一つも無い走行では、既存のペア機構の記録が従来どおりの語彙で出て、
/// 重なり系の新しい記録は 1 行も出ない（完了状態）。
///
/// 受け口そのものを置かない——これが本番の既定状態である（取り出しの相はグループが 1 本も
/// 無い間、鎖を公開しない）。よって適用系は仕事を持たず、積まれる指令はペア機構の 1 本だけ
/// である。
///
/// 判定に `origin=` の件数を使わないのは、書込の観測タグが凍結済みの `pair_fix_command`
/// 由来で `origin=zorder-pair` になるからである。語彙の判定は診断タグ
/// `[zorder-pair]`／`[zorder-group]`／`[zorder-chain]` で行う。
#[test]
fn a_run_without_group_declarations_keeps_the_pair_records_in_their_old_vocabulary() {
    let char_hwnd = create_test_window(w!("areka zorder chain default char"));
    let balloon_hwnd = create_test_window(w!("areka zorder chain default balloon"));

    let mut world = World::new();
    world.init_resource::<Schedules>();
    let char_window = spawn_window(&mut world, char_hwnd);
    let balloon_window = spawn_window(&mut world, balloon_hwnd);
    world
        .entity_mut(balloon_window)
        .insert(KeepDirectlyAbove { peer: char_window });

    wire_zorder_pair(&mut world);
    let _residue = drain_window_pos_commands();

    let (_, events) = capture(|| world.run_schedule(FrameFinalize));
    let commands = drain_window_pos_commands();

    teardown(&[balloon_hwnd, char_hwnd]);
    let _residue = drain_window_pos_commands();

    let messages: Vec<String> = events.iter().map(|e| e.message().to_string()).collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("[zorder-pair] owner-established")),
        "既存のペア機構の確立の記録が従来どおりの語彙で出ていない: {messages:?}"
    );
    assert!(
        !messages.iter().any(|m| m.contains("[zorder-group]")),
        "グループ指定が一つも無い走行でグループ系の記録が出ている（既定＝非強制が崩れている）: {messages:?}"
    );
    assert!(
        !messages.iter().any(|m| m.contains("[zorder-chain]")),
        "グループ指定が一つも無い走行で鎖系の記録が出ている（既定＝非強制が崩れている）: {messages:?}"
    );
    assert_eq!(
        commands.len(),
        1,
        "グループ指定の無い走行で積まれる指令は既存のペア機構の 1 本だけ: {commands:?}"
    );
    assert_eq!(
        commands[0].hwnd.as_raw(),
        balloon_hwnd.cast(),
        "積まれた 1 本が既存のペア機構の是正（バルーン窓）ではない"
    );
}

// -------------------------------------------------------------------------
// 結線の字面——並び順と同期点を消す書き換えを名指しで塞ぐ
// -------------------------------------------------------------------------

/// 結線は 6 本を**この並びの・同期点つきの連なり**で確定段へ載せる
/// （所有関係の確立 → 帯の系 → 相手の隣 → スコープ内ペアの維持 → 鎖の適用 → 相手の隣の確かめ直し。
/// `*_ignore_deferred` を使わない）。
///
/// 帯の系が組の維持より前であることも字面でしか押さえられない——組の是正は予約の列に積まれて
/// 巡の終わりに流れるので、帯の系を後ろへ回すと帯の外の観測で決めた是正が帯を崩すが、その差は
/// 実窓の帯の中でしか現れない。
///
/// 上の挙動の檻は組の維持の前後を測らない——**組の維持より後であること**は、
/// 書込先の交わらない 2 機構の前後を入れ替えても挙動に現れないので、字面でしか押さえら
/// れない。同期点の有無も同様に「同じ巡のうちに前段の結果が見えるか」という形でしか現れず、
/// その観測は実窓と実 Win32 を要する。
///
/// 走査は**説明文を落とした本文**へ当てる。素の全文には本 doc の語も入るので、当てる先を
/// 間違えると検査が恒真になる（対照はこのテストの末尾 3 本）。
#[test]
fn the_wiring_chains_the_six_systems_with_a_sync_point() {
    let raw = include_str!("spawn.rs");
    let code = code_only(raw);
    let squeezed = squeeze(&code);

    assert!(
        squeezed.contains(
            "FrameFinalize, ( establish_owner_links, apply_window_band, apply_window_beside, apply_zorder_pair_maintenance, apply_zorder_chain, recheck_window_beside, ) .chain(),"
        ),
        "確定段へ載る 6 本の連なりが本文に見当たらない（結線の回帰）: {squeezed}"
    );
    assert!(
        !code.contains("ignore_deferred"),
        "同期点を挿さない連ね方（`*_ignore_deferred`）が使われている＝前段が遅延コマンドで付けた結果が同じ巡に見えない"
    );

    // 対照——落とし過ぎ／落とし漏れが無いこと。
    assert!(
        code.contains("pub fn wire_zorder_pair(world: &mut World) {"),
        "説明文を落とす処理が本文まで落としている"
    );
    assert!(
        !code.contains("スコープ間には一切張らない"),
        "説明文が落ちていない（走査が恒真になっている）"
    );
    assert!(
        raw.contains("スコープ間には一切張らない"),
        "対照の前提が崩れている（素の全文に説明文が無い）"
    );
}

/// 空白の連なりを 1 つに詰める（改行や字下げの入り方で檻が壊れないようにする）。
fn squeeze(source: &str) -> String {
    source.split_whitespace().collect::<Vec<_>>().join(" ")
}
