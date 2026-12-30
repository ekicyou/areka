//! 終了の出所と、出所から告知の中身を読む関数。

use areka_kanade::{KanadeStopCause, ShioriFault};
use areka_sylphya::PersistFailure;
use bevy_ecs::prelude::Resource;

/// どの終了操作から来たか（記録の語彙・受け手は分岐しない）。
///
/// `Debug` 出力がそのまま実機ログの検索語になる（`origin=KanadeStopped(Quit)` のように
/// `ghost_quit` の `cause` と同じ語に揃う）。Fault は種類と理由（`String`）を運ぶので `Copy` ではない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitOrigin {
    /// kanade の終了系列の完了（メニューの終了・別れの台詞のあと・中断のあと）。
    KanadeStopped(KanadeStopCause),
    /// 強制退避（Ctrl+Shift+左ダブルクリック）。
    Escape,
    /// smoke の自動終了（`AREKA_APP_SMOKE_EXIT_MS`）。
    Smoke,
    /// kanade 未結線の起動でのゴースト窓への OS の閉鎖要求
    /// （結線済みならゴースト窓の閉鎖要求は `KanadeStopped` 経由で来る）。
    /// 生きた kanade の無い席を閉じて終えたときもこの出所を使う。
    OsClose,
    /// ゴーストの切替の途中で既定ゴーストへ戻せなかった（失敗の中身つき）。
    /// 告知の場面は kanade の停止の Fault と同じ（新しい場面は作らない）。
    GhostFallbackFailed(ShioriFault),
    /// OS のセッションの終了（シャットダウン・再起動・ログオフ＝`WM_ENDSESSION` の wParam が真）。
    /// 窓の手続きの中で後始末まで済ませる（`areka-session` の `session_end::end_session_from`）。失敗の中身は無い。
    SessionEnd,
    /// 記憶を書けなかった（最初の失敗の中身つき）。
    /// 降ろす手順は正規の道を通るので、印の判定では「きれいな終わり」の群に入る。
    MemoryWriteFailed(PersistFailure),
}

/// 最初に終了を指示した出所（World に 1 つ・書き込みは 1 度）。
///
/// 終了の操作 `quit_app` が無ければ挿し、2 度目以降は上書きせず `debug!(event="app_exit_again")` で流す
/// （`AppExit::request_exit` の「最初が勝つ」と同じ規則）。`run()` の後で `main` が読み、
/// [`fault_of`]・[`write_failure_of`] で告知と終了コードを決める。
#[derive(Resource)]
pub struct FirstExit(pub ExitOrigin);

/// SHIORI の失敗の告知を出すか・その失敗の中身。
///
/// 失敗の中身を返すのは「kanade の停止で原因が Fault」と「既定ゴーストへ戻せなかった」だけ
/// （告知の場面はどちらも SHIORI の失敗）。他の停止原因・強制退避・smoke の
/// 自動終了・OS の閉鎖要求・OS のセッションの終了は `None`（告知なし・終了コード 0）。
/// 記憶を書けなかった出所もここでは `None` で、告知と終了コードは [`write_failure_of`] が決める。
pub fn fault_of(origin: &ExitOrigin) -> Option<&ShioriFault> {
    match origin {
        ExitOrigin::KanadeStopped(KanadeStopCause::Fault(f))
        | ExitOrigin::GhostFallbackFailed(f) => Some(f),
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
        | ExitOrigin::MemoryWriteFailed(_) => None,
    }
}

/// 出所が記憶の書き込みの失敗なら中身（網羅の match）。
/// `main` は [`fault_of`] が無くこれが在れば「記憶を書けない」の告知を組み、終了コードを 1 にする。
pub fn write_failure_of(origin: &ExitOrigin) -> Option<&PersistFailure> {
    match origin {
        ExitOrigin::MemoryWriteFailed(f) => Some(f),
        ExitOrigin::KanadeStopped(_)
        | ExitOrigin::Escape
        | ExitOrigin::Smoke
        | ExitOrigin::OsClose
        | ExitOrigin::GhostFallbackFailed(_)
        | ExitOrigin::SessionEnd => None,
    }
}
