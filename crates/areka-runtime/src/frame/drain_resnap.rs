//! drain フェーズ＋resnap（[`run_drain_phase`]・[`resnap_shell_targets`] ほか）。

use areka_actor::RetainedReceiver;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use dola::TimeSpan;
use tracing::{debug, info, trace, warn};

use areka_emo_compose::ScaleRatio;
use areka_emo_present::{EmoPresenter, PresentCommand, TargetId};
use wintf::ecs::world::TickWaker;
use wintf::ecs::{SizeI, WindowPos};

use areka_placement::balloon_lock::apply_script_balloon_lock;
use areka_placement::chain_finalize::{
    ChainDeferReason, ChainFinalized, ScopeChainState, mark_non_positive_widths,
};
use areka_placement::chain_realign;
use areka_placement::chain_rule::{BootChain, boot_chain};
use areka_placement::diag::{DESPAWNED_SKIP_TAG, PlacementRoute};
use areka_placement::dpi_sync::{self, HoldSite};
use areka_placement::first_show::awaits_first_show;
use areka_placement::follow::{
    ClampScene, move_window_to, place_chain_in_work_area, resize_window_to,
};
use areka_placement::persist::persist_unremembered_char_positions;
use areka_placement::reset_balloon_pos::{BalloonResetTrigger, reset_balloon_positions};
use areka_placement::reset_pos::reset_window_positions;
use areka_placement::resolver::{PointPx, SizePx};
use areka_placement::script_alignment::apply_script_alignment;
use areka_placement::script_balloon::{
    apply_script_balloon_align, apply_script_balloon_offset, resettle_script_balloons,
};
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_placement::seat_windows::seat_windows;
use areka_placement::seat_windows::{put_seat_state, seat_state};
use areka_placement::sticky_group_ledger::{
    StickyGroupLedger, apply_reset_sticky, apply_set_sticky,
};

use super::super::move_cue::MoveBase;
use super::move_base_wait::{Landed, SeatShownSource, WiredSeats, base_at};
use super::move_hold::{ShownRatioSource, release_ready};
use super::timed_window::TimedRequest;
use super::{PositionCue, RuntimeWiring, shell_target};
use crate::target_map::window_scope;

/// 取り出しの相（drain）: attach 完了後のみ受信済み
/// `PresentCommand` を FIFO で `presenter.apply` へ適用する（画面に載らない途中の `ShowSurface` は畳む）。
///
/// attach 前はチャネルが保留バッファを兼ねる（取りこぼしなし・FIFO）ため **`attached` が立つまで
/// drain しない**。装着後は届いている指令を非ブロックで**先に集めてから**到着順に
/// `presenter.apply(world, cmd)` する（集め方・畳み方は [`drain_present_commands`]）。集めた後・当てる前に
/// 名指しの線を取り出し、作成待ちのスコープ宛ては預ける（`scope_add`）。`apply` は `()` を返し、失敗は
/// `cmd.reply`（本経路は常に `None`＝撃ちっぱなし）経由で、未装着等の異常は presenter 内部で
/// `error!` 済み。本フェーズは panic しない（`SurfaceOutput`→UI の非ブロック配送契約）。
///
/// drain は attach 後にのみ走るため `TargetNotAttached` は原理上発生しない（発生＝結線バグとして
/// presenter が `error!`）。
///
/// # 窓寸 reconcile は本フェーズの外側にある
///
/// 本フェーズは**指令の適用だけ**を担う。表示成立点の状態照合報告（`take_pending_resize`）を
/// 窓へ反映する `reconcile_reported_sizes` は、呼び出し順の所有者である
/// [`frame_system`](super::frame_system) が本フェーズの**後**に直接呼ぶ。バルーン可視性の相を
/// 「全 `\b` 指令の適用後」かつ「表示が積む窓寸要求の消化前」へ挟むため、順は適用 → 反映である。
pub fn run_drain_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World) {
    if !wiring.attached {
        return;
    }
    let mut buffers = std::mem::take(&mut wiring.present_drain);
    let took_talk = buffers.collect(&wiring.rx);
    // 集めた指令の名指しは先に送られているので、ここで取り出せば捌く時点で作成待ちが分かっている。
    super::scope_add::sync_named_scopes(wiring, seat, world);
    // このフレームで ShowSurface を適用した target を控え、適用の後に今の定義の書き手へ渡す
    // （drain → 書き手 → 文字層スケール相 → 文字の相）。
    for cmd in buffers.cmds.drain(..) {
        let Some(cmd) = wiring.scope_adds.route(world, seat, cmd) else {
            continue;
        };
        if let PresentCommand::ShowSurface { target, .. } = &cmd
            && !buffers.shown.contains(target)
        {
            buffers.shown.push(*target);
        }
        wiring.presenter.apply(world, cmd);
    }
    super::balloon_face::after_drain(wiring, seat, world, &buffers.shown);
    buffers.shown.clear();
    buffers.settle_capacity(&wiring.rx, took_talk);
    wiring.present_drain = buffers;
}

/// [`run_drain_phase`] がフレームをまたいで使い回す入れ物（フレームの終わりには空）。
#[derive(Default)]
pub(super) struct PresentDrainBuffers {
    fold: DrainFold,
    cmds: Vec<PresentCommand>,
    shown: Vec<TargetId>,
    /// 待機の大きさ（トークの列から何も取らなかったフレームで見た容量の最大・順は [`Self::capacities`]）。
    idle: [usize; 5],
}

impl PresentDrainBuffers {
    fn capacities(&self) -> [usize; 5] {
        [
            self.fold.received.capacity(),
            self.fold.kept.capacity(),
            self.fold.shown_later.capacity(),
            self.cmds.capacity(),
            self.shown.capacity(),
        ]
    }

