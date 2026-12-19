//! 着せ替えの中の取り込んだ絵の子の時計の檻（注入の時刻）。
//!
//! 取り込んだ絵の表は欄 2 のパスから絵のコマの列を引く答えを手で組み、
//! [`EmoWorld::bind_imports_with`] で解く（`table_import_tests.rs` と同じ組み方）。

use areka_emo_compose::{BindSet, Cell, EmoWorld, ImportKey, ImportSheet, PartKey, PatternState};
use dola::TimePoint;
use dola::time::testing::at_ms;

use super::{PartAnim, PartClocks};
use crate::state::Slot;
use crate::table::AnimationTable;
use crate::table::SlotGates;
use crate::test_support::{capture_logs, overlay_frame, part_playing as playing, scope};

const RED: u32 = 10;
const GREEN: u32 = 11;
const BLUE: u32 = 12;

/// 面 0 は着せ替え 2・3 に同じ `anim.png`（赤・緑・青 各 100ms）を冒頭の待ち 100 で取り込む。面 1 は
/// 着せ替えを持たない。面 4 は部品 100 を置き、100 が着せ替え 2 に同じ行を持つ。
const SHELL: &str = "surface0\n{\nelement0,overlay,body.png,0,0\n\
    animation2.interval,bind\nanimation2.pattern0,import,anim.png,100,8,0\n\
    animation3.interval,bind\nanimation3.pattern0,import,anim.png,100,8,0\n}\n\
    surface1\n{\nelement0,overlay,body.png,0,0\n}\n\
    surface4\n{\nelement0,overlay,100,0,0\n}\n\
    surface100\n{\nelement0,overlay,body.png,0,0\n\
    animation2.interval,bind\nanimation2.pattern0,import,anim.png,100,8,0\n}\n";

fn table() -> AnimationTable {
    let mut world = EmoWorld::build(&areka_parsers::shell::parse(SHELL));
    world.bind_imports_with(|path| {
        (path == "anim.png").then(|| {
            let sheet = ImportSheet {
                path: path.to_string(),
                frames: vec![RED, GREEN, BLUE],
                delays_ms: vec![100, 100, 100],
                original: (2, 2),
            };
            (sheet, None)
        })
    });
    AnimationTable::from_world(&world)
}

fn key(surface: u32, animation: u32) -> ImportKey {
    ImportKey {
        surface,
        animation,
        position: 0,
    }
}

/// 子の欄の絵（`None`＝載っていない＝経過 0 の答え）。
fn child(p: &PatternState, key: ImportKey) -> Option<u32> {
    match p.cell(Some(PartKey::Import(key)), 0) {
        Cell::Picture(id) => Some(id),
        Cell::Rest => None,
        other => panic!("子の欄に {other:?}"),
    }
}

fn clock(clocks: &PartClocks, key: ImportKey) -> Option<PartAnim> {
    clocks.clock_at(&scope(), Slot::Shell, PartKey::Import(key), 0)
}

/// 一番上 `top`・着せ替え `binds` で刻みを 1 回回す。`top_frames` は一番上の欄（呼ばれた着せ替えのコマ）。
fn tick_with(
    clocks: &mut PartClocks,
    table: &AnimationTable,
    top: u32,
    binds: &[u32],
    now: TimePoint,
    open: bool,
    mut p: PatternState,
) -> PatternState {
    clocks.advance(
        &scope(),
        Slot::Shell,
        top,
        &SlotGates {
            binds: &BindSet::from_ids(binds.iter().copied()),
            hover: None,
        },
        table,
        now,
        true,
        open,
        None,
        &mut crate::seeded_rng(0),
        (&mut crate::seeded_rng(0), &mut crate::seeded_rng(0)),
        &crate::test_support::NO_TOP,
        &mut crate::origin::CellHistory::default(),
        &mut p,
    );
    p
}

fn tick(
    clocks: &mut PartClocks,
    table: &AnimationTable,
    top: u32,
    binds: &[u32],
    now: TimePoint,
) -> PatternState {
    tick_with(
        clocks,
        table,
        top,
        binds,
        now,
        true,
        PatternState::default(),
    )
}

