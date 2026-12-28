//! 登場で着せ替えをしまい、戻す決まりの決定論テスト（合図を通さない）。

use dola::TimePoint;

use super::*;
use crate::bind::tests::groups_of;
use crate::bind::{BindResolver, apply_bind_directive, parse_bind_directive};
use crate::test_support::{capture_logs, one_frame_pattern};

const SHELL: &str = "charset,UTF-8\r\n\
sakura.bindgroup10.name,目,ノーマル\r\n\
sakura.bindgroup10.default,1\r\n\
sakura.bindgroup11.name,目,ジト\r\n\
sakura.bindoption0.group,目,mustselect\r\n\
sakura.bindgroup20.name,帽子,麦わら\r\n\
sakura.bindgroup21.name,帽子,ベレー\r\n\
sakura.bindgroup30.name,飾り,リボン\r\n\
sakura.bindgroup31.name,飾り,花\r\n\
sakura.bindoption1.group,飾り,multiple\r\n\
sakura.bindgroup40.name,ボタン,閉じる\r\n\
sakura.bindgroup40.hover,閉じる\r\n\
kero.bindgroup10.name,目,ノーマル\r\n\
kero.bindgroup11.name,目,ジト\r\n\
kero.bindgroup11.default,1\r\n\
kero.bindgroup20.name,帽子,麦わら\r\n";

const NORMAL: u32 = 10;
const JITO: u32 = 11;
const STRAW: u32 = 20;
const BERET: u32 = 21;
const RIBBON: u32 = 30;
const FLOWER: u32 = 31;
const CLOSE: u32 = 40;

fn s0() -> ActorKey {
    ActorKey::from("0")
}

fn s1() -> ActorKey {
    ActorKey::from("1")
}

/// 面 10 をスコープ 0 と 1 に出した状態。既定は 0 が目のノーマル、1 が目のジト。
fn setup() -> ScopeStates {
    let mut states = ScopeStates::new(DefaultBinds::from_groups(&groups_of(SHELL)));
    states.apply(&s0(), SurfaceTarget::Show(10));
    states.apply(&s1(), SurfaceTarget::Show(10));
    states
}

/// 台本の `\![bind,…]` の引数を当てる。
fn wear(states: &mut ScopeStates, scope: &ActorKey, tokens: &[&str]) {
    let resolver = BindResolver::from_groups(&groups_of(SHELL));
    apply_bind_directive(states, &resolver, scope, &parse_bind_directive(tokens));
}

/// 登場させ、返った中身が在れば着せる。
fn enter(states: &mut ScopeStates, who: &str, scope: &ActorKey) -> Option<BindApplyOutcome> {
    let dress = states.enter(who, scope)?;
    Some(states.replace_dress(scope, dress))
}

fn worn(states: &ScopeStates, scope: &ActorKey) -> Vec<u32> {
    states.worn_binds(scope).ids().to_vec()
}

fn note(part: &str) -> DressNote {
    DressNote {
        category: "帽子".into(),
        part: part.into(),
        on: true,
    }
}

#[test]
fn taking_turns_swaps_the_whole_dress_and_leaves_no_part_of_the_other() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    wear(&mut states, &s0(), &["目", "ジト", "1"]);
    wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);
    wear(&mut states, &s0(), &["飾り", "リボン", "1"]);
    wear(&mut states, &s0(), &["飾り", "花", "1"]);
    assert_eq!(worn(&states, &s0()), [JITO, STRAW, RIBBON, FLOWER]);

    enter(&mut states, "うにゅう", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL]);
    wear(&mut states, &s0(), &["帽子", "ベレー", "1"]);
    wear(&mut states, &s0(), &["飾り", "花", "1"]);

    enter(&mut states, "さくら", &s0());
    assert_eq!(worn(&states, &s0()), [JITO, STRAW, RIBBON, FLOWER]);
    enter(&mut states, "うにゅう", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL, BERET, FLOWER]);
}

#[test]
fn first_arrival_keeps_an_unlabelled_dress_and_resets_any_other() {
    let mut states = setup();
    wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);
    assert_eq!(enter(&mut states, "さくら", &s0()), None);
    assert_eq!(worn(&states, &s0()), [NORMAL, STRAW], "名札の無い場所");

    enter(&mut states, "うにゅう", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL], "居る場所");

    wear(&mut states, &s0(), &["帽子", "ベレー", "1"]);
    enter(&mut states, "うにゅう", &s1());
    wear(&mut states, &s0(), &["飾り", "花", "1"]);
    enter(&mut states, "まゆら", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL], "空いた場所");
}

