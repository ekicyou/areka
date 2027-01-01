//! OS のセッションの終了（シャットダウン・再起動・ログオフ）の後始末。
//!
//! `WM_ENDSESSION`（wParam が真）から戻った直後にプロセスは終了させられうるので、`run()` の後の
//! 後始末に頼らず、窓の手続きの中（本体が wintf の `OnSessionEnd` に差した受け手が呼ぶ [`end_session_from`]）で
//! 同期に済ませる: 予約を下ろす → 未処理の運行の通知を捌く → 層の間の知らせを受け手へ渡す → 終了を指示する →
//! ゴーストを「システム」の理由で降ろす → きれいな終わりなら起動中の印を消す → 書いている最中の
//! 背景の仕事を同じ予算の残りで待つ。続きは本体の受け手が、残った知らせを渡し、WinUI3 の部品の土台
//! （reactor のスレッド）を同じ予算の残りで止めてから、[`SessionEndDone::done`] で MAKOTO の DLL が降りるのを
//! 待ち、終わりを記録する（全体で 3 秒）。告知（メッセージボックス）は出さない（OS の終了を塞がない・失敗は記録に残る）。

use std::sync::Arc;
use std::time::{Duration, Instant};

use areka_ghost::MakotoHost;
use areka_kanade::{CloseReason, WaitBudget};
use bevy_ecs::prelude::*;

use crate::exit_wait;
use crate::ghost_quit::run_ghost_quit_phase;
use crate::ghost_seats_shutdown::{shutdown_all_seats, take_seats_for_exit};
use crate::seat_roster::SeatRoster;
use crate::session_mark::{MarkInputs, Teardown, settle_session_mark};
use crate::write_failure;
use areka_interface::boot_context::BootContext;
use areka_interface::exit::{ExitOrigin, FirstExit};
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_placement::seat::{seat_ghost_name, seats_in_map, take_from_seat_map};
use areka_runtime::app_exit::quit_app;
use areka_runtime::layer_notice_drain::drain_layer_notices;

/// OS のセッションの終了を 1 回処理した印（プロセスに高々 1 つ）。`fn main` の後始末はこれを見て
/// 告知も印の判定も行わない。
///
/// 2 通目以降の読み捨ては守りの判定: 本番では最初の受け手の `quit_app` が全ゴースト窓の entity を
/// 破棄するので、残りの窓への `WM_ENDSESSION` は wintf の破棄済みの打ち切りで止まり、ここまで来ない。
#[derive(Resource)]
pub struct SessionEnded;

/// OS のセッションの終了で SHIORI を待つ合計の上限。
/// 後始末に入った時点から数える。
pub const SESSION_END_SHIORI_LIMIT: Duration = Duration::from_secs(3);

/// 降りない MAKOTO の DLL を終わらせる手間を、予算の中に収めるための余り。
const MAKOTO_KILL_MARGIN: Duration = Duration::from_millis(200);

/// 後始末の終わりの記録の材料と、最後に待つ MAKOTO の鎖。
#[must_use = "土台を止めた後に done() で終わりを記録すること"]
pub struct SessionEndDone {
    started: Instant,
    down_ok: bool,
    shiori_cut: bool,
    makoto: Vec<Arc<MakotoHost>>,
    makoto_until: Instant,
}

impl SessionEndDone {
    /// MAKOTO の DLL が降りるのを期限まで待ち（期限を過ぎていれば残りをすぐ終わらせる）、後始末の終わりを
    /// 記録する（所要は予算の出発点から今まで）。
    pub fn done(self) {
        for chain in &self.makoto {
            chain.wait_unloaded(self.makoto_until);
        }
        tracing::info!(
            event = "os_session_end_done",
            ms = self.started.elapsed().as_millis() as u64,
            down_ok = self.down_ok,
            shiori_cut = self.shiori_cut,
            "[session_end] OS のセッションの終了の後始末を済ませた"
        );
    }
}

