use std::sync::Arc;

use areka_kanade::{
    AcceptedAnswer, AnswerKind, ClickButton, HoverEdge, MouseButton, MouseEventKind, MouseInput,
};

use crate::user_response::*;

fn answer(kind: AnswerKind, id: &str, text: &str, references: Vec<String>) -> ResponseBody {
    ResponseBody::Answer(AcceptedAnswer {
        kind,
        id: id.to_string(),
        text: text.to_string(),
        references,
        scope: 0,
        to_ghost: true,
    })
}

fn choice(id: &str) -> ResponseBody {
    answer(AnswerKind::Choice, id, "はい", Vec::new())
}

fn mouse(kind: MouseEventKind, region: Option<&str>) -> ResponseBody {
    ResponseBody::Mouse(MouseInput {
        scope: 0,
        x: 1,
        y: 2,
        region: region.map(str::to_string),
        kind,
    })
}

fn moved() -> ResponseBody {
    mouse(MouseEventKind::Move, Some("Head"))
}

fn ghost() -> Arc<str> {
    Arc::from("emo2")
}

fn push(h: &mut ResponseHistory, body: ResponseBody) -> PushResult {
    h.push(ghost(), body, 0).expect("積む種別")
}

fn lane_ids(h: &ResponseHistory, kind: ResponseKind) -> Vec<u64> {
    h.snapshot(KindSet::default().with(kind), 0)
        .records
        .iter()
        .map(|r| r.id)
        .collect()
}

fn recount(h: &ResponseHistory) {
    for lane in &h.lanes {
        let sum: usize = lane.records.iter().map(|r| record_bytes(r)).sum();
        assert_eq!(lane.bytes, sum);
        assert!(lane.bytes <= PER_KIND_BYTE_CAP);
        assert!(lane.records.len() <= PER_KIND_CAP);
    }
}

#[test]
fn kind_names_round_trip() {
    let names: Vec<_> = ResponseKind::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(
        names,
        [
            "choice",
            "anchor",
            "click",
            "double_click",
            "wheel",
            "drag",
            "move"
        ]
    );
    for kind in ResponseKind::ALL {
        assert_eq!(ResponseKind::from_name(kind.name()), Some(kind));
        assert!(KindSet::ALL.contains(kind));
        assert!(!KindSet::default().contains(kind));
    }
    assert_eq!(ResponseKind::from_name("hover"), None);
    assert!(KindSet::default().is_empty());
}

#[test]
fn mouse_kinds_map_to_record_kinds_and_hover_is_not_pushed() {
    let mut h = ResponseHistory::new();
    let cases = [
        (
            MouseEventKind::ButtonUp {
                button: ClickButton::Left,
                second_of_double: true,
            },
            ResponseKind::Click,
        ),
        (
            MouseEventKind::DoubleClick {
                button: MouseButton::Right,
            },
            ResponseKind::DoubleClick,
        ),
        (MouseEventKind::Wheel { delta: 120 }, ResponseKind::Wheel),
        (MouseEventKind::DragStart, ResponseKind::Drag),
        (MouseEventKind::DragEnd, ResponseKind::Drag),
        (MouseEventKind::Move, ResponseKind::Move),
    ];
    for (kind, expected) in cases {
        let id = push(&mut h, mouse(kind, None)).id;
        let snap = h.snapshot(KindSet::ALL, id - 1);
        assert_eq!(snap.records[0].kind(), expected);
    }
    let latest = h.latest_id();
    assert_eq!(
        h.push(
            ghost(),
            mouse(MouseEventKind::Hover(HoverEdge::Enter), None),
            0
        ),
        None
    );
    assert_eq!(h.latest_id(), latest);
    assert_eq!(h.snapshot(KindSet::ALL, 0).records.len(), cases.len());
}

#[test]
fn record_257_drops_oldest_of_same_kind_only() {
    let mut h = ResponseHistory::new();
    let click = push(
        &mut h,
        mouse(
            MouseEventKind::ButtonUp {
                button: ClickButton::Left,
                second_of_double: false,
            },
            Some("Head"),
        ),
    )
    .id;
    let first_move = push(&mut h, moved()).id;
    for _ in 1..PER_KIND_CAP {
        push(&mut h, moved());
    }
    assert_eq!(lane_ids(&h, ResponseKind::Move).len(), PER_KIND_CAP);
    assert_eq!(lane_ids(&h, ResponseKind::Move)[0], first_move);

    let last = push(&mut h, moved()).id;
    let moves = lane_ids(&h, ResponseKind::Move);
    assert_eq!(moves.len(), PER_KIND_CAP);
    assert_eq!(moves[0], first_move + 1);
    assert_eq!(*moves.last().unwrap(), last);
    assert_eq!(lane_ids(&h, ResponseKind::Click), [click]);
    recount(&h);
}

