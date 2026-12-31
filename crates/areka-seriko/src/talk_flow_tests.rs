//! 字が 1 つずつ現れている途中に当たる流れの `\s` の決定論テスト（字の場所の分かれ目・時刻・序数）。

use areka_emo_compose::{SurfaceKeyOutcome, TextPlace};
use dola::time::testing::{at_ms, ms};

use super::place_tests::routing;
use super::*;

/// 面 10（箱 `fuda`）と面 0（箱なし）。
const BOX: SurfaceKeyOutcome = SurfaceKeyOutcome::Show(10);
const PLAIN: SurfaceKeyOutcome = SurfaceKeyOutcome::Show(0);

/// 字の列を「時刻と、箱なら `b`・普通のバルーンなら `-`」で並べる。
fn show(feed: &TalkFeed) -> String {
    let glyphs = feed.glyphs.iter().map(|&(t, place, _)| {
        let mark = match feed.places[place].0 {
            TextPlace::Balloon => '-',
            TextPlace::Box(_) => 'b',
        };
        format!("{}{mark}", (t - at_ms(0)).as_ticks() / 10_000)
    });
    glyphs.collect::<Vec<_>>().join(" ")
}

/// `at` より前に現れた字は残り、後の字とちょうどの字は移る。時刻と序数は動かず、続きの塊は移った字に続く。
#[test]
fn the_rest_of_a_run_moves_and_keeps_its_times() {
    let routing = routing();
    for (at, want) in [
        (0, "0b 50b 100b 150b"),
        (30, "0- 50b 100b 150b"),
        (50, "0- 50b 100b 150b"),
        (51, "0- 50- 100b 150b"),
        (150, "0- 50- 100- 150b"),
        (151, "0- 50- 100- 150-"),
    ] {
        let mut feed = TalkFeed::default();
        feed.push_text(at_ms(0), ms(200), "あいうえ");
        feed.follow_flow_surface(at_ms(at), &routing, BOX);
        assert_eq!(show(&feed), want, "{at}");
        assert_eq!(feed.revealed_until(at_ms(100)), 3);
        // 続きの「お」を 1 字の間隔より早く送ると、移った字が在るときだけ 200 へ押される。
        feed.push_text(at_ms(190), ms(50), "お");
        let last = if at <= 150 { 200 } else { 190 };
        assert_eq!(feed.time_of(4), Some(at_ms(last)), "{at}");
    }
}

/// 行って戻ると、まだ現れていない字だけが戻り、間に現れた字は残る。
#[test]
fn a_second_flow_surface_brings_back_only_the_rest() {
    let routing = routing();
    let mut feed = TalkFeed::default();
    feed.push_text(at_ms(0), ms(250), "あいうえお");
    feed.follow_flow_surface(at_ms(60), &routing, BOX);
    // 刻みが数え終えた字を刈り込んでも同じ。
    feed.prune_before(3);
    feed.follow_flow_surface(at_ms(160), &routing, PLAIN);
    assert_eq!(show(&feed), "150b 200-");
    // 行き先は普通のバルーン: `\c` は残りの 200 だけを捨てる。
    assert_eq!(feed.restart_chain(at_ms(160)), [4]);
    assert_eq!(show(&feed), "150b");
}

/// 一度に現れる塊と、前の字に押されて遅れた塊では、ちょうどの時刻の字は残る（文字の層と同じ）。
#[test]
fn a_glyph_at_the_very_time_stays_unless_its_chunk_is_on_time() {
    let routing = routing();
    let mut feed = TalkFeed::default();
    feed.push_text(at_ms(0), ms(0), "はい");
    feed.follow_flow_surface(at_ms(0), &routing, BOX);
    assert_eq!(show(&feed), "0- 0-");

    let mut feed = TalkFeed::default();
    feed.push_text(at_ms(0), ms(0), "は");
    feed.push_text(at_ms(0), ms(100), "あい");
    feed.follow_flow_surface(at_ms(50), &routing, BOX);
    assert_eq!(show(&feed), "0- 50- 100b");

    let mut feed = TalkFeed::default();
    feed.push_mark(at_ms(0), ms(0));
    feed.push_text(at_ms(0), ms(100), "あい");
    feed.follow_flow_surface(at_ms(50), &routing, BOX);
    assert_eq!(show(&feed), "50- 100b", "印の後の塊も 1 字ぶん遅れる");

    let mut feed = TalkFeed::default();
    feed.push_text(at_ms(0), ms(150), "あいう");
    feed.restart_all(at_ms(50), &routing);
    feed.follow_flow_surface(at_ms(50), &routing, BOX);
    assert_eq!(show(&feed), "0- 50-", "追記の始まりで残した字は前に在る");
    assert_eq!(feed.revealed_at_event(at_ms(50)), 2, "数えるときも前に在る");
}

