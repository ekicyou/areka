//! 出入りの純関数の檻。

use areka_kanade::HoverEdge;

use super::{
    AnimPlan, AnimSighting, HoverSend, HoverSighting, HoverState, RestClock, RestPhase, RestPlan,
    RestSighting, plan_anim, plan_hover, plan_rest,
};

fn over(region: Option<&str>, surface: (i64, i64)) -> HoverSighting {
    HoverSighting::Over {
        scope: 1,
        client: (surface.0 * 2, surface.1 * 2),
        surface,
        region: region.map(str::to_owned),
    }
}

fn state(region: Option<&str>, surface: (i64, i64)) -> HoverState {
    HoverState {
        scope: 1,
        client: (surface.0 * 2, surface.1 * 2),
        surface,
        region: region.map(str::to_owned),
        anim_region: None,
        screen: (0, 0),
        rest: RestClock::default(),
    }
}

fn clocked(region: Option<&str>, surface: (i64, i64)) -> HoverState {
    HoverState {
        rest: RestClock {
            spent: true,
            phase: RestPhase::Counting { due_ms: 500 },
            hover_ms: Some(400),
        },
        ..state(region, surface)
    }
}

/// 同じ名前の上で動いても時計は引き継ぐ。
#[test]
fn moving_within_same_region_carries_rest_clock() {
    let prev = clocked(Some("Head"), (10, 20));
    let (next, _) = plan_hover(Some(&prev), over(Some("Head"), (11, 21)));
    assert_eq!(next.unwrap().rest, prev.rest);
}

/// 名前が替わると時計は初期値へ戻る。
#[test]
fn region_change_resets_rest_clock() {
    let prev = clocked(Some("Head"), (10, 20));
    let (next, _) = plan_hover(Some(&prev), over(Some("Bust"), (5, 6)));
    assert_eq!(next.unwrap().rest, RestClock::default());
    let (next, _) = plan_hover(Some(&prev), over(None, (5, 6)));
    assert_eq!(next.unwrap().rest, RestClock::default());
}

/// A → 無し → A で時計は戻る。
#[test]
fn leaving_and_returning_to_same_region_resets_rest_clock() {
    let prev = clocked(Some("Head"), (10, 20));
    let (mid, _) = plan_hover(Some(&prev), over(None, (5, 6)));
    let (back, _) = plan_hover(mid.as_ref(), over(Some("Head"), (10, 20)));
    assert_eq!(back.unwrap().rest, RestClock::default());
}

/// 最初の控えの時計は初期値。
#[test]
fn first_state_has_default_rest_clock() {
    let (next, _) = plan_hover(None, over(Some("Head"), (10, 20)));
    assert_eq!(next.unwrap().rest, RestClock::default());
}

fn s(edge: HoverEdge, region: Option<&str>, surface: (i64, i64)) -> HoverSend {
    HoverSend {
        edge,
        surface,
        region: region.map(str::to_owned),
    }
}

/// 覚えが無い→Over(r) は EnterAll(r)→Enter(r)。
#[test]
fn enter_window_onto_region_sends_enter_all_then_enter() {
    let (next, sends) = plan_hover(None, over(Some("Head"), (10, 20)));
    assert_eq!(next, Some(state(Some("Head"), (10, 20))));
    assert_eq!(
        sends,
        vec![
            s(HoverEdge::EnterAll, Some("Head"), (10, 20)),
            s(HoverEdge::Enter, Some("Head"), (10, 20)),
        ]
    );
}

/// 当たり判定が無い所: EnterAll だけ・Ref4 は空。
#[test]
fn enter_window_onto_nothing_sends_enter_all_with_empty_region() {
    let (next, sends) = plan_hover(None, over(None, (3, 4)));
    assert_eq!(next, Some(state(None, (3, 4))));
    assert_eq!(sends, vec![s(HoverEdge::EnterAll, None, (3, 4))]);
}

/// Over(A)→Over(A) は送らず、位置だけ覚え直す。
#[test]
fn staying_on_same_region_sends_nothing_and_updates_position() {
    let prev = state(Some("Head"), (10, 20));
    let (next, sends) = plan_hover(Some(&prev), over(Some("Head"), (11, 21)));
    assert_eq!(next, Some(state(Some("Head"), (11, 21))));
    assert!(sends.is_empty());
}

/// Over(無し)→Over(B) は Enter(B)。
#[test]
fn nothing_to_region_sends_enter() {
    let prev = state(None, (1, 1));
    let (next, sends) = plan_hover(Some(&prev), over(Some("Bust"), (5, 6)));
    assert_eq!(next, Some(state(Some("Bust"), (5, 6))));
    assert_eq!(sends, vec![s(HoverEdge::Enter, Some("Bust"), (5, 6))]);
}