    /// 受け口から取り出して畳み、当てる指令を `cmds` へ集める。受け口のトークの列
    /// （`PresentBridge::send_talk` が積む）から 1 つでも取ったら真を返す。
    fn collect(&mut self, rx: &RetainedReceiver<PresentCommand>) -> bool {
        let before = rx.burst_taken();
        drain_present_commands(rx, &mut self.fold, |cmd| self.cmds.push(cmd));
        rx.burst_taken() != before
    }

    /// フレームの終わり（`cmds` と `shown` は空）に呼ぶ。
    ///
    /// トークの列から取ったフレーム（`took_talk`）なら、受け口のトークの列の容量を返し（山が残って
    /// いれば取り終えたフレームで返る）、作業の入れ物を待機の大きさへ戻す。戻す時の確保はトークの間の
    /// 一時の確保。取らなかったフレームの指令は定常の列の物だけなので、その容量を待機の大きさに数える。
    fn settle_capacity(&mut self, rx: &RetainedReceiver<PresentCommand>, took_talk: bool) {
        if !took_talk {
            let now = self.capacities();
            for (idle, now) in self.idle.iter_mut().zip(now) {
                *idle = (*idle).max(now);
            }
            return;
        }
        rx.release_burst();
        let [received, kept, shown_later, cmds, shown] = self.idle;
        self.fold.received.shrink_to(received);
        self.fold.kept.shrink_to(kept);
        // 畳みは次の取り出しの頭で空にするので、中身は捨ててよい。
        self.fold.shown_later.clear();
        self.fold.shown_later.shrink_to(shown_later);
        self.cmds.shrink_to(cmds);
        self.shown.shrink_to(shown);
    }
}

/// [`drain_present_commands`] がフレームをまたいで使い回す入れ物（戻る時には空）。
#[derive(Default)]
pub(super) struct DrainFold {
    received: Vec<PresentCommand>,
    kept: Vec<PresentCommand>,
    shown_later: Vec<TargetId>,
}

/// 1 フレームの drain が受信端から取り出す指令の上限（送り手が受け手より速いときもフレームを終わらせる）。
///
/// 普段は届くのが 1 フレームに数件（動く絵で 1 target あたり毎秒十数件）なので当たらない。
pub(super) const MAX_DRAIN_PER_FRAME: usize = 1024;

/// [`run_drain_phase`] の本体（適用を閉包で受ける形・GPU 無しの檻へ入れるためのシーム）。
///
/// 1. 届いている指令を**適用より先に**上限 [`MAX_DRAIN_PER_FRAME`] まで集める。取り出しながら
///    適用すると、送り手（seriko）が送り続けるあいだ尽きず、適用 1 回が送りの間隔より重いと
///    フレームが終わらない（過去に実機で固まった）。上限を超えた分は捨てずにチャネルに残り、
///    次のフレームが到着順に取り出す（当たったら `warn!`）。
/// 2. 同じ target へ続く `reply` の無い `ShowSurface` は、後ろに同じ target の `ShowSurface` が
///    あれば画面に載らないので最後の 1 件だけ適用する（今のコマを出す）。`ShowSurface` 以外の指令は
///    区切りで、それをまたいで畳まない。`reply` 付きの指令は畳まない。
pub(super) fn drain_present_commands(
    rx: &RetainedReceiver<PresentCommand>,
    fold: &mut DrainFold,
    mut apply: impl FnMut(PresentCommand),
) {
    let DrainFold {
        received,
        kept,
        shown_later,
    } = fold;
    received.extend(std::iter::from_fn(|| rx.try_recv().ok()).take(MAX_DRAIN_PER_FRAME));
    if received.len() == MAX_DRAIN_PER_FRAME {
        warn!(
            cap = MAX_DRAIN_PER_FRAME,
            "drain: 1 フレームに取り出す上限に達した（残りがあれば次のフレームで到着順に適用する）"
        );
        TickWaker::new().wake();
    }
    // 後ろから見て、区切りまでのあいだに後の ShowSurface を持つ target を控える。
    shown_later.clear();
    let mut superseded = 0usize;
    for cmd in received.drain(..).rev() {
        if let PresentCommand::ShowSurface { target, reply, .. } = &cmd {
            if shown_later.contains(target) {
                if reply.is_none() {
                    superseded += 1;
                    continue;
                }
            } else {
                shown_later.push(*target);
            }
        } else {
            shown_later.clear();
        }
        kept.push(cmd);
    }
    if superseded > 0 {
        trace!(
            superseded,
            "drain: 同じ target へ続く ShowSurface を最後の 1 件に畳んだ（途中のコマは画面に載らない）"
        );
    }
    for cmd in kept.drain(..).rev() {
        apply(cmd);
    }
}

/// move drain フェーズ（`\![move]` の末端結線）: talk スレッド（`MoveCueSink`）から mpsc で届いた [`PositionCue`]
/// を非ブロックで FIFO 全件 drain し、UI スレッド上で種類ごとに適用する——`Move` は
/// 席の時間つきの窓（瞬時も [`instant_move`](super::timed_window::TimedWindows::instant_move) で）、`ResetWindowPos` は [`reset_window_positions`]（`OnResetWindowPos` は
/// 送らない）、吸着・組を作る・組を解く・バルーン位置初期化は
/// `placement` の各関数。
///
/// `PresentBridge`（[`run_drain_phase`]）と同型の跨ぎパターンだが、ゲートは `attached`（GPU）でなく
/// **指令ごとの預かり**である。
/// `\![move]` は動かす窓と基準の窓（`--base`）の両方が最初の面を表示して拡大率が取れるまで預かる
/// （判定は兄弟の [`release_ready`]）。GPU の装着だけを待つ形は取らない——装着の後でも最初の `\s` の
/// 前の窓は表示の前の仮の矩形のままで、そこを基準に当てると表示の後の照合で隙間が残る。
/// 預かった指令に関わる窓への後の指令は追い越さず、関わりの無い窓の指令は先に当てる。窓が表示した巡では
/// 同じ巡の表示の指令・窓寸の照合・再スナップの後に当たる（本相の置き場がそれらの後ろ）。
/// `GhostWindows` 未挿入の間はチャネルが保留バッファを兼ねる（[`Receiver::try_iter`] を呼ばず取りこぼさない）。
///
/// 各指令の適用は移動の口（`resolve_move_destination`・`land_move`）／[`reset_window_positions`] が完結させる: 窓/`WindowPos`/
/// 作業領域/主モニタ/並べ直しの材料の不在はいずれも同関数内で `warn!`＋`false`（非 panic）ゆえ、本フェーズは
/// 戻り値を捨てて次 directive へ進む（1 件の縮退が他 directive・talk を巻き込まない）。`try_iter` は
/// チャネルが空か全送信端 drop で尽きる（ブロックしない・empty/disconnected でも panic しない）。
///
/// 届いた指令を集めた後に名指しの線を取り出す。集めた指令の名指しは先に送られているので、判定の時点で
/// 作成待ちのスコープが分かっている（作成待ちに関わる指令は窓ができるまで預かる）。
pub fn run_move_drain_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World) {
    let Some(arrived) = take_arrived(wiring, seat, world) else {
        return;
    };
    super::scope_add::sync_named_scopes(wiring, seat, world);
    release_and_apply(wiring, &wiring.presenter, &WiredSeats, seat, world, arrived);
}

