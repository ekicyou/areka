//! 着せ替えが有効になった時刻の控えと、有効になり直した番号の後始末の檻。
//!
//! 着せ替えの合図はアクターと同じ順（`catch_up` → 着せ替えを当てる → `refresh`）で踏む。引き金の印を見る檻は、
//! 作り直しが印を付け直さないよう [`renew_dressed`] を直に呼び、残った印を次の開始の時刻で見分ける。

use areka_emo_compose::BindSet;
use dola::cue::test_support::carrier_cue;
use dola::time::testing::at_ms;

use super::bind_clock::renew_dressed;
use super::talk_tests::{NINE, Stage};
use super::test_support::{started, switch};
use super::tests::part_clock;
use super::*;
use crate::actor::{SerikoMsg, handle_message};
use crate::resolve::SurfaceTarget;
use crate::test_support::{capture_logs, count, part_playing, scope, text};

fn shell_key() -> (ActorKey, Slot) {
    (scope(), Slot::Shell)
}

/// 一番上の面 0 の行が `top`、部品 100 の行が `part` の舞台（面 0 は 100 を置く。既定の着せ替えは `binds`）。面 9 の
/// 組み合わせが、`top` と `part` に組み合わせが無くても表を「着せ替えが要る」にする。
fn stage(top: &str, part: &str, binds: &[u32]) -> Stage {
    bare_stage(
        &format!(
            "surface0\n{{\nelement0,overlay,100,0,0\n{top}}}\nsurface100\n{{\n{part}}}\n\
             surface1\n{{\n}}\n\
             surface9\n{{\nanimation5.interval,bind+always\nanimation5.pattern0,overlay,101,0\n\
             animation5.pattern1,overlay,102,500\n}}\nsurface101\n{{\n}}\nsurface102\n{{\n}}\n"
        ),
        binds,
    )
}

pub(super) fn bare_stage(shell: &str, binds: &[u32]) -> Stage {
    let mut st = Stage::shell(shell);
    st.states = ScopeStates::new(crate::DefaultBinds::uniform(BindSet::from_ids(
        binds.iter().copied(),
    )));
    st
}

/// 着せ替え `id` の組み合わせ `interval`（101 → 500ms で 102 を保つ）の行。
pub(super) fn anim(id: u32, interval: &str) -> String {
    format!(
        "animation{id}.interval,{interval}\nanimation{id}.pattern0,overlay,101,0\n\
         animation{id}.pattern1,overlay,102,500\n"
    )
}

/// 着せ替えの合図 1 つ（変わったときだけ作り直す）。出す指令を返す。
pub(super) fn bind(
    st: &mut Stage,
    who: &ActorKey,
    id: u32,
    on: bool,
    at: i64,
) -> Option<DisplayCommand> {
    let caught = st.rt.catch_up(who, Slot::Shell, at_ms(at), &mut st.states);
    match st.states.apply_bind(who, id, on) {
        crate::state::BindApplyOutcome::Changed(cmd) => {
            Some((st.rt.refresh(who, Slot::Shell, at_ms(at), &mut st.states)).unwrap_or(cmd))
        }
        _ => caught,
    }
}

/// 台本の着せ替えの命令 1 つ（(目, 閉) → 5）をアクターの入り口へ渡し、出た指令の数を返す。
fn command(st: &mut Stage, part_on: &str, at: i64) -> usize {
    let resolver = crate::BindResolver::from_groups(&crate::bind::tests::groups_of(
        "charset,UTF-8\r\nsakura.bindgroup5.name,目,閉\r\n",
    ));
    let cue = carrier_cue("0", "bind", &["目", "閉", part_on]);
    let mut out = crate::output::MockSurfaceOutput::new();
    let records = out.records();
    let _ = handle_message(
        &crate::SurfaceResolver::new(Default::default()),
        &resolver,
        &mut st.states,
        &mut st.rt,
        &mut out,
        SerikoMsg::Cue(TalkCue::scheduled(
            at_ms(at),
            cue.at,
            cue.actor,
            cue.command,
            cue.duration,
        )),
    );
    records.lock().unwrap().len()
}

/// 控えを（番号, 時刻, 文字の数）の列で読む。
fn noted(st: &Stage, who: &ActorKey) -> Vec<(u32, TimePoint, u64)> {
    st.rt.binds_on.get(who).map_or(Vec::new(), |on| {
        on.iter().map(|(&id, b)| (id, b.at, b.counted)).collect()
    })
}

