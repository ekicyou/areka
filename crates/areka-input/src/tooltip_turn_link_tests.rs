//! リンクのツールチップの番の檻。
//!
//! 見張りの檻の [`Scene`] に、土台を持つ層の代役を据える。止まりから問い合わせ・答え・出し消しまでを、
//! 見張りの系だけを回して見る。

use areka_actor::ReplySender;
use areka_interface::tooltip::TooltipProgress;
use areka_kanade::ReferencedResourceQuery;
use areka_kanade::resources::{ResourceId, ResourceOutcome};
use log_capture_kit::CapturedEvent;

use super::super::super::tooltip_turn::state_tests::{hides, install_fake, set_progress, shows};
use super::*;

#[path = "link_hover_region_tests.rs"]
mod region;

type Reply = ReplySender<Option<ResourceOutcome>>;

/// 答え 1 つ（送り口だけが落ちたら無し）。
type Outcome = Option<Option<ResourceOutcome>>;

const KINDS: [(SpanKind, &str); 2] = [(SpanKind::Choice, "choice"), (SpanKind::Anchor, "anchor")];

fn answered(text: &str) -> Option<ResourceOutcome> {
    Some(ResourceOutcome::Value(text.into()))
}

/// ツールチップの記録を「段 事象 種類/ID 出どころ 出したか [理由かきっかけ]」の 1 行にする（無い欄は `-`）。
fn lines(events: &[CapturedEvent]) -> Vec<String> {
    let wanted = |name: &str| name.contains("_tooltip_") && !name.contains("_cursor_");
    events
        .iter()
        .filter(|e| e.field_str("event").is_some_and(wanted))
        .map(|e| {
            let text = |name| e.field_str(name).unwrap_or("-");
            assert_eq!(e.field("seat"), Some("1"));
            format!(
                "{} {} {}/{} {} {} [{}]",
                e.level,
                text("event"),
                text("kind"),
                text("id"),
                text("source"),
                e.field("shown").unwrap_or("-"),
                e.field("cause").unwrap_or(text("reason")),
            )
        })
        .collect()
}

fn logged(f: impl FnOnce()) -> Vec<String> {
    lines(&capture(f).1)
}

impl Scene {
    fn with_tooltip(place: Where, commands: Vec<CueCommand>) -> Scene {
        let mut s = Scene::new(place, commands);
        install_fake(s.world());
        s
    }

    /// 時計を `ms` に合わせて 1 刻み回し、マウスのほかに届いた知らせを届いた順に返す。
    fn heard(&mut self, ms: u64) -> Vec<KanadeMsg> {
        self.clock.set(ms);
        char_watch(self.world());
        self.rx
            .try_iter()
            .filter(|msg| !matches!(msg, KanadeMsg::Mouse(_)))
            .collect()
    }

    /// 何も届かない 1 刻み。
    fn quiet(&mut self, ms: u64) {
        assert_eq!(self.heard(ms).len(), 0, "{ms}");
    }

    /// `to` へ入って 400 ミリ秒止まる。イベント、同じ Reference の問い合わせの順に 1 つずつ届き、答えの送り口を返す。
    fn ask(&mut self, to: (i32, i32), ms: u64) -> (String, Vec<String>, Reply) {
        self.enter(to, ms);
        self.quiet(ms + 399);
        let mut heard = self.heard(ms + 400).into_iter();
        let Some(KanadeMsg::RaiseEvent { id, references, .. }) = heard.next() else {
            panic!("先に届くのはイベント");
        };
        let Some(KanadeMsg::ReferencedResourceQuery(query)) = heard.next() else {
            panic!("次に届くのは問い合わせ");
        };
        assert!(heard.next().is_none());
        let ReferencedResourceQuery {
            id: resource,
            references: asked,
            reply,
        } = query;
        assert_eq!(resource, ResourceId::Fixed("balloon_tooltip"));
        assert_eq!(asked, references, "イベントと同じ Reference");
        (id, references, reply)
    }

    /// 選択肢の説明を出し終えた所（800 ミリ秒）。
    fn shown(place: Where) -> Scene {
        let (mut s, reply) = Scene::asking(place);
        reply.send(answered("説明")).unwrap();
        s.quiet(700);
        assert_eq!(shows().len(), 1);
        set_progress(TooltipProgress::Shown);
        s.quiet(800);
        assert_eq!(hides(), []);
        s
    }

    /// 行き先の在る選択肢 `x` の答えを待つ所（400 ミリ秒）。
    fn asking(place: Where) -> (Scene, Reply) {
        let mut commands = one_link(SpanKind::Choice, "x", &["https://a.example/"]);
        commands.extend(one_link(SpanKind::Anchor, "y", &[]));
        let mut s = Scene::with_tooltip(place, commands);
        let on = s.on(SpanKind::Choice);
        let reply = s.ask(on, 0).2;
        (s, reply)
    }
}

