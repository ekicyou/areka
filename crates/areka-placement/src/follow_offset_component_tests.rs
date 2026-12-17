//! 追従 Component の書込 4 本の契約のテスト。
//!
//! 純関数 [`rescale_follow_offset`] の判断分岐は兄弟ファイル `follow_offset_space_tests.rs` が全網羅する。
//! 本ファイルが固定するのは**状態の側**——「どの書込が基準対を置き換え、どれが置き換えないか」だけである。
//!
//! | 種別 | メソッド | 基準値 | 基準 DPI |
//! |---|---|---|---|
//! | 確立 | `new` | 与えた値 | 与えた値 |
//! | 確立 | `reestablish` | **置き換わる** | **その時の表示 DPI へ係留** |
//! | 追随 | `anchor_base_dpi` | 不変 | 未係留 → 係留 |
//! | 追随 | `apply_rescaled` | **不変** | **不変** |
//!
//! 私有欄への直接代入がコンパイルエラーになる性質は通常の `#[test]` では表現できない。
//! 代わりに、私有化が守る不変量——基準対を置き換える書込と置き換えない書込が混ざらない——を固定する。

use areka_emo_present::DisplayZoom;
use bevy_ecs::prelude::*;

use super::offset_space::{OffsetRescale, rescale_follow_offset};
use super::test_support::{dpi, point};
use super::{BalloonFollow, OffsetBase};

/// 檻の中だけで使う entity（Component の欄としての意味しか持たない）。
fn some_entity() -> Entity {
    let mut world = World::new();
    world.spawn_empty().id()
}

/// 本番の追随と同じ手順で表示 DPI `d` へ追随させる（基準対から引き直して現在値へ書く）。
fn follow_to(follow: &mut BalloonFollow, d: u16) {
    match rescale_follow_offset(&follow.base(), dpi(d), DisplayZoom::FULL) {
        OffsetRescale::Rescaled { offset, .. } => follow.apply_rescaled(offset),
        OffsetRescale::Unchanged => follow.apply_rescaled(follow.base().offset),
        other => panic!("係留済みの基準からの追随のはずが {other:?}"),
    }
}

#[test]
fn new_takes_the_base_pair_and_starts_at_the_base_value() {
    let e = some_entity();
    let base = OffsetBase {
        offset: point(11, 22),
        dpi: Some(dpi(120)),
        zoom: DisplayZoom::FULL,
    };
    let follow = BalloonFollow::new(e, base);

    assert_eq!(follow.balloon, e);
    assert_eq!(follow.offset(), point(11, 22));
    assert_eq!(follow.base(), base);
}

#[test]
fn new_with_an_unpinned_base_keeps_the_base_dpi_none() {
    let follow = BalloonFollow::new(some_entity(), OffsetBase::unpinned(point(-5, 7)));

    assert_eq!(follow.offset(), point(-5, 7));
    assert_eq!(follow.base().offset, point(-5, 7));
    assert_eq!(follow.base().dpi, None);
}

#[test]
fn reestablish_stamps_the_current_display_dpi_as_the_new_base() {
    let mut follow = BalloonFollow::new(
        some_entity(),
        OffsetBase {
            offset: point(10, 20),
            dpi: Some(dpi(96)),
            zoom: DisplayZoom::FULL,
        },
    );

    follow.reestablish(point(33, -44), dpi(192), DisplayZoom::FULL);

    assert_eq!(follow.offset(), point(33, -44));
    assert_eq!(
        follow.base(),
        OffsetBase {
            offset: point(33, -44),
            dpi: Some(dpi(192)),
            zoom: DisplayZoom::FULL,
        },
        "確立点は現在値と基準値の双方を新しい値で焼き直し、基準 DPI をその時の表示 DPI へ係留する"
    );
}

#[test]
fn reestablish_pins_a_previously_unpinned_base() {
    let mut follow = BalloonFollow::new(some_entity(), OffsetBase::unpinned(point(1, 2)));

    follow.reestablish(point(3, 4), dpi(144), DisplayZoom::FULL);

    assert_eq!(follow.base().dpi, Some(dpi(144)));
}

#[test]
fn anchor_base_dpi_pins_without_moving_the_value() {
    let mut follow = BalloonFollow::new(some_entity(), OffsetBase::unpinned(point(-120, 45)));

    follow.anchor_base_dpi(dpi(120));

    assert_eq!(
        follow.base().offset,
        point(-120, 45),
        "係留は基準値を 1 bit も動かさない（`areka-P0-balloon-offset-dpi` 要件 5.2）"
    );
    assert_eq!(follow.base().dpi, Some(dpi(120)));
    assert_eq!(
        follow.offset(),
        point(-120, 45),
        "係留は現在値も動かさない（永続値の腕はそのまま採用される）"
    );
}

#[test]
fn apply_rescaled_moves_the_value_but_never_the_base() {
    let base = OffsetBase {
        offset: point(100, -50),
        dpi: Some(dpi(96)),
        zoom: DisplayZoom::FULL,
    };
    let mut follow = BalloonFollow::new(some_entity(), base);

    follow.apply_rescaled(point(200, -100));

    assert_eq!(follow.offset(), point(200, -100));
    assert_eq!(
        follow.base(),
        base,
        "追随は基準対を変えない——出力を入力へ戻さないので誤差が連鎖しない（`areka-P0-balloon-offset-dpi` 要件 3.1）"
    );
}

#[test]
fn repeated_apply_rescaled_always_derives_from_the_same_base() {
    let base = OffsetBase {
        offset: point(64, 32),
        dpi: Some(dpi(96)),
        zoom: DisplayZoom::FULL,
    };
    let mut follow = BalloonFollow::new(some_entity(), base);

    let mut walked = Vec::new();
    for d in [192, 120, 96] {
        follow_to(&mut follow, d);
        walked.push(follow.offset());
    }

    assert_eq!(follow.base(), base);
    assert_eq!(
        walked,
        vec![point(128, 64), point(80, 40), point(64, 32)],
        "どの段も同じ基準から引き直す——120 が (80,40) なのは 192 の値から引かないため・96 で元へ戻る"
    );
}

#[test]
fn apply_rescaled_after_reestablish_derives_from_the_reestablished_base() {
    let mut follow = BalloonFollow::new(
        some_entity(),
        OffsetBase {
            offset: point(10, 10),
            dpi: Some(dpi(96)),
            zoom: DisplayZoom::FULL,
        },
    );

    follow.reestablish(point(70, 70), dpi(120), DisplayZoom::FULL);
    follow_to(&mut follow, 240);

    assert_eq!(
        follow.offset(),
        point(140, 140),
        "120 を基準に 240 へ倍になる（元の 96 の基準から引けば 175）"
    );
    assert_eq!(
        follow.base(),
        OffsetBase {
            offset: point(70, 70),
            dpi: Some(dpi(120)),
            zoom: DisplayZoom::FULL,
        },
        "ドラッグ由来の基準が確立したあとの追随は、その新しい基準を起点にする（`areka-P0-balloon-offset-dpi` 要件 3.5）"
    );
}

#[test]
fn the_follow_target_entity_survives_every_write() {
    let e = some_entity();
    let mut follow = BalloonFollow::new(e, OffsetBase::unpinned(point(0, 0)));

    follow.reestablish(point(1, 1), dpi(96), DisplayZoom::FULL);
    follow.anchor_base_dpi(dpi(120));
    follow.apply_rescaled(point(2, 2));

    assert_eq!(follow.balloon, e, "追従先は書込 4 本のいずれでも変わらない");
}
