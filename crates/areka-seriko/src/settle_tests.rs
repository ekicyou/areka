//! 面 1 つを時点 T まで進める口の檻。
//!
//! 表は SSP 2.9.23 の測りを写す。100・101・102 はコマの面、200 は
//! `always` のコマの頭。刻みの位相は書き出しの決め方（合図と同じ時刻 0 から 16ms ごと）。

use areka_emo_compose::{BindSet, Cell, FilmId, PartKey, PatternState};
use dola::TimeSpan;
use dola::time::testing::ms;

use super::{settle_surface, settle_time};
use crate::table::AnimationTable;
use crate::test_support::{film_sheet, film_world};

/// 0: runonce 赤→緑→青（各 100）。1: 0 の最後に `-1`。2: always だけ（8 コマ×50）。
/// 3: runonce 3 コマ×1000＋`random,1`（T までに 1 秒の境を 3 度越える）。
/// 4: runonce 3 コマ×1000＋periodic,1（`-1` まで 10ms）。5: 0 の runonce＋2 の always。
/// 6: runonce 2 本（100 と 100＋200）。7: 部品 8 を置くだけ（8 は runonce 500 を持つ）。
/// 9: 動く絵の子（3 コマ×100・終わりなし）＋runonce 450。
const SHELL: &str = "surface0\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,100,0,0\n\
    animation0.pattern1,overlay,101,100,0,0\n\
    animation0.pattern2,overlay,102,100,0,0\n}\n\
    surface1\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,100,0,0\n\
    animation0.pattern1,overlay,101,100,0,0\n\
    animation0.pattern2,overlay,102,100,0,0\n\
    animation0.pattern3,overlay,-1,100,0,0\n}\n\
    surface2\n{\nanimation1.interval,always\n\
    animation1.pattern0,overlay,200,50,0,0\nanimation1.pattern1,overlay,201,50,0,0\n\
    animation1.pattern2,overlay,202,50,0,0\nanimation1.pattern3,overlay,203,50,0,0\n\
    animation1.pattern4,overlay,204,50,0,0\nanimation1.pattern5,overlay,205,50,0,0\n\
    animation1.pattern6,overlay,206,50,0,0\nanimation1.pattern7,overlay,207,50,0,0\n}\n\
    surface3\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,1000,0,0\n\
    animation0.pattern1,overlay,101,1000,0,0\n\
    animation0.pattern2,overlay,102,1000,0,0\n\
    animation1.interval,random,1\n\
    animation1.pattern0,overlay,200,0,0,0\n}\n\
    surface4\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,1000,0,0\n\
    animation0.pattern1,overlay,101,1000,0,0\n\
    animation0.pattern2,overlay,102,1000,0,0\n\
    animation1.interval,periodic,1\n\
    animation1.pattern0,overlay,101,0,0,0\n\
    animation1.pattern1,overlay,-1,10,0,0\n}\n\
    surface5\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,100,0,0\n\
    animation0.pattern1,overlay,101,100,0,0\n\
    animation0.pattern2,overlay,102,100,0,0\n\
    animation1.interval,always\n\
    animation1.pattern0,overlay,200,50,0,0\nanimation1.pattern1,overlay,201,50,0,0\n\
    animation1.pattern2,overlay,202,50,0,0\nanimation1.pattern3,overlay,203,50,0,0\n\
    animation1.pattern4,overlay,204,50,0,0\nanimation1.pattern5,overlay,205,50,0,0\n\
    animation1.pattern6,overlay,206,50,0,0\nanimation1.pattern7,overlay,207,50,0,0\n}\n\
    surface6\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,100,0,0\n\
    animation1.interval,runonce\n\
    animation1.pattern0,overlay,101,100,0,0\n\
    animation1.pattern1,overlay,102,200,0,0\n}\n\
    surface7\n{\nelement0,overlay,8,0,0\n}\n\
    surface8\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,500,0,0\n}\n\
    surface9\n{\nelement0,overlay,a.png,0,0\n\
    animation0.interval,runonce\n\
    animation0.pattern0,overlay,100,450,0,0\n}\n\
    surface100\n{\n}\nsurface101\n{\n}\nsurface102\n{\n}\n";

/// 動く絵の子（コマの絵 10・11・12、各 100ms・周期 300）。
const FILM: FilmId = FilmId(10);

/// [`SHELL`] の表。`a.png` は分解と同じに子を置く element へ替える。
fn table() -> AnimationTable {
    let world = film_world(SHELL, &[("a.png", FILM)]);
    let sheet = film_sheet(FILM, "a.png", &[100, 100, 100], None);
    AnimationTable::from_world_and_films(&world, [sheet].iter(), &[])
}

