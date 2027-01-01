//! パラレルの流れが窓に触る場面（窓が初めて出る・字の箱）を、台本から表示の状態まで通す檻。

use std::collections::BTreeSet;

use areka_emo_compose::{EmoWorld, fold_boxes};
use areka_emo_text::place::TextPlace;
use areka_emo_text::state::{ActorTextState, TextItem};
use areka_parsers::shell::{parse, parse_boxes};
use areka_placement::seat_windows::SeatWindowsForTest as _;
use areka_runtime::spine::hold_support::HoldAt;
use dola::time::testing::at_ms;

use super::append_script_test_support::{START_MS, ScriptRig, events_of};
use super::parallel_script_tests::Stage;
use super::*;

/// スコープ 2 の状態（サーフェスと、見えている字）。窓がまだ無ければ `no-window`。
fn look_third(h: &SpineHarness, at: i64) -> String {
    let window = h.world.first_seat_windows().char_window(2);
    if window.is_none() {
        return "no-window".to_owned();
    }
    let surface = h.wiring.presenter.current_surface_id(shell_target(2));
    let surface = surface.map_or("-".to_owned(), |id| id.to_string());
    let runtime = h.runtime.borrow();
    let text = runtime.state().actor_state(&ActorKey::from("2"));
    let text = text.map_or(String::new(), |state| visible_glyphs(state, at));
    format!("{surface} {text}")
}

/// 時刻 `at` までに現れた字。
fn visible_glyphs(state: &ActorTextState, at: i64) -> String {
    let glyphs = state.items().iter().filter_map(|item| match item {
        TextItem::Glyph { text } => Some(&**text),
        _ => None,
    });
    glyphs.take(state.reveal().visible(at_ms(at))).collect()
}

/// 窓が初めて出るスコープに `\s` が続けば、既定のサーフェス（10）はどのフレームにも、出した面の列にも現れない。
/// 主のトークに書いたときと同じ。`\s` が続かなければ既定のサーフェスが出る。
#[test]
fn a_flow_first_shows_a_window_without_the_default_surface() {
    struct Case {
        script: &'static str,
        text: &'static str,
        /// 落ち着いた後のサーフェス。
        surface: u32,
        shown: &'static [u32],
    }
    let case = |script, text, surface, shown| Case {
        script,
        text,
        surface,
        shown,
    };
    let cases = [
        case(r"\p[2]\s[2100]A\w9\s[1000]\e", "A", 1000, &[2100, 1000]),
        case(
            r"\p[2]\![parallel,1]\s[2100]\w9\s[1000]\![parallel,0]A\e",
            "A",
            1000,
            &[2100, 1000],
        ),
        case(
            r"\p[2]\![parallel,1]\![parallel,0]\s[2100]A\w9\s[1000]\e",
            "A",
            1000,
            &[2100, 1000],
        ),
        case(
            r"\![parallel,1]\p[2]\s[2100]\w9\s[1000]\![parallel,0]\e",
            "",
            1000,
            &[2100, 1000],
        ),
        case(
            r"\![parallel]\p[2]\s[2100]\w9\s[1000]",
            "",
            1000,
            &[2100, 1000],
        ),
        case(r"\p[2]A\e", "A", 10, &[10]),
        case(r"\![parallel]\p[2]\w9\s[2100]", "", 2100, &[10, 2100]),
    ];
    for Case {
        script,
        text,
        surface,
        shown,
    } in cases
    {
        let (shown_tx, shown_rx) = mpsc::channel();
        let choices = SeatChoices {
            scope_naming: true,
            shown_tx: Some(shown_tx),
            ..SeatChoices::default()
        };
        let mut stage = Stage::reading(
            ScriptRig::boot_with_choices(choices, |shiori| shiori),
            look_third,
        );
        stage.send(START_MS, script);
        stage.expect(START_MS, &format!("{} {text}", shown[0]));
        stage.expect(START_MS + 1_000, &format!("{surface} {text}"));

        let sent: Vec<_> = shown_rx.try_iter().collect();
        let want: Vec<_> = shown.iter().map(|&id| ("2".to_owned(), id)).collect();
        assert_eq!(sent, want, "{script}");
        stage.assert_always(script, |state| {
            let surface = state.split(' ').next().expect("空でない");
            matches!(surface, "no-window" | "-") || shown.iter().any(|id| id.to_string() == surface)
        });
        stage.rig.shutdown();
    }
}

/// サーフェス 2100 だけに箱が在るシェル。
const BOX_SHELL: &str = "\
balloon.talk
{
size,100,40
}
surface2100
{
element1,balloon,talk,10,10
}
";