/// 作り直さずに、今の着せ替えを `at` で控えて後始末だけをする。
fn renew(st: &mut Stage, at: i64) {
    let LoopRuntime {
        config,
        armed,
        stopped_always,
        parts,
        binds_on,
        ..
    } = &mut st.rt;
    renew_dressed(
        binds_on,
        armed,
        stopped_always,
        parts,
        &shell_key(),
        &config.shell_table,
        &st.states,
        at_ms(at),
    );
}

// ── 控えの時刻 ──────────────────────────────────────────────────────────

/// 既定の着せ替えには、部品の動かない表でも最初の評価の時刻が付き、後の刻みと作り直しで変わらない。
#[test]
fn default_binds_are_noted_at_the_first_evaluation() {
    let mut st = stage(&anim(5, "bind+always"), "", &[5, 7]);
    st.show(0, 120);
    let first = [(5, at_ms(120), 0), (7, at_ms(120), 0)];
    assert_eq!(noted(&st, &scope()), first);
    st.tick(200);
    st.rt
        .catch_up(&scope(), Slot::Shell, at_ms(300), &mut st.states);
    assert_eq!(noted(&st, &scope()), first);
}

/// 外すと消え、入れ直すと入れ直した合図の時刻が付く。二重の有効化と、1 つの命令の途中で外れてまた入った番号は
/// 書き換えない。ほかの番号は動かない。
#[test]
fn only_a_number_dressed_again_gets_a_new_time() {
    let mut st = stage(&anim(5, "bind+always"), "", &[7]);
    let (me, seven) = (scope(), (7, at_ms(0), 0));
    st.show(0, 0);
    bind(&mut st, &me, 5, true, 1000);
    assert_eq!(noted(&st, &me), [(5, at_ms(1000), 0), seven]);

    bind(&mut st, &me, 5, true, 1500);
    assert_eq!(
        noted(&st, &me),
        [(5, at_ms(1000), 0), seven],
        "二重の有効化"
    );

    st.rt
        .catch_up(&me, Slot::Shell, at_ms(1700), &mut st.states);
    st.states.apply_bind(&me, 5, false);
    st.states.apply_bind(&me, 5, true);
    st.rt.refresh(&me, Slot::Shell, at_ms(1700), &mut st.states);
    assert_eq!(
        noted(&st, &me),
        [(5, at_ms(1000), 0), seven],
        "1 つの命令の途中で外れてまた入った"
    );

    bind(&mut st, &me, 5, false, 2000);
    assert_eq!(noted(&st, &me), [seven]);
    bind(&mut st, &me, 5, true, 3000);
    assert_eq!(noted(&st, &me), [(5, at_ms(3000), 0), seven]);
}

/// 控えと後始末は合図のスコープだけに効く。
#[test]
fn another_scope_keeps_its_times_and_marks() {
    let mut st = stage(&anim(5, "bind+always"), "", &[5]);
    let (me, other) = (scope(), ActorKey::from("1"));
    st.show(0, 0);
    st.states.apply(&other, SurfaceTarget::Show(0));
    st.rt
        .refresh(&other, Slot::Shell, at_ms(50), &mut st.states);
    for who in [&me, &other] {
        st.rt.stopped_always.insert((who.clone(), Slot::Shell, 5));
    }

    bind(&mut st, &me, 5, false, 1000);
    bind(&mut st, &me, 5, true, 2000);
    assert_eq!(noted(&st, &me), [(5, at_ms(2000), 0)]);
    assert_eq!(noted(&st, &other), [(5, at_ms(50), 0)]);
    assert_eq!(
        st.rt.stopped_always.iter().collect::<Vec<_>>(),
        [&(other, Slot::Shell, 5)]
    );
}

