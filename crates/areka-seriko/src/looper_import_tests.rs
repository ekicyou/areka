//! 注入の時刻で interval ごとの `import` の進み（周期・終わった後・遅れ）を固定する檻。
//!
//! 取り込んだ絵の表は欄 2 のパスから絵のコマの列を引く答えを手で組み、
//! [`EmoWorld::bind_imports_with`] で解く（`table_import_tests.rs` と同じ組み方）。時刻は `on_tick(now)`、
//! 乱数は注入列で、実時間の待ちは無い。

use std::sync::{Arc, Mutex};

use areka_emo_compose::{Cell, EmoWorld, FilmId, ImportFrame, ImportSheet, PartKey, PatternState};
use dola::time::testing::at_ms;

use super::test_support::switch;
use super::tests::{RngProbe, cfg, counting_rng};
use super::*;
use crate::resolve::SurfaceTarget;
use crate::test_support::{empty_states, film_picture, film_sheet, film_world, scope};

const RED: u32 = 10;
const GREEN: u32 = 11;
const BLUE: u32 = 12;
const STILL: u32 = 20;
const FILM: FilmId = FilmId(30);

/// 欄 1 つの読み（取り込んだ絵は絵の番号と位置、サーフェスを指すコマは面の番号）。
#[derive(Debug, PartialEq)]
enum Seen {
    Rest,
    Pic(u32, i64, i64),
    Surface(u32),
}

fn seen_in(p: &PatternState, part: Option<PartKey>, id: u32) -> Seen {
    match p.cell(part, id) {
        Cell::Rest => Seen::Rest,
        Cell::Imported(ImportFrame { picture, x, y }) => Seen::Pic(picture, x, y),
        Cell::Frame(f) => Seen::Surface(f.surface_id),
        other => panic!("想定外の欄 {other:?}"),
    }
}

fn pic(picture: u32) -> Seen {
    Seen::Pic(picture, 8, 0)
}

/// `text` の世界（`anim.png`＝赤・緑・青 各 100ms、`still.png`＝1 枚）の表。`film.png` の element は
/// 動く絵の子（コマ 30・31・32 各 100ms）にする。
fn table(text: &str) -> AnimationTable {
    let mut world: EmoWorld = film_world(text, &[("film.png", FILM)]);
    world.bind_imports_with(|path| {
        let (frames, delays_ms): (Vec<u32>, Vec<u32>) = match path {
            "anim.png" => (vec![RED, GREEN, BLUE], vec![100, 100, 100]),
            "still.png" => (vec![STILL], vec![0]),
            _ => return None,
        };
        Some((
            ImportSheet {
                path: path.to_string(),
                frames,
                delays_ms,
                original: (2, 2),
            },
            None,
        ))
    });
    let film = film_sheet(FILM, "film.png", &[100, 100, 100], None);
    AnimationTable::from_world_and_films(&world, [film].iter(), &[])
}

type Shown = (LoopRuntime, ScopeStates, Arc<Mutex<RngProbe>>);

/// 刻み 0 の後に面 `surface` を出す（アクターと同じ順）。
fn shown(text: &str, surface: u32, rng_values: &[u32]) -> Shown {
    let (rng, probe) = counting_rng(rng_values);
    let mut rt = LoopRuntime::new(cfg(table(text), rng));
    let mut states = empty_states();
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(surface), at_ms(0)).expect("面の表示の指令");
    (rt, states, probe)
}

/// 時刻 `t` の刻みを回した後の、animation `id` の欄（`part` は部品の段）。
fn at(s: &mut Shown, t: i64, part: Option<PartKey>, id: u32) -> Seen {
    s.0.on_tick(at_ms(t), &mut s.1);
    seen_in(s.1.current_pattern(&scope(), Slot::Shell), part, id)
}

fn check(s: &mut Shown, id: u32, expected: &[(i64, Seen)]) {
    for (t, want) in expected {
        assert_eq!(at(s, *t, None, id), *want, "{t}ms");
    }
}

fn shell(animations: &str) -> String {
    format!("surface0\n{{\nelement0,overlay,body.png,0,0\n{animations}}}\n")
}

const IMPORT: &str = "animation1.pattern0,import,anim.png,100,8,0\n";

#[test]
fn always_import_follows_leading_wait_frame_waits_and_cycle() {
    let mut s = shown(
        &shell(&format!("animation1.interval,always\n{IMPORT}")),
        0,
        &[],
    );
    check(
        &mut s,
        1,
        &[
            (50, Seen::Rest),
            (150, pic(RED)),
            (250, pic(GREEN)),
            (350, pic(BLUE)),
            (450, pic(BLUE)),
            (550, pic(RED)),
        ],
    );
}

#[test]
fn always_import_shows_the_frame_for_the_elapsed_time_after_a_late_tick() {
    let mut s = shown(
        &shell(&format!("animation1.interval,always\n{IMPORT}")),
        0,
        &[],
    );
    assert_eq!(at(&mut s, 50, None, 1), Seen::Rest);
    assert_eq!(
        at(&mut s, 1050, None, 1),
        pic(GREEN),
        "経過 1050 は周の 250"
    );
    assert_eq!(at(&mut s, 2150, None, 1), pic(RED), "経過 2150 は周の 150");
}

#[test]
fn runonce_import_leaves_the_last_frame() {
    let mut s = shown(
        &shell(&format!("animation1.interval,runonce\n{IMPORT}")),
        0,
        &[],
    );
    check(
        &mut s,
        1,
        &[
            (50, Seen::Rest),
            (150, pic(RED)),
            (250, pic(GREEN)),
            (350, pic(BLUE)),
            (2000, pic(BLUE)),
        ],
    );
}

