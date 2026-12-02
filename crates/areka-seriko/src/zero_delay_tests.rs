//! 注入の時刻で、待ち 0 のコマを飛ばした進み（element定義の動く絵・取り込んだ絵）を固定する檻。
//!
//! 「赤 0・緑 100・青 100ms」の絵は、どの時刻にも赤が出ない。

use areka_emo_compose::{Cell, EmoWorld, FilmId, ImportFrame, ImportSheet, PatternState};
use dola::time::testing::at_ms;

use super::test_support::switch;
use super::tests::{cfg, counting_rng};
use super::*;
use crate::resolve::SurfaceTarget;
use crate::test_support::{empty_states, film_picture, film_sheet, film_world, scope};

const RED: u32 = 10;
const GREEN: u32 = 11;
const BLUE: u32 = 12;
const FILM: FilmId = FilmId(30);

fn table(text: &str) -> AnimationTable {
    let mut world: EmoWorld = film_world(text, &[("film.png", FILM)]);
    world.bind_imports_with(|path| {
        (path == "anim.png").then(|| {
            (
                ImportSheet {
                    path: path.to_string(),
                    frames: vec![RED, GREEN, BLUE],
                    delays_ms: vec![0, 100, 100],
                    original: (2, 2),
                },
                None,
            )
        })
    });
    let film = film_sheet(FILM, "film.png", &[0, 100, 100], None);
    AnimationTable::from_world_and_films(&world, [film].iter(), &[])
}

fn pattern_at(rt: &mut LoopRuntime, states: &mut ScopeStates, t: i64) -> PatternState {
    rt.on_tick(at_ms(t), states);
    states.current_pattern(&scope(), Slot::Shell).clone()
}

fn start(text: &str) -> (LoopRuntime, ScopeStates) {
    let (rng, _) = counting_rng(&[]);
    let mut rt = LoopRuntime::new(cfg(table(text), rng));
    let mut states = empty_states();
    rt.on_tick(at_ms(0), &mut states);
    switch(&mut rt, &mut states, SurfaceTarget::Show(0), at_ms(0)).expect("面の表示の指令");
    (rt, states)
}

/// element定義の動く絵の子は、経過 0・50 と 200・250 は欄が空（合成の経過 0 の答え＝緑）、100・150 と 300 は青の欄で、
/// 赤の欄はどの時刻にも書かない。
#[test]
fn film_child_never_shows_the_zero_delay_frame() {
    let (mut rt, mut states) =
        start("surface0\n{\nelement0,overlay,body.png,0,0\nelement1,overlay,film.png,0,0\n}\n");
    let blue = FILM.0 + 2;
    for (t, want) in [
        (0, None),
        (50, None),
        (100, Some(blue)),
        (150, Some(blue)),
        (200, None),
        (250, None),
        (300, Some(blue)),
    ] {
        let p = pattern_at(&mut rt, &mut states, t);
        assert_eq!(film_picture(&p, FILM), want, "{t}ms");
    }
}

/// 取り込んだ絵は冒頭の待ち 100 の明けた時刻から同じ規則で進む（緑 100・青 200・次の周の冒頭の待ちの間は
/// 前の周の最後の青・次の周は 400 から緑）。赤は出ない。
#[test]
fn import_follows_the_same_rule_from_the_end_of_the_leading_wait() {
    let (mut rt, mut states) = start(
        "surface0\n{\nelement0,overlay,body.png,0,0\nanimation1.interval,always\n\
         animation1.pattern0,import,anim.png,100,8,0\n}\n",
    );
    for (t, want) in [
        (50, None),
        (100, Some(GREEN)),
        (150, Some(GREEN)),
        (200, Some(BLUE)),
        (250, Some(BLUE)),
        (350, Some(BLUE)),
        (450, Some(GREEN)),
        (550, Some(BLUE)),
    ] {
        let p = pattern_at(&mut rt, &mut states, t);
        let got = match p.cell(None, 1) {
            Cell::Rest => None,
            Cell::Imported(ImportFrame { picture, .. }) => Some(picture),
            other => panic!("{t}ms 想定外の欄 {other:?}"),
        };
        assert_eq!(got, want, "{t}ms");
    }
}