/// この巡に届いた位置の指令（非ブロック）。席の窓の表が無い間は取り出さない（チャネルが預かる）。
fn take_arrived(
    wiring: &RuntimeWiring,
    seat: GhostSeatId,
    world: &World,
) -> Option<Vec<PositionCue>> {
    seat_windows(world, seat).map(|_| wiring.move_rx.try_iter().collect())
}

/// [`run_move_drain_phase`] の本体（表示の拡大率を読み口で受ける形・GPU 無しの檻へ入れるためのシーム）。
/// 他の席の表示は席の表の結線から読む。
#[cfg(any(test, feature = "test-support"))]
pub fn run_move_drain_with<S: ShownRatioSource + ?Sized>(
    wiring: &RuntimeWiring,
    shown: &S,
    seat: GhostSeatId,
    world: &mut World,
) {
    run_move_drain_seats_with(wiring, shown, &WiredSeats, seat, world);
}

/// [`run_move_drain_with`] の他の席の表示も読み口で受ける形（2 体の檻へ入れるためのシーム）。
#[cfg(any(test, feature = "test-support"))]
pub fn run_move_drain_seats_with<S: ShownRatioSource + ?Sized, O: SeatShownSource + ?Sized>(
    wiring: &RuntimeWiring,
    shown: &S,
    others: &O,
    seat: GhostSeatId,
    world: &mut World,
) {
    let Some(arrived) = take_arrived(wiring, seat, world) else {
        return;
    };
    release_and_apply(wiring, shown, others, seat, world, arrived);
}

fn release_and_apply<S: ShownRatioSource + ?Sized, O: SeatShownSource + ?Sized>(
    wiring: &RuntimeWiring,
    shown: &S,
    others: &O,
    seat: GhostSeatId,
    world: &mut World,
    arrived: Vec<PositionCue>,
) {
    let landed = Landed::reusing(world, seat, shown, wiring.landed_sizes.take());
    let Some(windows) = seat_windows(world, seat) else {
        return;
    };
    let resolve_base = |base: &MoveBase| base_at(world, seat, others, base);
    let mut gate = super::default_pos_query::gate(world, seat);
    // 前の巡から預かった指令を先に、この巡に届いた指令を後に、順のまま判定する。
    // 当てない指令は預かりの列へ順のまま戻る（取りこぼさない）。wiring は shared 借用ゆえ列は RefCell。
    let ready = release_ready(
        &mut wiring.move_held.borrow_mut(),
        arrived,
        &mut wiring.move_ended_flows.borrow_mut(),
        wiring.move_talk_ends_seen.replace(wiring.talk_ends),
        wiring.talk_ends,
        super::resolve_frame_now(None, world),
        windows,
        &wiring.scope_adds.pending_scopes(),
        &landed,
        seat_state::<StickyGroupLedger>(world, seat),
        &resolve_base,
        &mut gate,
    );
    super::default_pos_query::after_release(world, seat, gate);
    resettle_script_balloons(world, seat, &|scope| landed.shown_ratio(scope).is_some());
    for cue in ready {
        let (directive, mode, stamp, release) = match cue {
            PositionCue::Move {
                directive,
                motion,
                mode,
                stamp,
                release,
            } if motion.duration > TimeSpan::ZERO => {
                let k = shown
                    .shown_ratio(directive.scope)
                    .unwrap_or(ScaleRatio::ONE);
                wiring.timed.borrow_mut().accept(TimedRequest::Move {
                    directive,
                    motion,
                    mode,
                    stamp,
                    release,
                    k,
                });
                continue;
            }
            PositionCue::Move {
                directive,
                mode,
                stamp,
                release,
                ..
            } => (directive, mode, stamp, release),
            PositionCue::MoveCancel { scope, stamp } => {
                wiring
                    .timed
                    .borrow_mut()
                    .accept(TimedRequest::MoveCancel { scope, stamp });
                continue;
            }
            PositionCue::SetScaling {
                directive,
                motion,
                stamp,
            } => {
                wiring.timed.borrow_mut().accept(TimedRequest::SetScaling {
                    directive,
                    motion,
                    stamp,
                });
                continue;
            }
            PositionCue::SetAlpha {
                directive,
                motion,
                stamp,
            } => {
                wiring.timed.borrow_mut().accept(TimedRequest::SetAlpha {
                    directive,
                    motion,
                    stamp,
                });
                continue;
            }
            // 並べ直しは拡大率の値を読まない（今の窓の大きさがすでに今の拡大率で描いた大きさ）。
            PositionCue::ResetWindowPos { .. } => {
                reset_window_positions(world, seat);
                continue;
            }
            // 吸着・組・バルーン位置初期化。台本の並び（組を作ってから `\![move]`）はこの 1 本の線の順で保たれる。
            PositionCue::SetAlignment { scope, word } => {
                apply_script_alignment(world, seat, scope, &word);
                continue;
            }
            PositionCue::SetSticky { tokens } => {
                apply_set_sticky(world, seat, &tokens);
                continue;
            }
            PositionCue::ResetSticky => {
                apply_reset_sticky(world, seat);
                continue;
            }
            PositionCue::ResetBalloonPos => {
                reset_balloon_positions(world, seat, BalloonResetTrigger::Script);
                continue;
            }
            // 台本の lock・unlock。記録は関数の中。
            PositionCue::BalloonMoveLock { scope, locked } => {
                apply_script_balloon_lock(world, seat, scope, locked);
                continue;
            }
            PositionCue::SetBalloonOffset { scope, offset } => {
                let landed = landed.shown_ratio(scope).is_some();
                apply_script_balloon_offset(world, seat, scope, offset, landed);
                continue;
            }
            PositionCue::SetBalloonAlign { scope, align } => {
                let landed = landed.shown_ratio(scope).is_some();
                apply_script_balloon_align(world, seat, scope, align, landed);
                continue;
            }
            // 預かりの判定が先に取り出している。
            PositionCue::InFlow(..) | PositionCue::ParallelEnded(_) => continue,
        };
        // 台本のオフセットは**作者基準 px**ゆえ、対象スコープのシェルへ実適用中の k で物理 px へ
        // 換算する（`move_cue_geometry.rs` の `compute_move_target`・`windowposition.x/y` と同じ写像）。
        // 真実源は表示層の `applied_ratio`＝「いま画面に載っている絵に実際に掛かった k」であり、
        // 導出しただけで適用に失敗した k は漏れてこない。k はこの 1 か所からだけ取り、モニタの DPI から
        // 計算し直さない。
        //
        // 預かりを抜けた移動は拡大率が取れている。取れないのは窓の無いスコープだけで（待っても表示されない）、
        // そのとき当てる側が窓の不在を warn! で残すので、ここは恒等で渡す。
        let k = shown
            .shown_ratio(directive.scope)
            .unwrap_or(ScaleRatio::ONE);
        wiring
            .timed
            .borrow_mut()
            .instant_move(world, seat, &directive, mode, stamp, release, k);
    }
    wiring.landed_sizes.replace(landed.into_window_sizes());
}