fn settle(table: &AnimationTable, surface_id: u32) -> PatternState {
    settle_surface(table, 0, &BindSet::default(), surface_id)
}

/// 一番上の animation `anim` の今のコマの面（出ていなければ `None`）。
fn top(p: &PatternState, anim: u32) -> Option<u32> {
    p.get(anim).map(|f| f.surface_id)
}

/// T は runonce の待ちの合計の最大。無ければ 0。部品の runonce は T を決めない。
#[test]
fn settle_time_is_the_longest_runonce() {
    let t = table();
    for (surface, want) in [
        (0, 300),
        (1, 400),
        (2, 0),
        (3, 3000),
        (4, 3000),
        (5, 300),
        (6, 300),
        (7, 0),
        (8, 500),
        (9, 450),
        (100, 0),
        (999, 0),
    ] {
        assert_eq!(
            settle_time(&t, surface, &BindSet::default()),
            ms(want),
            "面 {surface}"
        );
    }
}

/// 面 0: runonce の最後のコマが残る（SSP は左が青）。
#[test]
fn runonce_keeps_its_last_frame() {
    assert_eq!(top(&settle(&table(), 0), 0), Some(102));
}

/// 面 1: 最後が `-1` なら土台に戻る（SSP は灰だけ）。
#[test]
fn runonce_ending_in_minus_one_returns_to_the_base() {
    assert!(settle(&table(), 1).is_empty());
}

/// 面 2: always だけは T=0 で何も出ない（コマ 0 は待ち 50 の後）。
#[test]
fn always_alone_shows_nothing_at_zero() {
    assert!(settle(&table(), 2).is_empty());
}

/// 面 3: 1 秒の境を越えても `random,1` は抽選が当たらないので出ない（SSP 2.9.23 と同じ）。
#[test]
fn random_never_starts() {
    let p = settle(&table(), 3);
    assert_eq!(top(&p, 0), Some(102));
    assert_eq!(top(&p, 1), None);
}

/// 面 4: periodic は T まで進んで出る。書き出しの位相 0 では時刻 3000 の刻みが 3 周目の頭に当たる
/// （画面は刻みの格子がずれうるので、この行は書き出しの決め方を固定する）。
#[test]
fn periodic_fires_with_phase_zero() {
    let p = settle(&table(), 4);
    assert_eq!(top(&p, 0), Some(102));
    assert_eq!(top(&p, 1), Some(101));
}

/// 面 5: runonce＋always は T=300 の時点の always のコマ 5（SSP は `(160,200,50)`＝コマ 5）。
#[test]
fn always_beside_runonce_shows_the_frame_at_t() {
    let p = settle(&table(), 5);
    assert_eq!(top(&p, 0), Some(102));
    assert_eq!(top(&p, 1), Some(205));
}

/// 面 6: 2 本の runonce は長いほうまで進む（どちらも最後のコマが残る）。
#[test]
fn two_runonces_settle_at_the_longer() {
    let p = settle(&table(), 6);
    assert_eq!(top(&p, 0), Some(100));
    assert_eq!(top(&p, 1), Some(102));
}

/// 面 9: 動く絵の子は T=450 の時点のコマで繰り返す（1 周 300 を越えて 2 周目の 2 枚目＝絵 11）。
#[test]
fn film_child_loops_to_the_frame_at_t() {
    let p = settle(&table(), 9);
    assert_eq!(p.cell(Some(PartKey::Film(FILM)), 0), Cell::Picture(11));
    assert_eq!(top(&p, 0), Some(100));
}

/// 10: runonce の待ちの合計が上限ちょうど（1＋599,999＝600,000ms）。
/// 11: 上限の 1ms 後に次のコマへ替わる（600,000＋1）。
const LONG: &str = "surface10\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,1,0,0\n\
    animation0.pattern1,overlay,101,599999,0,0\n}\n\
    surface11\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,600000,0,0\n\
    animation0.pattern1,overlay,101,1,0,0\n}\n\
    surface100\n{\n}\nsurface101\n{\n}\n";

/// 待ちが上限ちょうどの面は `warn!` 0 行で、最後のコマが残る。
#[test]
fn wait_at_the_cap_keeps_the_last_frame() {
    let t = crate::test_support::table_of(LONG);
    let mut p = None;
    let logs = crate::test_support::capture_logs(|| p = Some(settle(&t, 10)));
    assert!(crate::test_support::warns(&logs).is_empty(), "{logs:?}");
    assert_eq!(top(&p.unwrap(), 0), Some(101));
}

