//! 選択肢の待ちの状態の移り方を、UI の受け取りの口から 1 本ずつ確かめる検査。
//!
//! 状態は外から読まず、「済んでいない選択肢の並び」と「押下が効くか」で見分ける。

use std::cell::RefCell;
use std::ops::ControlFlow;

use areka_sakura::contract::APPEND_TAG_CARRIER;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use dola::TimeSpan;
use dola::cue::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::{at_ms, ms};

use crate::actor::held::receive_msg;
use crate::actor::lookahead_tests::{ANCHOR, Delivery, NINE_WIDE, Rig, budoux_model};
use crate::actor::test_support::{
    balloon, capture_alive, choice, cue, cursor_model, geo_model, instant, level_count,
    pump_until_idle,
};
use crate::actor::{ResolvedBalloonText, TextLayerRuntime, TextSlotBinding};
use crate::sink::TextMsg;
use crate::state::{SpanKind, TextLayerConfig};

fn send(rt: &RefCell<TextLayerRuntime>, msg: TextMsg) {
    assert_eq!(receive_msg(rt, msg), Ok(ControlFlow::Continue(())));
}

/// 済んでいない選択肢の ID（場所の順・場所の中は届いた順）。
fn live(rt: &RefCell<TextLayerRuntime>) -> Vec<String> {
    rt.borrow()
        .state()
        .places()
        .flat_map(|(_, s)| {
            s.choices()
                .iter()
                .filter(|c| c.kind == SpanKind::Choice && !s.is_settled_choice(c))
                .map(|c| c.id.clone())
        })
        .collect()
}

fn append_talk() -> Vec<TalkCue> {
    vec![instant(
        "0",
        CueCommand::command_carrier(APPEND_TAG_CARRIER, Vec::new()),
    )]
}

/// スコープ 0 に選択肢 a、スコープ 1 に選択肢 b を出した文字の層。
struct Stage(RefCell<TextLayerRuntime>);

impl Stage {
    /// 選択待ちの前。
    fn closed() -> Self {
        let stage = Stage(RefCell::new(TextLayerRuntime::new(
            TextLayerConfig::default(),
        )));
        stage.arrive("0", "a").arrive("1", "b")
    }

    fn open() -> Self {
        Self::closed().began()
    }

    /// 待ちを引き継ぎ、前のトークも終わった。
    fn kept() -> Self {
        Self::open().kept_by_next().ended()
    }

    fn appending() -> Self {
        Self::kept().next(append_talk())
    }

    fn then(self, msg: TextMsg) -> Self {
        send(&self.0, msg);
        self
    }

    fn began(self) -> Self {
        self.then(TextMsg::ChoiceWaitBegan)
    }

    fn kept_by_next(self) -> Self {
        self.then(TextMsg::ChoiceWaitKept)
    }

    fn dropped(self) -> Self {
        self.then(TextMsg::ChoiceWaitDropped)
    }

    fn ended(self) -> Self {
        self.then(TextMsg::TalkEnded)
    }

    fn next(self, upcoming: Vec<TalkCue>) -> Self {
        self.then(TextMsg::Upcoming(upcoming))
    }

    /// 選択肢の合図が届く。
    fn arrive(self, actor: &str, id: &str) -> Self {
        self.0.borrow_mut().apply_cue(&choice(actor, id));
        self
    }

    fn press(self, actor: &str) -> Self {
        self.0.borrow_mut().settle_choices_at(&balloon(actor));
        self
    }

    #[track_caller]
    fn live(self, expected: &[&str]) -> Self {
        assert_eq!(live(&self.0), expected);
        self
    }

    /// 閉じている: 選べる選択肢が無く、次に届いた選択肢は済みにならず、押下も受けない。
    #[track_caller]
    fn assert_closed(self) {
        self.live(&[]).arrive("0", "z").press("0").live(&["z"]);
    }

    /// 選ばれた後: 選べる選択肢が無く、後から届いた選択肢は着いたときに済む。
    #[track_caller]
    fn assert_spent(self) -> Self {
        self.live(&[]).arrive("0", "late").live(&[])
    }
}