#[test]
fn resting_sends_the_event_then_the_query_exactly_at_the_deadline() {
    for place in PLACES {
        for (kind, _) in KINDS {
            let mut s = Scene::with_tooltip(place, one_link(kind, "x", &["a", "", "c"]));
            let on = s.on(kind);
            let (event, references, _reply) = s.ask(on, 0);
            let expected = hovered(kind, &["い", "x", "a", "", "c"]);
            assert_eq!([(event, references)], expected[..], "{place:?}");
            for ms in [401, 800, 60_000] {
                s.quiet(ms);
            }
            assert_eq!(shows(), [], "答えを待つ間は出さない");
        }
    }
}

/// 答えと、出る文字。答えに文字が無ければ行き先を全部出し、行き先も無ければ何も出さない。
#[test]
fn each_answer_chooses_between_the_explanation_and_the_destinations() {
    let failed = Some(ResourceOutcome::Failed("timeout".into()));
    // 答え、警告の理由、何も出せないときの理由。
    let outcomes: [(Outcome, Option<&str>, &str); 6] = [
        (Some(answered("説明")), None, ""),
        (Some(answered("")), None, "no_answer"),
        (Some(Some(ResourceOutcome::NoContent)), None, "no_answer"),
        (Some(failed), Some("timeout"), "query_failed"),
        (Some(None), Some("not_sent"), "not_sent"),
        (None, Some("not_sent"), "not_sent"),
    ];
    let links: [(&[&str], Option<&str>); 3] = [
        (&["tokyo"], None),
        (&["https://a.example/"], Some("https://a.example/")),
        (
            &["https://a.example/", "x", "mailto:b@example.com"],
            Some("https://a.example/\nmailto:b@example.com"),
        ),
    ];
    for place in PLACES {
        for (kind, name) in KINDS {
            let commands = links.map(|(references, _)| one_link(kind, "x", references));
            let mut s = Scene::with_tooltip(place, commands.concat());
            let rows = s.rows();
            assert_eq!(rows.len(), links.len(), "前提: 全部のリンクが見えている");
            let mut ms = 0;
            for (row, (_, destination)) in rows.iter().zip(links) {
                for (outcome, warned, reason) in outcomes.clone() {
                    let what = format!("{place:?} {name} {destination:?} {outcome:?}");
                    let expected = match &outcome {
                        Some(Some(ResourceOutcome::Value(text))) if !text.is_empty() => {
                            Some(("shiori", text.clone()))
                        }
                        _ => destination.map(|d| ("destination", d.to_owned())),
                    };
                    let reply = s.ask(row_center(row), ms).2;
                    let before = shows().len();
                    match outcome {
                        Some(outcome) => reply.send(outcome).unwrap(),
                        None => drop(reply),
                    }
                    let log = logged(|| {
                        s.quiet(ms + 500);
                        if expected.is_some() {
                            set_progress(TooltipProgress::Shown);
                        }
                        s.quiet(ms + 600);
                        s.quiet(ms + 5_000);
                    });
                    let texts: Vec<_> = shows().drain(before..).map(|r| r.text).collect();
                    let (source, text) = expected.unzip();
                    assert_eq!(texts, Vec::from_iter(text), "{what}");

                    let warning = warned.map(|reason| {
                        format!("WARN link_tooltip_query_failed {name}/x - - [{reason}]")
                    });
                    let result = match source {
                        Some(source) => format!("{source} true []"),
                        None => format!("none false [{reason}]"),
                    };
                    let result = format!("DEBUG link_tooltip_opportunity {name}/x {result}");
                    let expected: Vec<_> = warning.into_iter().chain([result]).collect();
                    assert_eq!(log, expected, "{what}");
                    ms += 10_000;
                }
            }
        }
    }
}

/// kanade が止まっていれば、答えを待たずに行き先を出す。
#[test]
fn a_stopped_kanade_warns_and_shows_the_destination_at_once() {
    for (references, texts, result) in [
        (&["tokyo"][..], &[][..], Some("none false [not_sent]")),
        (&["https://a.example/"], &["https://a.example/"], None),
    ] {
        let mut s =
            Scene::with_tooltip(Where::Balloon, one_link(SpanKind::Choice, "x", references));
        let on = s.on(SpanKind::Choice);
        s.enter(on, 0);
        drop(std::mem::replace(&mut s.rx, mpsc::channel().1));
        let log = logged(|| s.quiet(400));
        let shown: Vec<_> = shows().into_iter().map(|r| r.text).collect();
        assert_eq!(shown, texts);
        let warning = "WARN link_tooltip_query_failed choice/x - - [not_sent]".to_owned();
        let result = result.map(|r| format!("DEBUG link_tooltip_opportunity choice/x {r}"));
        let expected: Vec<_> = [warning].into_iter().chain(result).collect();
        assert_eq!(log, expected);
    }
}