/// 上限を越える面は `warn!` 1 行（面・上限・作者の待ち）を残し、上限の時点のコマ（替わる前）を返す。
#[test]
fn wait_over_the_cap_stops_at_the_cap() {
    let t = crate::test_support::table_of(LONG);
    let mut p = None;
    let logs = crate::test_support::capture_logs(|| p = Some(settle(&t, 11)));
    let warns = crate::test_support::warns(&logs);
    assert_eq!(warns.len(), 1, "{logs:?}");
    for field in ["surface_id=11", "max_ticks=37500"] {
        assert!(warns[0].contains(field), "{field}: {}", warns[0]);
    }
    let wait = warns[0]
        .split_whitespace()
        .find_map(|f| f.strip_prefix("wait="))
        .and_then(|v| v.parse::<TimeSpan>().ok());
    assert_eq!(wait, Some(ms(600_001)), "{}", warns[0]);
    assert_eq!(top(&p.unwrap(), 0), Some(100));
}

/// 面 0: runonce 3 コマ（面 100・101・102）の待ちが範囲（100-300）。
const RANGED: &str = "surface0\n{\nanimation0.interval,runonce\n\
    animation0.pattern0,overlay,100,100-300,0,0\n\
    animation0.pattern1,overlay,101,100-300,0,0\n\
    animation0.pattern2,overlay,102,100-300,0,0\n}\n\
    surface100\n{\n}\nsurface101\n{\n}\nsurface102\n{\n}\n";

/// 範囲つきの runonce の T は、常に 0 の待ちの乱数で始めたその再生が選んだ待ちの合計で、
/// 書き出しはその T で最後のコマに着く（最小の合計で数えると最後のコマの手前で止まる）。
#[test]
fn ranged_runonce_settles_at_the_waits_it_picked() {
    let t = crate::test_support::table_of(RANGED);
    let anim = &t.animations(0)[0];
    let mut zero: crate::LoopRng = Box::new(|_| 0);
    let picked =
        crate::pace::Pace::start(anim, dola::TimePoint::ZERO, &mut zero).lap_total(&anim.frames, 0);
    assert_ne!(picked, ms(300), "選びが最小のままでは試験にならない");
    assert_eq!(settle_time(&t, 0, &BindSet::default()), picked);
    assert_eq!(top(&settle(&t, 0), 0), Some(102));
}

/// 0: 着せ替え 1 の `bind+runonce`（300）。1: `bind+runonce` 300＋`runonce` 100。
/// 2: `runonce+random,1`（2 コマ・1500）。3: `runonce+periodic,1`（2 コマ・周期ちょうどの 1000）。
/// 4: `runonce+periodic,1`（周期の 2 倍の 2000）。5: `bind+runonce+periodic,1`（1000）。
/// 6: `runonce+periodic,1`（100）＋`runonce` 1000。7: `runonce+talk,1`（100）。
/// 8: 部品 3 を置き、自分は `runonce` 1000。9: 部品 3 を置くだけ。10: `bind+always`＋`bind+periodic,1`。
/// 11: `runonce+periodic,1` の最後が `-1`（1000）。
const COMBINED: &str = "surface0\n{\nanimation1.interval,bind+runonce\n\
    animation1.pattern0,overlay,100,100,0,0\n\
    animation1.pattern1,overlay,102,200,0,0\n}\n\
    surface1\n{\nanimation1.interval,bind+runonce\n\
    animation1.pattern0,overlay,100,100,0,0\n\
    animation1.pattern1,overlay,102,200,0,0\n\
    animation2.interval,runonce\n\
    animation2.pattern0,overlay,101,100,0,0\n}\n\
    surface2\n{\nanimation1.interval,runonce+random,1\n\
    animation1.pattern0,overlay,100,500,0,0\n\
    animation1.pattern1,overlay,102,1000,0,0\n}\n\
    surface3\n{\nanimation1.interval,runonce+periodic,1\n\
    animation1.pattern0,overlay,100,500,0,0\n\
    animation1.pattern1,overlay,102,500,0,0\n}\n\
    surface4\n{\nanimation1.interval,runonce+periodic,1\n\
    animation1.pattern0,overlay,100,0,0,0\n\
    animation1.pattern1,overlay,102,2000,0,0\n}\n\
    surface5\n{\nanimation1.interval,bind+runonce+periodic,1\n\
    animation1.pattern0,overlay,100,500,0,0\n\
    animation1.pattern1,overlay,102,500,0,0\n}\n\
    surface6\n{\nanimation1.interval,runonce+periodic,1\n\
    animation1.pattern0,overlay,100,50,0,0\n\
    animation1.pattern1,overlay,102,50,0,0\n\
    animation2.interval,runonce\n\
    animation2.pattern0,overlay,101,1000,0,0\n}\n\
    surface7\n{\nanimation1.interval,runonce+talk,1\n\
    animation1.pattern0,overlay,102,100,0,0\n}\n\
    surface8\n{\nelement0,overlay,3,0,0\n\
    animation1.interval,runonce\n\
    animation1.pattern0,overlay,101,1000,0,0\n}\n\
    surface9\n{\nelement0,overlay,3,0,0\n}\n\
    surface10\n{\nanimation1.interval,bind+always\n\
    animation1.pattern0,overlay,100,100,0,0\n\
    animation2.interval,bind+periodic,1\n\
    animation2.pattern0,overlay,101,100,0,0\n}\n\
    surface11\n{\nanimation1.interval,runonce+periodic,1\n\
    animation1.pattern0,overlay,100,500,0,0\n\
    animation1.pattern1,overlay,-1,500,0,0\n}\n\
    surface100\n{\n}\nsurface101\n{\n}\nsurface102\n{\n}\n";

