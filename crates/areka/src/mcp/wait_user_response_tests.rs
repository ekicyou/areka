//! `wait_user_response` の照会・書式・暦の決定論テスト。
//!
//! 照会と書式は履歴の型を手元で作って確かめる（プロセスの置き場を共有しない）。入口を通す
//! テストは固有のゴースト名で自分の記録だけを見る。

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use areka_actor::ReplyError;

use areka_input::user_response::{ResponseHistory, TRUNCATED_SUFFIX};
use areka_kanade::{AcceptedAnswer, AnswerKind, HoverEdge, MouseInput};
use areka_mcp::ToolOutcome;
use areka_mcp::tools::wait_user_response::KIND_NAMES;
use areka_mcp::tools::{Pending, ToolCall, ToolRequest};
use areka_placement::seat::GhostSeatId;

use super::*;
use crate::mcp::kanade_fake_test_support::{self, body_and_error};

const T: u64 = 1_765_000_000;

fn choice(id: &str, text: &str, refs: &[&str], to_ghost: bool) -> ResponseBody {
    ResponseBody::Answer(AcceptedAnswer {
        kind: AnswerKind::Choice,
        id: id.to_string(),
        text: text.to_string(),
        references: refs.iter().map(|r| r.to_string()).collect(),
        scope: 0,
        to_ghost,
    })
}

fn anchor(id: &str) -> ResponseBody {
    ResponseBody::Answer(AcceptedAnswer {
        kind: AnswerKind::Anchor,
        id: id.to_string(),
        text: "link".to_string(),
        references: Vec::new(),
        scope: 1,
        to_ghost: true,
    })
}

fn mouse(kind: MouseEventKind, region: Option<&str>) -> ResponseBody {
    ResponseBody::Mouse(MouseInput {
        scope: 0,
        x: 10,
        y: 20,
        region: region.map(str::to_string),
        kind,
    })
}

fn push(h: &mut ResponseHistory, ghost: &str, body: ResponseBody) {
    h.push(Arc::from(ghost), body, T).expect("積める種別");
}

/// A・B 2 体の 6 件（番号 1〜6）。
fn history() -> ResponseHistory {
    let mut h = ResponseHistory::new();
    push(&mut h, "A", choice("yes", "はい", &[], false));
    push(&mut h, "B", mouse(MouseEventKind::Move, Some("Head")));
    push(&mut h, "A", anchor("OnLink"));
    push(&mut h, "B", choice("no", "いいえ", &[], true));
    push(&mut h, "A", mouse(MouseEventKind::Move, None));
    push(&mut h, "A", choice("x", "x", &[], true));
    h
}

fn query(kinds: &[ResponseKind], ghost: Option<&str>, since: u64, max: Option<usize>) -> Query {
    Query {
        kinds: if kinds.is_empty() {
            KindSet::ALL
        } else {
            kinds.iter().fold(KindSet::default(), |s, &k| s.with(k))
        },
        ghost: ghost.map(str::to_string),
        since_id: since,
        max_count: max,
    }
}

fn ids_of(h: &ResponseHistory, q: &Query) -> Option<Vec<u64>> {
    let text = answer(&h.snapshot(q.kinds, q.since_id), q)?;
    Some(kanade_fake_test_support::ids(&text))
}

// ---- 絞り込み ----

#[test]
fn without_conditions_all_records_oldest_first() {
    assert_eq!(
        ids_of(&history(), &query(&[], None, 0, None)),
        Some(vec![1, 2, 3, 4, 5, 6])
    );
}

#[test]
fn kinds_since_ghost_and_max_count_combine() {
    let h = history();
    let c = ResponseKind::Choice;
    let m = ResponseKind::Move;
    assert_eq!(ids_of(&h, &query(&[c], None, 0, None)), Some(vec![1, 4, 6]));
    assert_eq!(
        ids_of(&h, &query(&[c, m], None, 0, None)),
        Some(vec![1, 2, 4, 5, 6])
    );
    assert_eq!(
        ids_of(&h, &query(&[], Some("A"), 0, None)),
        Some(vec![1, 3, 5, 6])
    );
    assert_eq!(ids_of(&h, &query(&[], None, 4, None)), Some(vec![5, 6]));
    assert_eq!(ids_of(&h, &query(&[], None, 0, Some(2))), Some(vec![5, 6]));
    assert_eq!(
        ids_of(&h, &query(&[c], Some("A"), 1, Some(1))),
        Some(vec![6])
    );
    assert_eq!(ids_of(&h, &query(&[c], Some("B"), 4, None)), None);
    assert_eq!(
        ids_of(&h, &query(&[ResponseKind::Wheel], None, 0, None)),
        None
    );
}