/// 合成寸法列を受け、shell サーフェス寸が変わった scope の char 窓のみ [`resize_window_to`] を
/// 駆動する純粋判定部（headless テスト対象・GPU 不要）。
///
/// [`GhostWindows`] Resource を world から取得（未挿入は no-op＝Preconditions）。各
/// `(scope, shown_size)` について:
/// - `char_window(scope)` が `None`（未知 scope）→ skip（再適用対象の char 窓が無い）。
/// - **非正寸**（`w <= 0 || h <= 0`）→ skip（[`resize_window_to`] と二重防波堤）。
/// - char 窓 `WindowPos.size` と `SizeI::new(w, h)` が**異なるときのみ** [`resize_window_to`] を
///   呼ぶ（同寸は no-op＝冗長駆動回避）。
///
/// **balloon 窓には一切触れない**（scope→`char_window` 写像のみ）。判定・反映は
/// World 操作に閉じ GPU を要しない（GPU 結合は薄い [`resnap_shell_targets`] が担う）。
pub(super) fn resnap_from_sizes(
    world: &mut World,
    seat: GhostSeatId,
    sizes: impl Iterator<Item = (usize, SizePx)>,
) {
    let Some(ghost_windows) = seat_windows(world, seat) else {
        return;
    };
    // scope→char_window を先に解決して collect し、world の不変借用を後段の &mut ループへ跨がせない
    // （借用衝突回避）。未知 scope・非正寸はここで弾く（二重防波堤）。
    let mut targets: Vec<(Entity, SizePx)> = Vec::new();
    for (scope, shown_size) in sizes {
        let Some(char_window) = ghost_windows.char_window(scope) else {
            continue;
        };
        if shown_size.w <= 0 || shown_size.h <= 0 {
            debug!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                ?shown_size,
                "resnap: 非正寸のため skip（Req3.4・二重防波堤）"
            );
            continue;
        }
        targets.push((char_window, shown_size));
    }
    for (char_window, shown_size) in targets {
        let current = world.get::<WindowPos>(char_window).and_then(|wp| wp.size);
        if current == Some(SizeI::new(shown_size.w, shown_size.h)) {
            continue;
        }
        // 異寸のみ: `resize_window_to` が T の再適用と随伴を 1 呼出で書く。
        // 経路タグは Resnap（毎フレーム再スナップ）。
        resize_window_to(world, char_window, shown_size, PlacementRoute::Resnap);
    }
}

/// drain 後に shell サーフェス寸法の変化を検知し、変化した char 窓のみアンカー再適用を駆動する
/// 薄いアダプタ（`presenter` を read-only 消費）。
///
/// [`GhostWindows`] の `scopes()` を回し、[`PhysicalSizeSource`]（本番は
/// [`EmoPresenter::target_physical_size`]＝k 倍後の物理寸）を `shell_target(scope)` で引く
/// （`balloon_target` は読まない＝shell 限定）。`None`（初回 `ShowSurface` 前＝未表示）は skip。
/// `i32::try_from` で [`SizePx`] 化し、**変換失敗・0** は skip（`try_from(0)=Ok(0)` ゆえ 0 を
/// 明示的に弾く）。得た `(scope, SizePx)` 列を [`resnap_from_sizes`] へ渡す——**presenter 借用を
/// 解いてから**（先に `Vec` へ collect してから world を mut 借用する）。
///
/// 未表示 target・未装着 presenter は全 scope skip（panic しない）。`GhostWindows` 未挿入でも
/// 安全（`resnap_from_sizes` が no-op）。
pub(super) fn resnap_shell_targets(presenter: &EmoPresenter, seat: GhostSeatId, world: &mut World) {
    resnap_with(presenter, seat, world)
}

