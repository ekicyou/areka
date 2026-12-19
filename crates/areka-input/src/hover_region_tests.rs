//! 出入りの純関数の檻。

use areka_kanade::HoverEdge;

use super::{AnimPlan, AnimSighting, HoverSend, HoverSighting, HoverState, plan_anim, plan_hover};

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
    }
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