// ── 状態図の矢印 ──

#[test]
fn began_opens_the_press_of_the_pressed_place_only() {
    Stage::closed().press("0").live(&["a", "b"]);
    Stage::open().live(&["a", "b"]).press("0").live(&["b"]);
}

#[test]
fn talk_end_closes_an_open_wait() {
    Stage::open().ended().assert_closed();
}

#[test]
fn a_kept_wait_survives_the_talk_end_and_a_press_settles_every_place() {
    Stage::open()
        .kept_by_next()
        .live(&["a", "b"])
        .ended()
        .live(&["a", "b"])
        .press("0")
        .assert_spent();
}

#[test]
fn the_append_preview_keeps_the_wait_and_its_talk_end_closes_it() {
    Stage::appending().live(&["a", "b"]).ended().assert_closed();
}

#[test]
fn a_press_while_appending_settles_every_place() {
    Stage::appending().press("0").assert_spent();
}

#[test]
fn began_while_appending_returns_to_the_press_of_one_place() {
    Stage::appending()
        .began()
        .live(&["a", "b"])
        .press("0")
        .live(&["b"])
        .ended()
        .assert_closed();
}

#[test]
fn an_append_hands_the_wait_over_to_the_next_append() {
    Stage::appending()
        .arrive("0", "c")
        .kept_by_next()
        .ended()
        .live(&["a", "c", "b"])
        .next(append_talk())
        .live(&["a", "c", "b"])
        .press("1")
        .assert_spent();
}

#[test]
fn a_spent_wait_settles_late_choices_until_the_talk_end() {
    let ordinary = Stage::open()
        .press("0")
        .arrive("0", "late")
        .live(&["b"])
        .press("1");
    ordinary.assert_spent().ended().assert_closed();
    Stage::appending()
        .press("0")
        .assert_spent()
        .ended()
        .assert_closed();
}

#[test]
fn dropped_closes_a_kept_wait() {
    Stage::kept().dropped().assert_closed();
}

// ── 図に無い並び ──

/// 引き継ぎの答えを返さずに終わったトークの後には、引き継ぎの知らせなしで届く。
#[test]
fn dropped_without_a_wait_changes_nothing() {
    Stage::closed()
        .dropped()
        .live(&["a", "b"])
        .began()
        .press("0")
        .live(&["b"]);
    Stage::open().ended().dropped().assert_closed();
}

#[test]
fn kept_without_a_wait_does_not_outlive_the_talk_end() {
    Stage::closed().kept_by_next().ended().assert_closed();
}

/// 追記の台本が、最初の刻みの前に閉じた。合図を送っていないのでトークの終わりは届かない。
#[test]
fn dropped_closes_an_append_that_ended_before_its_first_tick() {
    Stage::appending().dropped().assert_closed();
    Stage::appending().press("0").dropped().assert_closed();
    Stage::kept().press("0").dropped().assert_closed();
}

/// 引き継ぐ相手が始まる前に、もう 1 度引き継ぐ。
#[test]
fn an_append_that_never_started_hands_the_wait_over_again() {
    Stage::kept()
        .kept_by_next()
        .live(&["a", "b"])
        .next(append_talk())
        .live(&["a", "b"])
        .press("0")
        .assert_spent();
}

/// 追記の台本が何も出さずに終わり、引き継ぎの答えも返さないまま、次の追記の台本が始まった。
#[test]
fn an_append_preview_right_after_another_keeps_the_wait() {
    Stage::appending()
        .next(append_talk())
        .live(&["a", "b"])
        .ended()
        .assert_closed();
}

/// 追記の台本の `\c` は前の台本の選択肢を消し、その後の選択肢だけが選べる。
#[test]
fn clear_in_the_append_script_removes_the_carried_choice() {
    let s = Stage::appending();
    s.0.borrow_mut().apply_cue(&instant("0", CueCommand::Clear));
    s.live(&["b"])
        .arrive("0", "c")
        .live(&["c", "b"])
        .press("0")
        .assert_spent();
}

