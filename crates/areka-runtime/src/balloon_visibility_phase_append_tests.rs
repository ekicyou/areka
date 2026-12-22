// =============================================================================
// 利用者の中断と追記の始まりが同じフレームに着いたときの決定論テスト
//
// 本物の文字の層へ cue を流し、本物の観測の収集・判断・発行を 1 フレーム通す。headless の表示層は
// 窓を可視にできないので、窓と箱が出ているかはテストが観測へ書き、窓の表示は発行を試みたか
// （失敗の記録）で見る。
// =============================================================================

use areka_placement::seat::SeatMapForTest;
use areka_sakura::contract::APPEND_TAG_CARRIER;
use dola::cue::{CueCommand, TalkCue};
use dola::time::testing::at_ms;
use log_capture_kit::capture;

use super::super::test_support::{SIGNAL_AT, ms};
use super::test_support::{attach_headless, runtime, world_at};
use super::*;

const BREAK: TalkLifecycleSignal = TalkLifecycleSignal::UserBreak { at: SIGNAL_AT };
const STARTED: TalkLifecycleSignal = TalkLifecycleSignal::TalkStarted {
    at: SIGNAL_AT,
    talk_id: None,
};

fn cue(at: u32, command: CueCommand, duration: u32) -> TalkCue {
    TalkCue::scheduled(
        TimePoint::ZERO,
        ms(at),
        ActorKey::from("0"),
        command,
        ms(duration),
    )
}

fn appended(at: u32) -> TalkLifecycleSignal {
    TalkLifecycleSignal::TalkAppended {
        at: at_ms(at.into()),
        talk_id: None,
    }
}

fn append(at: u32) -> TalkCue {
    cue(
        at,
        CueCommand::command_carrier(APPEND_TAG_CARRIER, Vec::new()),
        0,
    )
}

/// 台詞の出ている場所。
#[derive(Clone, Copy, Debug)]
enum Place {
    Window,
    Box,
}

struct Rig {
    presenter: EmoPresenter,
    runtime: Rc<RefCell<TextLayerRuntime>>,
    world: World,
    state: BalloonVisibilityState,
    place: Place,
    out: bool,
}

/// 1 フレームの発行: 箱を隠す印を立てたか・窓の表示を試みたか。
#[derive(Debug, PartialEq)]
struct Issued {
    box_hidden: bool,
    window_shown: bool,
}

impl Rig {
    /// 250ms ごとに 1 字現れる「あいうえお」の 1 字目が出ているところまで進める。
    fn talking(place: Place) -> Rig {
        let mut presenter = EmoPresenter::new();
        let mut world = world_at(at_ms(0));
        world.put_first_seat_map(BalloonHover::default());
        attach_headless(&mut presenter, &mut world, 0);
        let mut rig = Rig {
            presenter,
            runtime: runtime(),
            world,
            state: BalloonVisibilityState::default(),
            place,
            out: true,
        };
        rig.frame(
            0,
            &[STARTED],
            &[
                cue(0, CueCommand::ClearAll, 0),
                cue(0, CueCommand::Text("あいうえお".into()), 1_250),
            ],
        );
        rig
    }

    /// 普通のバルーンの場所で見えている字の数（隠す印が立っている間は増えない）。
    fn shown_glyphs(&self, now: u32) -> usize {
        let actor = ActorKey::from("0");
        self.runtime
            .borrow()
            .balloon_shown_glyphs(&actor, None, at_ms(now.into()))
    }