#[test]
fn byte_cap_drops_several_at_once_and_keeps_the_new_record() {
    let mut h = ResponseHistory::new();
    let big_refs = || vec!["あ".repeat(TEXT_CAP_CHARS); REFERENCES_CAP];
    for i in 0..20 {
        push(
            &mut h,
            answer(
                AnswerKind::Choice,
                &i.to_string(),
                &"い".repeat(TEXT_CAP_CHARS),
                vec!["う".repeat(TEXT_CAP_CHARS)],
            ),
        );
        recount(&h);
    }
    let first_big = push(&mut h, answer(AnswerKind::Choice, "big1", "", big_refs())).id;
    recount(&h);
    let before = lane_ids(&h, ResponseKind::Choice).len();
    let second_big = push(&mut h, answer(AnswerKind::Choice, "big2", "", big_refs())).id;
    recount(&h);
    let after = lane_ids(&h, ResponseKind::Choice);
    assert!(
        after.len() < before,
        "1 回で複数件捨てる: {before} -> {}",
        after.len()
    );
    assert_eq!(*after.last().unwrap(), second_big);
    assert!(after.contains(&first_big));
}

#[test]
fn a_single_largest_record_is_kept() {
    let mut h = ResponseHistory::new();
    let refs = vec!["あ".repeat(TEXT_CAP_CHARS * 2); REFERENCES_CAP + 5];
    let long = "え".repeat(TEXT_CAP_CHARS * 2);
    let id = h
        .push(
            Arc::from(long.as_str()),
            answer(AnswerKind::Anchor, &long, &long, refs),
            0,
        )
        .unwrap()
        .id;
    assert_eq!(lane_ids(&h, ResponseKind::Anchor), [id]);
    recount(&h);
}

#[test]
fn kept_strings_have_capacity_equal_to_len() {
    let mut h = ResponseHistory::new();
    let roomy = |s: &str| {
        let mut out = String::with_capacity(4096);
        out.push_str(s);
        out
    };
    h.push(
        ghost(),
        ResponseBody::Answer(AcceptedAnswer {
            kind: AnswerKind::Choice,
            id: roomy("id"),
            text: roomy(&"か".repeat(TEXT_CAP_CHARS + 3)),
            references: vec![roomy("r1"), roomy("r2")],
            scope: 1,
            to_ghost: false,
        }),
        0,
    );
    h.push(
        ghost(),
        ResponseBody::Mouse(MouseInput {
            scope: 0,
            x: 0,
            y: 0,
            region: Some(roomy("Head")),
            kind: MouseEventKind::Move,
        }),
        0,
    );
    for record in h.snapshot(KindSet::ALL, 0).records {
        match &record.body {
            ResponseBody::Answer(a) => {
                for s in [&a.id, &a.text].into_iter().chain(&a.references) {
                    assert_eq!(s.capacity(), s.len());
                }
            }
            ResponseBody::Mouse(m) => {
                let region = m.region.as_ref().unwrap();
                assert_eq!(region.capacity(), region.len());
            }
        }
    }
}

#[test]
fn fit_text_cuts_at_1024_chars_and_is_idempotent() {
    let exact = "あ".repeat(TEXT_CAP_CHARS);
    let mut s = exact.clone();
    fit_text(&mut s);
    assert_eq!(s, exact);

    let mut over = format!("{exact}い");
    fit_text(&mut over);
    assert_eq!(over, format!("{exact}{TRUNCATED_SUFFIX}"));
    assert_eq!(over.capacity(), over.len());

    let mut again = over.clone();
    fit_text(&mut again);
    assert_eq!(again, over);
}

#[test]
fn long_ghost_name_and_region_are_cut() {
    let mut h = ResponseHistory::new();
    let long = "x".repeat(TEXT_CAP_CHARS + 1);
    h.push(
        Arc::from(long.as_str()),
        mouse(MouseEventKind::Move, Some(&long)),
        0,
    );
    let record = &h.snapshot(KindSet::ALL, 0).records[0];
    let cut = format!("{}{TRUNCATED_SUFFIX}", "x".repeat(TEXT_CAP_CHARS));
    assert_eq!(&*record.ghost, cut);
    let ResponseBody::Mouse(m) = &record.body else {
        panic!("マウスの記録");
    };
    assert_eq!(m.region.as_deref(), Some(cut.as_str()));
}

