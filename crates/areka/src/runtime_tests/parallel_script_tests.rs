//! パラレルの流れ（1 本まるごと・区間）を、台本から本番のフレームの表示の状態まで通す檻。
//!
//! 表示の状態は 1 行の字で比べる（[`look`]）: `scope 0 の見えている字|scope 1 の見えている字`・
//! 2 つの scope のサーフェス・2 つのバルーンの表示・話しているか・トークの終わりの数。

use dola::time::testing::at_ms;
use wintf::ecs::pointer::DoubleClick;

use super::append_script_test_support::{
    START_MS, ScriptRig, events_of, line_in, line_of, status_of,
};
use super::*;

const SCOPES: [&str; 2] = ["0", "1"];

/// 時刻 `at` の表示の状態。
fn look(h: &SpineHarness, at: i64) -> String {
    let [text0, text1] = SCOPES.map(|scope| {
        let runtime = h.runtime.borrow();
        let revealed = runtime
            .state()
            .visible_glyphs(&ActorKey::from(scope), at_ms(at));
        let (text, _) = line_in(h, scope);
        text.chars().take(revealed).collect::<String>()
    });
    let presenter = &h.wiring.presenter;
    let [surface0, surface1] = [0, 1].map(|scope| {
        presenter
            .current_surface_id(shell_target(scope))
            .map_or("-".to_owned(), |id| id.to_string())
    });
    let [balloon0, balloon1] = [0, 1].map(|scope| {
        let shown = presenter.target_visible(balloon_target(scope));
        if shown.expect("バルーンは装着済み") {
            "on"
        } else {
            "off"
        }
    });
    let status = status_of(h);
    let talk = match (status.contains("talking"), status.contains("choosing")) {
        (true, true) => "choosing",
        (true, false) => "talking",
        (false, false) => "idle",
        (false, true) => "choosing-without-talk",
    };
    let ended = h.wiring.talk_ends;
    format!("{text0}|{text1} {surface0},{surface1} {balloon0},{balloon1} {talk} {ended}")
}

/// 時刻を与えて表示の状態を読む舞台。回した全部のフレームの状態を、変わるたびに 1 つ残す。
pub(super) struct Stage {
    pub(super) rig: ScriptRig,
    pub(super) seen: Vec<String>,
    /// 表示の状態の読み方。
    look: fn(&SpineHarness, i64) -> String,
}

impl Stage {
    fn boot(rig: ScriptRig) -> Self {
        Self::reading(rig, look)
    }

    pub(super) fn reading(rig: ScriptRig, look: fn(&SpineHarness, i64) -> String) -> Self {
        Self {
            rig,
            seen: Vec::new(),
            look,
        }
    }

    /// 今の時刻のまま、状態が変わらなくなるまで回して、その状態を返す。
    pub(super) fn settle(&mut self) -> String {
        settle_bounded(|| {
            self.rig.step();
            let now = (self.look)(self.rig.harness(), self.rig.now());
            let changed = self.seen.last() != Some(&now);
            if changed {
                self.seen.push(now);
            }
            usize::from(changed)
        });
        self.seen.last().expect("1 度は読む").clone()
    }

    /// 時刻 `at` で状態が `want` になり、そのまま動かない。
    #[track_caller]
    pub(super) fn expect(&mut self, at: i64, want: &str) {
        self.rig.step_at(at);
        let seen = RefCell::new(std::mem::take(&mut self.seen));
        let look = self.look;
        self.rig.until(&format!("{at}: {want}"), |h| {
            let now = look(h, at);
            let done = now == want;
            let mut seen = seen.borrow_mut();
            if seen.last() != Some(&now) {
                eprintln!("{at}: {now}");
                seen.push(now);
            }
            done
        });
        self.seen = seen.into_inner();
        assert_eq!(self.settle(), want, "{at}");
    }

    /// 時刻 `at` へ進めてから台本を流す。
    #[track_caller]
    pub(super) fn send(&mut self, at: i64, script: &str) {
        self.rig.step_at(at);
        self.rig.send_script(script);
    }