    fn frame(&mut self, now: u32, signals: &[TalkLifecycleSignal], cues: &[TalkCue]) -> Issued {
        let now = at_ms(now.into());
        {
            let mut runtime = self.runtime.borrow_mut();
            runtime.advance(now);
            for cue in cues {
                runtime.apply_cue(cue);
            }
        }
        let mut observations = collect_observations(
            &self.presenter,
            &self.runtime,
            &mut self.world,
            GhostSeatId::FIRST,
            &[0],
            Some(now),
            signals.to_vec(),
            &mut self.state,
        );
        let observed = observations.scopes.get_mut(&0).expect("装着済み");
        match self.place {
            Place::Window => observed.visible = self.out,
            Place::Box => {
                observed.box_showing = self.out;
                if let Some(text) = &mut observed.append_text {
                    text.in_box = true;
                }
                // 箱のある絵の間は、窓に出ている字は 0。
                observed.visible_glyphs = Some(GlyphObservation {
                    count: 0,
                    clear_count: 0,
                });
            }
        }
        let (_, events) = capture(|| {
            let external = log_external_transitions(&self.state, &observations);
            assert!(external.is_empty(), "外からの変化に数えない");
            let decision = decide(&mut self.state, &observations, Some(now), ms(30_000));
            issue_actions(
                &mut self.presenter,
                &mut self.world,
                &self.runtime,
                &mut self.state,
                &observations,
                &decision.actions,
            );
        });
        let logged = |text: &str| events.iter().any(|e| e.message().contains(text));
        let issued = Issued {
            box_hidden: logged("箱を隠す印を立てた（次の台詞の頭まで）"),
            window_shown: logged("表示の発行に失敗"),
        };
        self.out = issued.window_shown || (self.out && !issued.box_hidden);
        issued
    }
}

/// 中断のフレームでは前の台詞の字も 1 つ増えている。中断が後ならどちらの場所も隠れたままで、
/// 追記が後なら字が足されたときだけ出る。
#[test]
fn a_break_in_the_frame_of_an_append_hides_unless_text_was_added_after_it() {
    let text = || cue(250, CueCommand::Text("は".into()), 0);
    let break_first = [BREAK, appended(250)];
    let append_first = [appended(250), BREAK];
    for place in [Place::Window, Place::Box] {
        for (name, signals, cues, comes_back) in [
            ("中断 → 字の無い追記", break_first, vec![append(250)], false),
            (
                "中断 → 字のある追記",
                break_first,
                vec![append(250), text()],
                true,
            ),
            (
                "字の無い追記 → 中断",
                append_first,
                vec![append(250)],
                false,
            ),
            (
                "字のある追記 → 中断",
                append_first,
                vec![append(250), text()],
                false,
            ),
        ] {
            let mut rig = Rig::talking(place);
            let issued = rig.frame(250, &signals, &cues);
            assert_eq!(
                issued,
                Issued {
                    box_hidden: !comes_back,
                    window_shown: comes_back && matches!(place, Place::Window),
                },
                "{place:?}: {name}"
            );
            assert_eq!(rig.out, comes_back, "{place:?}: {name}");
            if comes_back {
                continue;
            }
            for now in [500, 2_000] {
                assert_eq!(
                    rig.frame(now, &[], &[]),
                    Issued {
                        box_hidden: false,
                        window_shown: false
                    },
                    "{place:?}: {name}（{now}ms）"
                );
            }
        }
    }
}

/// 字の無い追記で隠れたままの窓は、続く追記で字が足されたフレームに出る。
#[test]
fn a_window_kept_hidden_comes_back_with_the_next_added_text() {
    let mut rig = Rig::talking(Place::Window);
    rig.frame(250, &[BREAK, appended(250)], &[append(250)]);
    assert!(!rig.out, "前提: 隠れている");
    rig.frame(
        1_000,
        &[appended(1_000)],
        &[append(1_000), cue(1_000, CueCommand::Text("は".into()), 0)],
    );
    assert!(rig.out);
}

/// 中断と同じフレームに始まったふつうの台本の字は、窓にも箱にも出る。
#[test]
fn an_ordinary_talk_in_the_frame_of_the_break_is_shown() {
    for place in [Place::Window, Place::Box] {
        let mut rig = Rig::talking(place);
        let issued = rig.frame(
            250,
            &[BREAK, STARTED],
            &[
                cue(250, CueCommand::ClearAll, 0),
                cue(250, CueCommand::Text("は".into()), 0),
            ],
        );
        assert_eq!(
            issued,
            Issued {
                box_hidden: false,
                window_shown: matches!(place, Place::Window)
            },
            "{place:?}"
        );
    }
}