#[test]
fn max_count_zero_with_matches_answers_zero_records_without_waiting() {
    let h = history();
    let q = query(&[], None, 0, Some(0));
    let text = answer(&h.snapshot(q.kinds, q.since_id), &q).expect("合う記録があるので待たない");
    assert_eq!(text, "latest_id=6 missed=false\r\n(no responses)");
}

#[test]
fn empty_answer_has_latest_id_and_missed() {
    assert_eq!(
        empty_answer(42, true),
        "latest_id=42 missed=true\r\n(no responses)"
    );
}

#[test]
fn missed_is_reported_for_dropped_records_of_read_kinds_only() {
    let mut h = ResponseHistory::new();
    push(&mut h, "A", choice("yes", "はい", &[], false));
    for _ in 0..=user_response::PER_KIND_CAP {
        push(&mut h, "A", mouse(MouseEventKind::Move, None));
    }
    let moves = query(&[ResponseKind::Move], None, 0, Some(1));
    let text = answer(&h.snapshot(moves.kinds, 0), &moves).unwrap();
    assert!(
        text.starts_with("latest_id=258 missed=true\r\n#258 "),
        "{text}"
    );
    let choices = query(&[ResponseKind::Choice], None, 0, None);
    let text = answer(&h.snapshot(choices.kinds, 0), &choices).unwrap();
    assert!(
        text.starts_with("latest_id=258 missed=false\r\n#1 "),
        "{text}"
    );
}

// ---- 書式 ----

#[test]
fn every_kind_renders_verbatim() {
    let mut h = ResponseHistory::new();
    push(&mut h, "Emily", choice("yes", "はい", &["r2", "r3"], false));
    push(&mut h, "Emily", anchor("OnLink"));
    push(
        &mut h,
        "Emily",
        mouse(
            MouseEventKind::ButtonUp {
                button: ClickButton::XButton2,
                second_of_double: true,
            },
            Some("Head"),
        ),
    );
    push(
        &mut h,
        "Emily",
        mouse(
            MouseEventKind::DoubleClick {
                button: MouseButton::Right,
            },
            None,
        ),
    );
    push(
        &mut h,
        "Emily",
        mouse(MouseEventKind::Wheel { delta: -120 }, Some("Bust")),
    );
    push(
        &mut h,
        "Emily",
        mouse(MouseEventKind::DragStart, Some("Head")),
    );
    push(&mut h, "Emily", mouse(MouseEventKind::DragEnd, None));
    push(&mut h, "Emily", mouse(MouseEventKind::Move, Some("Head")));
    assert!(
        h.push(
            Arc::from("Emily"),
            mouse(MouseEventKind::Hover(HoverEdge::Enter), None),
            T
        )
        .is_none()
    );
    let q = query(&[], None, 0, None);
    let text = answer(&h.snapshot(q.kinds, 0), &q).unwrap();
    let expected = [
        "latest_id=8 missed=false",
        r#"#1 2025-12-06T05:46:40Z [choice] Emily : scope=0 to_ghost=false id="yes" text="はい" refs=["r2","r3"]"#,
        r#"#2 2025-12-06T05:46:40Z [anchor] Emily : scope=1 to_ghost=true id="OnLink" text="link" refs=[]"#,
        r#"#3 2025-12-06T05:46:40Z [click] Emily : scope=0 x=10 y=20 button=x2 region="Head" second_of_double=true"#,
        "#4 2025-12-06T05:46:40Z [double_click] Emily : scope=0 x=10 y=20 button=right region=none",
        r#"#5 2025-12-06T05:46:40Z [wheel] Emily : scope=0 x=10 y=20 delta=-120 region="Bust""#,
        "#6 2025-12-06T05:46:40Z [drag] Emily : scope=0 x=10 y=20 edge=start",
        "#7 2025-12-06T05:46:40Z [drag] Emily : scope=0 x=10 y=20 edge=end",
        r#"#8 2025-12-06T05:46:40Z [move] Emily : scope=0 x=10 y=20 region="Head""#,
    ]
    .join("\r\n");
    assert_eq!(text, expected);
}