#[test]
fn stowed_dress_returns_even_in_an_unlabelled_place() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);
    enter(&mut states, "うにゅう", &s0());

    enter(&mut states, "さくら", &s1());

    assert_eq!(worn(&states, &s1()), [NORMAL, STRAW]);
}

#[test]
fn arriving_where_already_seated_changes_and_records_nothing() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);

    let logs = capture_logs(|| assert_eq!(states.enter("さくら", &s0()), None));

    assert_eq!(logs, [""; 0]);
    assert_eq!(worn(&states, &s0()), [NORMAL, STRAW]);
    enter(&mut states, "うにゅう", &s0());
    enter(&mut states, "さくら", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL, STRAW], "名札も残っている");
}

#[test]
fn dress_changed_outside_the_script_is_stowed_too() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    states.apply_bind(&s0(), RIBBON, true);
    enter(&mut states, "うにゅう", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL]);

    enter(&mut states, "さくら", &s0());

    assert_eq!(worn(&states, &s0()), [NORMAL, RIBBON]);
}

#[test]
fn name_notes_are_stowed_and_the_published_copy_follows() {
    let mut states = setup();
    let copy = states.worn_copy();
    enter(&mut states, "さくら", &s0());
    // 組は替わらず、名前の控えだけが在る（今の面に無い名前の操作）。
    let same = states.worn_binds(&s0()).clone();
    states.redress(&s0(), same, vec![note("王冠")]);

    let left = enter(&mut states, "うにゅう", &s0());
    assert_eq!(left, Some(BindApplyOutcome::Unchanged));
    assert_eq!(states.dress_notes(&s0()), []);
    assert_eq!(copy.notes(&s0()), []);

    let back = enter(&mut states, "さくら", &s0());
    assert_eq!(back, Some(BindApplyOutcome::Unchanged));
    assert_eq!(states.dress_notes(&s0()), [note("王冠")]);
    assert_eq!(copy.notes(&s0()), [note("王冠")]);
}

#[test]
fn part_shown_only_while_hovered_is_not_stowed() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    states.set_hover(&s0(), Some("閉じる"), TimePoint::ZERO);
    assert!(states.current_binds(&s0()).contains(CLOSE));
    wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);

    enter(&mut states, "うにゅう", &s0());
    assert_eq!(
        states.current_binds(&s0()).ids(),
        [NORMAL, CLOSE],
        "乗ったままなら、次の人の上にも出る"
    );
    states.set_hover(&s0(), None, TimePoint::ZERO);
    enter(&mut states, "さくら", &s0());

    assert_eq!(states.current_binds(&s0()).ids(), [NORMAL, STRAW]);
}

#[test]
fn moving_carries_the_untouched_dress_and_vacates_the_old_place() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    enter(&mut states, "うにゅう", &s1());
    wear(&mut states, &s1(), &["帽子", "麦わら", "1"]);

    enter(&mut states, "さくら", &s1());

    assert_eq!(worn(&states, &s1()), [NORMAL], "移った先の既定に化けない");
    assert_eq!(worn(&states, &s0()), [NORMAL], "元の場所の姿は残る");
    assert_eq!(states.surface_of(&s0(), Slot::Shell), Some(10));

    wear(&mut states, &s0(), &["帽子", "ベレー", "1"]);
    enter(&mut states, "うにゅう", &s0());
    assert_eq!(
        worn(&states, &s0()),
        [JITO, STRAW],
        "移った先に居た人はしまわれた"
    );
    enter(&mut states, "まゆら", &s1());
    enter(&mut states, "さくら", &s1());
    assert_eq!(
        worn(&states, &s1()),
        [NORMAL],
        "空いた場所で替えた帽子は、移った人の物にならない"
    );
}