/// 隠れた場所に追記の字と中断が同じフレームで着くと、隠れたままになる。字が追記の始まりと同じ
/// フレームでも、後のフレームでも同じ。
#[test]
fn text_added_to_a_hidden_place_in_the_frame_of_a_break_stays_hidden() {
    let text = |at| cue(at, CueCommand::Text("はい".into()), 500);
    for place in [Place::Window, Place::Box] {
        for later in [false, true] {
            let mut rig = Rig::talking(place);
            rig.frame(250, &[BREAK], &[]);
            assert!(!rig.out, "前提: 隠れている");
            let start = appended(1_000);
            if later {
                rig.frame(1_000, &[start], &[append(1_000)]);
                rig.frame(1_100, &[BREAK], &[text(1_100)]);
            } else {
                rig.frame(1_000, &[start, BREAK], &[append(1_000), text(1_000)]);
            }
            let hidden = rig.shown_glyphs(1_100);
            for now in [1_600, 5_000] {
                assert!(!rig.frame(now, &[], &[]).window_shown, "{place:?} {later}");
                if matches!(place, Place::Box) {
                    assert_eq!(rig.shown_glyphs(now), hidden, "箱が出ない（{later}）");
                }
            }
        }
    }
}

/// 中断の後に始まった追記を、文字の層だけが先に受け取っても、足した字は出る（知らせは次のフレーム）。
#[test]
fn an_append_whose_notice_comes_a_frame_late_is_still_shown() {
    let text = |at| cue(at, CueCommand::Text("は".into()), 0);
    let notice = [appended(250)];
    for place in [Place::Window, Place::Box] {
        let mut rig = Rig::talking(place);
        let issued = rig.frame(250, &[BREAK], &[append(250), text(250)]);
        let shown_at_once = Issued {
            box_hidden: false,
            window_shown: matches!(place, Place::Window),
        };
        assert_eq!(
            issued, shown_at_once,
            "{place:?}: 字のある追記はそのフレームに出る"
        );
        rig.frame(266, &notice, &[]);
        assert!(rig.out, "{place:?}");

        let mut rig = Rig::talking(place);
        rig.frame(250, &[BREAK], &[append(250)]);
        assert!(!rig.out, "{place:?}: 字が無い間は隠れる");
        let hidden = rig.shown_glyphs(250);
        let issued = rig.frame(266, &notice, &[text(266)]);
        assert_eq!(issued.window_shown, matches!(place, Place::Window));
        assert_eq!(rig.shown_glyphs(266), hidden + 1, "{place:?}");
    }
}

/// 中断した追記の合図や字が中断より後のフレームに届いても、隠れた場所は出直さない。中断の時に出ている
/// 場所が 1 つも無くても同じ。次の追記の字では出る。
#[test]
fn cues_of_an_interrupted_append_that_arrive_late_stay_hidden() {
    let text = |at| cue(at, CueCommand::Text("はい".into()), 500);
    for place in [Place::Window, Place::Box] {
        for name in ["合図も字も後", "字だけ後"] {
            let mut rig = Rig::talking(place);
            let (now, late) = if name == "字だけ後" {
                rig.frame(250, &[BREAK], &[]);
                rig.frame(1_000, &[appended(1_000)], &[append(1_000)]);
                rig.frame(1_100, &[BREAK], &[]);
                (1_116, vec![text(1_100)])
            } else {
                rig.frame(250, &[appended(250), BREAK], &[]);
                (266, vec![append(250), text(250)])
            };
            assert!(!rig.frame(now, &[], &late).window_shown, "{place:?} {name}");
            // 隠した時刻ちょうどの字までは数に入る。印が下りると、残りの字も時刻とともに増える。
            let hidden = rig.shown_glyphs(now);
            assert!(!rig.frame(5_000, &[], &[]).window_shown);
            assert_eq!(rig.shown_glyphs(5_000), hidden, "{place:?} {name}");

            let next = [append(6_000), text(6_000)];
            let issued = rig.frame(6_000, &[appended(6_000)], &next);
            assert_eq!(issued.window_shown, matches!(place, Place::Window));
            assert!(
                rig.shown_glyphs(6_000) > hidden,
                "{place:?} {name}: 次の追記"
            );
        }
    }
}
