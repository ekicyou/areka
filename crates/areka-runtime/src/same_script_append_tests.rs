//! 前の台詞と書き足しの台本（`\C`）の合図を 1 本の列にして文字の層と口パクの両方へ流すと、口の再生の
//! 始まりが字の現れる時刻と等しい。
//!
//! 両方の台本を本物の再生機で刻んだ列を使う。口パクが持つ字の列は外から読めないので、表示の指令の
//! 口のコマから始まりを逆算する（[`mouth_starts`]）。

use dola::TimePoint;
use dola::time::testing::at_ms;

use crate::same_script_test_support::{
    Frontend, Played, STEP, SerikoLooks, grid, mouth_starts, play, run_frontend, seriko_at,
};

/// 前の台詞の起点。10 字が 50 ms ごとに現れる。
const ORIGIN: i64 = 1_000;
const LINE: &str = r"\0\s[0]あいうえおかきくけこ\e";
/// 待ちを挟む書き足し。頭の待ちは、前の台詞の最後の口（30 ms）の再生に足した字が埋もれないように置く。
const ADDED: &str = r"\C\_w[35]さし\_w[120]すせ\e";
/// 足した 4 字が現れる時刻（書き足しの始まりから）。
const ADDED_AFTER: [i64; 4] = [35, 85, 255, 305];
/// どちらの字も現れ終わった時刻。
const LAST: i64 = 2_300;

/// 前の台詞を、`append_at` の前の刻みで中断する（終わっていればそのまま）。書き足しは `append_at` に始まる。
fn line_then_append(append_at: i64) -> [Played; 2] {
    let last_tick = append_at - (append_at - ORIGIN) % STEP;
    [
        play(LINE, ORIGIN, ORIGIN, &[], Some(last_tick)),
        play(ADDED, append_at, append_at, &[], None),
    ]
}

/// 2 つの列を、出た順の 1 本にする。
fn joined([line, added]: [Played; 2]) -> Played {
    let end = added.end;
    let items = line.items.into_iter().chain(added.items).collect();
    Played { items, end }
}

/// 時刻どおりに受けた口パクの、口の再生の始まり。
fn mouths(played: &Played) -> Vec<TimePoint> {
    let ticks = grid(ORIGIN, LAST, STEP);
    let looks: SerikoLooks = grid(ORIGIN, LAST, 5)
        .into_iter()
        .map(|t| (t, seriko_at(played, &ticks, t)))
        .collect();
    mouth_starts(&looks)
}

fn times(ms: &[i64]) -> Vec<TimePoint> {
    ms.iter().copied().map(at_ms).collect()
}

/// 字の現れる途中（1110）・字の現れるちょうど（1100）・台詞の終わった後（1700）の書き足しのどれでも、
/// 残った字と足した字の全部で、口の始まりと字の時刻が等しい。
#[test]
fn mouth_starts_match_the_glyph_times_after_an_append() {
    let line: Vec<i64> = (0..10).map(|i| ORIGIN + 50 * i).collect();
    for (append_at, kept) in [(1_110, 3), (1_100, 3), (1_700, 10)] {
        let played = joined(line_then_append(append_at));
        let last = at_ms(LAST);
        let looks = run_frontend(
            &played,
            &grid(ORIGIN, LAST, 5),
            false,
            std::slice::from_ref(&last),
        );
        let added = ADDED_AFTER.map(|after| append_at + after);
        let want = times(&[&line[..kept], &added].concat());
        assert_eq!(looks[&last].reveal_times(), want, "字の時刻（{append_at}）");
        assert_eq!(mouths(&played), want, "口の始まり（{append_at}）");
    }
}

/// 書き足しの合図が遅れて届き、その発火時刻より後の字を画面に見せた後なら、文字の層は見せた字を残す。
/// 口パクは残さないので前の字は比べず、足した字の時刻だけが口の始まりと等しい。
#[test]
fn mouth_starts_match_the_added_glyphs_when_the_append_arrives_late() {
    const APPEND_AT: i64 = 1_110;
    let [line, added] = line_then_append(APPEND_AT);
    let mut front = Frontend::new();
    for (at, item) in &line.items {
        front.deliver(*at, item);
    }
    assert_eq!(
        front.frame(at_ms(1_160)).glyphs,
        4,
        "前提: 1150 の字も見せた"
    );
    for (at, item) in &added.items {
        front.deliver(*at, item);
    }
    let look = front.frame(at_ms(LAST));

    let want = times(&ADDED_AFTER.map(|after| APPEND_AT + after));
    let glyphs = look.reveal_times();
    assert_eq!(
        glyphs.len(),
        4 + want.len(),
        "見せた 4 字は残る: {glyphs:?}"
    );
    assert_eq!(glyphs[4..], want, "足した字の時刻");
    let mouths = mouths(&joined([line, added]));
    assert_eq!(mouths[mouths.len() - want.len()..], want, "足した字の口");
}