    /// 今までに回した全部のフレームの状態が `held` を満たす。
    #[track_caller]
    pub(super) fn assert_always(&self, what: &str, held: impl Fn(&str) -> bool) {
        let broken: Vec<_> = self.seen.iter().filter(|state| !held(state)).collect();
        assert!(broken.is_empty(), "{what}: {broken:?}");
    }
}

/// 台本だけを流したときの、scope 0 の字と字の時刻。
fn line_alone(script: &str) -> (String, Vec<dola::TimePoint>) {
    let mut rig = ScriptRig::boot(|shiori| shiori);
    rig.send_script(script);
    rig.until("台詞の始まり", |h| !line_of(h).0.is_empty());
    rig.until_talk_ends(1, START_MS + 10_000);
    let line = rig.line();
    rig.shutdown();
    line
}

/// 台詞の途中に届いた 1 本は、サーフェスだけを替えて戻す。出ていた字は残り、続きの字は、1 本が無いときと
/// 同じ時刻に出る。
#[test]
fn a_parallel_script_during_a_line_changes_only_the_surface() {
    const LINE: &str = r"\0\s[0]ABCDEFGHIJ\e";
    let alone = line_alone(LINE);

    let mut stage = Stage::boot(ScriptRig::boot(|shiori| shiori));
    stage.send(START_MS, LINE);
    stage.expect(START_MS, "A| 0,- on,off talking 0");
    stage.expect(1_210, "ABCDE| 0,- on,off talking 0");
    let shown = stage.rig.harness().wiring.shown_talk_id();
    stage.seen.clear();

    stage.send(1_220, r"\![parallel]\0\s[2100]\_w[100]\s[0]");
    stage.expect(1_220, "ABCDE| 2100,- on,off talking 0");
    assert_eq!(stage.rig.line(), alone);
    stage.expect(1_319, "ABCDEFG| 2100,- on,off talking 0");
    stage.expect(1_320, "ABCDEFG| 0,- on,off talking 0");
    stage.expect(1_499, "ABCDEFGHIJ| 0,- on,off talking 0");
    stage.assert_always("字とバルーンが残る", |state| {
        state.starts_with("ABCDE") && state.ends_with("on,off talking 0")
    });
    assert_eq!(stage.rig.line(), alone);
    assert_eq!(stage.rig.harness().wiring.shown_talk_id(), shown);
    stage.expect(1_500, "ABCDEFGHIJ| 0,- on,off idle 1");

    stage.rig.shutdown();
}

/// 話していない時の 1 本は、サーフェスだけを替える。どのフレームでもバルーンは出ず、話している事にも、
/// トークの終わりにもならない（字を書いても読み捨てる）。前の台詞の時間切れも延ばさず、隠れた前の台詞も出し直さない。
#[test]
fn a_parallel_script_without_a_talk_never_shows_a_balloon() {
    let mut stage = Stage::boot(ScriptRig::boot(|shiori| shiori));
    stage.expect(START_MS, "| -,- off,off idle 0");
    stage.send(
        START_MS,
        r"\![parallel]\0\s[2100]読み捨てる字\_w[100]\1\s[1000]\_w[100]\0\s[0]",
    );
    stage.expect(START_MS, "| 2100,- off,off idle 0");
    stage.expect(1_100, "| 2100,1000 off,off idle 0");
    stage.expect(1_200, "| 0,1000 off,off idle 0");
    stage.expect(1_300, "| 0,1000 off,off idle 0");
    stage.assert_always("話していない", |s| s.ends_with("off,off idle 0"));
    assert_eq!(stage.rig.harness().wiring.shown_talk_id(), None);

    stage.send(1_300, r"\0\s[0]\![set,balloontimeout,500]AB\e");
    stage.expect(1_300, "A| 0,1000 on,off talking 0");
    stage.expect(1_400, "AB| 0,1000 on,off idle 1");
    let shown = stage.rig.harness().wiring.shown_talk_id();
    assert!(shown.is_some());
    stage.send(1_850, r"\![parallel]\0\s[2100]\_w[100]\s[1000]");
    stage.expect(1_850, "AB| 2100,1000 on,off idle 1");
    stage.expect(1_899, "AB| 2100,1000 on,off idle 1");
    stage.expect(1_900, "AB| 2100,1000 off,off idle 1");
    stage.seen.clear();
    stage.expect(1_950, "AB| 1000,1000 off,off idle 1");
    stage.send(2_000, r"\![parallel]\0\s[2100]読み捨てる字\_w[100]\s[0]");
    stage.expect(2_000, "AB| 2100,1000 off,off idle 1");
    stage.expect(2_100, "AB| 0,1000 off,off idle 1");
    stage.assert_always("隠れたまま", |s| s.ends_with("off,off idle 1"));
    assert_eq!(stage.rig.harness().wiring.shown_talk_id(), shown);
    assert_eq!(events_of(stage.rig.harness()), []);

    stage.rig.shutdown();
}