#[test]
fn an_answer_reads_the_two_characters_as_a_newline_and_keeps_the_rest() {
    let (mut s, reply) = Scene::asking(Where::Balloon);
    let text = concat!(r"一\n二", "\r\n三\r四\n", r"\0%username\_a[x]");
    reply.send(answered(text)).unwrap();
    s.quiet(500);
    let text = concat!("一\n二\n三\n四\n", r"\0%username\_a[x]");
    assert_eq!(shows()[0].text, text);
}

/// 題は行き先に数えない。
#[test]
fn a_destination_stays_on_one_line_as_it_is_written() {
    let id = r"script:\![open,file,C:\new\memo.txt]";
    let url = "https://a.example/1\t2\r\n3\n4\r5";
    let links = vec![
        choice(id, "い", &[]),
        choice(
            "x",
            "https://label.example/",
            &[url, r"https://b.example/\n"],
        ),
    ];
    let mut s = Scene::with_tooltip(Where::ShellBox, links);
    let rows = s.rows();
    let texts = [
        r"C:\new\memo.txt",
        concat!("https://a.example/1 2 3 4 5\n", r"https://b.example/\n"),
    ];
    for (i, (ordinal, text)) in [0, 1].into_iter().zip(texts).enumerate() {
        let row = rows.iter().find(|r| r.ordinal == ordinal);
        let ms = i as u64 * 10_000;
        let reply = s.ask(row_center(row.expect("当たりの行")), ms).2;
        reply.send(Some(ResourceOutcome::NoContent)).unwrap();
        s.quiet(ms + 500);
        assert_eq!(shows()[i].text, text);
    }
}

/// 待つ間に動いていれば、答えが届いた時の点に出す。
#[test]
fn the_tooltip_is_shown_at_the_cursor_of_the_answered_tick() {
    for place in PLACES {
        let mut s = Scene::with_tooltip(place, one_link(SpanKind::Choice, "x", &[]));
        let (on, cursor) = placed(&mut s);
        let reply = s.ask(on, 0).2;
        s.point((on.0 + 1, on.1));
        reply.send(answered("説明")).unwrap();
        s.quiet(500);
        let shows = shows();
        assert_eq!(shows[0].at, (cursor.0 + 1, cursor.1), "{place:?}");
        let avoid = shows[0].avoid;
        assert!(avoid.left < cursor.0 && avoid.right > cursor.0, "{place:?}");
    }
}

#[test]
fn moving_inside_the_link_and_redrawing_keep_the_tooltip() {
    for place in PLACES {
        let mut commands = one_link(SpanKind::Anchor, "x", &[]);
        commands.retain(|c| *c != CueCommand::AnchorEnd);
        let mut s = Scene::with_tooltip(place, commands);
        let on = s.on(SpanKind::Anchor);
        let reply = s.ask(on, 0).2;
        reply.send(answered("説明")).unwrap();
        s.quiet(500);
        set_progress(TooltipProgress::Shown);
        s.point((on.0 + 1, on.1));
        s.quiet(600);
        s.present();
        s.quiet(700);
        s.apply(vec![text("う")]);
        s.quiet(800);
        s.point(on);
        s.quiet(900);
        s.quiet(3_600_000);
        assert_eq!(shows().len(), 1, "{place:?}");
        assert_eq!(hides(), [], "{place:?}");
    }
}

/// 消すきっかけ 1 つ: 記録に残る名前・中身・起こし方（メニューは返した預かりの間だけ開く）。
type Trigger = (
    &'static str,
    &'static str,
    fn(&mut Scene) -> Option<HoldGuard>,
);

const TRIGGERS: [Trigger; 13] = [
    ("LeftLink", "リンクの外へ出た", |s| {
        let off = s.off();
        s.point(off);
        None
    }),
    ("LeftLink", "窓を出た", |s| {
        let window = s.window();
        s.leave(window);
        None
    }),
    ("LeftLink", "別のリンクへ移った", |s| {
        let on = s.on(SpanKind::Anchor);
        s.point(on);
        None
    }),
    ("LeftLink", "リンクが消えた", |s| {
        s.apply(vec![CueCommand::Clear]);
        None
    }),
    ("Pressed", "押した", |s| {
        let window = s.window();
        let mut state = s.world().get_mut::<PointerState>(window).unwrap();
        state.left_down = true;
        None
    }),
    ("Pressed", "押したまま", |s| {
        s.mouse().buttons_held = || true;
        None
    }),
    ("InputClosed", SHUTS[0].0, SHUTS[0].1),
    ("InputClosed", SHUTS[1].0, SHUTS[1].1),
    ("Hidden", SHUTS[2].0, SHUTS[2].1),
    ("Hidden", "窓の印が外れた", |s| {
        let window = s.window();
        let mut window = s.world().entity_mut(window);
        window.remove::<(BalloonWindowMarker, CharWindowMarker)>();
        None
    }),
    ("Leaving", SHUTS[3].0, SHUTS[3].1),
    ("Leaving", SHUTS[4].0, SHUTS[4].1),
    ("SeatGone", "席が消えた", |s| {
        s.world().take_first_seat_map::<MouseWiring>();
        None
    }),
];