#[test]
fn names_differing_by_case_or_width_are_different_people() {
    for (who, near) in [("Sakura", "sakura"), ("Sakura", "Ｓakura"), ("ア", "ｱ")] {
        let mut states = setup();
        enter(&mut states, who, &s0());
        wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);

        enter(&mut states, near, &s0());
        assert_eq!(worn(&states, &s0()), [NORMAL], "{near}");
        enter(&mut states, who, &s0());
        assert_eq!(worn(&states, &s0()), [NORMAL, STRAW], "{who}");
    }
}

#[test]
fn replacing_the_dress_reissues_only_a_shown_surface() {
    let dress = || ScopeDress {
        worn: Some(BindSet::from_ids([STRAW])),
        notes: Vec::new(),
    };
    let mut states = setup();
    let mut held = one_frame_pattern(NORMAL, 7);
    held.set(STRAW, crate::test_support::overlay_frame(8));
    states.commit_pattern(&s0(), Slot::Shell, held);

    assert_eq!(
        states.replace_dress(&s0(), dress()),
        BindApplyOutcome::Changed(DisplayCommand::Show {
            scope: s0(),
            surface_id: 10,
            binds: BindSet::from_ids([STRAW]),
            pattern: one_frame_pattern(STRAW, 8),
        }),
        "面はそのままで、外れた組のコマだけが消える"
    );
    assert_eq!(states.worn_copy().get(&s0()), dress().worn);
    assert_eq!(
        states.replace_dress(&s0(), dress()),
        BindApplyOutcome::Unchanged
    );

    states.apply(&s1(), SurfaceTarget::Hide);
    for scope in [s1(), ActorKey::from("2")] {
        assert_eq!(
            states.replace_dress(&scope, dress()),
            BindApplyOutcome::StateOnly
        );
        assert_eq!(states.surface_of(&scope, Slot::Shell), None);
        assert_eq!(worn(&states, &scope), [STRAW]);
    }
}

#[test]
fn every_move_of_a_name_is_recorded_with_what_became_of_the_dress() {
    let mut states = setup();
    let logs = capture_logs(|| {
        states.enter("さくら", &s0());
        states.enter("うにゅう", &s1());
        states.enter("さくら", &s1());
        states.enter("うにゅう", &s0());
        states.enter("ま\nゆら", &s0());
    });

    let expected = [
        ("さくら", "0", "as_is"),
        ("うにゅう", "1", "as_is"),
        ("さくら", "0", "stowed"),
        ("うにゅう", "1", "stowed"),
        ("さくら", "1", "restored"),
        ("うにゅう", "0", "restored"),
        ("うにゅう", "0", "stowed"),
        ("ま\nゆら", "0", "initial"),
    ];
    assert_eq!(logs.len(), expected.len(), "{logs:#?}");
    for (line, (who, scope, dress)) in logs.iter().zip(expected) {
        let fields =
            format!(r#"name="actor" verb="enter" who={who:?} scope={scope} dress="{dress}""#);
        assert!(line.starts_with("level=INFO "), "{line}");
        assert!(line.ends_with(&fields), "{fields} でない: {line}");
    }
}

#[test]
fn leaving_stows_one_dress_and_keeps_the_picture() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    enter(&mut states, "うにゅう", &s1());
    wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);
    let same = states.worn_binds(&s0()).clone();
    states.redress(&s0(), same, vec![note("王冠")]);

    let logs = capture_logs(|| states.leave("さくら"));

    assert_stowed_records(&logs, "leave", &[("さくら", "0")]);
    assert_eq!(states.surface_of(&s0(), Slot::Shell), Some(10));
    assert_eq!(states.current_binds(&s0()).ids(), [NORMAL, STRAW]);
    assert_eq!(states.dress_notes(&s0()), [note("王冠")]);

    enter(&mut states, "まゆら", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL], "前の人の服は残らない");
    enter(&mut states, "さくら", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL, STRAW]);
    let logs = capture_logs(|| assert_eq!(states.enter("うにゅう", &s1()), None));
    assert_eq!(logs, [""; 0], "ほかの人は居るまま");
}

#[test]
fn leaving_while_absent_changes_and_records_nothing() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);
    states.leave("さくら");
    wear(&mut states, &s0(), &["帽子", "ベレー", "1"]);
    enter(&mut states, "うにゅう", &s1());

    let logs = capture_logs(|| {
        states.leave("さくら");
        states.leave("まゆら");
    });

    assert_eq!(logs, [""; 0]);
    let logs = capture_logs(|| assert_eq!(states.enter("うにゅう", &s1()), None));
    assert_eq!(logs, [""; 0], "居る人の名札は残る");
    enter(&mut states, "さくら", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL, STRAW], "しまった物は残る");
}