/// Over(A)→Over(無し) は Leave(A)・座標は今の位置。
#[test]
fn region_to_nothing_sends_leave_at_current_position() {
    let prev = state(Some("Head"), (10, 20));
    let (next, sends) = plan_hover(Some(&prev), over(None, (30, 40)));
    assert_eq!(next, Some(state(None, (30, 40))));
    assert_eq!(sends, vec![s(HoverEdge::Leave, Some("Head"), (30, 40))]);
}

/// Over(A)→Over(B) は Leave(A)→Enter(B)・どちらも今の位置。
#[test]
fn region_to_region_sends_leave_then_enter() {
    let prev = state(Some("Head"), (10, 20));
    let (next, sends) = plan_hover(Some(&prev), over(Some("Bust"), (12, 50)));
    assert_eq!(next, Some(state(Some("Bust"), (12, 50))));
    assert_eq!(
        sends,
        vec![
            s(HoverEdge::Leave, Some("Head"), (12, 50)),
            s(HoverEdge::Enter, Some("Bust"), (12, 50)),
        ]
    );
}

/// Over(A)→Away は Leave(A)→LeaveAll(A)・座標は窓の中で最後に見た位置。
#[test]
fn leaving_window_from_region_sends_leave_then_leave_all_at_last_seen() {
    let prev = state(Some("Head"), (10, 20));
    let (next, sends) = plan_hover(Some(&prev), HoverSighting::Away);
    assert_eq!(next, None);
    assert_eq!(
        sends,
        vec![
            s(HoverEdge::Leave, Some("Head"), (10, 20)),
            s(HoverEdge::LeaveAll, Some("Head"), (10, 20)),
        ]
    );
}

/// 当たり判定が無い所: LeaveAll だけ・Ref4 は空・最後に見た位置。
#[test]
fn leaving_window_from_nothing_sends_leave_all_only() {
    let prev = state(None, (7, 8));
    let (next, sends) = plan_hover(Some(&prev), HoverSighting::Away);
    assert_eq!(next, None);
    assert_eq!(sends, vec![s(HoverEdge::LeaveAll, None, (7, 8))]);
}

/// 覚えが無い→Away は何もしない。
#[test]
fn away_without_state_sends_nothing() {
    let (next, sends) = plan_hover(None, HoverSighting::Away);
    assert_eq!(next, None);
    assert!(sends.is_empty());
}

fn name(n: &str) -> Option<String> {
    Some(n.to_owned())
}

fn plan(next: Option<String>, send: bool) -> AnimPlan {
    AnimPlan { next, send }
}

#[test]
fn anim_seen_new_name_sends() {
    assert_eq!(
        plan_anim(None, AnimSighting::Seen(name("Head"))),
        plan(name("Head"), true)
    );
    assert_eq!(
        plan_anim(Some("Head"), AnimSighting::Seen(name("Hand"))),
        plan(name("Hand"), true)
    );
}

#[test]
fn anim_seen_same_name_does_not_send() {
    assert_eq!(
        plan_anim(Some("Head"), AnimSighting::Seen(name("Head"))),
        plan(name("Head"), false)
    );
    assert_eq!(plan_anim(None, AnimSighting::Seen(None)), plan(None, false));
}

#[test]
fn anim_seen_none_after_name_sends_leave() {
    assert_eq!(
        plan_anim(Some("Head"), AnimSighting::Seen(None)),
        plan(None, true)
    );
}

#[test]
fn anim_rechecked_sends_even_with_same_name() {
    assert_eq!(
        plan_anim(Some("Head"), AnimSighting::Rechecked(name("Head"))),
        plan(name("Head"), true)
    );
    assert_eq!(
        plan_anim(None, AnimSighting::Rechecked(None)),
        plan(None, true)
    );
}

#[test]
fn anim_fields_do_not_change_shiori_edges() {
    let mut prev = state(Some("Head"), (10, 20));
    prev.anim_region = name("Head");
    prev.screen = (500, 600);
    let (next, sends) = plan_hover(Some(&prev), over(Some("Head"), (10, 20)));
    assert!(sends.is_empty());
    let next = next.expect("still over");
    assert_eq!(next.region, prev.region);
    assert_eq!(next.anim_region, name("Head"));
    assert_eq!(next.screen, (500, 600));
    let (_, sends) = plan_hover(Some(&prev), over(Some("Hand"), (10, 20)));
    assert_eq!(sends.len(), 2);
}

fn tick(now_ms: u64) -> RestSighting {
    RestSighting {
        now_ms,
        moved: false,
        held: false,
        closed: false,
    }
}

fn moved(now_ms: u64) -> RestSighting {
    RestSighting {
        moved: true,
        ..tick(now_ms)
    }
}