/// 主のトーク 1 本と、時刻つきで届くパラレルの 1 本の列と、時刻ごとの表示の状態。
struct Case {
    name: &'static str,
    main: &'static str,
    flows: &'static [(i64, &'static str)],
    states: &'static [(i64, &'static str)],
}

/// 流れは 2 本以上が同時に走り、同じ scope を書けば後から当てた方が残る。同じ時刻なら、主のトーク・先に
/// 始まった流れ・後の流れの順に当たる。
#[test]
fn flows_run_side_by_side_and_the_last_write_wins() {
    let cases = [
        Case {
            name: "別の scope の 1 本が 2 つ",
            main: r"\0\s[0]ABCDEFGHIJKL\e",
            flows: &[
                (1_220, r"\![parallel]\0\s[2100]\_w[200]\s[0]"),
                (1_220, r"\![parallel]\1\s[1000]\_w[100]\s[2100]"),
            ],
            states: &[
                (START_MS, "A| 0,- on,off talking 0"),
                (1_220, "ABCDE| 2100,1000 on,off talking 0"),
                (1_320, "ABCDEFG| 2100,2100 on,off talking 0"),
                (1_420, "ABCDEFGHI| 0,2100 on,off talking 0"),
                (1_600, "ABCDEFGHIJKL| 0,2100 on,off idle 1"),
            ],
        },
        Case {
            name: "1 本と区間",
            main: r"\0\s[0]AB\![parallel,1]\s[2100]\_w[200]\s[1000]\![parallel,0]CDEFGHIJ\e",
            flows: &[(1_220, r"\![parallel]\1\s[2100]\_w[200]\s[1000]")],
            states: &[
                (START_MS, "A| 0,- on,off talking 0"),
                (1_100, "ABC| 2100,- on,off talking 0"),
                (1_220, "ABCDE| 2100,2100 on,off talking 0"),
                (1_300, "ABCDEFG| 1000,2100 on,off talking 0"),
                (1_420, "ABCDEFGHI| 1000,1000 on,off talking 0"),
                (1_500, "ABCDEFGHIJ| 1000,1000 on,off idle 1"),
            ],
        },
        Case {
            name: "1 つのトークの区間が 2 つ",
            main: concat!(
                r"\0\s[0]AB\![parallel,1]\s[2100]\_w[200]\s[1000]\![parallel,0]CD",
                r"\1\![parallel,1]\s[2100]\_w[200]\s[1000]\![parallel,0]\0EFGH\e",
            ),
            flows: &[],
            states: &[
                (START_MS, "A| 0,- on,off talking 0"),
                (1_100, "ABC| 2100,- on,off talking 0"),
                (1_200, "ABCDE| 2100,2100 on,off talking 0"),
                (1_300, "ABCDEFG| 1000,2100 on,off talking 0"),
                (1_400, "ABCDEFGH| 1000,1000 on,off idle 1"),
            ],
        },
        Case {
            name: "同じ scope を時刻をずらして書く",
            main: r"\0\s[0]ABCDEFGHIJKL\e",
            flows: &[
                (1_220, r"\![parallel]\0\s[2100]\_w[200]\s[0]"),
                (1_320, r"\![parallel]\0\s[1000]\_w[200]\s[2100]"),
            ],
            states: &[
                (START_MS, "A| 0,- on,off talking 0"),
                (1_220, "ABCDE| 2100,- on,off talking 0"),
                (1_320, "ABCDEFG| 1000,- on,off talking 0"),
                (1_420, "ABCDEFGHI| 0,- on,off talking 0"),
                (1_520, "ABCDEFGHIJK| 2100,- on,off talking 0"),
            ],
        },
        Case {
            name: "同じ scope を同じ時刻に書く",
            main: r"\0\s[0]ABCDEFGHIJKL\e",
            flows: &[
                (1_220, r"\![parallel]\0\s[2100]\_w[100]\s[0]"),
                (1_220, r"\![parallel]\0\s[1000]\_w[100]\s[2100]"),
            ],
            states: &[
                (START_MS, "A| 0,- on,off talking 0"),
                (1_220, "ABCDE| 1000,- on,off talking 0"),
                (1_320, "ABCDEFG| 2100,- on,off talking 0"),
            ],
        },
        Case {
            name: "主のトークと同じ時刻に書く",
            main: r"\0\s[0]AB\s[1000]CDEF\e",
            flows: &[(START_MS, r"\![parallel]\0\_w[100]\s[2100]")],
            states: &[
                (START_MS, "A| 0,- on,off talking 0"),
                (1_050, "AB| 0,- on,off talking 0"),
                (1_100, "ABC| 2100,- on,off talking 0"),
            ],
        },
    ];
    for case in cases {
        eprintln!("{}", case.name);
        let mut stage = Stage::boot(ScriptRig::boot(|shiori| shiori));
        stage.rig.send_script(case.main);
        let mut flows = case.flows.iter().peekable();
        for &(at, state) in case.states {
            while let Some((sent, flow)) = flows.next_if(|(sent, _)| *sent <= at) {
                stage.send(*sent, flow);
            }
            stage.expect(at, state);
        }
        assert!(flows.next().is_none(), "前提: 全部の 1 本を流した");
        stage.rig.shutdown();
    }
}