/// 控えの文字の数は、その面が数え終えた数: 見え始めは 0、途中の合図はその時刻までに現れた数、刻みより遅れて
/// 届いた合図は刻みが数え終えた数。
#[test]
fn noted_glyphs_are_those_the_face_has_counted() {
    let mut st = stage(&anim(5, "bind+talk,3"), "", &[7]);
    let me = scope();
    st.show(1, 0);
    st.hear(0, text(dola::TimeSpan::ZERO, "0", NINE));
    st.tick(1000);
    st.show(0, 1000);
    assert_eq!(
        noted(&st, &me),
        [(7, at_ms(0), 0)],
        "組み合わせの無い面でも控えは面が見えた時から"
    );
    // 1 字 50 ms で 2000 から 9 字: 2000・2050・…・2400。
    st.hear(2000, text(dola::TimeSpan::ZERO, "0", NINE));
    bind(&mut st, &me, 5, true, 2110);
    let revealed = revealed_at(&st.rt.feeds, &me, at_ms(2110)) - 9;
    assert!((1..9).contains(&revealed), "途中の合図: {revealed}");
    assert_eq!(noted(&st, &me)[0], (5, at_ms(2110), revealed));

    bind(&mut st, &me, 5, false, 2120);
    st.tick(3000);
    bind(&mut st, &me, 5, true, 2130);
    assert_eq!(
        noted(&st, &me)[0],
        (5, at_ms(2130), 9),
        "刻みが数え終えた文字は有効になる前に入る"
    );

    // 面に入り直すと数えは 0 から。前から有効な番号の控えは前の面のまま。
    st.show(1, 4000);
    bind(&mut st, &me, 5, false, 4100);
    bind(&mut st, &me, 5, true, 4200);
    assert_eq!(noted(&st, &me)[0], (5, at_ms(4200), 0));
}

/// 隠れている面への命令も、何も出さずに合図の時刻で控える。前と同じ集合へ戻っても時刻は入れ直した時のもの。
#[test]
fn commands_on_a_hidden_face_are_noted_at_their_fire_times() {
    let mut st = stage(&anim(5, "bind+always"), "", &[5, 7]);
    let (me, seven) = (scope(), (7, at_ms(0), 0));
    st.show(0, 0);
    switch(&mut st.rt, &mut st.states, SurfaceTarget::Hide, at_ms(500));

    assert_eq!(command(&mut st, "0", 1000), 0);
    assert_eq!(noted(&st, &me), [seven]);
    assert_eq!(command(&mut st, "1", 2000), 0);
    assert_eq!(noted(&st, &me), [(5, at_ms(2000), 0), seven]);

    st.show(0, 3000);
    assert_eq!(noted(&st, &me), [(5, at_ms(2000), 0), seven]);
}

/// 刻みより遅れて処理した命令の控えも、処理した時でなく合図の時刻。
#[test]
fn a_late_command_is_noted_at_its_fire_time() {
    let mut st = stage(&anim(5, "bind+always"), "", &[]);
    st.show(0, 0);
    st.tick(3000);
    assert_eq!(command(&mut st, "1", 2130), 1);
    assert_eq!(noted(&st, &scope()), [(5, at_ms(2130), 0)]);
}

/// 組み合わせの無い表（`bind+random` と単独の `always`）では、作り直しは控えに触らない。
#[test]
fn shells_without_combinations_are_not_noted_by_refresh() {
    let shell = format!(
        "surface0\n{{\n{}{}}}\nsurface101\n{{\n}}\nsurface102\n{{\n}}\n",
        anim(5, "bind+random,2"),
        anim(6, "always")
    );
    let mut st = bare_stage(&shell, &[5, 7]);
    st.show(0, 0);
    st.tick(100);
    bind(&mut st, &scope(), 5, false, 1000);
    bind(&mut st, &scope(), 5, true, 2000);
    assert!(st.rt.binds_on.is_empty());
}

// ── 後始末 ──────────────────────────────────────────────────────────────

/// `stop` で止めた `bind+always` は、入れ直した合図の時刻から繰り返す。ほかの番号の入れ直しと、着せ替えの要らない
/// 同じ番号の `always` では止まったまま。
#[test]
fn a_stopped_always_restarts_only_when_its_own_bind_is_dressed_again() {
    for (interval, redressed, expected) in [
        ("bind+always", 5, Some(at_ms(2000))),
        ("bind+always", 7, None),
        ("always", 5, None),
    ] {
        let mut st = stage(&anim(5, interval), "", &[5, 7]);
        let me = scope();
        st.show(0, 0);
        assert_eq!(started(&st.rt, Slot::Shell, 5), Some(at_ms(0)));
        st.rt.playback.clear();
        st.rt.stopped_always.insert((me.clone(), Slot::Shell, 5));

        bind(&mut st, &me, redressed, false, 1000);
        assert_eq!(started(&st.rt, Slot::Shell, 5), None);
        bind(&mut st, &me, redressed, true, 2000);
        assert_eq!(
            started(&st.rt, Slot::Shell, 5),
            expected,
            "{interval} {redressed}"
        );
    }
}