#[test]
fn everyone_leaving_keeps_stowed_dresses_and_unlabelled_places() {
    let s2 = ActorKey::from("2");
    let mut states = setup();
    enter(&mut states, "まゆら", &s0());
    wear(&mut states, &s0(), &["飾り", "リボン", "1"]);
    enter(&mut states, "さくら", &s0());
    wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);
    enter(&mut states, "うにゅう", &s1());
    wear(&mut states, &s1(), &["帽子", "麦わら", "1"]);
    states.apply_bind(&s2, FLOWER, true);

    let logs = capture_logs(|| states.leave_all());

    assert_stowed_records(&logs, "leave", &[("さくら", "0"), ("うにゅう", "1")]);
    assert_eq!(worn(&states, &s0()), [NORMAL, STRAW]);
    assert_eq!(worn(&states, &s1()), [JITO, STRAW]);
    assert_eq!(capture_logs(|| states.leave_all()), [""; 0]);

    assert_eq!(enter(&mut states, "ななし", &s2), None, "名札の無い場所");
    assert_eq!(worn(&states, &s2), [FLOWER]);
    enter(&mut states, "はじめ", &s1());
    assert_eq!(worn(&states, &s1()), [JITO], "空いた場所");
    enter(&mut states, "まゆら", &s1());
    assert_eq!(worn(&states, &s1()), [NORMAL, RIBBON]);
    enter(&mut states, "うにゅう", &s0());
    assert_eq!(worn(&states, &s0()), [JITO, STRAW]);
    enter(&mut states, "さくら", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL, STRAW]);
}

#[test]
fn dress_changed_in_a_vacated_place_belongs_to_no_one() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    states.leave("さくら");

    states.apply(&s0(), SurfaceTarget::Show(11));
    wear(&mut states, &s0(), &["帽子", "ベレー", "1"]);
    assert_eq!(states.surface_of(&s0(), Slot::Shell), Some(11));
    assert_eq!(worn(&states, &s0()), [NORMAL, BERET]);

    let logs = capture_logs(|| {
        enter(&mut states, "うにゅう", &s0());
    });
    assert_eq!(logs.len(), 1, "しまった記録は無い: {logs:#?}");
    assert_eq!(worn(&states, &s0()), [NORMAL]);
    assert_eq!(states.dress_notes(&s0()), []);
    enter(&mut states, "さくら", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL]);
}

#[test]
fn losing_a_scope_stows_its_occupant_and_keeps_the_place_vacated() {
    let mut states = setup();
    enter(&mut states, "さくら", &s0());
    wear(&mut states, &s0(), &["帽子", "ベレー", "1"]);
    enter(&mut states, "うにゅう", &s1());
    wear(&mut states, &s1(), &["帽子", "麦わら", "1"]);
    let same = states.worn_binds(&s1()).clone();
    states.redress(&s1(), same, vec![note("王冠")]);
    let keep = BTreeSet::from([s0()]);

    let logs = capture_logs(|| {
        states.retain_scopes(&keep);
        states.rebase_balloon();
    });

    assert_stowed_records(&logs, "scope_lost", &[("うにゅう", "1")]);
    assert_eq!(worn(&states, &s0()), [NORMAL, BERET]);
    assert_seated(&mut states, "さくら", &s0());
    let again = capture_logs(|| {
        states.retain_scopes(&keep);
    });
    assert_eq!(again, [""; 0], "空いた場所が消えても記録しない");

    wear(&mut states, &s1(), &["帽子", "麦わら", "1"]);
    enter(&mut states, "まゆら", &s1());
    assert_eq!(worn(&states, &s1()), [JITO], "空いた場所の印が残る");
    enter(&mut states, "うにゅう", &s0());
    assert_eq!(worn(&states, &s0()), [JITO, STRAW]);
    assert_eq!(states.dress_notes(&s0()), [note("王冠")]);
}