#[test]
fn an_ordinary_talk_leaves_nothing_selectable() {
    for stage in [Stage::open(), Stage::kept(), Stage::appending()] {
        stage.next(vec![choice("0", "n")]).assert_closed();
    }
    Stage::kept()
        .press("0")
        .next(vec![choice("0", "n")])
        .assert_closed();
}

/// 待ちを引き継いでいない追記の台本は、自分の選択待ちに入るまで押下を受けない。
#[test]
fn an_append_without_a_carried_wait_starts_closed() {
    Stage::open().ended().next(append_talk()).assert_closed();
    Stage::open().next(append_talk()).assert_closed();
}

// ── 押下と置き換えの行き違い ──

/// 押した後に引き継ぎの知らせが着いた: 残りの場所もその場で済み、間のトークの終わりでは閉じず、
/// 次のトークの選択肢は着いたときに済み、次のトークの終わりで閉じる。
#[test]
fn a_press_that_crosses_the_handover_stays_spent_through_the_next_talk() {
    Stage::open()
        .press("0")
        .live(&["b"])
        .kept_by_next()
        .assert_spent()
        .ended()
        .assert_spent()
        .next(append_talk())
        .assert_spent()
        .ended()
        .assert_closed();
}

/// 引き継いだ後、次のトークが始まる前に押した（前のトークの終わりの前と後）。
#[test]
fn a_press_before_the_append_starts_stays_spent_through_it() {
    for stage in [
        Stage::open().kept_by_next().press("0").ended(),
        Stage::kept().press("0"),
    ] {
        stage
            .assert_spent()
            .next(append_talk())
            .assert_spent()
            .ended()
            .assert_closed();
    }
}

#[test]
fn a_wait_that_begins_after_the_press_does_not_reopen() {
    Stage::appending().press("0").began().assert_spent();
}

// ── 届いた順・隠れたスコープ・本番の経路 ──

/// 2 つの知らせは、前に届いた合図が当たるまで列で待ち、その後に届いた順で当たる。
#[test]
fn the_notices_wait_in_line_behind_undue_cues() {
    let s = Stage::open();
    let later = |id: &str, at: u32| TextMsg::Cue(cue("0", ms(at), choice("0", id).command));
    let s = s
        .then(later("c", 100))
        .kept_by_next()
        .ended()
        .then(later("d", 200))
        .dropped();
    let due = |at: u32| s.0.borrow_mut().advance(at_ms(0) + ms(at));
    due(100);
    assert_eq!(
        live(&s.0),
        ["a", "c", "b"],
        "引き継ぎが終わりより先に当たる"
    );
    due(200);
    assert_eq!(
        live(&s.0),
        [""; 0],
        "終わりの知らせは最後の合図の後に当たる"
    );
}

/// 隠れたスコープの選択肢も、同じ時に残り、同じ時に済む。
#[test]
fn choices_of_a_hidden_scope_follow_the_same_rules() {
    let hidden = || {
        let s = Stage::kept();
        s.0.borrow_mut().hide_boxes(&ActorKey::from("1"));
        let s = s.next(append_talk());
        s.0.borrow_mut().apply_cue(&append_talk()[0]);
        s.live(&["a", "b"])
    };
    hidden().press("0").assert_spent();
    hidden().ended().assert_closed();
}

