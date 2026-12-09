//! `tick_wake` の決定論テスト。
//!
//! 旗はプロセス共有だが、判定の中身は [`Wake`] という素の構造体に閉じている。ほとんどの
//! テストは自分専用の [`Wake::new`] を作って調べるので、並列に走る他のテストの書き換えが
//! 見えることはない。プロセス共有の入口（[`mark`]／[`take`]）を通す 1 本だけは錠で直列化し、
//! 「立てた旗が含まれる」ことだけを見る（他所が同時に立てた旗まで否定しない）。
//!
//! その錠は **`ecs::world::TICK_WAKE_TEST_LOCK` ただ 1 つ**である。プロセス共有の旗は
//! 1 つしか無いので、錠も 1 つでなければ意味がない——同じテストバイナリの中で共有の旗に
//! 触る検査（本ファイル・`world_tick_gate_tests.rs`・`runtime/tick_bridge.rs`・
//! `ecs/drag/systems.rs`）は、全部この同じ錠を取ってから触る。ここに自前の錠を作っては
//! ならない。
//!
//! なお錠は**他の検査**からしか守らない。旗を立てるのは本番の経路（窓書込指令の積み上げ
//! ほか）で、そちらは錠を知らないから、「旗が立っていないはず」を共有の旗の上で主張して
//! はならない。主張してよいのは「立てた旗が含まれる」側だけである。
//!
//! 実時間の閾値は 1 つも使わない。期限の検査は「今」を引数で与える合成時刻
//! だけで組み、`sleep` を一切挟まない。

use super::*;

use std::collections::BTreeSet;
use std::time::Duration;

use dola::time::testing::{at_ms, ms};

use crate::ecs::world::TICK_WAKE_TEST_LOCK as GLOBAL_TEST_LOCK;

use crate::bindings::{
    WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_MOUSEHOVER, WM_MOUSELEAVE, WM_MOUSEMOVE,
    WM_NCMOUSELEAVE, WM_PAINT, WM_TIMER, WM_USER, WM_WINDOWPOSCHANGED,
};

/// 合成時刻の基点。実時刻を読まないので、端の近くへ寄ることもない。
fn base() -> TimePoint {
    at_ms(3_600_000)
}

// ---------------------------------------------------------------- 旗のビット

#[test]
fn ten_flags_are_distinct_single_bits_in_declaration_order() {
    let expected: [WakeBits; 10] = [
        POINTER,
        DRAG,
        WINDOW_CMD,
        ZORDER,
        WM_GEOMETRY,
        APP,
        ANIM,
        REARM,
        GRAPHICS,
        FORCE,
    ];

    for (index, flag) in expected.iter().enumerate() {
        assert_eq!(
            flag.bits().count_ones(),
            1,
            "旗はビット 1 本のはず: index={index} bits={:#x}",
            flag.bits()
        );
        assert_eq!(
            flag.bits(),
            1u32 << index,
            "旗の並びは宣言順に bit 0..9 のはず: index={index}"
        );
    }

    let distinct: BTreeSet<u32> = expected.iter().map(|f| f.bits()).collect();
    assert_eq!(distinct.len(), 10, "10 本の旗はすべて異なるビットのはず");
}

#[test]
fn all_table_lists_every_flag_with_a_unique_name() {
    assert_eq!(ALL.len(), 10, "名前表は 10 件のはず");

    let names: BTreeSet<&str> = ALL.iter().map(|(name, _)| *name).collect();
    assert_eq!(names.len(), 10, "名前は重複しないはず: {ALL:?}");

    let bits: BTreeSet<u32> = ALL.iter().map(|(_, flag)| flag.bits()).collect();
    assert_eq!(bits.len(), 10, "名前表のビットは重複しないはず");

    assert_eq!(ALL[0].0, "POINTER", "名前表の先頭は POINTER のはず");
    assert_eq!(ALL[9].0, "FORCE", "名前表の末尾は FORCE のはず");
    for (index, (name, flag)) in ALL.iter().enumerate() {
        assert_eq!(
            flag.bits(),
            1u32 << index,
            "名前表の並びはビットの並びと一致するはず: {name}"
        );
    }
}

#[test]
fn none_is_empty_and_contains_is_a_subset_test() {
    assert_eq!(WakeBits::NONE.bits(), 0, "NONE は空のはず");

    let both = POINTER | DRAG;
    assert!(
        both.bits() & POINTER.bits() != 0,
        "OR した旗は両方を含むはず"
    );
    assert!(both.bits() & DRAG.bits() != 0, "OR した旗は両方を含むはず");
    assert!(!both.contains(ZORDER), "立てていない旗は含まないはず");

    let mut acc = WakeBits::NONE;
    acc |= APP;
    acc |= APP;
    assert_eq!(acc, APP, "同じ旗を 2 度立てても結果は同じはず（冪等）");
}

// ------------------------------------------------------------ 立てる／倒す