fn box_shell() -> ShellBoxAssets {
    let world = EmoWorld::build(&parse(BOX_SHELL));
    let (layout, report) = fold_boxes(&parse_boxes(BOX_SHELL), &BTreeMap::new(), &world);
    assert_eq!(report.issues, vec![]);
    ShellBoxAssets {
        layout,
        aliases: world.alias_snapshot(),
        surface_ids: BTreeSet::from([0, 1000, 2100]),
        ..ShellBoxAssets::default()
    }
}

/// スコープ 0 の状態: サーフェス・普通のバルーンの字と表示・箱の字と、字の見えている箱の数。
fn look_boxes(h: &SpineHarness, at: i64) -> String {
    let actor = ActorKey::from("0");
    let surface = h.wiring.presenter.current_surface_id(shell_target(0));
    let balloon = h.wiring.presenter.target_visible(balloon_target(0));
    let runtime = h.runtime.borrow();
    let text = |boxed: bool| -> String {
        let places = runtime.state().places();
        let here = places
            .filter(|(key, _)| key.actor == actor && (key.place != TextPlace::Balloon) == boxed);
        here.map(|(_, state)| visible_glyphs(state, at)).collect()
    };
    format!(
        "{} balloon:{}:{} box:{}:{}",
        surface.map_or("-".to_owned(), |id| id.to_string()),
        text(false),
        if balloon == Some(true) { "on" } else { "off" },
        text(true),
        runtime.shown_boxes(&actor).len(),
    )
}

/// 箱の在る絵が出ている間に始まった字は箱へ出て、箱の無い絵へ戻した後の字は普通のバルーンへ出る。もう出ていた字は
/// 動かない。区間でも、別に届いた 1 本でも、主のトークが同じ時刻に書いた `\s` と同じになる。
#[test]
fn a_flow_surface_sends_the_later_glyphs_where_a_talk_surface_sends_them() {
    const LINE: &str = r"\0\s[0]ABC\w1DEF\w1GHI\e";
    let cases = [
        (r"\0\s[0]ABC\s[2100]\w1DEF\s[0]\w1GHI\e", None),
        (
            r"\0\s[0]ABC\![parallel,1]\s[2100]\_w[200]\s[0]\![parallel,0]\w1DEF\w1GHI\e",
            None,
        ),
        (LINE, Some(r"\![parallel]\s[2100]\_w[200]\s[0]")),
    ];
    for (line, flow) in cases {
        let choices = SeatChoices {
            boxes: Some(box_shell()),
            ..SeatChoices::default()
        };
        let rig = ScriptRig::boot_with_choices(choices, |shiori| shiori);
        let mut stage = Stage::reading(rig, look_boxes);
        stage.send(START_MS, line);
        stage.expect(START_MS, "0 balloon:A:on box::0");
        stage.expect(1_149, "0 balloon:ABC:on box::0");
        if let Some(flow) = flow {
            stage.send(1_150, flow);
        }
        stage.expect(1_150, "2100 balloon:ABC:off box::0");
        stage.expect(1_200, "2100 balloon:ABC:off box:D:1");
        stage.expect(1_349, "2100 balloon:ABC:off box:DEF:1");
        stage.expect(1_350, "0 balloon:ABC:on box:DEF:0");
        stage.expect(1_400, "0 balloon:ABCG:on box:DEF:0");
        stage.expect(1_500, "0 balloon:ABCGHI:on box:DEF:0");
        stage.rig.shutdown();
    }
}

/// 台本 `line` の途中に `flows`（時刻と 1 本）を流し、`steps`（時刻と状態）を順に確かめる。
fn walk_boxes(line: &str, flows: &[(i64, &str)], steps: &[(i64, &str)]) {
    let choices = SeatChoices {
        boxes: Some(box_shell()),
        ..SeatChoices::default()
    };
    let rig = ScriptRig::boot_with_choices(choices, |shiori| shiori);
    let mut stage = Stage::reading(rig, look_boxes);
    stage.send(START_MS, line);
    for (at, want) in steps {
        for (_, flow) in flows.iter().filter(|(sent, _)| sent == at) {
            stage.send(*at, flow);
        }
        stage.expect(*at, want);
    }
    stage.rig.shutdown();
}

/// タグの無いひと続きの字の途中で流れが箱の在る絵を出すと、まだ現れていない字は箱へ出て、もう出ていた字は普通の
/// バルーンに残る。主のトークが同じ所に書いた `\s` と同じ。
#[test]
fn a_flow_surface_amid_an_unbroken_run_sends_the_rest_to_the_box() {
    let steps = [
        (START_MS, "0 balloon:A:on box::0"),
        (1_149, "0 balloon:ABC:on box::0"),
        (1_150, "2100 balloon:ABC:off box:D:1"),
        (1_199, "2100 balloon:ABC:off box:D:1"),
        (1_200, "2100 balloon:ABC:off box:DE:1"),
        (1_450, "2100 balloon:ABC:off box:DEFGHIJ:1"),
    ];
    walk_boxes(r"\0\s[0]ABC\s[2100]DEFGHIJ\e", &[], &steps);
    let flows = [(1_150, r"\![parallel]\s[2100]")];
    walk_boxes(r"\0\s[0]ABCDEFGHIJ\e", &flows, &steps);
}