#[test]
fn replacing_the_shell_discards_every_stowed_dress_and_keeps_remaining_names() {
    let mut states = setup();
    for who in ["まゆら", "さくら"] {
        enter(&mut states, who, &s0());
        wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);
    }
    enter(&mut states, "うにゅう", &s1());
    wear(&mut states, &s1(), &["帽子", "麦わら", "1"]);
    let shell = SHELL.replace(
        "bindgroup21.name",
        "bindgroup21.default,1\r\nsakura.bindgroup21.name",
    );

    let logs = capture_logs(|| {
        states.retain_scopes(&BTreeSet::from([s0()]));
        states.rebase_shell(DefaultBinds::from_groups(&groups_of(&shell)));
    });

    assert_stowed_records(&logs[..1], "scope_lost", &[("うにゅう", "1")]);
    assert_discard_record(&logs[1..], 2);
    assert_eq!(worn(&states, &s0()), [NORMAL, BERET], "新しいシェルの既定");
    assert_seated(&mut states, "さくら", &s0());

    wear(&mut states, &s1(), &["帽子", "麦わら", "1"]);
    enter(&mut states, "うにゅう", &s1());
    assert_eq!(worn(&states, &s1()), [JITO], "外れた人も初登場になる");
    enter(&mut states, "まゆら", &s1());
    assert_eq!(worn(&states, &s1()), [JITO], "前からしまってあった人も");
}

#[test]
fn discarding_stowed_dresses_touches_neither_names_nor_worn_dresses() {
    let mut states = setup();
    for who in ["まゆら", "さくら"] {
        enter(&mut states, who, &s0());
        wear(&mut states, &s0(), &["帽子", "麦わら", "1"]);
    }
    enter(&mut states, "うにゅう", &s1());
    states.leave("うにゅう");
    wear(&mut states, &s1(), &["帽子", "麦わら", "1"]);

    let logs = capture_logs(|| states.discard_stowed());

    assert_discard_record(&logs, 2);
    assert_eq!(capture_logs(|| states.discard_stowed()), [""; 0]);
    assert_eq!(worn(&states, &s0()), [NORMAL, STRAW]);
    assert_eq!(worn(&states, &s1()), [JITO, STRAW]);
    assert_seated(&mut states, "さくら", &s0());
    enter(&mut states, "うにゅう", &s1());
    assert_eq!(worn(&states, &s1()), [JITO], "空いた場所の印が残る");
    enter(&mut states, "まゆら", &s0());
    assert_eq!(worn(&states, &s0()), [NORMAL], "初登場になる");
}

#[test]
fn replacing_definitions_without_any_name_records_nothing() {
    let mut states = setup();
    wear(&mut states, &s1(), &["帽子", "麦わら", "1"]);

    let logs = capture_logs(|| {
        states.retain_scopes(&BTreeSet::from([s0()]));
        states.rebase_shell(DefaultBinds::from_groups(&groups_of(SHELL)));
        states.discard_stowed();
    });

    assert_eq!(logs, [""; 0]);
    wear(&mut states, &s1(), &["帽子", "麦わら", "1"]);
    assert_eq!(
        enter(&mut states, "さくら", &s1()),
        None,
        "名札の無い場所のまま"
    );
}

fn assert_seated(states: &mut ScopeStates, who: &str, scope: &ActorKey) {
    let logs = capture_logs(|| assert_eq!(states.enter(who, scope), None));
    assert_eq!(logs, [""; 0], "{who} は {scope} に居るまま");
}

fn assert_discard_record(logs: &[String], count: usize) {
    let [line] = logs else {
        panic!("1 件でない: {logs:#?}");
    };
    let fields = format!(r#"name="actor" verb="discard" count={count} dress="discarded""#);
    assert!(line.starts_with("level=INFO "), "{line}");
    assert!(line.ends_with(&fields), "{fields} でない: {line}");
}

fn assert_stowed_records(logs: &[String], verb: &str, expected: &[(&str, &str)]) {
    assert_eq!(logs.len(), expected.len(), "{logs:#?}");
    for (line, (who, scope)) in logs.iter().zip(expected) {
        let fields =
            format!(r#"name="actor" verb={verb:?} who={who:?} scope={scope} dress="stowed""#);
        assert!(line.starts_with("level=INFO "), "{line}");
        assert!(line.ends_with(&fields), "{fields} でない: {line}");
    }
}
