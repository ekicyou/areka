//! 追記の始まり（`\C`）を、台本から行の列まで本番の経路で流す検査。
//!
//! 決まった字幅（`FixedMetrics`・字の丈 20＝全角 1 字 20）で、GPU なしに行の列を取る。前の台詞は
//! 途中で止めてから追記の台本を流す。

use areka_parsers::balloon::BalloonModel;
use areka_sakura::contract::{ActorKey, CueCommand, TalkCue};
use dola::time::testing::{at_ms, ms};
use dola::{TimePoint, TimeSpan};
use tracing::Level;

use crate::actor::lookahead_tests::{
    ANCHOR, Delivery, EMO2_BOOT_TALK, NINE_WIDE, Rig, Talk, budoux_model, cells,
    char_by_char_model, show,
};
use crate::actor::test_support::{capture_checked, level_count, pump_until_idle};
use crate::layout::VisibleWindow;
use crate::place::PlaceKey;
use crate::region::ScaleContract;
use crate::scroll_marker::{PlaceScroll, window_for};
use crate::state::TextItem;

/// 追記の台本の始まり。前の台詞の字がとうに出終わる時刻より後。
const NEXT: TimePoint = at_ms(150_000);
/// その次の追記の台本の始まり。
const THIRD: TimePoint = at_ms(200_000);

fn place(actor: &str) -> PlaceKey {
    PlaceKey::balloon(&ActorKey::from(actor))
}

/// 台本を流し始め、最初の `count` 個の判定の時刻まで届けて止める。止めた時の行を返す。
fn play_until(
    rig: &Rig,
    script: &str,
    anchor: TimePoint,
    key: &PlaceKey,
    count: usize,
) -> Vec<Vec<String>> {
    let mut talk = rig.play(script, anchor, Delivery::Staged);
    let mut rows = Vec::new();
    for t in talk.times.clone().into_iter().take(count) {
        talk.tick(t);
        rows = rig.rows(key, talk.at(t));
    }
    stop(talk);
    rows
}

/// 台本を最後まで届ける。段階ごとに、前からある字 `before` が動かないことを確かめる。
fn play_out(rig: &Rig, mut talk: Talk, key: &PlaceKey, before: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for t in talk.times.clone() {
        talk.tick(t);
        rows = rig.rows(key, talk.at(t));
        assert_kept(before, &rows);
    }
    stop(talk);
    rows
}

/// 再生機を落とす（本番の中断・終わりと同じく、受け口がトークの終わりを送る）。
fn stop(talk: Talk) {
    drop(talk);
    pump_until_idle();
}

/// `before` の字がどれも、`after` の同じ行の同じ番目に残っている。
fn assert_kept(before: &[Vec<String>], after: &[Vec<String>]) {
    let (was, now) = (cells(before), cells(after));
    assert!(
        now.starts_with(&was),
        "見えていた字が動いたか消えた: {:?} → {:?}",
        show(before),
        show(after)
    );
}

/// 場所の最後の境目の残り（字と、字の丈）。
fn last_tail(rig: &Rig, key: &PlaceKey) -> Vec<(String, f32)> {
    let rt = rig.runtime.borrow();
    let state = rt.state().place_state(key).expect("場所がある");
    let tail = state
        .items()
        .iter()
        .rev()
        .find_map(|item| match item {
            TextItem::Seam { tail } => Some(tail.clone()),
            _ => None,
        })
        .expect("境目がある");
    tail.iter()
        .map(|(text, id)| {
            let look = state.styles().resolve(*id, &state.look_layers().default);
            (text.to_string(), look.height)
        })
        .collect()
}

fn rev(rig: &Rig) -> u64 {
    rig.runtime.borrow().lookahead_rev
}