#[test]
fn mark_then_take_returns_the_bits_and_clears_them() {
    let wake = Wake::new();
    let now = base();

    wake.mark(APP);
    wake.mark(ZORDER);

    let first = wake.take(now);
    assert_eq!(
        first.bits,
        (APP | ZORDER).bits(),
        "立てた旗がそのまま読めるはず"
    );
    assert!(
        !first.deadline_due,
        "期限を入れていないので到来はしないはず"
    );

    let second = wake.take(now);
    assert_eq!(second.bits, 0, "一度読んだら倒れているはず");
    assert!(second.is_empty(), "旗も期限も無ければ空のはず");
}

#[test]
fn a_flag_marked_right_after_take_is_seen_by_the_following_take() {
    let wake = Wake::new();
    let now = base();

    wake.mark(ANIM);
    assert_eq!(wake.take(now).bits, ANIM.bits(), "倒す前の旗が読めるはず");

    wake.mark(POINTER);
    assert_eq!(
        wake.take(now).bits,
        POINTER.bits(),
        "倒した直後に立てた旗は次の読み取りで取れるはず"
    );
}

#[test]
fn a_flag_marked_on_another_thread_is_seen_by_the_next_take() {
    let wake = Wake::new();
    let now = base();

    std::thread::scope(|scope| {
        scope.spawn(|| {
            wake.mark(APP);
        });
    });

    let snapshot = wake.take(now);
    assert_eq!(
        snapshot.bits,
        APP.bits(),
        "別スレッドで立てた旗が次の読み取りで見えるはず"
    );
}

#[test]
fn every_flag_marked_from_its_own_thread_survives_into_one_take() {
    let wake = Wake::new();
    let now = base();
    let flags: Vec<WakeBits> = ALL.iter().map(|(_, flag)| *flag).collect();

    let shared = &wake;
    std::thread::scope(|scope| {
        for flag in &flags {
            scope.spawn(move || shared.mark(*flag));
        }
    });

    let snapshot = wake.take(now);
    assert_eq!(
        snapshot.bits,
        (1u32 << 10) - 1,
        "10 スレッドが同時に立てた旗は 1 本も落ちないはず"
    );
}

#[test]
fn the_process_wide_entry_points_round_trip_a_flag() {
    // 錠の毒化（他のテストが持ったまま panic した）で連鎖的に赤くしない。
    let _guard = GLOBAL_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let now = base();

    let _ = take(now);
    mark(GRAPHICS);
    let snapshot = take(now);

    assert!(
        WakeBits(snapshot.bits).contains(GRAPHICS),
        "プロセス共有の入口でも立てた旗が読めるはず: bits={:#x}",
        snapshot.bits
    );
}

// -------------------------------------------------------------------- 期限

#[test]
fn no_deadline_is_never_due() {
    let wake = Wake::new();
    let snapshot = wake.take(base() + ms(1000));
    assert!(!snapshot.deadline_due, "期限が無ければ到来はしないはず");
}

#[test]
fn the_earliest_deadline_is_kept_and_fires_once() {
    let wake = Wake::new();
    let base = base();

    wake.arm_deadline(base + ms(50));
    wake.arm_deadline(base + ms(10));

    let before = wake.take(base + ms(9));
    assert!(!before.deadline_due, "期限より前では到来しないはず");

    let at = wake.take(base + ms(10));
    assert!(at.deadline_due, "期限ちょうどで到来するはず");

    let after = wake.take(base + ms(11));
    assert!(!after.deadline_due, "到来した期限は倒れているはず");
}

#[test]
fn a_later_deadline_does_not_push_back_an_earlier_one() {
    let wake = Wake::new();
    let base = base();

    wake.arm_deadline(base + ms(10));
    wake.arm_deadline(base + ms(50));

    assert!(
        wake.take(base + ms(10)).deadline_due,
        "後から入れた遅い期限に上書きされないはず"
    );
}

#[test]
fn a_pending_deadline_survives_a_take_that_is_too_early() {
    let wake = Wake::new();
    let base = base();

    wake.arm_deadline(base + ms(20));
    assert!(!wake.take(base).deadline_due, "まだ到来しないはず");
    assert!(!wake.take(base + ms(19)).deadline_due, "まだ到来しないはず");
    assert!(
        wake.take(base + ms(20)).deadline_due,
        "早すぎる読み取りで期限が消えてはいけない"
    );
}

#[test]
fn a_deadline_armed_before_the_reference_point_is_due_immediately() {
    let wake = Wake::new();

    let now = base();
    wake.arm_deadline(now - ms(3_600_000));
    assert!(
        wake.take(now).deadline_due,
        "過ぎた期限は次の読み取りで到来として出るはず"
    );
}

#[test]
fn a_deadline_alone_makes_the_snapshot_non_empty() {
    let wake = Wake::new();
    let base = base();

    wake.arm_deadline(base);
    let snapshot = wake.take(base);
    assert_eq!(snapshot.bits, 0, "旗は立てていないはず");
    assert!(!snapshot.is_empty(), "期限の到来だけでも空ではないはず");
}

