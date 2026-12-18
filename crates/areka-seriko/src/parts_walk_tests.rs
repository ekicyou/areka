//! 親が先の部品の走査の檻。
//!
//! 表は `surfaces.txt` の本文から解析 → 畳み込み → [`AnimationTable`](crate::table::AnimationTable) の実経路で組む。
//! 時刻は `advance`／`refresh` の時刻、乱数は呼ばれた回数を数える注入列で、どちらも決定論。

use areka_emo_compose::{BindSet, PatternState};
use dola::time::testing::at_ms;

use super::PartClocks;
use super::tests::{calls, cell_of, tick};
use crate::looper::tests::counting_rng;
use crate::origin::CellHistory;
use crate::state::Slot;
use crate::table::SlotGates;
use crate::test_support::{part_playing, scope, table_of};

/// 一番上 0 の着せ替え 5 が 100 を描く。100 の `always` は経過 0 で 300、100ms から 1100ms まで 201 を
/// 出す（周期 1100）。300 は `always` と `random` を持ち、100 が 201 を出す間は見えない。
const HIDDEN: &str = "surface0\n{\nanimation5.interval,bind\nanimation5.pattern0,overlay,100,0,0,0\n}\nsurface100\n{\nanimation0.interval,always\nanimation0.pattern0,overlay,300,0,0,0\nanimation0.pattern1,overlay,201,100,0,0\nanimation0.pattern2,overlay,201,1000,0,0\n}\nsurface300\n{\nanimation0.interval,always\nanimation0.pattern0,overlay,301,0,0,0\nanimation0.pattern1,overlay,302,100,0,0\nanimation1.interval,random,2\nanimation1.pattern0,overlay,303,50,0,0\n}\nsurface201\n{\n}\nsurface301\n{\n}\nsurface302\n{\n}\nsurface303\n{\n}\n";

/// 親の部品が書いたコマが `always` の経過 0 の先を置き換えたら、その先の部品は乱数を引かず、
/// `always` の時計も生まれない。親の周が頭へ戻って見えたら、そこで初めて評価される。
#[test]
fn part_replaced_by_its_parents_frame_draws_no_rng_and_starts_no_always() {
    let table = table_of(HIDDEN);
    let binds = BindSet::from_ids([5]);
    let (mut rng, probe) = counting_rng(&[]);
    let mut clocks = PartClocks::default();

    // 合図の後の作り直し: 100 の `always` は 1000 で生まれ、1150 の絵は 201。
    let mut p = PatternState::default();
    clocks.refresh(
        &scope(),
        Slot::Shell,
        0,
        &SlotGates {
            binds: &binds,
            hover: None,
        },
        &table,
        (at_ms(1000), at_ms(1150)),
        true,
        None,
        (&mut crate::seeded_rng(0), &mut crate::seeded_rng(0)),
        &crate::test_support::NO_TOP,
        false,
        &mut CellHistory::default(),
        &mut p,
    );
    assert_eq!(cell_of(&p, 100), Some(Some(201)));
    assert_eq!(
        clocks.clock(&scope(), 300, 0),
        None,
        "見えない部品の always の時計は生まれない"
    );

    let empty = PatternState::default();
    let p = tick(
        &mut clocks,
        &table,
        0,
        &binds,
        at_ms(1200),
        true,
        &mut rng,
        &empty,
    );
    assert_eq!(cell_of(&p, 100), Some(Some(201)));
    assert_eq!(calls(&probe), 0, "見えない部品は抽選の乱数を引かない");
    assert_eq!(clocks.clock(&scope(), 300, 0), None);
    assert_eq!(clocks.clock(&scope(), 300, 1), None);
    assert_eq!(p.part(300).next(), None);
    assert_eq!(
        clocks.walk_edge_calls(),
        3,
        "一番上・100・201 の辺だけを数える"
    );

    // 100 の周が頭へ戻ると 300 が見え、そこで初めて引いて生まれる。
    let p = tick(
        &mut clocks,
        &table,
        0,
        &binds,
        at_ms(2100),
        true,
        &mut rng,
        &empty,
    );
    assert_eq!(cell_of(&p, 100), None);
    assert_eq!(calls(&probe), 1);
    assert_eq!(clocks.clock(&scope(), 300, 0), part_playing(at_ms(2100)));
    assert_eq!(clocks.walk_edge_calls(), 4, "一番上・100・300・301");
}