fn counting(due_ms: u64) -> RestClock {
    RestClock {
        spent: false,
        phase: RestPhase::Counting { due_ms },
        hover_ms: Some(400),
    }
}

fn no_read() -> u64 {
    panic!("止まりの時間を読み直した")
}

#[test]
fn rest_outside_region_stops_counting() {
    let (next, plan) = plan_rest(counting(500), false, moved(100), no_read);
    assert_eq!(next.phase, RestPhase::Settled);
    assert_eq!(plan, RestPlan::Idle);
}

#[test]
fn rest_spent_does_not_count_even_when_moved() {
    let prev = RestClock {
        spent: true,
        ..RestClock::default()
    };
    let (next, plan) = plan_rest(prev, true, moved(100), no_read);
    assert_eq!(next, prev);
    assert_eq!(plan, RestPlan::Idle);
}

#[test]
fn rest_held_button_spends_the_stay() {
    let seen = RestSighting {
        held: true,
        ..moved(100)
    };
    let (next, plan) = plan_rest(counting(500), true, seen, no_read);
    assert!(next.spent);
    assert_eq!(next.phase, RestPhase::Settled);
    assert_eq!(plan, RestPlan::Idle);
}

#[test]
fn rest_closed_gate_pauses_and_forgets_the_deadline() {
    let seen = RestSighting {
        closed: true,
        ..moved(600)
    };
    let (next, plan) = plan_rest(counting(500), true, seen, no_read);
    assert_eq!(next.phase, RestPhase::Paused);
    assert!(!next.spent);
    assert_eq!(plan, RestPlan::Idle);
}

#[test]
fn rest_move_restarts_from_now_plus_hover_time() {
    let (next, plan) = plan_rest(counting(500), true, moved(333), no_read);
    assert_eq!(next.phase, RestPhase::Counting { due_ms: 733 });
    assert_eq!(plan, RestPlan::Wait { due_ms: 733 });
}

#[test]
fn rest_reopened_gate_restarts_from_that_tick() {
    let prev = RestClock {
        phase: RestPhase::Paused,
        ..counting(0)
    };
    let (next, plan) = plan_rest(prev, true, tick(1_000), no_read);
    assert_eq!(next.phase, RestPhase::Counting { due_ms: 1_400 });
    assert_eq!(plan, RestPlan::Wait { due_ms: 1_400 });
}

#[test]
fn rest_deadline_reached_is_due_and_settles() {
    let (next, plan) = plan_rest(counting(500), true, tick(500), no_read);
    assert_eq!(plan, RestPlan::Due);
    assert_eq!(next.phase, RestPhase::Settled);
    assert!(!next.spent);
}

#[test]
fn rest_one_ms_before_deadline_waits() {
    let (next, plan) = plan_rest(counting(500), true, tick(499), no_read);
    assert_eq!(plan, RestPlan::Wait { due_ms: 500 });
    assert_eq!(next, counting(500));
}

#[test]
fn rest_settled_without_move_stays_idle() {
    let (next, plan) = plan_rest(RestClock::default(), true, tick(100), no_read);
    assert_eq!(next, RestClock::default());
    assert_eq!(plan, RestPlan::Idle);
}

#[test]
fn rest_press_then_gate_close_and_open_does_not_restart() {
    let held = RestSighting {
        held: true,
        ..tick(100)
    };
    let (c, _) = plan_rest(counting(500), true, held, no_read);
    let closed = RestSighting {
        closed: true,
        ..tick(200)
    };
    let (c, p1) = plan_rest(c, true, closed, no_read);
    let (c, p2) = plan_rest(c, true, tick(300), no_read);
    let (c, p3) = plan_rest(c, true, moved(400), no_read);
    assert_eq!(
        (p1, p2, p3),
        (RestPlan::Idle, RestPlan::Idle, RestPlan::Idle)
    );
    assert!(c.spent);
    assert_eq!(c.phase, RestPhase::Settled);
}

#[test]
fn rest_hover_time_is_read_once_per_stay_and_not_rounded() {
    let mut reads = 0;
    let mut read = || {
        reads += 1;
        137
    };
    let (c, p) = plan_rest(RestClock::default(), true, moved(16), &mut read);
    assert_eq!(p, RestPlan::Wait { due_ms: 153 });
    assert_eq!(c.hover_ms, Some(137));
    let (c, p) = plan_rest(c, true, moved(40), &mut read);
    assert_eq!(p, RestPlan::Wait { due_ms: 177 });
    let (c, p) = plan_rest(c, true, tick(177), &mut read);
    assert_eq!(p, RestPlan::Due);
    let (_, p) = plan_rest(c, true, moved(200), &mut read);
    assert_eq!(p, RestPlan::Wait { due_ms: 337 });
    assert_eq!(reads, 1);
}