/// 表示中 target の**物理寸**（k 倍後）だけを引く最小シーム（[`EmoPresenter::target_physical_size`]
/// の抽象）。
///
/// `EmoPresenter` から `Some` を得るには実 GPU で `ShowSurface` を完了させた装着済み target が
/// 要る。ゆえに「resnap が **どの `TargetId` を読むか**」（shell か balloon か）は、素の
/// `EmoPresenter::new()` を渡す存在チェックでは**全 target が `None` に潰れて観測できない**——
/// `shell_target`→`balloon_target` の 1 トークン変異が檻をすり抜ける。
///
/// 本トレイトは兄弟の [`ScaleReportSource`] と同型の意図を持つ: **frame 側の結線**を GPU 無しの
/// 決定論檻へ入れるためのシーム（判断分岐は in-crate 純テスト）。
// 公開の `FrameHarness::run_resnap`・`run_chain_finalize`・`run_chain_realign` が名指すので開ける
pub trait PhysicalSizeSource {
    /// 表示中なら適用済み k を掛けた物理寸を返す。未装着・未表示は `None`。
    fn physical_size(&self, target: TargetId) -> Option<(u32, u32)>;
}

impl PhysicalSizeSource for EmoPresenter {
    fn physical_size(&self, target: TargetId) -> Option<(u32, u32)> {
        self.target_physical_size(target)
    }
}

/// [`resnap_shell_targets`] の本体（[`PhysicalSizeSource`] 越しに寸を引く形へ一般化したもの）。
///
/// 本番経路は `resnap_shell_targets` が**本体を持たずここへ委譲する**だけである——実装を 2 つに
/// 割らないことが要点で、fake 相手の檻が「本番も同じ判断をしている」ことを担保する
/// （実装が分岐していると fake は緑のまま本番だけ壊れ得る）。
///
/// # 破棄済み窓の打ち切り
///
/// scope ループの**冒頭**で char 窓 entity の存在を確認し、既に despawn 済みなら
/// `debug!`（[`DESPAWNED_SKIP_TAG`]）で当該 scope を打ち切って**他 scope は処理し切る**
/// （終了処理の正常系ゆえ警告以上を出さない）。寸の問い合わせより手前に置くのは、
/// 破棄済み窓のために表示側へ問い合わせる意味が無いためである。
pub(super) fn resnap_with<S: PhysicalSizeSource + ?Sized>(
    source: &S,
    seat: GhostSeatId,
    world: &mut World,
) {
    // scope 識別は席の窓の正本経由。無ければ shell 寸を引く対象が無い＝no-op。
    let Some(ghost_windows) = seat_windows(world, seat) else {
        return;
    };
    // presenter 借用を解いてから resnap_from_sizes（&mut World）を呼ぶため、先に collect する。
    let mut sizes: Vec<(usize, SizePx)> = Vec::new();
    for scope in ghost_windows.scopes() {
        // 破棄済みの窓は debug で打ち切り、**他 scope は処理し切る**。寸の問い合わせより手前に置く——
        // 素通りさせると下流 `resize_window_to` が破棄済み窓ぶん呼ばれる。
        if let Some(char_window) = ghost_windows.char_window(scope)
            && world.get_entity(char_window).is_err()
        {
            debug!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                entity = ?char_window,
                "{DESPAWNED_SKIP_TAG} resnap: char 窓 entity が破棄済み（despawn）→ 本 scope を正常系として打ち切り（他 scope は継続）"
            );
            continue;
        }
        // 整合ゲート: 待ち札のある窓へはこの経路からも書かない。
        // 見送った寸は持ち越し用に溜めない——本関数は毎フレーム**表示側の現物理寸を読み直す**
        // ので、待ちが解けたフレームに同じ食い違いがそのまま再び見える（拡大率の相が先に
        // 1 本書けば、そこで一致してべき等 skip で抜ける）。
        if let Some(char_window) = ghost_windows.char_window(scope)
            && dpi_sync::defers_window_write(world, char_window, HoldSite::Resnap)
        {
            continue;
        }
        // shell target のみを読む。窓 client に合わせるべき寸は **物理寸**（k 倍後）であって native
        // 原寸ではない。`text_slot_view()` のように両者を選べる口ではなく、**物理寸だけを返す**
        // `target_physical_size` を引く（native で駆動すると k≠1 で DPI 相 reconcile と同一フレーム内で
        // 綱引きになり窓が原寸へ引き戻される）。丸めは presenter 側が確定済みゆえ通貨変換のみ行う。
        // 未表示（初回 ShowSurface 前）・未装着は `None` → skip。
        // shell/balloon の取り違えは `resnap_reads_shell_targets_only_and_ignores_balloon_geometry`
        // と `resnap_queries_shell_targets_only` が排他的に殺す。
        let Some(s) = window_scope(scope) else {
            continue;
        };
        let Some((w, h)) = source.physical_size(shell_target(s)) else {
            continue;
        };
        let (Ok(w), Ok(h)) = (i32::try_from(w), i32::try_from(h)) else {
            debug!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                w, h, "resnap: 物理寸の i32 変換に失敗 → skip（Req3.4）"
            );
            continue;
        };
        // 0 は skip（try_from(0)=Ok(0) ゆえ明示的に弾く）。負値は u32 起点ゆえ生じない。
        if w == 0 || h == 0 {
            debug!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                "resnap: 物理寸が 0 → skip（Req3.4・try_from(0)=Ok を明示的に弾く）"
            );
            continue;
        }
        let current = ghost_windows
            .char_window(scope)
            .and_then(|window| world.get::<WindowPos>(window))
            .and_then(|wp| wp.size);
        if current == Some(SizeI::new(w, h)) {
            continue;
        }
        sizes.push((scope, SizePx { w, h }));
    }
    resnap_from_sizes(world, seat, sizes.into_iter());
}