fn refresh(
    clocks: &mut PartClocks,
    table: &AnimationTable,
    binds: &[u32],
    at: TimePoint,
    now: TimePoint,
) -> PatternState {
    let mut p = PatternState::default();
    clocks.refresh(
        &scope(),
        Slot::Shell,
        0,
        &SlotGates {
            binds: &BindSet::from_ids(binds.iter().copied()),
            hover: None,
        },
        table,
        (at, now),
        true,
        None,
        (&mut crate::seeded_rng(0), &mut crate::seeded_rng(0)),
        &crate::test_support::NO_TOP,
        false,
        &mut crate::origin::CellHistory::default(),
        &mut p,
    );
    p
}

/// 着せた時刻に生まれ、冒頭の待ち・各コマの待ち・2 周目の冒頭の待ちの間の最後のコマの順に進む。外した
/// 刻みから描かず時計を捨て（`debug!`）、着け直すとその時刻から数え直す。
#[test]
fn child_runs_from_the_dressing_time_and_restarts_when_dressed_again() {
    let table = table();
    let k = key(0, 2);
    let mut clocks = PartClocks::default();

    let lines = capture_logs(|| {
        tick(&mut clocks, &table, 0, &[], at_ms(500));
        assert_eq!(clock(&clocks, k), None, "着せる前は時計が無い");

        let p = tick(&mut clocks, &table, 0, &[2], at_ms(1000));
        assert_eq!(clock(&clocks, k), playing(at_ms(1000)));
        assert_eq!(child(&p, k), None);
        let mut at = |t| child(&tick(&mut clocks, &table, 0, &[2], at_ms(t)), k);
        assert_eq!(at(1050), None, "1 周目の冒頭の待ち");
        assert_eq!(at(1150), Some(RED));
        assert_eq!(at(1350), Some(BLUE));
        assert_eq!(
            at(1450),
            Some(BLUE),
            "2 周目の冒頭の待ちは前の周の最後のコマ"
        );
        assert_eq!(at(1550), Some(RED));

        let p = tick(&mut clocks, &table, 0, &[], at_ms(1600));
        assert_eq!(child(&p, k), None, "外した刻みから描かない");
        assert_eq!(clock(&clocks, k), None);

        let p = tick(&mut clocks, &table, 0, &[2], at_ms(3000));
        assert_eq!(clock(&clocks, k), playing(at_ms(3000)));
        assert_eq!(child(&p, k), None);
        let mut at = |t| child(&tick(&mut clocks, &table, 0, &[2], at_ms(t)), k);
        assert_eq!(at(3050), None, "着け直した時刻から数え直す");
        assert_eq!(at(3150), Some(RED));
    });
    let debug = |needle: &str| {
        lines
            .iter()
            .filter(|l| l.contains("level=DEBUG") && l.contains(needle))
            .filter(|l| l.contains("part=import:0/2/0"))
            .count()
    };
    assert_eq!(
        debug("seriko: part always の時計が生まれた"),
        2,
        "{lines:#?}"
    );
    assert_eq!(
        debug("seriko: part 着せ替えの取り込んだ絵の時計を捨てた"),
        1,
        "{lines:#?}"
    );
}

/// 面を隠して戻す・着せ替えの無い面へ替えて戻す・窓が閉じる、のどれでも時計を捨て、見えた時刻から数え直す。
#[test]
fn child_restarts_after_the_surface_is_hidden_switched_or_closed() {
    let table = table();
    let k = key(0, 2);
    let mut clocks = PartClocks::default();

    tick(&mut clocks, &table, 0, &[2], at_ms(1000));
    clocks.drop_hidden(&scope(), Slot::Shell, &table);
    assert_eq!(clock(&clocks, k), None, "面が隠れたら捨てる");
    tick(&mut clocks, &table, 0, &[2], at_ms(2000));
    assert_eq!(clock(&clocks, k), playing(at_ms(2000)), "戻った時刻から");

    let p = tick(&mut clocks, &table, 1, &[2], at_ms(2100));
    assert_eq!(child(&p, k), None);
    assert_eq!(clock(&clocks, k), None, "着せ替えの無い面へ替えたら捨てる");
    tick(&mut clocks, &table, 0, &[2], at_ms(3000));
    assert_eq!(clock(&clocks, k), playing(at_ms(3000)));

    let p = tick_with(
        &mut clocks,
        &table,
        0,
        &[2],
        at_ms(3150),
        false,
        PatternState::default(),
    );
    assert_eq!(child(&p, k), None);
    assert_eq!(clock(&clocks, k), None, "窓が閉じたら捨てる");
    tick(&mut clocks, &table, 0, &[2], at_ms(4000));
    assert_eq!(clock(&clocks, k), playing(at_ms(4000)), "開いた時刻から");
}