#[test]
fn each_trigger_hides_the_tooltip_exactly_once() {
    for place in PLACES {
        for (cause, name, trigger) in TRIGGERS {
            let mut s = Scene::shown(place);
            let menu = trigger(&mut s);
            let log = logged(|| {
                s.quiet(900);
                s.quiet(910);
            });
            drop(menu);
            let expected = format!("DEBUG link_tooltip_hidden choice/x - - [{cause}]");
            assert_eq!(log, [expected], "{place:?} {name}");
            assert_eq!(hides().len(), 1, "{place:?} {name}");
            assert_eq!(shows().len(), 1, "{place:?} {name}");
        }
    }
}

/// 同じ刻みに届いた答えも、行き先も、後から届いた答えも出さない。
#[test]
fn each_trigger_before_the_answer_discards_the_answer_and_the_destination() {
    let same_tick = [
        Some(answered("遅い")),
        Some(Some(ResourceOutcome::NoContent)),
        None,
    ];
    for place in PLACES {
        for (_, name, trigger) in TRIGGERS {
            for early in same_tick.clone() {
                let what = format!("{place:?} {name} {early:?}");
                let (mut s, reply) = Scene::asking(place);
                let menu = trigger(&mut s);
                let mut reply = Some(reply);
                if let Some(answer) = early {
                    reply.take().unwrap().send(answer).unwrap();
                }
                let log = logged(|| s.quiet(500));
                let expected =
                    "DEBUG link_tooltip_opportunity choice/x none false [ended_before_shown]";
                assert_eq!(log, [expected], "{what}");
                if let Some(reply) = reply {
                    assert!(reply.send(answered("遅い")).is_err(), "{what}: 受け口");
                }
                drop(menu);
                s.quiet(510);
                assert_eq!(shows(), [], "{what}");
            }
        }
    }
}

/// イベントだけが届き、使えるようになった後も出ない。
#[test]
fn an_unusable_or_starting_foundation_sends_only_the_event() {
    let marks = [
        (Some(TooltipAvailability::Starting), "starting"),
        (
            Some(TooltipAvailability::Unavailable("absent".into())),
            "unavailable",
        ),
        (None, "unavailable"),
    ];
    for place in PLACES {
        for (mark, reason) in marks.clone() {
            let commands = one_link(SpanKind::Choice, "x", &["https://a.example/"]);
            let mut s = Scene::with_tooltip(place, commands);
            s.world().remove_resource::<TooltipAvailability>();
            if let Some(mark) = mark {
                s.world().insert_resource(mark);
            }
            let on = s.on(SpanKind::Choice);
            let (sent, logs) = capture(|| s.rest(on, 0));
            let expected = hovered(SpanKind::Choice, &["い", "x", "https://a.example/"]);
            assert_eq!(sent, expected, "{place:?} {reason}");
            let expected = format!("DEBUG link_tooltip_opportunity choice/x none false [{reason}]");
            assert_eq!(lines(&logs), [expected], "{place:?}");
            s.world().insert_resource(TooltipAvailability::Ready);
            for ms in [500, 5_000] {
                s.quiet(ms);
            }
            assert_eq!(shows(), [], "{place:?} {reason}");
        }
    }
}

#[test]
fn a_failure_to_show_warns_once_and_the_next_stay_still_works() {
    for place in PLACES {
        let (mut s, reply) = Scene::asking(place);
        reply.send(Some(ResourceOutcome::NoContent)).unwrap();
        let log = logged(|| {
            s.quiet(500);
            set_progress(TooltipProgress::Failed("place".into()));
            s.quiet(600);
            s.quiet(5_000);
        });
        let expected = [
            "WARN link_tooltip_show_failed choice/x - - [place]",
            "DEBUG link_tooltip_opportunity choice/x destination false [show_failed]",
        ];
        assert_eq!(log, expected, "{place:?}");
        assert_eq!(hides(), [], "{place:?}");
        let on = s.on(SpanKind::Choice);
        s.ask(on, 10_000);
    }
}