/// 一番上の 1 回の印と周期の周は、着せ替えが要る animation の番号が入れ直されたときだけ捨てる。どの検体も印を 1 つ
/// だけ持ち、残っていれば次の開始が無い。
#[test]
fn top_marks_are_forgotten_only_for_the_redressed_bound_animation() {
    for (interval, redressed, now, expected) in [
        ("bind+runonce", 5, 3900, vec![at_ms(3400)]),
        ("bind+runonce", 7, 3900, vec![]),
        ("runonce", 5, 3900, vec![]),
        ("bind+periodic,1", 5, 4500, vec![at_ms(4400)]),
        ("bind+periodic,1", 7, 3900, vec![]),
        ("periodic,1", 5, 3900, vec![]),
    ] {
        let mut st = stage(&anim(5, interval), "", &[5, 7]);
        st.show(0, 0);
        let a = st.rt.config.shell_table.animations(0)[0].clone();
        let starts = |st: &Stage, now| {
            st.rt.armed[&shell_key()].next_starts(
                &a,
                at_ms(now),
                None,
                st.rt.binds_on.get(&scope()),
            )
        };
        let LoopRuntime {
            armed, binds_on, ..
        } = &mut st.rt;
        armed.get_mut(&shell_key()).expect("構えている").commit(
            &a,
            at_ms(3000),
            false,
            binds_on.get(&scope()),
        );
        assert_eq!(starts(&st, 3050), [], "{interval}: 印が付いている");

        st.states.apply_bind(&scope(), redressed, false);
        renew(&mut st, 3100);
        st.states.apply_bind(&scope(), redressed, true);
        renew(&mut st, 3400);
        assert_eq!(starts(&st, now), expected, "{interval} {redressed}");
    }
}

/// 刻みの間に外して入れ直した部品の `bind+always` は、残っていた時計を捨てて入れ直した時刻から始まる。捨てた記録は
/// 着せ替えから外れて止めたのと同じ 1 行。二重の有効化では巻き戻らない。
#[test]
fn a_part_clock_left_between_ticks_restarts_at_the_redress() {
    let mut st = stage("", &anim(5, "bind+always"), &[5]);
    let me = scope();
    st.show(0, 0);
    st.tick(1000);
    assert_eq!(
        part_clock(&st.rt, Slot::Shell, 100, 5),
        part_playing(at_ms(0))
    );
    bind(&mut st, &me, 5, true, 1100);
    assert_eq!(
        part_clock(&st.rt, Slot::Shell, 100, 5),
        part_playing(at_ms(0))
    );

    let logs = capture_logs(|| {
        bind(&mut st, &me, 5, false, 1200);
        bind(&mut st, &me, 5, true, 1300);
    });
    assert_eq!(
        part_clock(&st.rt, Slot::Shell, 100, 5),
        part_playing(at_ms(1300))
    );
    assert_eq!(
        count(&logs, "bind から外れた ID の再生を停止"),
        1,
        "{logs:#?}"
    );
}

/// 表の差し替えは控えを捨て、次の面の評価が新しい時刻を付ける。スコープを外すとそのスコープの控えだけが消える。
#[test]
fn replacing_the_shell_and_dropping_a_scope_drop_the_times() {
    let mut st = stage(&anim(5, "bind+always"), "", &[5]);
    let (me, other) = (scope(), ActorKey::from("1"));
    st.show(0, 0);
    st.states.apply(&other, SurfaceTarget::Show(0));
    st.rt
        .refresh(&other, Slot::Shell, at_ms(50), &mut st.states);
    st.rt
        .retain_scopes(&std::iter::once(me.clone()).collect(), &st.states);
    assert_eq!(noted(&st, &other), []);
    assert_eq!(noted(&st, &me), [(5, at_ms(0), 0)]);

    st.rt.stop_slot_kind(Slot::Shell, &st.states);
    st.rt
        .refresh_replaced(&me, Slot::Shell, at_ms(700), &mut st.states);
    assert_eq!(noted(&st, &me), [(5, at_ms(700), 0)]);
}