/// 区間の間、主のトークは待たない。後ろの字は区間が無いときと同じ時刻に出て、トークは区間より先に終わる。
/// 区間はその後も最後まで流れる。
#[test]
fn a_section_does_not_make_the_main_talk_wait() {
    let alone = line_alone(r"\0\s[0]AB\1\0CDEF\e");

    let mut stage = Stage::boot(ScriptRig::boot(|shiori| shiori));
    stage.send(
        START_MS,
        r"\0\s[0]AB\1\![parallel,1]\s[2100]\_w[400]\s[1000]\![parallel,0]\0CDEF\e",
    );
    stage.expect(START_MS, "A| 0,- on,off talking 0");
    stage.expect(1_099, "AB| 0,- on,off talking 0");
    stage.expect(1_100, "ABC| 0,2100 on,off talking 0");
    assert_eq!(stage.rig.line(), alone);
    stage.expect(1_299, "ABCDEF| 0,2100 on,off talking 0");
    stage.expect(1_300, "ABCDEF| 0,2100 on,off idle 1");
    stage.expect(1_499, "ABCDEF| 0,2100 on,off idle 1");
    stage.expect(1_500, "ABCDEF| 0,1000 on,off idle 1");
    assert_eq!(stage.rig.line(), alone);

    stage.rig.shutdown();
}

/// 選択肢の待ちの間に届いた 1 本は最後まで流れ、選択肢は選べるまま残る。その後に選べば、イベントが 1 回
/// 送られて待ちが終わる。
#[test]
fn a_parallel_script_runs_to_its_end_during_a_choice_wait() {
    let mut stage = Stage::boot(ScriptRig::boot(|shiori| shiori.get("OnPrev", Ok(None))));
    stage.send(START_MS, r"\0\s[0]\q[前,OnPrev,r0]\e");
    stage.expect(START_MS, "前| 0,- on,off choosing 0");
    stage.expect(1_500, "前| 0,- on,off choosing 0");
    stage.seen.clear();

    stage.send(
        2_000,
        r"\![parallel]\0\s[2100]\_w[200]\s[1000]\_w[200]\s[0]",
    );
    for (at, state) in [
        (2_000, "前| 2100,- on,off choosing 0"),
        (2_200, "前| 1000,- on,off choosing 0"),
        (2_400, "前| 0,- on,off choosing 0"),
    ] {
        stage.expect(at, state);
        assert_eq!(stage.rig.selectable(), ["OnPrev"], "{at}");
    }
    stage.assert_always("待ちが残る", |s| s.ends_with("on,off choosing 0"));
    assert_eq!(stage.rig.waits_began(), 1);
    assert_eq!(events_of(stage.rig.harness()), []);

    let (scope, choice) = stage.rig.row_at("OnPrev");
    stage.rig.press(scope, choice, DoubleClick::None);
    stage.expect(2_400, "前| 0,- on,off idle 1");
    assert!(stage.rig.selectable().is_empty());
    assert_eq!(
        events_of(stage.rig.harness()),
        [RecordedCall::Get {
            id: "OnPrev".to_owned(),
            references: vec!["r0".to_owned()],
        }]
    );

    stage.rig.shutdown();
}