/// 台本から流す: 前の台本の選択肢も追記の台本の選択肢も、追記の字が続いている間に選べる。
/// 選んだ後に現れる選択肢は選べない。
#[test]
fn choices_of_the_append_script_are_selectable_from_the_moment_they_appear() {
    let start = || {
        let mut rig = Rig::new();
        rig.attach("0", &budoux_model(), NINE_WIDE);
        let mut first = rig.play("\\0\\q[はい,a]", ANCHOR, Delivery::Staged);
        for t in first.times.clone() {
            first.tick(t);
            rig.runtime.borrow_mut().advance(first.at(t));
        }
        send(&rig.runtime, TextMsg::ChoiceWaitBegan);
        send(&rig.runtime, TextMsg::ChoiceWaitKept);
        drop(first);
        pump_until_idle();

        let mut next = rig.play(
            "\\C\\0\\_w[1000]\\q[いいえ,b]\\_w[1000]\\q[たぶん,c]",
            at_ms(150_000),
            Delivery::Staged,
        );
        next.tick(TimeSpan::ZERO);
        rig.runtime.borrow_mut().advance(next.at(TimeSpan::ZERO));
        assert_eq!(live(&rig.runtime), ["a"], "追記の字の前");
        next.tick(ms(1000));
        rig.runtime.borrow_mut().advance(next.at(ms(1000)));
        assert_eq!(live(&rig.runtime), ["a", "b"], "現れた時から両方");
        (rig, next)
    };
    let finish = |rig: &Rig, next: &mut crate::actor::lookahead_tests::Talk| {
        let t = *next.times.last().expect("台本に合図がある");
        next.tick(t);
        rig.runtime.borrow_mut().advance(next.at(t));
    };

    let (rig, mut next) = start();
    rig.runtime.borrow_mut().settle_choices_at(&balloon("0"));
    assert_eq!(live(&rig.runtime), [""; 0]);
    finish(&rig, &mut next);
    assert_eq!(live(&rig.runtime), [""; 0], "選んだ後に現れた選択肢");

    let (rig, mut next) = start();
    finish(&rig, &mut next);
    assert_eq!(live(&rig.runtime), ["a", "b", "c"]);
    drop(next);
    pump_until_idle();
    assert_eq!(live(&rig.runtime), [""; 0], "追記の台本の終わり");
}

// ── 押した飛び先の記録 ──

fn refs(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| v.to_string()).collect()
}

#[test]
fn a_destination_is_the_id_and_the_references_in_order() {
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    let ((), events) = capture_alive(|| {
        rt.mark_anchor_visited("id", &refs(&["a", "b"]));
        rt.mark_anchor_visited("id", &refs(&["a", "b"]));
    });
    assert_eq!(rt.visited_anchors.len(), 1);
    assert_eq!(
        level_count(&events, tracing::Level::DEBUG),
        1,
        "記録は新しく足したときだけ"
    );
    assert!(rt.anchor_visited("id", &refs(&["a", "b"])));
    for (id, other) in [
        ("ID", &["a", "b"] as &[&str]),
        ("other", &["a", "b"]),
        ("id", &["a", "c"]),
        ("id", &["a"]),
        ("id", &[]),
        ("id", &["b", "a"]),
    ] {
        assert!(!rt.anchor_visited(id, &refs(other)), "{id} {other:?}");
    }
}

#[test]
fn visited_destinations_survive_clears_forgetting_and_redefinition() {
    let actor = ActorKey::from("0");
    let image = (120, 60);
    let binding =
        || TextSlotBinding::new(Entity::PLACEHOLDER, Entity::PLACEHOLDER, 1.0, image, image);
    let mut rt = TextLayerRuntime::new(TextLayerConfig::default());
    rt.register_actor(
        actor.clone(),
        binding(),
        ResolvedBalloonText::resolve(&geo_model(), image),
    );
    rt.mark_anchor_visited("id", &[]);

    rt.apply_cue(&instant("0", CueCommand::Clear));
    assert!(rt.anchor_visited("id", &[]), "内容を消す操作");
    rt.apply_cue(&instant("0", CueCommand::ClearAll));
    assert!(rt.anchor_visited("id", &[]), "台詞の頭");
    rt.forget_actor(&mut World::new(), &actor);
    assert!(rt.anchor_visited("id", &[]), "スコープの窓の消去");
    rt.register_actor(
        actor,
        binding(),
        ResolvedBalloonText::resolve(&cursor_model(), image),
    );
    assert!(rt.anchor_visited("id", &[]), "定義の差し替え");

    let fresh = TextLayerRuntime::new(TextLayerConfig::default());
    assert!(!fresh.anchor_visited("id", &[]));
    assert!(fresh.visited_anchors.is_empty());
}