/// 後の塊や印がもう届いていても（遅れたフレーム）、ちょうどの時刻の字の側は、その時刻に最後に現れた物の現れ方で決まる
/// （文字の層と同じ）。
#[test]
fn a_later_chunk_does_not_change_which_side_a_glyph_is_on() {
    type Push = fn(&mut TalkFeed);
    let cases: [(Push, i64, &str, u64); 3] = [
        (
            |feed| {
                feed.push_text(at_ms(100), ms(0), "はい");
                feed.push_text(at_ms(150), ms(50), "字");
            },
            100,
            "0- 50- 100- 100- 150b",
            4,
        ),
        (
            |feed| feed.push_text(at_ms(100), ms(0), "はい"),
            50,
            "0- 50b 100b 100b",
            1,
        ),
        (
            |feed| {
                feed.push_mark(at_ms(50), ms(0));
                feed.push_text(at_ms(100), ms(50), "字");
            },
            50,
            "0- 50- 100b",
            2,
        ),
    ];
    for (later, flow, want, counted) in cases {
        let mut feed = TalkFeed::default();
        feed.push_text(at_ms(0), ms(100), "AB");
        later(&mut feed);
        feed.follow_flow_surface(at_ms(flow), &routing(), BOX);
        assert_eq!(
            (show(&feed).as_str(), feed.revealed_at_event(at_ms(flow))),
            (want, counted)
        );
    }
}

/// 行き先がもう替わっていても、数えるのは、ちょうどの時刻に最後に現れた字の側で決まる。
#[test]
fn the_count_before_a_flow_surface_ignores_the_current_destination() {
    let routing = routing();
    for (tied, counted) in [("", 1), ("はい", 4)] {
        let mut feed = TalkFeed::default();
        feed.push_text(at_ms(0), ms(100), "AB");
        feed.push_text(at_ms(50), ms(0), tied);
        feed.follow_surface(&routing, BOX);
        feed.follow_flow_surface(at_ms(50), &routing, PLAIN);
        assert_eq!(feed.revealed_at_event(at_ms(50)), counted, "{tied}");
    }
}

/// `\C`・その最初の字・流れの `\s` が同じ時刻に続いても、`\C` が残した字は動かず、足した字だけが移る。時刻をずらしても、
/// 同じ所に `\s` を書いた主のトークと、字の場所・時刻・数えが同じになる。
#[test]
fn an_append_near_the_flow_surface_matches_the_talk_surface() {
    const ADDED: [&str; 4] = ["x", "y", "z", "w"];
    let routing = routing();
    let run = |append: i64, flow: i64, in_talk: bool| {
        let mut feed = TalkFeed::default();
        feed.push_text(at_ms(0), ms(200), "あいうえ");
        feed.restart_all(at_ms(append), &routing);
        let push = |feed: &mut TalkFeed, at: i64, text: &[&str]| {
            if !text.is_empty() {
                feed.push_text(at_ms(at), ms(50 * text.len() as u32), &text.concat());
            }
        };
        let counted;
        if in_talk {
            // ちょうどの時刻に現れる字は `\s` の後ろに在る。
            let before = (flow - append + 49) / 50;
            let (head, rest) = ADDED.split_at(before as usize);
            push(&mut feed, append, head);
            feed.follow_surface(&routing, BOX);
            counted = feed.revealed_until(at_ms(flow));
            push(&mut feed, append + before * 50, rest);
        } else {
            push(&mut feed, append, &ADDED);
            feed.follow_flow_surface(at_ms(flow), &routing, BOX);
            counted = feed.revealed_at_event(at_ms(flow));
        }
        push(&mut feed, 600, &["末"]);
        (show(&feed), counted)
    };
    assert_eq!(
        run(50, 50, false),
        ("0- 50- 50b 100b 150b 200b 600b".to_owned(), 2)
    );
    for append in (0..=200).step_by(5) {
        for flow in (append..=append + 200).step_by(5) {
            let (flowed, talked) = (run(append, flow, false), run(append, flow, true));
            assert_eq!(flowed, talked, "追記 {append}・流れ {flow}");
        }
    }
}

/// 行き先の替わらない `\s` と、現れ終わった後の `\s` は、字を動かさない。
#[test]
fn nothing_moves_without_a_new_destination_or_a_rest() {
    let routing = routing();
    let mut feed = TalkFeed::default();
    feed.push_text(at_ms(0), ms(100), "あい");
    feed.follow_flow_surface(at_ms(10), &routing, PLAIN);
    feed.follow_flow_surface(at_ms(10), &routing, SurfaceKeyOutcome::Unresolved);
    feed.follow_flow_surface(at_ms(60), &routing, BOX);
    assert_eq!(show(&feed), "0- 50-");
}