#[test]
fn references_keep_first_32_and_count_the_rest() {
    let mut h = ResponseHistory::new();
    let refs: Vec<String> = (0..REFERENCES_CAP + 1).map(|i| i.to_string()).collect();
    h.push(
        ghost(),
        answer(AnswerKind::Choice, "id", "t", refs.clone()),
        0,
    );
    h.push(
        ghost(),
        answer(
            AnswerKind::Choice,
            "id",
            "t",
            refs[..REFERENCES_CAP].to_vec(),
        ),
        0,
    );
    let snap = h.snapshot(KindSet::ALL, 0);
    for (record, dropped) in snap.records.iter().zip([1, 0]) {
        let ResponseBody::Answer(a) = &record.body else {
            panic!("答えの記録");
        };
        assert_eq!(a.references, refs[..REFERENCES_CAP]);
        assert_eq!(record.dropped_references, dropped);
    }
}

#[test]
fn ids_are_shared_across_kinds_and_not_advanced_by_drops() {
    let mut h = ResponseHistory::new();
    assert_eq!(h.latest_id(), 0);
    assert_eq!(push(&mut h, choice("a")).id, 1);
    assert_eq!(push(&mut h, moved()).id, 2);
    for _ in 0..PER_KIND_CAP {
        push(&mut h, moved());
    }
    assert_eq!(h.latest_id(), 2 + PER_KIND_CAP as u64);
    assert_eq!(push(&mut h, choice("b")).id, h.latest_id());
    assert_eq!(h.latest_id(), 3 + PER_KIND_CAP as u64);
}

#[test]
fn missed_is_true_only_for_read_kinds_after_since_id() {
    let mut h = ResponseHistory::new();
    push(&mut h, choice("a"));
    for _ in 0..=PER_KIND_CAP {
        push(&mut h, moved());
    }
    let dropped_move = 2;

    let choices = h.snapshot(KindSet::default().with(ResponseKind::Choice), 0);
    assert!(!choices.missed);
    assert_eq!(choices.records.len(), 1);

    let moves = KindSet::default().with(ResponseKind::Move);
    assert!(h.snapshot(moves, 0).missed);
    assert!(h.snapshot(moves, dropped_move - 1).missed);
    assert!(!h.snapshot(moves, dropped_move).missed);
    assert!(h.snapshot(KindSet::ALL, 0).missed);
}

#[test]
fn snapshot_returns_selected_kinds_after_since_id_in_id_order() {
    let mut h = ResponseHistory::new();
    push(&mut h, choice("a"));
    push(&mut h, moved());
    push(&mut h, answer(AnswerKind::Anchor, "x", "y", Vec::new()));
    push(&mut h, choice("b"));
    push(&mut h, moved());

    let snap = h.snapshot(
        KindSet::default()
            .with(ResponseKind::Choice)
            .with(ResponseKind::Anchor),
        1,
    );
    let ids: Vec<_> = snap.records.iter().map(|r| r.id).collect();
    assert_eq!(ids, [3, 4]);
    assert_eq!(snap.latest_id, 5);
    assert!(!snap.missed);
    assert!(h.snapshot(KindSet::default(), 0).records.is_empty());
}

#[test]
fn wake_follows_the_wake_kind_set() {
    let mut h = ResponseHistory::new();
    assert!(!push(&mut h, choice("a")).wake);
    h.set_wake_kinds(KindSet::default().with(ResponseKind::Choice));
    assert!(push(&mut h, choice("b")).wake);
    assert!(!push(&mut h, moved()).wake);
    h.set_wake_kinds(KindSet::default());
    assert!(!push(&mut h, choice("c")).wake);
}

#[test]
fn push_answer_lands_in_the_process_store() {
    let ghost = "push_answer_lands_in_the_process_store";
    let before = latest_id();
    let ResponseBody::Answer(a) = choice("store") else {
        unreachable!()
    };
    push_answer(ghost, a);

    let snap = snapshot(KindSet::ALL, before);
    let mine: Vec<_> = snap.records.iter().filter(|r| &*r.ghost == ghost).collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].kind(), ResponseKind::Choice);
    assert!(mine[0].at_unix_secs > 0);
    assert!(latest_id() >= mine[0].id);
}

#[test]
fn push_mouse_drops_hover_in_the_process_store() {
    let ghost: Arc<str> = Arc::from("push_mouse_drops_hover_in_the_process_store");
    let before = latest_id();
    let ResponseBody::Mouse(hover) = mouse(MouseEventKind::Hover(HoverEdge::Enter), None) else {
        unreachable!()
    };
    push_mouse(&ghost, hover);
    let ResponseBody::Mouse(moved) = mouse(MouseEventKind::Move, None) else {
        unreachable!()
    };
    push_mouse(&ghost, moved);

    let snap = snapshot(KindSet::ALL, before);
    let kinds: Vec<_> = snap
        .records
        .iter()
        .filter(|r| r.ghost == ghost)
        .map(|r| r.kind())
        .collect();
    assert_eq!(kinds, [ResponseKind::Move]);
}

#[test]
fn connect_kanade_installs_once() {
    connect_kanade();
    connect_kanade();
    assert!(!areka_kanade::install_answer_outlet(push_answer));
}