// ---------------------------------------------------------------------------
// 実表示寸での連鎖再解決
// ---------------------------------------------------------------------------

/// 初期配置を**実表示寸**で一度きり確定させる。
///
/// 本番経路は [`resnap_shell_targets`] と同じく本体を持たず [`finalize_chain_once_with`] へ
/// 委譲する（実装を 2 つに割らない＝fake 相手の檻が本番の判断を担保する）。
pub(super) fn finalize_chain_once(presenter: &EmoPresenter, seat: GhostSeatId, world: &mut World) {
    finalize_chain_once_with(presenter, seat, world)
}

/// [`finalize_chain_once`] の本体（[`PhysicalSizeSource`] 越しに寸を引く形へ一般化したもの）。
///
/// # 駆動条件（すべて満たしたフレームで 1 度だけ走る）
///
/// - [`ChainFinalized`] 未挿入（＝まだ確定していない）。
/// - [`GhostWindows`] が在り、スコープが 1 つ以上ある。
/// - **全スコープ**（1 度も表示していないスコープ 2 以降の窓を除く）について実表示寸が引け、
///   かつ char 窓の `WindowPos` の寸が**それと一致**して
///   いる。一致しない間は [`resnap_from_sizes`] の再適用が未 landing＝位置が確定していないため
///   見送る（次フレームで再挑戦する）。この条件により「resize の反映を待たずに古い位置で連鎖を
///   解く」取り違えが構造的に起こらない。
///
/// いずれか 1 つでも欠ける scope があれば**確定させずに戻る**。窓破棄後の
/// フレームでも `WindowPos` 不在で見送るだけで、panic もログ汚染もしない。
///
/// 例外はスコープ 0 だけで、スコープ 1 の初めての表示を待つ間に絵が出たら、その巡に一度だけ
/// 既定位置を解き直す（[`first_show::settle_shown_head`]）。相方が現れる瞬間に、もう見えている本体を
/// 動かさないため。確定はその本体を動かさず、後ろのスコープの基準にする。
///
/// # 見送りの可観測性
///
/// 見送りの理由は「ゴースト待ち」と「areka 自身の待ち」に仕分ける。仕分けは理由の全列挙子を
/// 書いた `match` で決める（理由が増えたら、足した側がコンパイルエラーでどちらかを選ぶ）。
///
/// - **ゴースト待ち**（窓が無い・スコープが無い・まだ一度も表示されていない）は数えない。
///   `trace!` を 1 行残して戻るだけで、[`defer_chain_finalize`] を呼ばない（窓を閉じた後に
///   数の記録が作り直されることも無い）。この待ちの長さはゴーストの台本しだい（最初の `\s`
///   をいつ出すか）で決まり、巡でも秒でも決まった数で区切る限り、どこかのゴーストの正常な
///   待ちで鳴ってしまうため。「まだ一度も表示されていない」には表示側がまだ装着されていない
///   巡も含まれる（走査からは見分けられない）。装着の失敗は装着の側が自分で記録する。
/// - **areka 自身の待ち**（表示された後の処理が着地しない）は今日どおり [`defer_chain_finalize`]
///   へ渡す。有界の待ち（[`CHAIN_FINALIZE_STALL_FRAMES`]）を超えても未確定なら**一度だけ**
///   理由つきの `warn!` を出し、正常な待ちと永久に条件が揃わない停滞をログから見分けられる
///   ようにする。
///
/// 走査はスコープの昇順で最初に躓いた理由 1 つで打ち切るので、仕分けもその 1 つで決まる。
/// 同じ巡に areka 自身の理由と未表示が重なっていれば、先に躓いたスコープの側で決まる。
///
/// # 初めての表示の詰め直し
///
/// 頭で毎巡 [`first_show::note_first_shows`] を呼ぶ。確定の後に初めて表示したスコープ 2 以降の
/// 窓は、ここから番号の大きい側を詰め直す（確定の一度きりとは別）。
///
/// [`CHAIN_FINALIZE_STALL_FRAMES`]: areka_placement::chain_finalize::CHAIN_FINALIZE_STALL_FRAMES
pub(super) fn finalize_chain_once_with<S: PhysicalSizeSource + ?Sized>(
    source: &S,
    seat: GhostSeatId,
    world: &mut World,
) {
    first_show::note_first_shows(source, seat, world);
    // 一度きり。確定後のサーフェス切替では駆動しない＝会話中に位置が動かない。
    if seat_state::<ChainFinalized>(world, seat).is_some() {
        return;
    }
    let (mut states, mut targets) = ChainScan::default();
    if let Err(reason) = scan_chain_states(source, world, seat, &mut states, &mut targets) {
        match reason {
            // ゴースト待ち: 数えない（長さはゴーストの台本しだい）。
            ChainDeferReason::NoGhostWindows
            | ChainDeferReason::NoScopes
            | ChainDeferReason::NotShownYet { .. } => {
                trace!(
                    scope = ?reason.scope(),
                    reason = %reason,
                    "chain_finalize: ゴースト待ちのため見送りを数えない（窓が無い・まだ一度も表示されていない）"
                );
                first_show::settle_shown_head(world, seat, &states, &targets);
            }
            // areka 自身の待ち: 今日どおり数える。
            ChainDeferReason::NoCharWindow { .. }
            | ChainDeferReason::UnusableShownSize { .. }
            | ChainDeferReason::NoWindowPos { .. }
            | ChainDeferReason::IncompleteWindowPos { .. }
            | ChainDeferReason::ResnapNotLanded { .. }
            // `collect_chain_states` は返さない（解き直し専用・網羅のため置く）。
            | ChainDeferReason::DpiSyncHeld { .. } => defer_chain_finalize(world, seat, reason),
        }
        return;
    }

    // 組ごとの決め。記憶に位置の無い
    // スコープ（既定の位置がある）は、既定のままなら resolver と同じ揃え方の規則で解き直し
    // （`boot_default_decision`）、既定から動かされたか台本の `\![move]` が置いた窓
    // （x が既定のままでも）は動かさない。記憶から戻したスコープ（既定の位置が無い）は
    // 「台本の印 → 組の窓 → 覚えた印」の順で決める。基準は前の窓の解いた後の x（resolve_chain）。
    //
    // 鎖に入るスコープと組の決めは鎖の規則（`areka_placement::chain_rule`）で組む: 揃え方と
    // `defaultx` は並べ直し（`reset_pos::reset_window_positions`）と同じく descript の値から引き、
    // descript か窓の今の揃え方が左右の辺のスコープは resolver と同じく横の連なりの外
    // （動かさず、次のスコープの基準にもしない）。
    let scopes = states.len();
    let resolve_from = first_show::first_unsettled_scope(world, &targets);
    let BootChain {
        mut slots,
        states,
        targets,
        resolved,
    } = boot_chain(world, seat, &states, &targets, resolve_from);

    mark_non_positive_widths(&mut slots);
    // 解いた鎖を基準の窓のモニタの作業領域の中に置く。
    // 場面は記録の語だけ: 既定の位置が有れば起動の並べ直し、無ければ記憶からの隣り合わせ。
    let has_default = |scope: usize| {
        states
            .iter()
            .any(|s| s.scope == scope && s.default_x.is_some())
    };
    let placed = place_chain_in_work_area(world, &slots, &targets, |scope| {
        if has_default(scope) {
            ClampScene::BootRepack
        } else {
            ClampScene::RememberedJoin
        }
    });
    let moves: Vec<_> = resolved
        .into_iter()
        .chain(placed)
        .filter(|p| p.to != p.from)
        .collect();
    // 記憶から戻した組は、動かさない組も含めて組ごとに 1 行残す。
    for (i, (slot, state)) in slots.iter().zip(&states).enumerate().skip(1) {
        if state.default_x.is_some() {
            continue;
        }
        let decision = slot.decision.as_str();
        let to_x = moves
            .iter()
            .find(|m| m.scope == slot.scope)
            .map_or(slot.current_x, |m| m.to.x);
        info!(
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            prev_scope = slots[i - 1].scope,
            scope = slot.scope,
            decision,
            from_x = slot.current_x,
            to_x,
            dx = to_x.saturating_sub(slot.current_x),
            "chain_finalize: 記憶から戻した組の判断を下した（覚えた印で今の幅に隣り合わせる・要件 6.3・7.1）"
        );
    }
    for m in &moves {
        let Some(&(_, entity, _)) = targets.iter().find(|(s, _, _)| *s == m.scope) else {
            continue;
        };
        // 記憶に位置の無い組は今の行のまま（記憶から戻した組は上の組の行が出ている）。
        if has_default(m.scope) {
            info!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope = m.scope,
                from_x = m.from.x,
                to_x = m.to.x,
                "chain_finalize: 実表示寸で連鎖を再解決（初期配置の確定・areka-P0-scope-chain-gap 7.1）"
            );
        }
        // 反映は `move_window_to`（`MoveCue` を名乗る・バルーン随伴の offset 維持を内包）。
        // Y は寄せが縦に収めたときだけ変わる（それ以外は今の Y＝下端吸着は再アンカーが保つ）。
        move_window_to(world, entity, m.to.x, m.to.y);
    }

    first_show::carry_moves_to_defaults(world, seat, &moves);

    put_seat_state(world, seat, ChainFinalized);
    // 記憶に位置が無い窓の位置をここで書く。
    // 印の内側に置くので同じ窓の一式で 1 度だけ通り、並べ終える前に終わった回は書かない。
    // 動かすスコープが 0 件の回でも呼ぶ。確定の側の呼び手はここ。並べ直し（`reset_pos.rs`）も呼ぶ。
    persist_unremembered_char_positions(world, seat);
    debug!(
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        scopes,
        moved = moves.len(),
        "chain_finalize: 初期配置を確定（以後のサーフェス切替では駆動しない・areka-P0-scope-chain-gap 7.4）"
    );
}