/// 組み合わせの T は先の 1 回（と `runonce`）の長さだけで、着せ替えが要るものは有効な番号だけを数える。
#[test]
fn settle_time_counts_one_play_of_the_dressed_combinations() {
    let t = crate::test_support::table_of(COMBINED);
    for (surface, undressed, dressed) in [
        (0, 0, 300),
        (1, 100, 300),
        (2, 1500, 1500),
        (3, 1000, 1000),
        (4, 2000, 2000),
        (5, 0, 1000),
        (6, 1000, 1000),
        (7, 100, 100),
        (8, 1000, 1000),
        (9, 0, 0),
        (10, 0, 0),
        (11, 1000, 1000),
    ] {
        for (binds, want) in [
            (BindSet::default(), undressed),
            (BindSet::from_ids([1]), dressed),
            (BindSet::from_ids([2]), undressed),
        ] {
            let got = settle_time(&t, surface, &binds);
            assert_eq!(got, ms(want), "面 {surface}・着せ替え {:?}", binds.ids());
        }
    }
}

/// `bind+runonce` は有効なら最後のコマ、無効なら何も出ない（横の `runonce` はどちらでも出る）。
#[test]
fn bind_runonce_shows_its_last_frame_only_when_dressed() {
    let t = crate::test_support::table_of(COMBINED);
    for (binds, want) in [
        (BindSet::from_ids([1]), Some(102)),
        (BindSet::default(), None),
    ] {
        assert_eq!(top(&settle_surface(&t, 0, &binds, 0), 1), want);
        assert_eq!(top(&settle_surface(&t, 0, &binds, 5), 1), want);
        let both = settle_surface(&t, 0, &binds, 1);
        assert_eq!((top(&both, 1), top(&both, 2)), (want, Some(101)));
    }
}

/// 先の 1 回の最後のコマが残る: 抽選につないでも、長さが周期のちょうど倍数でも、ほかの `runonce` を
/// 待つ間に次の周の境を越えても（次の周は始まらない）。最後が `-1` なら土台に戻る。
#[test]
fn once_first_combinations_keep_the_last_frame_of_the_first_play() {
    let t = crate::test_support::table_of(COMBINED);
    for surface in [2, 3, 4, 6, 7] {
        assert_eq!(top(&settle(&t, surface), 1), Some(102), "面 {surface}");
    }
    assert!(settle(&t, 11).is_empty());
}

/// 部品の組み合わせは単独の `runonce` と同じに扱う: T は決めず、T までに先の 1 回が終わっていれば
/// 最後のコマが残る（次の周は始まらない）。
#[test]
fn once_first_on_a_part_does_not_set_the_time_but_keeps_its_last_frame() {
    let t = crate::test_support::table_of(COMBINED);
    let frames = |surface| crate::test_support::part_frames(&settle(&t, surface), 3);
    assert_eq!(frames(8), vec![(1, 102)]);
    assert_eq!(frames(9), vec![]);
}

/// hover の animation は書き出しに乗っている名前が無いので、落ち着き時刻にも絵にも出ない（部品の中も同じ）。
#[test]
fn hover_animations_do_not_change_the_settle() {
    let t = crate::test_support::table_of(
        "surface0\n{\nelement0,overlay,100,0,0\nanimation0.interval,runonce\n\
         animation0.pattern0,overlay,101,100,0,0\n\
         animation1.interval,hover+runonce,頭\nanimation1.pattern0,overlay,102,900,0,0\n\
         animation2.interval,hover,頭\nanimation2.pattern0,overlay,102,0,0,0\n}\n\
         surface100\n{\nanimation3.interval,hover+runonce,頭\n\
         animation3.pattern0,overlay,102,900,0,0\n}\n",
    );
    assert_eq!(settle_time(&t, 0, &BindSet::default()), ms(100));
    let p = settle(&t, 0);
    assert_eq!(top(&p, 0), Some(101));
    assert_eq!((top(&p, 1), top(&p, 2)), (None, None));
    assert_eq!(crate::test_support::part_frames(&p, 100), vec![]);
}