/// 印の無い台本と、届く時刻と、時刻ごとの表示の状態。
struct Unmarked {
    scripts: &'static [(i64, &'static str)],
    states: &'static [(i64, &'static str)],
}

/// 印の無い台本は、流れの受け手が在っても無くても、同じ時刻に同じ状態を見せる。
///
/// 期待の時刻は台本から数えた物（1 字と `\w1` は 50 ms・`\_w[n]` は n ms・起点は届いた時刻）。
#[test]
fn scripts_without_the_mark_show_the_same_states_with_and_without_flow_sinks() {
    let talks = [
        Unmarked {
            scripts: &[(
                START_MS,
                r"\0\s[0]ひとりめ。\1\s[2100]ふたりめ。\n\w4\0\s[2100]おわり。\e",
            )],
            states: &[
                (START_MS, "ひ| 0,- on,off talking 0"),
                (1_249, "ひとりめ。| 0,- on,off talking 0"),
                (1_250, "ひとりめ。|ふ 0,2100 on,on talking 0"),
                (1_450, "ひとりめ。|ふたりめ。 0,2100 on,on talking 0"),
                (1_699, "ひとりめ。|ふたりめ。 0,2100 on,on talking 0"),
                (1_700, "ひとりめ。お|ふたりめ。 2100,2100 on,on talking 0"),
                (
                    1_899,
                    "ひとりめ。おわり。|ふたりめ。 2100,2100 on,on talking 0",
                ),
                (
                    1_900,
                    "ひとりめ。おわり。|ふたりめ。 2100,2100 on,on idle 1",
                ),
            ],
        },
        Unmarked {
            scripts: &[(
                START_MS,
                r"\s[2100]\_w[50]アヒルやアヒル\_w[300]\c\s[1000]\e",
            )],
            states: &[
                (START_MS, "| 2100,- off,off talking 0"),
                (1_049, "| 2100,- off,off talking 0"),
                (1_050, "ア| 2100,- on,off talking 0"),
                (1_350, "アヒルやアヒル| 2100,- on,off talking 0"),
                (1_699, "アヒルやアヒル| 2100,- on,off talking 0"),
                (1_700, "| 1000,- off,off idle 1"),
            ],
        },
        Unmarked {
            scripts: &[
                (START_MS, r"\0\s[0]ABCDEFGHIJ\e"),
                (1_260, r"\C\s[1000]XX\1\s[2100]\q[前,OnPrev]\e"),
            ],
            states: &[
                (START_MS, "A| 0,- on,off talking 0"),
                (1_250, "ABCDEF| 0,- on,off talking 0"),
                (1_260, "ABCDEFX| 1000,- on,off talking 1"),
                (1_359, "ABCDEFXX| 1000,- on,off talking 1"),
                (1_360, "ABCDEFXX|前 1000,2100 on,on choosing 1"),
                (2_400, "ABCDEFXX|前 1000,2100 on,on choosing 1"),
            ],
        },
    ];
    for talk in talks {
        let ends = [false, true].map(|flows| {
            let mut stage = Stage::boot(ScriptRig::boot_with_flows(flows, |shiori| shiori));
            let mut scripts = talk.scripts.iter().peekable();
            for &(at, state) in talk.states {
                while let Some((sent, script)) = scripts.next_if(|(sent, _)| *sent <= at) {
                    stage.send(*sent, script);
                }
                stage.expect(at, state);
            }
            let h = stage.rig.harness();
            let lines = SCOPES.map(|scope| line_in(h, scope));
            let end = (lines, stage.rig.waits_began(), events_of(h));
            stage.rig.shutdown();
            end
        });
        assert_eq!(ends[0], ends[1]);
    }
}