#[test]
fn click_buttons_render_their_names() {
    let names = [
        (ClickButton::Left, "left"),
        (ClickButton::Right, "right"),
        (ClickButton::Middle, "middle"),
        (ClickButton::XButton1, "x1"),
        (ClickButton::XButton2, "x2"),
    ];
    for (button, name) in names {
        assert_eq!(click_button(button), name);
    }
}

#[test]
fn string_values_are_quoted_and_escaped_into_one_line() {
    let mut h = ResponseHistory::new();
    push(&mut h, "G", choice("a\"b\\c", "1\r\n2\t3", &["x\ny"], true));
    let q = query(&[], None, 0, None);
    let text = answer(&h.snapshot(q.kinds, 0), &q).unwrap();
    assert_eq!(
        text.split("\r\n").nth(1).unwrap(),
        r#"#1 2025-12-06T05:46:40Z [choice] G : scope=0 to_ghost=true id="a\"b\\c" text="1\r\n2\t3" refs=["x\ny"]"#
    );
    assert_eq!(text.split("\r\n").count(), 2);
}

#[test]
fn dropped_references_are_counted() {
    let mut h = ResponseHistory::new();
    let refs: Vec<String> = (0..user_response::REFERENCES_CAP + 3)
        .map(|i| i.to_string())
        .collect();
    let refs: Vec<&str> = refs.iter().map(String::as_str).collect();
    push(&mut h, "G", choice("a", "b", &refs, true));
    let q = query(&[], None, 0, None);
    let text = answer(&h.snapshot(q.kinds, 0), &q).unwrap();
    assert!(text.ends_with(r#","31"] refs_truncated=3"#), "{text}");
}

// ---- 暦 ----

#[test]
fn utc_text_crosses_calendar_boundaries() {
    let cases = [
        (0, "1970-01-01T00:00:00Z"),
        (86_399, "1970-01-01T23:59:59Z"),
        (951_782_399, "2000-02-28T23:59:59Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (951_868_800, "2000-03-01T00:00:00Z"),
        (4_107_542_399, "2100-02-28T23:59:59Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
        (2_147_483_648, "2038-01-19T03:14:08Z"),
    ];
    for (secs, text) in cases {
        assert_eq!(utc_text(secs), text, "{secs}");
    }
}

// ---- 種別の名 ----

#[test]
fn mcp_kind_names_equal_history_kind_names() {
    let names: Vec<&str> = ResponseKind::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(names, KIND_NAMES);
}

// ---- ゴースト名の解決と入口 ----

fn args(ghost_name: Option<&str>, since_id: i64, wait_ms: i64) -> Args {
    Args {
        kinds: Vec::new(),
        ghost_name: ghost_name.map(str::to_string),
        since_id: Some(since_id),
        max_count: None,
        wait_ms: Some(wait_ms),
    }
}

fn handle_now(actives: &[ActiveGhost], args: Args) -> ToolOutcome {
    let (request, pending) = ToolRequest::new(ToolCall::WaitUserResponse(args.clone()));
    let ToolRequest { reply, .. } = request;
    handle(&mut World::new(), actives, args, reply);
    kanade_fake_test_support::answer(&pending)
}

fn active(name: &str) -> ActiveGhost {
    ActiveGhost {
        seat: GhostSeatId::FIRST,
        name: Some(name.to_string()),
        sakura_name: None,
        root: PathBuf::from(r"C:\ssp\ghost\wait_user_response_test"),
    }
}

#[test]
fn not_running_ghost_name_is_cannot_find() {
    let expected = (
        "NG:Cannot find active ghost from specified name".to_string(),
        true,
    );
    assert_eq!(
        body_and_error(&handle_now(&[], args(Some("Nobody"), 0, 0))),
        expected
    );
    assert_eq!(
        body_and_error(&handle_now(&[active("Emily")], args(Some("Nobody"), 0, 0))),
        expected
    );
}

#[test]
fn resolved_name_is_trimmed_like_records() {
    let long = "名".repeat(user_response::TEXT_CAP_CHARS + 5);
    let q = query_of(&[active(&long)], &args(Some(&long), 0, 0)).unwrap();
    let expected = format!(
        "{}{TRUNCATED_SUFFIX}",
        "名".repeat(user_response::TEXT_CAP_CHARS)
    );
    assert_eq!(q.ghost.as_deref(), Some(expected.as_str()));
    let mut h = ResponseHistory::new();
    push(&mut h, &long, mouse(MouseEventKind::Move, None));
    assert_eq!(ids_of(&h, &q), Some(vec![1]));
}

#[test]
fn zero_ghosts_without_name_reads_all_records_at_once() {
    let ghost: Arc<str> = Arc::from("wait_user_response_tests:zero_ghosts");
    let since = user_response::latest_id();
    user_response::push_mouse(
        &ghost,
        MouseInput {
            scope: 0,
            x: 1,
            y: 2,
            region: None,
            kind: MouseEventKind::Move,
        },
    );
    let (body, is_error) = body_and_error(&handle_now(&[], args(None, since as i64, 0)));
    assert!(!is_error);
    assert!(
        body.contains(" [move] wait_user_response_tests:zero_ghosts : scope=0 x=1 y=2 region=none"),
        "{body}"
    );
}

#[test]
fn no_match_with_wait_zero_answers_empty_at_once() {
    let latest = user_response::latest_id();
    let ghost = "wait_user_response_tests:no_match";
    let (body, is_error) = body_and_error(&handle_now(
        &[active(ghost)],
        args(Some(ghost), latest as i64, 0),
    ));
    assert!(!is_error);
    assert!(body.ends_with("\r\n(no responses)"), "{body}");
    assert!(body.starts_with("latest_id="), "{body}");
}

// ---- 待ちの置き場と覗き（時計を注入） ----

const WAIT: Duration = Duration::from_secs(8);

/// `ghost` の choice を待つ 1 件（見た所は `h` の今の最新・期限は `base` から 8 秒）。
fn waiter(h: &ResponseHistory, ghost: &str, base: Instant) -> (Waiter, Pending) {
    let args = args(Some(ghost), h.latest_id() as i64, 8_000);
    let (request, pending) = ToolRequest::new(ToolCall::WaitUserResponse(args));
    let waiter = Waiter {
        query: query(&[ResponseKind::Choice], Some(ghost), h.latest_id(), None),
        deadline: base + WAIT,
        checked_through: h.latest_id(),
        reply: request.reply,
    };
    (waiter, pending)
}

fn poll_at(
    waits: &mut Vec<Waiter>,
    h: &ResponseHistory,
    now: Instant,
) -> (KindSet, Option<Instant>) {
    poll_waits(waits, now, h.latest_id(), |k, s| h.snapshot(k, s))
}

#[test]
fn waiter_is_answered_by_a_record_pushed_before_the_deadline() {
    let base = Instant::now();
    let mut h = history();
    let (w, pending) = waiter(&h, "A", base);
    let mut waits = vec![w];

    let (kinds, earliest) = poll_at(&mut waits, &h, base + Duration::from_secs(1));
    assert_eq!(kinds, KindSet::default().with(ResponseKind::Choice));
    assert_eq!(earliest, Some(base + WAIT));
    assert!(kanade_fake_test_support::try_outcome(&pending).is_none());

    push(&mut h, "A", choice("yes", "はい", &[], false));
    let (kinds, earliest) = poll_at(&mut waits, &h, base + Duration::from_secs(2));
    let (body, is_error) = body_and_error(&kanade_fake_test_support::answer(&pending));
    assert!(!is_error);
    assert_eq!(kanade_fake_test_support::ids(&body), vec![7]);
    assert!(body.starts_with("latest_id=7 missed=false\r\n"), "{body}");
    assert!(waits.is_empty());
    assert_eq!((kinds, earliest), (KindSet::default(), None));
}

#[test]
fn waiter_gets_the_empty_answer_at_its_deadline() {
    let base = Instant::now();
    let mut h = history();
    let (w, pending) = waiter(&h, "A", base);
    let mut waits = vec![w];
    // 他の名・他の種別の記録では答えない。
    push(&mut h, "B", choice("no", "いいえ", &[], true));
    push(&mut h, "A", mouse(MouseEventKind::Move, None));

    poll_at(&mut waits, &h, base + WAIT - Duration::from_millis(1));
    assert!(kanade_fake_test_support::try_outcome(&pending).is_none());

    let (kinds, earliest) = poll_at(&mut waits, &h, base + WAIT);
    assert_eq!(
        body_and_error(&kanade_fake_test_support::answer(&pending)),
        (
            "latest_id=8 missed=false\r\n(no responses)".to_string(),
            false
        )
    );
    assert!(waits.is_empty());
    assert_eq!((kinds, earliest), (KindSet::default(), None));
}

#[test]
fn unmoved_latest_skips_the_query_and_an_unwatched_push_does_not_wake() {
    let base = Instant::now();
    let mut h = history();
    let (w, _pending) = waiter(&h, "A", base);
    let mut waits = vec![w];
    let reads = Cell::new(0);
    let (kinds, _) = poll_waits(&mut waits, base, h.latest_id(), |k, s| {
        reads.set(reads.get() + 1);
        h.snapshot(k, s)
    });
    assert_eq!(
        reads.get(),
        0,
        "最新番号が見た所から進んでいなければ照会しない"
    );

    h.set_wake_kinds(kinds);
    let moved = h.push(Arc::from("A"), mouse(MouseEventKind::Move, None), T);
    assert!(
        !moved.expect("積める種別").wake,
        "見ていない種別の積みは tick を起こさない"
    );
    let chose = h.push(Arc::from("A"), choice("yes", "はい", &[], false), T);
    assert!(
        chose.expect("積める種別").wake,
        "見ている種別の積みは起こす"
    );
}

#[test]
fn no_waits_means_no_wake_kinds() {
    let base = Instant::now();
    let h = history();
    assert_eq!(
        poll_at(&mut Vec::new(), &h, base),
        (KindSet::default(), None)
    );

    let (w, pending) = waiter(&h, "A", base);
    let mut waits = vec![w];
    drop(pending);
    assert_eq!(poll_at(&mut waits, &h, base), (KindSet::default(), None));
    assert!(waits.is_empty(), "待つ側の居ない待ちは捨てる");
}

fn installed() -> World {
    let mut world = World::new();
    let (_tx, inbox) = mpsc::channel();
    crate::mcp::install(&mut world, inbox);
    world
}

fn handle_held(world: &mut World, ghost: &str) -> Pending {
    let args = args(Some(ghost), user_response::latest_id() as i64, 8_000);
    let (request, pending) = ToolRequest::new(ToolCall::WaitUserResponse(args.clone()));
    handle(world, &[active(ghost)], args, request.reply);
    assert!(
        kanade_fake_test_support::try_outcome(&pending).is_none(),
        "まだ答えない"
    );
    pending
}

#[test]
fn held_wait_is_answered_on_the_drain_after_a_push() {
    let ghost = "wait_user_response_tests:held";
    let mut world = installed();
    let pending = handle_held(&mut world, ghost);
    assert_eq!(world.non_send::<ResponseWaits>().0.len(), 1);

    user_response::push_mouse(
        &Arc::from(ghost),
        MouseInput {
            scope: 0,
            x: 3,
            y: 4,
            region: None,
            kind: MouseEventKind::Move,
        },
    );
    crate::mcp::drain(&mut world);
    let (body, is_error) = body_and_error(&kanade_fake_test_support::answer(&pending));
    assert!(!is_error);
    assert!(
        body.contains(&format!(" [move] {ghost} : scope=0 x=3 y=4 region=none")),
        "{body}"
    );
    assert!(world.non_send::<ResponseWaits>().0.is_empty());
}

#[test]
fn close_answers_the_held_wait_with_shutting_down() {
    let mut world = installed();
    let pending = handle_held(&mut world, "wait_user_response_tests:close");
    crate::mcp::close(&mut world);
    assert!(matches!(pending.try_answer(), Err(ReplyError::Dropped)));
    assert!(world.get_non_send::<ResponseWaits>().is_none());
}

#[test]
fn wait_after_close_is_shutting_down_at_once() {
    let ghost = "wait_user_response_tests:after_close";
    let mut world = installed();
    crate::mcp::close(&mut world);
    let args = args(Some(ghost), user_response::latest_id() as i64, 8_000);
    let (request, pending) = ToolRequest::new(ToolCall::WaitUserResponse(args.clone()));
    handle(&mut world, &[active(ghost)], args, request.reply);
    assert!(matches!(pending.try_answer(), Err(ReplyError::Dropped)));
}