// ---------------------------------------------------------------------------
// DPI 遷移後の連鎖再解決
// ---------------------------------------------------------------------------

/// 遷移後の連鎖の解き直しを 1 回試みる（`frame_system` が連鎖確定の**直後**に呼ぶ）。
///
/// 本番経路は [`finalize_chain_once`] と同じく本体を持たず
/// [`realign_chain_once_with_source`] へ委譲する（実装を 2 つに割らない）。
pub(super) fn realign_chain_once(presenter: &EmoPresenter, seat: GhostSeatId, world: &mut World) {
    realign_chain_once_with_source(presenter, seat, world)
}

// 外へはテストのビルド（`test-support`）でだけ開く。crate の中は毎フレームの相が使う（道と名前は同じ）。
#[cfg(feature = "test-support")]
pub use test_open::realign_chain_once_with_source;
#[cfg(not(feature = "test-support"))]
pub(super) use test_open::realign_chain_once_with_source;

mod test_open {
    use super::*;

    /// [`realign_chain_once`] の本体（[`PhysicalSizeSource`] 越しに寸を引く形へ一般化したもの）。
    ///
    /// 判断そのもの（武装しているか・待ち札が残っていないか・解き直して武装を解く）は
    /// [`areka_placement::chain_realign`] が持つ。ここが供給するのは走査だけである——
    /// 「全スコープの窓寸が実表示寸へ揃ったか」の判定を起動時確定と**同一の実装**
    /// （[`collect_chain_states`]）で行うために、走査を関数として渡す。
    ///
    /// 走査を配置層へ移さないのは、表示側の寸の引き口（[`PhysicalSizeSource`]）と target 採番
    /// （`shell_target`）が表示層の語彙だからである（配置層はどちらも知らない）。
    pub fn realign_chain_once_with_source<S: PhysicalSizeSource + ?Sized>(
        source: &S,
        seat: GhostSeatId,
        world: &mut World,
    ) {
        chain_realign::realign_chain_once_with(world, seat, |world| {
            collect_chain_states(source, world, seat)
        });
    }
}

