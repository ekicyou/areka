//! 後始末と OS のセッションの終了が共有する起動中の印の判定。

use areka_placement::seat::GhostSeatId;

use crate::app_exit;
use crate::seat_roster::{FinishOutcome, SeatRoster};

/// 起動中の印の判定の材料（`run()` の後に組み、降ろした後に [`settle_session_mark`] へ渡す）。
pub struct MarkInputs {
    /// 記憶の置き場（App スコープ）。
    pub app_profile_dir: std::path::PathBuf,
    /// 起動の文脈の argv の旗。
    pub argv_session: bool,
    /// 最初に終了を指示した出所（無ければ `None`）。
    pub first: Option<app_exit::ExitOrigin>,
    /// 最初の起動が LogSink へ倒れたか（倒れた先の成否を問わない）。
    pub logsink_fallback: bool,
}

/// 降ろした結果（`fn main` の後始末と OS のセッションの終了が組む）。
#[derive(Debug, Clone)]
pub struct Teardown {
    /// メッセージループ（`run()`）が成功したか。
    pub run_ok: bool,
    /// きれいに降りなかった席と理由の語（降ろしの失敗・上限での打ち切り）。
    pub unclean: Vec<(GhostSeatId, &'static str)>,
}

/// きれいな終わりの判定の結論。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkVerdict {
    /// きれいに終わった＝印を消す。
    Clear,
    /// きれいに終わらなかった＝印を残す（理由は記録の `reason`）。
    Keep(&'static str),
    /// argv で始まったプロセス＝印に触れない。
    Untouched,
}

/// アプリ全体のきれいな終わりの判定（後始末と OS のセッションの終了が共有する唯一の判定）。
///
/// 時系列で最初に起きた理由を採る。上から順に: argv で始まったプロセスは触らない → どれかの席が
/// LogSink へ倒れた → 最初の出所が無い → 出所が失敗（SHIORI の失敗・既定へ戻せない致命）→ `run()` の
/// 失敗 → それ以外は消す（席ごとの降ろしの失敗と打ち切りは [`settle_session_mark`] が席の項目だけを残す）。出所は網羅の match で見るので、出所を足すとこの判定の漏れがコンパイルで止まる。
/// 名前は見ないので、倒れたのが既定ゴースト自身でも同じく残す。
pub fn session_mark_verdict(
    first: Option<&app_exit::ExitOrigin>,
    argv_session: bool,
    logsink_fallback: bool,
    run_ok: bool,
) -> MarkVerdict {
    use app_exit::ExitOrigin;
    use areka_kanade::KanadeStopCause;
    if argv_session {
        return MarkVerdict::Untouched;
    }
    if logsink_fallback {
        return MarkVerdict::Keep("logsink_fallback");
    }
    let Some(first) = first else {
        return MarkVerdict::Keep("no_exit_origin");
    };
    match first {
        ExitOrigin::KanadeStopped(KanadeStopCause::Fault(_)) => return MarkVerdict::Keep("fault"),
        ExitOrigin::GhostFallbackFailed(_) => return MarkVerdict::Keep("switch_fatal"),
        ExitOrigin::KanadeStopped(
            KanadeStopCause::Quit
            | KanadeStopCause::Forced
            | KanadeStopCause::CloseSilent
            | KanadeStopCause::DeadlineExceeded,
        )
        | ExitOrigin::Escape
        | ExitOrigin::Smoke
        | ExitOrigin::OsClose
        | ExitOrigin::SessionEnd
        | ExitOrigin::MemoryWriteFailed(_) => {}
    }
    if !run_ok {
        return MarkVerdict::Keep("run_failed");
    }
    MarkVerdict::Clear
}

/// 降ろした後の印の始末: アプリ全体の判定と席ごとのきれいでない降り方を名簿の終わりの書き方へ渡し、
/// 印が空になれば `info!(session_mark_cleared)`、残れば理由つきの `info!(session_mark_kept)`
/// （`boot_resolve::keep_session_mark`）、読み取りだけで落ちた席が無ければ
/// `info!(session_mark_clear_withheld)`、argv なら `debug!` だけ。名簿が無ければ（起動の文脈の無い
/// World）印を丸ごと消すか残す。呼ぶのはゴーストの実行系が 0 の時点だけ。印を書けなかった失敗は組の
/// 2 つ目で返す（記録済み）。
pub fn settle_session_mark(
    mark: &MarkInputs,
    end: &Teardown,
    roster: Option<&mut SeatRoster>,
) -> (MarkVerdict, Option<areka_sylphya::PersistFailure>) {
    use crate::boot_resolve;
    let verdict = session_mark_verdict(
        mark.first.as_ref(),
        mark.argv_session,
        mark.logsink_fallback,
        end.run_ok,
    );
    let dir = &mark.app_profile_dir;
    let first = mark.first.as_ref();
    let failed = match (verdict, roster) {
        (MarkVerdict::Untouched, _) => {
            tracing::debug!(
                event = "session_mark_untouched_argv",
                "[session_mark] argv で始まったプロセスなので起動中の印に触れません"
            );
            None
        }
        (MarkVerdict::Keep(reason), roster) => {
            let failed = roster.and_then(|roster| {
                roster
                    .finish(
                        dir,
                        &FinishOutcome {
                            app_keep: Some(reason),
                            unclean_seats: Vec::new(),
                        },
                    )
                    .err()
            });
            boot_resolve::keep_session_mark(dir, reason, first);
            failed
        }
        (MarkVerdict::Clear, Some(roster)) => {
            let outcome = FinishOutcome {
                app_keep: None,
                unclean_seats: end.unclean.iter().map(|&(seat, _)| seat).collect(),
            };
            let failed = roster.finish(dir, &outcome).err();
            if failed.is_none() {
                let withheld = areka_sylphya::persist::withhold::withholds(dir);
                if withheld && end.unclean.is_empty() {
                    tracing::info!(
                        event = "session_mark_clear_withheld",
                        "[session_mark] 読み取りだけなので、起動中の印に触れていません"
                    );
                } else if withheld || boot_resolve::read_session_mark(dir).is_some() {
                    let reason = end.unclean.first().map_or("seat_fallen", |&(_, r)| r);
                    boot_resolve::keep_session_mark(dir, reason, first);
                } else {
                    tracing::info!(
                        event = "session_mark_cleared",
                        "[session_mark] きれいに終わったので起動中の印を消しました"
                    );
                }
            }
            failed
        }
        (MarkVerdict::Clear, None) => match end.unclean.first() {
            None => boot_resolve::clear_session_mark(dir).err(),
            Some(&(_, reason)) => {
                boot_resolve::keep_session_mark(dir, reason, first);
                None
            }
        },
    };
    (verdict, failed)
}

#[cfg(test)]
#[path = "session_mark_tests.rs"]
mod tests;