/// 箱で始まったひと続きの字の途中で流れが箱の無い絵へ戻すと、まだ現れていない字は普通のバルーンへ出る。もう一度
/// 箱の在る絵を出せば、残りはまた箱へ出る。
#[test]
fn a_flow_surface_amid_an_unbroken_run_brings_the_rest_back_to_the_balloon() {
    let steps = [
        (START_MS, "2100 balloon::off box:A:1"),
        (1_149, "2100 balloon::off box:ABC:1"),
        (1_150, "0 balloon:D:on box:ABC:0"),
        (1_200, "0 balloon:DE:on box:ABC:0"),
        (1_299, "0 balloon:DEF:on box:ABC:0"),
        (1_300, "2100 balloon:DEF:off box:ABCG:1"),
        (1_450, "2100 balloon:DEF:off box:ABCGHIJ:1"),
    ];
    walk_boxes(r"\0\s[2100]ABC\s[0]DEF\s[2100]GHIJ\e", &[], &steps);
    let flows = [
        (1_150, r"\![parallel]\s[0]"),
        (1_300, r"\![parallel]\s[2100]"),
    ];
    walk_boxes(r"\0\s[2100]ABCDEFGHIJ\e", &flows, &steps);
}

/// 移動の台本を流す時刻（ミリ秒）。実時計より遠い先に置く: kanade は知らせの処理が済んだ時刻を実時計で読むので、
/// 続きが先へずれず、台本に書いた時刻のまま出る。
const FAR: i64 = 1_000_000_000_000;

pub(super) fn char_x(h: &SpineHarness, scope: usize) -> i32 {
    let window = h.world.first_seat_windows().char_window(scope);
    let pos = h.world.get::<WindowPos>(window.expect("char 窓"));
    pos.and_then(|pos| pos.position).expect("位置がある").x
}

/// 2 つのスコープのサーフェスと窓の x と、スコープ 0 の見えている字。
pub(super) fn look_moves(h: &SpineHarness, at: i64) -> String {
    let [first, second] = [0, 1].map(|scope| {
        let surface = h.wiring.presenter.current_surface_id(shell_target(scope));
        let surface = surface.map_or("-".to_owned(), |id| id.to_string());
        format!("{surface}@{}", char_x(h, scope as usize))
    });
    let runtime = h.runtime.borrow();
    let text = runtime.state().actor_state(&ActorKey::from("0"));
    let text = text.map_or(String::new(), |state| visible_glyphs(state, at));
    format!("{first} {second} {text}")
}

fn notice(event: &str, scope: &str, x: &str, elapsed_ms: &str) -> RecordedCall {
    RecordedCall::Notify {
        id: event.to_owned(),
        references: [event, scope, "complete", x, "1044", "0", "0", elapsed_ms]
            .map(str::to_owned)
            .to_vec(),
    }
}