/// 着せ替えの変化の出来事の作り直しで、出来事の時刻に生まれる（次の刻みまで遅らせない）。
#[test]
fn child_is_born_at_the_event_time_of_the_refresh() {
    let table = table();
    let k = key(0, 2);

    let mut clocks = PartClocks::default();
    let p = refresh(&mut clocks, &table, &[2], at_ms(1000), at_ms(1000));
    assert_eq!(clock(&clocks, k), playing(at_ms(1000)));
    assert_eq!(child(&p, k), None, "出来事の時刻の欄は経過 0 の答え");

    let mut clocks = PartClocks::default();
    let p = refresh(&mut clocks, &table, &[2], at_ms(1000), at_ms(1150));
    assert_eq!(clock(&clocks, k), playing(at_ms(1000)));
    assert_eq!(child(&p, k), Some(RED), "出来事の時刻から数える");

    let p = refresh(&mut clocks, &table, &[], at_ms(1200), at_ms(1200));
    assert_eq!(child(&p, k), None);
    assert_eq!(clock(&clocks, k), None, "外した出来事で捨てる");
}

/// 呼ばれて一番上の欄にコマを持つ間は子が見えず、時計が無い。コマが外れた刻みに生まれる。
#[test]
fn called_dressing_has_no_child_clock() {
    let table = table();
    let k = key(0, 2);
    let mut clocks = PartClocks::default();
    let called = || {
        let mut p = PatternState::default();
        p.set(2, overlay_frame(5));
        p
    };

    tick(&mut clocks, &table, 0, &[2], at_ms(1000));
    let p = tick_with(&mut clocks, &table, 0, &[2], at_ms(1150), true, called());
    assert_eq!(child(&p, k), None);
    assert_eq!(clock(&clocks, k), None, "呼ばれて再生している間は捨てる");
    assert!(!clocks.moving_visible(0, &BindSet::from_ids([2]), &table, &called()));

    tick(&mut clocks, &table, 0, &[2], at_ms(2000));
    assert_eq!(clock(&clocks, k), playing(at_ms(2000)));
}

/// 部品の面の中の着せ替えも同じに回る（鍵の面は部品の番号）。
#[test]
fn child_in_a_part_surface_runs_the_same() {
    let table = table();
    let k = key(100, 2);
    let mut clocks = PartClocks::default();

    let p = tick(&mut clocks, &table, 4, &[2], at_ms(1000));
    assert_eq!(clock(&clocks, k), playing(at_ms(1000)));
    assert_eq!(child(&p, k), None);
    let mut at = |t| child(&tick(&mut clocks, &table, 4, &[2], at_ms(t)), k);
    assert_eq!(at(1050), None);
    assert_eq!(at(1150), Some(RED));
    assert_eq!(at(1450), Some(BLUE));
    let p = tick(&mut clocks, &table, 4, &[], at_ms(1500));
    assert_eq!(child(&p, k), None);
    assert_eq!(clock(&clocks, k), None);
}

/// 同じ画像を取り込む 2 つの着せ替えの子は、それぞれ見えた時刻から別々に進む。
#[test]
fn two_dressings_with_the_same_picture_advance_separately() {
    let table = table();
    let mut clocks = PartClocks::default();

    tick(&mut clocks, &table, 0, &[2], at_ms(1000));
    tick(&mut clocks, &table, 0, &[2, 3], at_ms(1100));
    let p = tick(&mut clocks, &table, 0, &[2, 3], at_ms(1250));
    assert_eq!(child(&p, key(0, 2)), Some(GREEN));
    assert_eq!(child(&p, key(0, 3)), Some(RED));
}

/// 見える子に動く animation が在れば、一番上の再生が無い刻みでも部品の経路を通す。
#[test]
fn visible_child_makes_a_moving_part_visible() {
    let table = table();
    let mut clocks = PartClocks::default();
    let p = PatternState::default();
    assert!(!clocks.moving_visible(0, &BindSet::default(), &table, &p));
    assert!(clocks.moving_visible(0, &BindSet::from_ids([2]), &table, &p));
    assert!(clocks.moving_visible(4, &BindSet::from_ids([2]), &table, &p));
    assert!(!clocks.moving_visible(1, &BindSet::from_ids([2]), &table, &p));
}