/// 塊「‥‥ええと、」は 3 つの合図に分かれて届き、行に収まらないので 2 行目から始まる。最初の
/// 「‥」だけが出た所で止めて書き足しても、「‥」は 2 行目の頭に残る（全文を先に替えたり残りを
/// 届いた字だけから取ったりすると 1 行目へ移る）。
#[test]
fn a_talk_cut_inside_a_chunk_keeps_its_rows_from_the_preview_through_the_added_text() {
    let mut rig = Rig::new();
    rig.attach("1", &budoux_model(), NINE_WIDE);
    let key = place("1");
    let ((), events) = capture_checked(|| {
        let shown = play_until(&rig, EMO2_BOOT_TALK, ANCHOR, &key, 4);
        assert_eq!(show(&shown), ["イイジャン！", "‥"], "前提: 止めた所");

        let installed = rev(&rig);
        let mut next = rig.play("\\C\\1はい", NEXT, Delivery::Staged);
        for late in [0, 16, 33] {
            assert_eq!(
                rig.rows(&key, NEXT + ms(late)),
                shown,
                "合図が届くまでのフレーム（{late}ms）"
            );
        }
        assert_eq!(rev(&rig), installed, "届いた時点では全文を替えない");

        // 途中で装着し直しても、合図が届くまでは前の台詞の全文のまま。
        rig.attach("1", &budoux_model(), NINE_WIDE);
        assert_eq!(rig.rows(&key, NEXT + ms(40)), shown, "装着し直した後");

        let before_cue = rev(&rig);
        next.tick(TimeSpan::ZERO);
        assert_kept(&shown, &rig.rows(&key, NEXT + ms(50)));
        assert_eq!(rev(&rig), before_cue + 1, "合図の直後に 1 回だけ作り直す");

        let end = play_out(&rig, next, &key, &shown);
        assert_eq!(show(&end), ["イイジャン！", "‥はい"]);
    });
    assert_eq!(level_count(&events, Level::WARN), 0, "{events:?}");
    let tail: String = last_tail(&rig, &key).into_iter().map(|(t, _)| t).collect();
    assert_eq!(tail, "‥ええと、", "残りは区間の全文から取る");
}

/// 字の無い追記では、行も字の時刻も変わらない。その後の追記でも警告は出ない。
#[test]
fn an_append_without_text_changes_no_row() {
    let mut rig = Rig::new();
    rig.attach("1", &budoux_model(), NINE_WIDE);
    let key = place("1");
    let ((), events) = capture_checked(|| {
        let shown = play_until(&rig, EMO2_BOOT_TALK, ANCHOR, &key, 4);
        let times = |rig: &Rig| {
            let rt = rig.runtime.borrow();
            let state = rt.state().place_state(&key).expect("場所がある");
            state.reveal().times().to_vec()
        };
        let before = times(&rig);
        let talk = rig.play("\\C\\1\\s[10]\\e", NEXT, Delivery::Staged);
        assert_eq!(play_out(&rig, talk, &key, &shown), shown);
        assert_eq!(times(&rig), before);

        let talk = rig.play("\\C\\1はい", THIRD, Delivery::Staged);
        let end = play_out(&rig, talk, &key, &shown);
        assert_eq!(show(&end), ["イイジャン！", "‥はい"]);
    });
    assert_eq!(level_count(&events, Level::WARN), 0, "{events:?}");
}

/// 追記の台本も塊の途中で止め、もう 1 度書き足す。
#[test]
fn a_second_append_after_a_mid_chunk_cut_keeps_both_earlier_talks() {
    let mut rig = Rig::new();
    rig.attach("1", &budoux_model(), NINE_WIDE);
    let key = place("1");
    let ((), events) = capture_checked(|| {
        let first = play_until(&rig, EMO2_BOOT_TALK, ANCHOR, &key, 4);
        let second = play_until(
            &rig,
            "\\C\\1イイジャン！\\_w[450]‥\\_w[150]‥\\_w[150]ええと、",
            NEXT,
            &key,
            4,
        );
        assert_eq!(
            show(&second),
            ["イイジャン！", "‥イイジャン！", "‥"],
            "前提: 2 本目も塊の途中で止まる"
        );
        assert_kept(&first, &second);
        let talk = rig.play("\\C\\1はい", THIRD, Delivery::Staged);
        assert_eq!(rig.rows(&key, THIRD), second, "3 本目の合図の前");
        let end = play_out(&rig, talk, &key, &second);
        assert_eq!(show(&end), ["イイジャン！", "‥イイジャン！", "‥はい"]);
    });
    assert_eq!(level_count(&events, Level::WARN), 0, "{events:?}");
}

/// 字は 50ms ごとに現れる。合図の時刻は 110ms、届くのは 2 フレーム後で、その間に 4 字目（150ms）を
/// 見せている。5 字目（200ms）は、合図を当てるフレームの時刻には来ているが、まだ見せていない。
#[test]
fn glyphs_shown_before_a_late_cue_arrives_are_not_taken_back() {
    let mut rig = Rig::new();
    rig.attach("0", &budoux_model(), NINE_WIDE);
    let key = place("0");
    let mut first = rig.play("\\0あいうえおかきく", ANCHOR, Delivery::Staged);
    first.tick(TimeSpan::ZERO);
    let text = |at: u32| show(&rig.rows(&key, ANCHOR + ms(at))).concat();
    assert_eq!(text(100), "あいう", "前提: 1 字 50ms");
    stop(first);

    let mut next = rig.play("\\Cん", ANCHOR + ms(110), Delivery::Staged);
    assert_eq!(text(126), "あいう");
    assert_eq!(text(160), "あいうえ");
    next.tick(TimeSpan::ZERO);
    assert_eq!(
        text(205),
        "あいうえん",
        "見せた 4 字目は残り、5 字目は出ない"
    );

    let rt = rig.runtime.borrow();
    let state = rt.state().place_state(&key).expect("場所がある");
    assert_eq!(
        state.reveal().times()[3..],
        [ANCHOR + ms(110); 2],
        "見せた字は合図の時刻に合わせ、足した字は合図の時刻から現れる"
    );
}

