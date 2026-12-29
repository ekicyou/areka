//! 起動中の印の判定の表・判定の始末・印を消せないときの告知のテスト。

use temp_path_kit::TempPath;

use super::*;
use crate::boot_resolve::{read_session_mark, seed_session_mark};
use crate::session_end::test_support::fault;
use areka_interface::exit::ExitOrigin;
use areka_kanade::{KanadeStopCause, ShioriFaultKind};
use areka_sylphya::{PersistKey, PersistScope};
use log_capture_kit::capture;

fn kanade_fault() -> ExitOrigin {
    ExitOrigin::KanadeStopped(KanadeStopCause::Fault(fault(
        ShioriFaultKind::ConnectFailed,
    )))
}

/// 降ろした結果（メッセージループの成否・きれいに降りなかった席は無し）。
fn end(run_ok: bool) -> Teardown {
    Teardown {
        run_ok,
        unclean: Vec::new(),
    }
}

/// 時系列で最初の理由を採る。上から順に: argv のセッションは触らない → LogSink へ倒れた →
/// 出所なし → 失敗の出所 → `run()` の失敗 → それ以外は消す。
/// 判定は名前を見ないので、倒れたのが既定ゴースト自身でも同じ行で印が残る。
#[test]
fn session_mark_verdict_table() {
    use KanadeStopCause::{CloseSilent, DeadlineExceeded, Forced, Quit};
    let fatal = ExitOrigin::GhostFallbackFailed(fault(ShioriFaultKind::Internal));
    let clean = [
        ExitOrigin::KanadeStopped(Quit),
        ExitOrigin::KanadeStopped(Forced),
        ExitOrigin::KanadeStopped(CloseSilent),
        ExitOrigin::KanadeStopped(DeadlineExceeded),
        ExitOrigin::Escape,
        ExitOrigin::Smoke,
        ExitOrigin::OsClose,
        ExitOrigin::SessionEnd,
        // 記憶を書けなかった終わりも降ろす手順は正規の道を通る＝消す側。
        ExitOrigin::MemoryWriteFailed(areka_sylphya::PersistFailure {
            scope: PersistScope::App,
            dir: None,
            keys: vec![PersistKey::LastRunning],
            cause: areka_sylphya::PersistFailureCause::NoRoot,
        }),
    ];
    let quit = ExitOrigin::KanadeStopped(Quit);
    let v = session_mark_verdict;

    let mut got: Vec<MarkVerdict> = clean
        .iter()
        .map(|o| v(Some(o), false, false, true))
        .collect();
    let mut want = vec![MarkVerdict::Clear; clean.len()];
    let others = [
        (
            v(Some(&kanade_fault()), false, false, true),
            MarkVerdict::Keep("fault"),
        ),
        (
            v(Some(&fatal), false, false, true),
            MarkVerdict::Keep("switch_fatal"),
        ),
        (
            v(None, false, false, true),
            MarkVerdict::Keep("no_exit_origin"),
        ),
        (
            v(Some(&quit), false, false, false),
            MarkVerdict::Keep("run_failed"),
        ),
        // 失敗の出所は run() の失敗より先に理由になる。
        (
            v(Some(&kanade_fault()), false, false, false),
            MarkVerdict::Keep("fault"),
        ),
        // argv で始まったプロセスは出所・成否によらず触らない（切替の後の致命も）。
        (v(Some(&quit), true, false, true), MarkVerdict::Untouched),
        (v(Some(&fatal), true, false, true), MarkVerdict::Untouched),
        (v(None, true, false, false), MarkVerdict::Untouched),
        // LogSink へ倒れた: 倒れたのが時系列で最初なので倒れた語が勝つ（argv の上書きは先に効く）。
        (
            v(Some(&kanade_fault()), false, true, true),
            MarkVerdict::Keep("logsink_fallback"),
        ),
        (
            v(Some(&fatal), false, true, true),
            MarkVerdict::Keep("logsink_fallback"),
        ),
        (
            v(None, false, true, true),
            MarkVerdict::Keep("logsink_fallback"),
        ),
        (
            v(Some(&quit), false, true, false),
            MarkVerdict::Keep("logsink_fallback"),
        ),
        (v(Some(&quit), true, true, true), MarkVerdict::Untouched),
        (v(None, true, true, false), MarkVerdict::Untouched),
    ];
    for o in &clean {
        for run_ok in [false, true] {
            got.push(v(Some(o), false, true, run_ok));
            want.push(MarkVerdict::Keep("logsink_fallback"));
        }
    }
    for (g, w) in others {
        got.push(g);
        want.push(w);
    }
    assert_eq!(got, want);
}