/// OS のセッションの終了の後始末を済ませ、終わりを記録する値を返す（2 通目以降は何もせず `None`）。
///
/// ゴーストを降ろす待ちと背景の仕事の待ちは、同じ `budget` から数える（足し算にしない）。
/// MAKOTO の DLL が降りるのは、ここでは待たない（降りない DLL が、印の始末と土台の停止の時間を使うため）。
/// 呼び手は戻った後に残りの知らせを取り出し、土台を同じ `budget` で止めてから [`SessionEndDone::done`] を呼ぶ。
///
/// 切替の予約を先に下ろすので、後から届く停止通知が切替先を起こさない。未処理の運行の通知は
/// 予約を外した後に終了の相で捌くので、先に届いていた SHIORI の失敗が最初の出所として勝つ。
/// 捌く前にアプリの終わりの最中を立てる。全部の席のゴーストを（終わりを起こした席を先に、残りを起きた順に）
/// `CloseReason::SystemAll` で同期に降ろし（kanade の強制終了が `OnCloseAll` と `OnClose` を Ref0＝`system` の
/// NOTIFY で送ってから SHIORI を降ろし、記憶を書き出す）、背景で降ろし中の席も待って、SHIORI を待つ合計を
/// 予算の上限（本番は [`SESSION_END_SHIORI_LIMIT`]）に収める（上限に達したら見張りが補助プロセスを終わらせて待ちを解く）。
/// 起動中の印は、アプリ全体の判定と席ごとの結果（打ち切った・降ろせなかった席だけを残す）で決める。
///
/// # join と同期の送信
/// 降ろす処理の join は UI スレッド（この関数を呼ぶ窓の手続きのスレッド）を塞ぎ、その間は
/// 送られてきたメッセージを配らない。それでも止まらない理由:
/// - areka のどのスレッドも UI スレッドの窓へ同期に送らない。ゴーストの実行系（kanade・shiori・
///   dispatcher ほか）から UI への知らせはすべて `mpsc` の送信。shiori のスレッドの
///   `SendMessageTimeoutW` の宛先は 32bit の補助プロセスの message-only 窓（別プロセス）で、
///   補助プロセスからの応答の宛先は shiori のスレッドが持つ親窓。wintf の窓の操作は UI スレッド
///   自身が行い、VSync のスレッドは窓に触らない。標準のツールチップ（wintf の `ecs/tooltip`）
///   への `SendMessageW` も UI スレッドが自分で作った窓宛て＝直接の呼び出し。COM は MTA なので、別スレッドからの呼び出しが
///   メッセージで取り次がれない。したがって join が待つ相手は、UI スレッドを待たない。
/// - 外から UI の窓へ同期に送る相手（IME・シェル・他のアプリ）は送り手の側が待つだけで、join は
///   それに依らないので輪にならない。その送信は後始末から戻った後に返る
///   （`session_end_sync_send_tests.rs` が固定する）。本番ソースの同期の送信の在りかは
///   `log-capture-kit` の `tests/sync_send_guard_test.rs` の許可表が固定する。
/// - 理屈の上で残る唯一の輪は、補助プロセスの中の SHIORI・SAORI が `OnClose` の処理中などに
///   areka の窓へ同期に送る形（UI スレッドの join → kanade → shiori のスレッドの往復 → 補助
///   プロセスの中の送信 → UI スレッド）。この輪は [`SESSION_END_SHIORI_LIMIT`] に達した時点で
///   見張りが補助プロセスを終わらせて切る。
/// - reactor のスレッドから主スレッドへの知らせも `mpsc` の送信と起床の旗で、主スレッドの窓へ
///   同期に送らない。止める待ちは知らせの線の `recv_timeout` で、同じ予算の残りで切れる。
///
/// 所要は `os_session_end_done` の `ms` で実機サインオフで測る。
pub fn end_session_from(world: &mut World, budget: WaitBudget) -> Option<SessionEndDone> {
    if world.contains_resource::<SessionEnded>() {
        tracing::debug!(
            event = "os_session_end_again",
            "[session_end] セッションの終了は処理済み——読み捨てる"
        );
        return None;
    }
    let WaitBudget { started, limit } = budget;
    world.insert_resource(SessionEnded);
    crate::seat_closing::begin_app_ending(world);
    tracing::info!(
        event = "os_session_end_begin",
        "[session_end] OS のセッションの終了: 窓の手続きの中で後始末を済ませる"
    );
    // 背景の仕事の門を閉じる（待っている依頼を捨て、以後は書き始めない・待つのは印の始末の後）。
    let closing = exit_wait::begin_close(world);

    for seat in seats_in_map::<SwitchInFlight>(world) {
        if take_from_seat_map::<SwitchInFlight>(world, seat).is_some() {
            tracing::info!(
                event = "ghost_switch_cancelled",
                reason = "session_end",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                "[session_end] 切替の予約を下ろした（後から届く停止通知で切替先を起こさない）"
            );
        }
    }
    run_ghost_quit_phase(world);
    drain_layer_notices(world);
    quit_app(world, ExitOrigin::SessionEnd);

    // 倒れた旗は全部の席のセッションから、降ろす前に読む。
    let seats = take_seats_for_exit(world);
    let logsink_fallback = seats.iter().any(|s| s.session.seated.logsink_fallback());
    let down = shutdown_all_seats(
        seats,
        CloseReason::SystemAll,
        Some(WaitBudget { started, limit }),
    );
    let down_ok = match &down.result {
        Ok(()) => true,
        Err(err) => {
            tracing::error!(
                event = "os_session_end_down_failed",
                error = %err,
                "[session_end] ゴーストを降ろせなかった——降ろせなかった席を起動中の印に残す（次の起動は Ref6/7 付き）"
            );
            false
        }
    };
    let shiori_cut = down.shiori_cut;
    let reap_failed = crate::seat_closing::wait_reaping(world, budget);

    // 降ろした後（実行系が 0）なので UI スレッドが App スコープへ直接書いてよい。
    let first = world.get_resource::<FirstExit>().map(|f| f.0.clone());
    let mark = world.get_resource::<BootContext>().map(|ctx| MarkInputs {
        app_profile_dir: ctx.app_profile_dir.clone(),
        argv_session: ctx.argv_session,
        first,
        logsink_fallback,
    });
    let clear_failed = match mark {
        Some(mark) => {
            let end = Teardown {
                run_ok: true,
                unclean: down.unclean(),
            };
            let mut roster = world.get_resource_mut::<SeatRoster>();
            settle_session_mark(&mark, &end, roster.as_deref_mut()).1
        }
        None => {
            tracing::warn!(
                event = "boot_context_missing",
                "[session_end] 起動の文脈が無いので起動中の印を消せません（次の起動は前回落ちたとして Ref6/7 付きになります）"
            );
            None
        }
    };
    // 印を消せなかった失敗と降ろす途中の失敗は記録だけ（告知は OS の終了を塞ぐので出さない）。
    write_failure::log_only(world, clear_failed.or(reap_failed));

    // 書いている最中の背景の仕事を、降ろす待ちと同じ出発点・同じ上限で待つ（足し算にしない）。印の始末の後なので、待つ間に終わらされても印は済んでいる。
    closing.wait(WaitBudget { started, limit });

    Some(SessionEndDone {
        started,
        down_ok,
        shiori_cut,
        makoto: down.makoto,
        makoto_until: started + limit.saturating_sub(MAKOTO_KILL_MARGIN),
    })
}

#[cfg(any(test, feature = "test-support"))]
#[path = "session_end_test_support.rs"]
pub mod test_support;

#[cfg(test)]
#[path = "session_end_deadline_tests.rs"]
mod deadline_tests;

#[cfg(test)]
#[path = "session_end_makoto_tests.rs"]
mod makoto_tests;

#[cfg(test)]
#[path = "session_end_sync_send_tests.rs"]
mod sync_send_tests;

#[cfg(test)]
#[path = "session_end_tests.rs"]
mod tests;