#[test]
fn one_tick_before_the_deadline_is_not_due_and_the_deadline_itself_is() {
    let wake = Wake::new();
    let at = base();

    wake.arm_deadline(at);
    let one_tick_before = TimePoint::from_ticks(at.as_ticks() - 1);
    assert!(
        !wake.take(one_tick_before).deadline_due,
        "100ns 手前では到来しないはず"
    );
    assert!(wake.take(at).deadline_due, "その時刻ちょうどで到来するはず");
}

#[test]
fn deadline_after_adds_the_wait_to_now() {
    let now = base();
    assert_eq!(
        deadline_after(now, Duration::from_millis(250)),
        now + ms(250),
        "長さ 250ms は今に 250ms を足した時刻になるはず"
    );
}

#[test]
fn deadline_after_a_zero_wait_is_now_itself() {
    let now = base();
    assert_eq!(
        deadline_after(now, Duration::ZERO),
        now,
        "長さ 0 は今のまま"
    );
}

#[test]
fn deadline_after_the_maximum_wait_saturates_and_is_not_the_sentinel() {
    let at = deadline_after(base(), Duration::MAX);
    assert_eq!(at, TimePoint::MAX, "収まらない長さは端で止まるはず");

    let wake = Wake::new();
    wake.arm_deadline(at);
    assert!(
        !wake.take(base()).deadline_due,
        "遠い先の期限は今は到来しないはず"
    );
    assert!(
        wake.take(TimePoint::MAX).deadline_due,
        "端で止めた期限は番兵と取り違えられず、残って最後に到来するはず"
    );
}

// ------------------------------------------------------------------ 写像表

#[test]
fn the_known_message_table_has_no_duplicate_messages_and_no_empty_bits() {
    let messages: BTreeSet<u32> = KNOWN_MESSAGE_TABLE.iter().map(|(msg, _)| *msg).collect();
    assert_eq!(
        messages.len(),
        KNOWN_MESSAGE_TABLE.len(),
        "既知メッセージの表に重複があってはいけない"
    );

    for (msg, expected) in KNOWN_MESSAGE_TABLE {
        assert_ne!(
            *expected,
            WakeBits::NONE,
            "既知メッセージが「旗なし」に落ちてはいけない: msg={msg:#x}"
        );
        assert_ne!(
            *expected, FORCE,
            "既知メッセージが未知扱い（FORCE）に落ちてはいけない: msg={msg:#x}"
        );
    }
}

/// 純関数は表を引くだけ: 低位のメッセージ番号を総なめし、表に在れば表の旗、無ければ
/// `FORCE` になることを確かめる（扱うメッセージは最大でも `WM_DPICHANGED`=0x02E0 なので、
/// 0x0000..=0x03FF で全件に届く）。
#[test]
fn every_message_gets_its_table_bits_or_force() {
    for msg in 0u32..=0x03FF {
        if let Some((_, expected)) = KNOWN_MESSAGE_TABLE.iter().find(|(m, _)| *m == msg) {
            assert_eq!(wake_bits_for_message(msg), *expected, "msg={msg:#x}");
            continue;
        }
        assert_eq!(
            wake_bits_for_message(msg),
            FORCE,
            "表に無いのに固有の旗へ落ちるメッセージがある（表と純関数の食い違い）: msg={msg:#x}"
        );
    }
}

#[test]
fn geometry_messages_map_to_wm_geometry() {
    for msg in [WM_DPICHANGED as u32, WM_WINDOWPOSCHANGED as u32] {
        assert_eq!(
            wake_bits_for_message(msg),
            WM_GEOMETRY,
            "幾何・DPI 系は WM_GEOMETRY のはず: msg={msg:#x}"
        );
    }
}

#[test]
fn pointer_messages_map_to_pointer() {
    for msg in [
        WM_MOUSEMOVE as u32,
        WM_MOUSELEAVE as u32,
        WM_NCMOUSELEAVE as u32,
    ] {
        assert_eq!(
            wake_bits_for_message(msg),
            POINTER,
            "ポインタ系は POINTER のはず: msg={msg:#x}"
        );
    }
}

/// 止まった通知（`WM_MOUSEHOVER`）はカーソルの出し直しの合図なので、全走でなくポインタの旗。
#[test]
fn mouse_hover_maps_to_pointer() {
    assert_eq!(wake_bits_for_message(WM_MOUSEHOVER as u32), POINTER);
}

#[test]
fn unknown_messages_map_to_force() {
    for msg in [
        0u32,
        WM_PAINT as u32,
        WM_ERASEBKGND as u32,
        WM_KEYDOWN as u32,
        WM_TIMER as u32,
        WM_USER as u32 + 7,
        0xFFFF,
    ] {
        assert_eq!(
            wake_bits_for_message(msg),
            FORCE,
            "表に無いメッセージは FORCE（疑わしいときは回す）のはず: msg={msg:#x}"
        );
    }
}