/// 判定の始末: 消すなら印が消え、残すなら理由つきの `info!(session_mark_kept)`、触らないなら
/// `debug!(session_mark_untouched_argv)`。どれも記憶の置き場の印をそれ以外に変えない。
#[test]
fn settle_session_mark_applies_the_verdict() {
    let tmp = TempPath::new("mark-settle");
    let mut outcomes = Vec::new();
    for (argv_session, first, event) in [
        (false, Some(ExitOrigin::Smoke), "session_mark_cleared"),
        (false, Some(kanade_fault()), "session_mark_kept"),
        (true, Some(ExitOrigin::Smoke), "session_mark_untouched_argv"),
    ] {
        let app_profile_dir = tmp.child(event);
        seed_session_mark(&app_profile_dir, "A").expect("起動中の印を書けない");
        let mark = MarkInputs {
            app_profile_dir: app_profile_dir.clone(),
            argv_session,
            first,
            logsink_fallback: false,
        };
        let (verdict, events) = capture(|| settle_session_mark(&mark, &end(true), None).0);
        let logged = crate::session_end::test_support::levels_of(&events, event);
        let reason =
            crate::session_end::test_support::event_field(&events, "session_mark_kept", "reason");
        outcomes.push((verdict, logged, reason, read_session_mark(&app_profile_dir)));
    }
    assert_eq!(
        outcomes,
        vec![
            (MarkVerdict::Clear, vec![tracing::Level::INFO], None, None),
            (
                MarkVerdict::Keep("fault"),
                vec![tracing::Level::INFO],
                Some("fault".to_owned()),
                Some("A".to_owned())
            ),
            (
                MarkVerdict::Untouched,
                vec![tracing::Level::DEBUG],
                None,
                Some("A".to_owned())
            ),
        ],
        "判定の始末が崩れた（判定・記録の水準の並び・残す理由・印）"
    );
}

/// 終わるときに名簿が印を書けない → 後始末の 2 つ目が失敗・途中の告知が 1 件で `Err`。
#[test]
fn clear_mark_unwritable_tells_running_once() {
    let tmp = TempPath::under_target("mark-write-clear");
    let app = tmp.child("app-profile");
    let mut roster = SeatRoster::new(true);
    roster.add(&app, "A").expect("印を書く");
    roster.bind("A", crate::seat_roster::tests::seats(1)[0]);
    let restore = crate::boot_resolve::boot_resolve_tests::make_memory_read_only(&app);
    let ((verdict, failed), events) = capture(|| {
        settle_session_mark(
            &MarkInputs {
                app_profile_dir: app,
                argv_session: false,
                first: Some(ExitOrigin::Escape),
                logsink_fallback: false,
            },
            &end(true),
            Some(&mut roster),
        )
    });
    restore();
    assert_eq!(verdict, MarkVerdict::Clear);
    assert_eq!(
        crate::session_end::test_support::levels_of(&events, "roster_write_failed"),
        vec![tracing::Level::ERROR],
        "名簿の終わりの書き込みを通る"
    );
    let failed = failed.expect("印を消せない失敗が返る");
    let (told, events) = log_capture_kit::capture(|| {
        crate::write_failure::tell_at_close(None, Some(failed), None, true)
    });
    let alerts = crate::boot_resolve::boot_resolve_tests::events_named(&events, "alert");
    assert_eq!(
        (told.is_err(), alerts.len()),
        (true, 1),
        "(終了コード 1・告知の数): {events:?}"
    );
    let scene = alerts[0].field("scene").unwrap_or_default();
    assert!(
        scene.contains("Running") && scene.contains("LastRunning"),
        "途中の告知で、起動中の印: {scene}"
    );
}