/// `--event=` つきの同期の移動が終わると、NOTIFY が送られ、その流れの続きだけが出る。主のトークの字は待たされず、
/// 主のトークとほかの流れの区切りは解けない。面のまだ来ていない窓が在る時に、前へ並べ直しを書いても続く。
#[test]
fn a_flow_goes_on_after_its_own_move_and_releases_no_other_wait() {
    struct Case {
        scripts: &'static [&'static str],
        /// 流した後の時間（ミリ秒）と、その時の状態。
        steps: &'static [(i64, &'static str)],
        /// `OnOther` の処理が済んだ後の状態（在れば、`steps` の終わりは `OnOther` の処理の途中）。
        rest: &'static [(i64, &'static str)],
        notices: Vec<RecordedCall>,
    }
    let cases = [
        // 話している間に、2 本の流れが別々の移動を待つ。
        Case {
            scripts: &[
                r"\0\s[2100]\1\s[2100]\0ABCDEFGHIJKL\e",
                r"\![parallel]\![move,--X=200,--base=global,--time=300,--event=OnDone]\s[2101]\_w[100]\s[2102]",
                r"\![parallel]\p[1]\![move,--X=100,--base=global,--time=500,--event=OnOther]\s[2101]",
            ],
            steps: &[
                (0, "2100@2238 2100@1902 A"),
                (150, "2100@1219 2100@1361 ABCD"),
                (299, "2100@207 2100@824 ABCDEF"),
                (300, "2101@200 2100@821 ABCDEFG"),
                (399, "2101@200 2100@464 ABCDEFGH"),
                (400, "2102@200 2100@460 ABCDEFGHI"),
                (499, "2102@200 2100@104 ABCDEFGHIJ"),
                (500, "2102@200 2100@100 ABCDEFGHIJK"),
            ],
            rest: &[(500, "2102@200 2101@100 ABCDEFGHIJK")],
            notices: vec![
                notice("OnDone", "0", "200", "300"),
                notice("OnOther", "1", "100", "500"),
            ],
        },
        // 主のトークも自分の移動を待っている。
        Case {
            scripts: &[
                r"\0\s[2100]\1\s[2100]\0A\![move,--X=100,--base=global,--time=500,--event=OnOther]BC\e",
                r"\![parallel]\p[1]\![move,--X=200,--base=global,--time=300,--event=OnDone]\s[2101]\_w[100]\s[2102]",
            ],
            steps: &[
                (0, "2100@2238 2100@1902 A"),
                (299, "2100@1173 2100@206 A"),
                (300, "2100@1169 2101@200 A"),
                (400, "2100@741 2102@200 A"),
                (549, "2100@104 2102@200 A"),
                (550, "2100@100 2102@200 A"),
            ],
            rest: &[
                (550, "2100@100 2102@200 AB"),
                (600, "2100@100 2102@200 ABC"),
            ],
            notices: vec![
                notice("OnDone", "1", "200", "300"),
                notice("OnOther", "0", "100", "500"),
            ],
        },
        // 区間（「A」の後の 50 から始まる）。
        Case {
            scripts: &[
                r"\0\s[2100]\1\s[2100]\0A\![parallel,1]\![move,--X=200,--base=global,--time=300,--event=OnDone]\s[2101]\_w[100]\s[2102]\![parallel,0]BCDEFGHIJKL\e",
            ],
            steps: &[
                (0, "2100@2238 2100@1902 A"),
                (300, "2100@540 2100@1902 ABCDEFG"),
                (349, "2100@207 2100@1902 ABCDEFG"),
                (350, "2101@200 2100@1902 ABCDEFGH"),
                (449, "2101@200 2100@1902 ABCDEFGHI"),
                (450, "2102@200 2100@1902 ABCDEFGHIJ"),
            ],
            rest: &[],
            notices: vec![notice("OnDone", "0", "200", "300")],
        },
        // 並べ直しは面の来ていないスコープ 1 を待つ。自分の流れの移動が終わる時に先に当たり、移動を塞がない。
        Case {
            scripts: &[
                r"\![parallel]\s[2100]\![execute,resetwindowpos]\![move,--X=200,--base=global,--time=300,--event=OnDone]\s[2101]\_w[100]\s[2102]",
            ],
            steps: &[
                (0, "2100@2238 -@1049 "),
                (299, "2100@2238 -@1049 "),
                (300, "2101@200 -@1960 "),
                (399, "2101@200 -@1960 "),
                (400, "2102@200 -@1960 "),
            ],
            rest: &[],
            notices: vec![notice("OnDone", "0", "200", "300")],
        },
    ];
    for Case {
        scripts,
        steps,
        rest,
        notices,
    } in cases
    {
        // 並べ直しは、名指しの線と一緒に据わる既定の位置の材料を読む。
        let choices = SeatChoices {
            scope_naming: true,
            ..SeatChoices::default()
        };
        let rig = ScriptRig::boot_with_choices(choices, |shiori| {
            shiori_of_moves(shiori).hold_at(HoldAt::Notify("OnOther"))
        });
        let mut stage = Stage::reading(rig, look_moves);
        for script in scripts {
            stage.send(FAR, script);
            stage.settle();
        }
        for (after, want) in steps {
            stage.expect(FAR + after, want);
        }
        if let Some((last, want)) = steps.last().filter(|_| !rest.is_empty()) {
            let shiori = stage.rig.harness().shiori_handle.clone();
            wait_until("OnOther の処理", Progress::Unknown, || shiori.holding())
                .unwrap_or_else(|failure| panic!("{failure}"));
            stage.expect(FAR + last, want);
            shiori.release();
        }
        for (after, want) in rest {
            stage.expect(FAR + after, want);
        }
        let mut events = events_of(stage.rig.harness());
        events.retain(|call| matches!(call, RecordedCall::Notify { .. }));
        assert_eq!(events, notices, "{scripts:?}");
        stage.rig.shutdown();
    }
}

pub(super) fn shiori_of_moves(
    shiori: ScriptedShioriBackendBuilder,
) -> ScriptedShioriBackendBuilder {
    // 起動の先読みと、並べ直しの照会の 2 回ぶん。
    let ids = &areka_kanade::resources::BOOT_DEFAULT_POSITION_IDS;
    let ids = ids.iter().chain(ids.iter());
    ids.fold(shiori, |shiori, id| shiori.get(id.as_str(), Ok(None)))
        .notify("OnDone", Ok(()))
        .notify("OnOther", Ok(()))
}