/// 確定の走査結果——判定へ渡す状態列と、反映へ渡す `(scope, char 窓 entity, 現在位置)` の列。
///
/// 現在位置を持ち回るのは Y を据え置くため。
type ChainScan = (Vec<ScopeChainState>, Vec<(usize, Entity, PointPx)>);

/// [`scan_chain_states`] の全スコープがそろった結果だけを返す形（部分適用しない）。
fn collect_chain_states<S: PhysicalSizeSource + ?Sized>(
    source: &S,
    world: &World,
    seat: GhostSeatId,
) -> Result<ChainScan, ChainDeferReason> {
    let (mut states, mut targets) = ChainScan::default();
    scan_chain_states(source, world, seat, &mut states, &mut targets)?;
    Ok((states, targets))
}

/// 確定に要る入力をスコープの昇順に `states` と `targets` へ積む。駆動条件を 1 つでも欠くスコープが
/// あればその場で打ち切り、**見送った理由**を返す（それより前のスコープの分は積んだまま残る）。
fn scan_chain_states<S: PhysicalSizeSource + ?Sized>(
    source: &S,
    world: &World,
    seat: GhostSeatId,
    states: &mut Vec<ScopeChainState>,
    targets: &mut Vec<(usize, Entity, PointPx)>,
) -> Result<(), ChainDeferReason> {
    let Some(ghost_windows) = seat_windows(world, seat) else {
        return Err(ChainDeferReason::NoGhostWindows);
    };

    for scope in ghost_windows.scopes() {
        let Some(char_window) = ghost_windows.char_window(scope) else {
            return Err(ChainDeferReason::NoCharWindow { scope });
        };
        // `None` は「既定配置ではない」（記憶から戻したスコープ）。ここでは打ち切らずそのまま渡す。
        // 起動の並べ直しは `None` のスコープを覚えた印で決め（`left`／`right` は今の幅で隣り合わせ、
        // `none`・印なし・組の窓・台本の印は動かさない）、拡大率の変化の後の詰め直しはこの値を
        // 使わず変わる直前の隣り合いで決める。
        //
        // 読む値は「起動時の既定」ではなく**「最後にシステムが置いた既定位置」**である。
        // システム由来の再アンカーでは単一の窓書込口が同じ量を書込先へ運ぶ。
        let default_x = ghost_windows.default_char_pos(scope).map(|p| p.x);
        // 表示未成立（初回 ShowSurface 前）は実表示寸が未確定＝まだ確定できない。
        let Some(s) = window_scope(scope) else {
            return Err(ChainDeferReason::NotShownYet { scope });
        };
        let Some((w, h)) = source.physical_size(shell_target(s)) else {
            // スコープ 2 以降は初めての表示まで鎖の外（初めての表示の巡に `first_show` が詰め直す）。
            if awaits_first_show(world, scope, char_window) {
                continue;
            }
            return Err(ChainDeferReason::NotShownYet { scope });
        };
        let (Ok(iw), Ok(ih)) = (i32::try_from(w), i32::try_from(h)) else {
            return Err(ChainDeferReason::UnusableShownSize { scope, w, h });
        };
        if iw <= 0 || ih <= 0 {
            return Err(ChainDeferReason::UnusableShownSize { scope, w, h });
        }
        let Some(wp) = world.get::<WindowPos>(char_window) else {
            return Err(ChainDeferReason::NoWindowPos { scope });
        };
        let (Some(pos), Some(size)) = (wp.position, wp.size) else {
            return Err(ChainDeferReason::IncompleteWindowPos { scope });
        };
        // 再アンカーが未 landing＝位置が確定していない。次フレームへ送る。
        if size.width != iw || size.height != ih {
            return Err(ChainDeferReason::ResnapNotLanded {
                scope,
                shown: (iw, ih),
                window: (size.width, size.height),
            });
        }
        states.push(ScopeChainState {
            scope,
            current_x: pos.x,
            width: iw,
            default_x,
        });
        targets.push((scope, char_window, PointPx { x: pos.x, y: pos.y }));
    }

    if states.is_empty() {
        // 窓がまだ生えていない。確定させずに次フレームへ。
        return Err(ChainDeferReason::NoScopes);
    }
    Ok(())
}

#[cfg(test)]
#[path = "drain_resnap_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "drain_resnap_alloc_tests.rs"]
mod alloc_tests;

#[cfg(test)]
#[path = "drain_resnap_capacity_tests.rs"]
mod capacity_tests;

#[path = "drain_resnap_defer.rs"]
mod defer;
use defer::defer_chain_finalize;

#[path = "drain_resnap_first_show.rs"]
pub(super) mod first_show;

// 本体のテスト（`crates/areka/src/runtime_tests/`）が使う私有の関数（中で記録を出す相の部品）へそのまま渡す口（`test-support` のときだけ・
// 本番の可視性は変えない）。
#[cfg(feature = "test-support")]
pub mod test_support {
    use areka_placement::seat::GhostSeatId;
    use bevy_ecs::world::World;

    use super::PhysicalSizeSource;

    /// [`super::finalize_chain_once_with`] へそのまま渡す。
    pub fn finalize_chain_once_with<S: PhysicalSizeSource + ?Sized>(
        source: &S,
        seat: GhostSeatId,
        world: &mut World,
    ) {
        super::finalize_chain_once_with(source, seat, world)
    }

    /// [`super::resnap_with`] へそのまま渡す。
    pub fn resnap_with<S: PhysicalSizeSource + ?Sized>(
        source: &S,
        seat: GhostSeatId,
        world: &mut World,
    ) {
        super::resnap_with(source, seat, world)
    }
}