/// 塊「天気ですね」の後ろの 4 字は小さい字で、まだ届いていない。書き足す字が別の大きさを
/// 使っても、残りは小さい字のまま測られ、「天」は 1 行目に残る。
#[test]
fn the_rest_is_measured_with_its_own_look_after_the_added_text_brings_another() {
    let mut rig = Rig::new();
    rig.attach("0", &budoux_model(), NINE_WIDE);
    let key = place("0");
    let ((), events) = capture_checked(|| {
        let mut first = rig.play(
            "\\0今日はいい天\\f[height,10]気ですね",
            ANCHOR,
            Delivery::Staged,
        );
        first.tick(TimeSpan::ZERO);
        let shown = rig.rows(&key, ANCHOR + ms(299));
        assert_eq!(show(&shown), ["今日はいい天"]);
        stop(first);

        let next = rig.play("\\C\\f[height,30]大", NEXT, Delivery::Staged);
        let end = play_out(&rig, next, &key, &shown);
        assert_eq!(show(&end), ["今日はいい天大"]);
    });
    assert_eq!(level_count(&events, Level::WARN), 0, "{events:?}");
    let small = |s: &str| (s.to_owned(), 10.0);
    assert_eq!(
        last_tail(&rig, &key),
        [small("気"), small("で"), small("す"), small("ね")]
    );
}

/// 届いた字が全文と食い違う場所は全文で配置していないので、残りも届いた字から取る。
#[test]
fn the_rest_comes_from_the_arrived_text_where_the_full_text_is_not_in_use() {
    let mut rig = Rig::new();
    rig.attach("0", &budoux_model(), NINE_WIDE);
    let key = place("0");
    let mut first = rig.play("\\0あいう\\_w[500]かき", ANCHOR, Delivery::Staged);
    first.tick(TimeSpan::ZERO);
    rig.emit(TalkCue::scheduled(
        ANCHOR,
        ms(150),
        ActorKey::from("0"),
        CueCommand::Text("さし".into()),
        ms(100),
    ));
    rig.rows(&key, ANCHOR + ms(60));
    stop(first);
    let mut next = rig.play("\\C", ANCHOR + ms(60), Delivery::Staged);
    next.tick(TimeSpan::ZERO);
    rig.rows(&key, ANCHOR + ms(151));
    let tail: String = last_tail(&rig, &key).into_iter().map(|(t, _)| t).collect();
    assert_eq!(tail, "うさし");
}

/// あふれたら、前の台詞と足した字を 1 本の台本で書いたときと同じ行の列・同じ送りになる。
#[test]
fn overflowing_text_scrolls_as_one_run_with_the_previous_talk() {
    // 行送り 22（字 20 ＋ 行間 2）で 3 行が入る高さ。
    let image = (NINE_WIDE.0, 70);
    let key = place("0");
    let last = at_ms(300_000);
    let run = |model: &BalloonModel, scripts: &[&str]| {
        let mut rig = Rig::new();
        rig.attach("0", model, image);
        for (i, script) in scripts.iter().enumerate() {
            let anchor = ANCHOR + ms(50_000 * i as u32);
            let mut talk = rig.play(script, anchor, Delivery::Staged);
            for t in talk.times.clone() {
                talk.tick(t);
                rig.rows(&key, talk.at(t));
            }
            stop(talk);
        }
        let lines = rig.lines(&key, last);
        let rt = rig.runtime.borrow();
        let input = &rt.layout_input[&key];
        let (window, _) = window_for(
            &lines,
            &input.region,
            input.mode,
            &mut PlaceScroll::default(),
            &ScaleContract::new(1.0, None),
        );
        (lines, window)
    };
    for model in [char_by_char_model(), budoux_model()] {
        let (before, still) = run(&model, &["\\0一\\n二\\n三"]);
        assert_eq!((before.len(), still.first_visible_line), (3, 0), "前提");

        let (lines, window) = run(&model, &["\\0一\\n二\\n三", "\\C四\\n五"]);
        let rows: Vec<String> = lines
            .iter()
            .map(|l| l.glyphs.iter().map(|g| &*g.text).collect())
            .collect();
        assert_eq!(rows, ["一", "二", "三四", "五"]);
        assert_eq!(
            window.first_visible_line, 1,
            "古い 1 行だけが送られ、前の台詞の残りと足した字が並ぶ"
        );
        let whole: (_, VisibleWindow) = run(&model, &["\\0一\\n二\\n三四\\n五"]);
        assert_eq!((lines, window), whole);
    }
}