#[test]
fn random_import_plays_once_then_waits_for_the_next_draw() {
    let mut s = shown(
        &shell(&format!("animation1.interval,random,1\n{IMPORT}")),
        0,
        &[0],
    );
    check(
        &mut s,
        1,
        &[
            (500, Seen::Rest),
            (1050, Seen::Rest),
            (1150, pic(RED)),
            (1250, pic(GREEN)),
            (1350, pic(BLUE)),
            (1450, pic(BLUE)),
        ],
    );
    assert_eq!(s.2.lock().unwrap().calls, 1, "再生中は抽選しない");
    assert_eq!(
        at(&mut s, 2050, None, 1),
        pic(BLUE),
        "外れた抽選で繰り返さない"
    );
    assert_eq!(s.2.lock().unwrap().calls, 2, "次の境界で抽選する");
}

#[test]
fn minus_one_after_the_import_makes_the_picture_vanish() {
    let mut s = shown(
        &shell(&format!(
            "animation1.interval,random,1\n{IMPORT}animation1.pattern1,overlay,-1,100,0,0\n"
        )),
        0,
        &[0],
    );
    check(
        &mut s,
        1,
        &[
            (1050, Seen::Rest),
            (1150, pic(RED)),
            (1350, pic(BLUE)),
            (1450, pic(BLUE)),
            (1550, Seen::Rest),
        ],
    );
}

#[test]
fn single_picture_always_shows_after_its_leading_wait() {
    let mut s = shown(
        &shell("animation1.interval,always\nanimation1.pattern0,import,still.png,100,8,0\n"),
        0,
        &[],
    );
    check(
        &mut s,
        1,
        &[
            (50, Seen::Rest),
            (150, Seen::Pic(STILL, 8, 0)),
            (450, Seen::Pic(STILL, 8, 0)),
        ],
    );
}

#[test]
fn import_then_overlay_in_one_always_runs_in_pattern_order() {
    let mut s = shown(
        &shell(&format!(
            "animation1.interval,always\n{IMPORT}animation1.pattern1,overlay,104,100,0,0\n"
        )),
        0,
        &[],
    );
    check(
        &mut s,
        1,
        &[
            (250, pic(GREEN)),
            (450, pic(BLUE)),
            (550, Seen::Surface(104)),
        ],
    );
}

#[test]
fn second_import_starts_after_the_first() {
    let mut s = shown(
        &shell(&format!(
            "animation1.interval,always\n{IMPORT}animation1.pattern1,import,still.png,50,1,2\n"
        )),
        0,
        &[],
    );
    check(
        &mut s,
        1,
        &[
            (350, pic(BLUE)),
            (425, pic(BLUE)),
            (475, Seen::Pic(STILL, 1, 2)),
        ],
    );
}

#[test]
fn imports_in_different_animations_advance_separately() {
    let mut s = shown(
        &shell(&format!(
            "animation1.interval,always\n{IMPORT}\
             animation2.interval,always\nanimation2.pattern0,import,anim.png,300,8,0\n"
        )),
        0,
        &[],
    );
    assert_eq!(at(&mut s, 250, None, 1), pic(GREEN));
    assert_eq!(at(&mut s, 250, None, 2), Seen::Rest);
    assert_eq!(at(&mut s, 450, None, 1), pic(BLUE));
    assert_eq!(at(&mut s, 450, None, 2), pic(GREEN));
    assert_eq!(at(&mut s, 550, None, 1), pic(RED));
    assert_eq!(at(&mut s, 550, None, 2), pic(BLUE));
}

#[test]
fn film_child_and_import_of_the_same_image_show_different_frames() {
    let mut s = shown(
        &shell(&format!(
            "element1,overlay,film.png,0,0\nanimation1.interval,always\n{IMPORT}"
        )),
        0,
        &[],
    );
    s.0.on_tick(at_ms(150), &mut s.1);
    let p = s.1.current_pattern(&scope(), Slot::Shell);
    assert_eq!(film_picture(p, FILM), Some(31), "動く絵の子は 2 コマ目");
    assert_eq!(seen_in(p, None, 1), pic(RED), "animation の再生は 1 コマ目");
    s.0.on_tick(at_ms(250), &mut s.1);
    let p = s.1.current_pattern(&scope(), Slot::Shell);
    assert_eq!(film_picture(p, FILM), Some(32));
    assert_eq!(seen_in(p, None, 1), pic(GREEN));
}

#[test]
fn import_inside_a_part_surface_lands_in_the_part_cell_with_the_same_frame() {
    let animation = format!("animation1.interval,always\n{IMPORT}");
    let text = format!(
        "surface0\n{{\nelement0,overlay,body.png,0,0\n{animation}}}\n\
         surface4\n{{\nelement0,overlay,100,0,0\n}}\n\
         surface100\n{{\nelement0,overlay,part.png,0,0\n{animation}}}\n"
    );
    let mut s = shown(&text, 4, &[]);
    let part = Some(PartKey::Surface(100));
    for (t, want) in [
        (50, Seen::Rest),
        (150, pic(RED)),
        (250, pic(GREEN)),
        (450, pic(BLUE)),
    ] {
        assert_eq!(at(&mut s, t, part, 1), want, "{t}ms");
        let p = s.1.current_pattern(&scope(), Slot::Shell);
        assert_eq!(seen_in(p, None, 1), Seen::Rest, "一番上の欄は空");
    }
}
