//! 書き足しの台本（`\C`）を、SHIORI の返事と外からの台本から、本番のフレームの表示の状態まで通す檻。

use areka_placement::seat_windows::SeatWindowsForTest as _;
use areka_runtime::balloon_visibility::configured_timeout;
use areka_runtime::frame::window_state::test_support::on;
use areka_runtime::frame::wiring::test_support::window_state;
use dola::time::testing::{at_ms, delta_ms, ms};

use super::append_script_test_support::{START_MS, ScriptRig, line_of, script_zorder_of};
use super::*;

fn char_position(h: &SpineHarness, scope: usize) -> Point {
    let window = h
        .world
        .first_seat_windows()
        .char_window(scope)
        .expect("キャラ窓");
    h.world
        .get::<WindowPos>(window)
        .and_then(|pos| pos.position)
        .expect("位置が在る")
}

fn shown_surface(h: &SpineHarness, scope: u32) -> Option<u32> {
    h.wiring.presenter.current_surface_id(shell_target(scope))
}

/// 台詞の後に、ぱすたが窓の位置と重なりを直す台本を流すと、その指令が全部実行され、台詞は、その台本の
/// 終わりから台詞の指定した待ち時間の直前まで出ていて、ちょうどで隠れる。
///
/// 台詞は、常に手前をオンにし、別の順の重なりの組を載せておく。重なりを戻す指令が抜けると、同じ窓を
/// 押さえる 2 つ目の組は断られるので、組が入れ替わった事が 2 つの指令の証拠になる。emo2 では相方の面 10 は
/// 別名で 2110 か 2210 を指し、キャラ窓は画面の下にそろうので、移動は横の位置だけに現れる。
#[test]
fn pasta_restack_script_runs_every_command_and_keeps_the_line_until_its_timeout() {
    const WAIT_MS: i64 = 3_000;
    const EVENT: &str = "OnPastaShellScale";
    let mut rig = ScriptRig::boot(|shiori| shiori.get(EVENT, Ok(None)));
    rig.send_script(concat!(
        r"\0\s[0]\1\s[2100]\0\![set,balloontimeout,3000]\![set,windowstate,stayontop]",
        r"\![set,zorder,s1,b1,s0]あいうえお\e",
    ));
    assert_ne!(ms(WAIT_MS as u32), configured_timeout(), "前提");
    rig.until("台詞と、台詞の指令", |h| {
        line_of(h).0 == "あいうえお"
            && shown_surface(h, 0) == Some(0)
            && shown_surface(h, 1) == Some(2100)
            && on(window_state(&h.wiring))
            && script_zorder_of(h).len() == 1
    });
    let first_order = rig.script_zorder();
    assert_ne!(
        char_position(rig.harness(), 1).x,
        char_position(rig.harness(), 0).x,
        "前提: 2 人の窓は別の所に在る"
    );
    rig.until_talk_ends(1, START_MS + 1_000);
    let line = rig.line();
    assert_eq!((rig.revealed(), rig.balloon_shown()), (5, Some(true)));

    // 台詞の待ち時間の半ばに流す（台詞の終わりから数え続けると、下の「直前」より前に隠れる）。
    let restack_ms = START_MS + 2_500;
    rig.step_at(restack_ms);
    rig.send_script(concat!(
        r"\C\1\s[10]\![move,--X=0,--Y=0,--time=0,--base=0,--base-offset=left.top,",
        r"--move-offset=left.top,--option=ignore-sticky-window]\0\![reset,zorder]",
        r"\![set,zorder,s0,b0,s1]\![set,windowstate,!stayontop]",
        r"\![get,property,OnPastaShellScale,currentghost.scope(0).scaling,",
        r"currentghost.scope(0).currentmonitor.dpi]\e",
    ));
    rig.until_talk_ends(2, restack_ms);
    rig.until("重ね直しの指令", |h| {
        matches!(shown_surface(h, 1), Some(2110 | 2210))
            && char_position(h, 1).x == char_position(h, 0).x
            && script_zorder_of(h) != first_order
            && !on(window_state(&h.wiring))
            && h.shiori_handle.non_status_calls().iter().any(
                |c| matches!(c, RecordedCall::Get { id, references } if id == EVENT && references.len() == 2),
            )
    });
    let order = rig.script_zorder();
    assert_eq!(order.len(), 1, "{order:?}");
    assert_eq!(
        order[0].iter().filter(|w| *w != "b1").collect::<Vec<_>>(),
        ["s0", "b0", "s1"],
        "書いた順（`b1` は書かれていないので補われる）"
    );

    for at in [restack_ms, restack_ms + WAIT_MS - 1] {
        rig.step_at(at);
        assert_eq!(rig.balloon_shown(), Some(true), "{at}");
        assert_eq!((rig.line(), rig.revealed()), (line.clone(), 5), "{at}");
    }
    rig.step_at(restack_ms + WAIT_MS);
    assert_eq!(rig.balloon_shown(), Some(false), "ちょうどで隠れる");

    rig.shutdown();
}

/// 台詞の 5 字目まで現れた所で `\CXX` を流すと、現れた 5 字と `XX` だけが残る。前の字は時刻が変わらず、
/// 残りの字は、元の台詞が終わる時刻を過ぎても出てこない。
#[test]
fn append_during_a_line_keeps_only_the_revealed_glyphs_and_the_added_ones() {
    let mut rig = ScriptRig::boot(|shiori| shiori);
    rig.send_script(r"\0\s[0]ABCDEFGHIJ\e");
    rig.until("台詞の字", |h| line_of(h).0 == "ABCDEFGHIJ");
    let (_, before) = rig.line();
    assert_eq!(
        before[9] - before[4],
        delta_ms(250),
        "前提: 字の間隔は 50 ms"
    );

    let cut_ms = START_MS + (before[4] - at_ms(START_MS)).as_ticks() / 10_000 + 20;
    rig.step_at(cut_ms);
    assert_eq!((rig.revealed(), rig.balloon_shown()), (5, Some(true)));
    assert_eq!(rig.harness().wiring.talk_ends, 0, "前提: 台詞は再生の途中");

    rig.send_script(r"\CXX\e");
    rig.until("足した字", |h| line_of(h).0.ends_with("XX"));
    let (text, times) = rig.line();
    assert_eq!(text, "ABCDEXX");
    assert_eq!(times[..5], before[..5], "現れた字は現れ直さない");
    assert!(
        times[5] >= at_ms(cut_ms) && times[6] - times[5] == delta_ms(50),
        "足した字は追記の始まりから 1 字ずつ: {times:?}"
    );
    assert_eq!(rig.balloon_shown(), Some(true), "追記の始まりで隠れない");

    rig.until_talk_ends(2, cut_ms + 1_000);
    assert_eq!(rig.line(), (text, times));
    assert_eq!((rig.revealed(), rig.balloon_shown()), (7, Some(true)));

    rig.shutdown();
}
