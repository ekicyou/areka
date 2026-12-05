//! 読み取りだけの走りの、起動中の印の 3 つの書き手と後始末の記録。
//!
//! プロセスに 1 つの状態は `withhold_everything` を呼ばず、試験ごとの根に立てた
//! `WithholdGuard` だけで控える。根はワークツリーの `target\` の下だけ。

use areka_sylphya::persist::withhold::WithholdGuard;
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::boot_resolve_tests::{count_event, events_named};
use super::*;
use crate::readonly::tests::tree;

/// 根の取っ手の下で、名簿の書き込み（起こす前の追加・切替の書き換え）と印の消去は成功を返し、
/// 書いたときの記録を出さず、控えたときの記録を出し、置き場に何も作らない。
#[test]
fn mark_writers_withhold_under_the_guard() {
    let tmp = TempPath::under_target("mark-readonly-writers");
    let app = tmp.child("app");
    let _guard = WithholdGuard::under(&app);
    let seat = crate::seat_roster::tests::seats(1)[0];
    let mut roster = crate::seat_roster::SeatRoster::new(true);

    let (results, events) = capture(|| {
        let added = roster.add(&app, "動いている子");
        roster.bind("動いている子", seat);
        (
            added,
            roster.replace(&app, seat, "切替先"),
            clear_session_mark(&app),
        )
    });
    assert!(
        results.0.is_ok() && results.1.is_ok() && results.2.is_ok(),
        "{results:?}"
    );
    let counts: Vec<(&str, usize)> = [
        "roster_written",
        "session_mark_cleared",
        "roster_withheld",
        "session_mark_clear_withheld",
    ]
    .into_iter()
    .map(|e| (e, count_event(&events, e)))
    .collect();
    assert_eq!(
        counts,
        vec![
            ("roster_written", 0),
            ("session_mark_cleared", 0),
            ("roster_withheld", 2),
            ("session_mark_clear_withheld", 1),
        ]
    );
    assert!(!app.exists(), "置き場は作られない");
}

/// 前のふつうの走りの印を植えると、読み手がその印を読み、後始末の後もファイルの印が同じ。
#[test]
fn planted_mark_is_read_and_file_stays_after_cleanup() {
    let tmp = TempPath::under_target("mark-readonly-planted");
    let app = tmp.child("app");
    seed_session_mark(&app, "前の子").expect("ふつうの走りで印を書く");
    let before = tree(&app);

    let _guard = WithholdGuard::under(&app);
    assert_eq!(read_session_mark(&app), Some("前の子".to_owned()));
    let seat = crate::seat_roster::tests::seats(1)[0];
    let mut roster = crate::seat_roster::SeatRoster::new(true);
    roster.add(&app, "今の子").expect("控える");
    roster.bind("今の子", seat);
    roster.replace(&app, seat, "切替先").expect("控える");
    clear_session_mark(&app).expect("控える");
    keep_session_mark(&app, "run_failed", None);
    drop(_guard);

    assert_eq!(tree(&app), before, "置き場の木と中身は前のまま");
    assert_eq!(read_session_mark(&app), Some("前の子".to_owned()));
}

/// きれいに終わらなかった後始末は、読み取りだけの文を `readonly = true` で 1 件だけ出し、
/// 控えの印で次の起動を予告しない。
#[test]
fn keep_mark_says_readonly_without_foretelling() {
    let tmp = TempPath::under_target("mark-readonly-keep");
    let app = tmp.child("app");
    let _guard = WithholdGuard::under(&app);
    seed_session_mark(&app, "動いている子").expect("控える");

    let ((), events) = capture(|| keep_session_mark(&app, "run_failed", None));
    let kept = events_named(&events, "session_mark_kept");
    assert_eq!(kept.len(), 1, "{events:?}");
    assert_eq!(kept[0].field("readonly"), Some("true"));
    let text = kept[0].message();
    assert!(text.contains("読み取りだけ"), "{text}");
    assert!(!text.contains("Ref6/7 付き"), "{text}");
}
