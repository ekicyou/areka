//! 差し替えの相。
//!
//! drain の直後に毎フレーム 1 回、席の進行中の印 [`SkinSwitchInFlight`] の段を見る。
//!
//! - 待ちの段: 台詞の切れ目の返事と背景の資産づくりの結果を `try_recv` だけで覗く（UI スレッドを
//!   塞がない）。中止・取りやめ・無視・失敗なら記録を 1 件残して印を消す（差し替え・イベント・
//!   記憶は 0）。資産がそろった後に切れ目を受けたら seriko へ差し替えを頼み、スコープの作成待ちを
//!   取り消して頼んだ段へ進む。
//! - 頼んだ段（完了の段）: 置き換えの返信を `try_recv` だけで覗き、どれかが失敗・脱落なら
//!   `error!` を 1 件残して印を消す（記憶・通知 0）。全部そろえば後始末（荷物に無い今の窓を外し、
//!   `finish_shell`／`finish_balloon` の順で入れ直し、材料を入れ替えて窓の集まりを新しい答えに
//!   合わせる）をして `info!(skin_switch_done)` を残し、印を消す。
//!
//! 切替の経路は終了の指示を出さない。

use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::TryRecvError;
use std::time::Instant;

use areka_actor::{ReplyReceiver, reply_channel};
use areka_emo_present::PresentOutcome;
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_interface::reload_in_flight::{skin_applied, skin_is_reload};
use areka_interface::seat_current::{BalloonDecision, BalloonRoute, GhostSeatCurrent};
use areka_interface::seat_ghost::{
    SeatGhost, seat_ghost, seat_ghost_mut, seat_kanade, seat_ref_name, seat_seriko,
};
use areka_interface::skin::{SkinCandidate, SkinKind};
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_kanade::{GapLeft, KanadeMsg, MarkedEnd, ShioriMethod, TalkGap};
use areka_seriko::SerikoReplace;
use areka_sylphya::PersistKey;
use bevy_ecs::world::World;
use dola::TimePoint;
use dola::cue::ActorKey;
use tracing::{debug, error, info, warn};

use super::balloon_face::{FaceCause, select_balloon_face};
use super::balloon_props_install::{MeasureTools, install_scope_props};
use super::display_scaling::{
    relink_after_shell_switch, standard_sizes_before, write_swapped_standard_sizes,
};
use super::scope_add;
use super::{RuntimeWiring, reconcile_reported_sizes, resolve_frame_now};
use crate::assets::actor_keyed_balloon_tables;
use crate::last_skin::{record_last_balloon, record_last_shell};
use crate::shell_box_assets::ShellBoxAssets;
use crate::shell_cursor_assets::ShellCursorAssets;
use crate::shell_memory;
use crate::shell_tooltip_table::ShellTooltipTable;
use crate::skin_facts_copy;
use crate::skin_switch::{
    BalloonSwapScope, SkinSwitchInFlight, SkinSwitchStage, SwapFinish, skin_ref_name, skin_ref_path,
};
use crate::switch_assets::{SwapBuilt, SwapPayload};
use crate::target_map::window_scope;
use areka_placement::balloon_lock::replace_balloon_lock_descript;
use areka_placement::config::build_placement_config;
use areka_placement::descript_window_keys::{read_balloon_dontmove, read_balloon_syncscale};
use areka_placement::reseed::{
    BalloonPlacementInputs, apply_shell_descript, reanchor_char_windows,
};
use areka_placement::reset_pos::DefaultPlacementBasis;
use areka_placement::seat::{
    GhostSeatId, GhostSeatIndex, in_seat_map, put_in_seat_map, seat_ghost_name, take_from_seat_map,
};
use areka_placement::seat_windows::{put_seat_state, seat_state, seat_windows};
use areka_placement::source::DescriptSource;
use areka_placement::spawn::GhostWindows;
use areka_placement::sticky_group_ledger::replace_sticky_descript;
use areka_placement::waiting_balloon_ops::swap_balloon_author_dpi;

/// 差し替えの世代（プロセスで単調に進む＝ゴーストをまたいでも置き場の荷物と合図を取り違えない）。
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

// 外へはテストのビルド（`test-support`）でだけ開く。crate の中は毎フレームの相が使う（道と名前は同じ）。
#[cfg(not(feature = "test-support"))]
pub(super) use test_open::run_switch_phase;
#[cfg(not(feature = "test-support"))]
use test_open::split;
#[cfg(feature = "test-support")]
pub use test_open::{run_switch_phase, split};

mod test_open {
    use super::*;

    /// 差し替えの相（`frame_system` の drain の直後に毎フレーム 1 回）。席に印が無ければ無操作。
    pub fn run_switch_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World) {
        let Some(mut flight) = take_from_seat_map::<SkinSwitchInFlight>(world, seat) else {
            return;
        };
        // 相の終わりの知らせに載せる鍵（相は印を外して進むので、外した印から控える）。
        let key = (flight.kind, flight.target.dir.clone());
        let keep = match flight.stage {
            SkinSwitchStage::Waiting { .. } => {
                let keep = step_waiting(&mut flight, wiring, world, seat);
                if matches!(flight.stage, SkinSwitchStage::Committed { .. }) {
                    scope_add::cancel_pending(wiring, seat, world);
                }
                keep.then_some(flight)
            }
            SkinSwitchStage::Committed { .. } => step_committed(flight, wiring, world, seat),
        };
        match keep {
            Some(flight) => put_in_seat_map(world, seat, flight),
            // 完了・中止・取りやめ・失敗のどれでも、相が終わったら 1 度だけ告げる。
            None => tell(
                world,
                LayerNotice::SkinPhaseEnded {
                    seat,
                    kind: key.0,
                    dir: key.1,
                },
            ),
        }
    }

    /// 資産を荷物の中身・seriko の定義・後始末の残りへ分ける。
    pub fn split(
        built: SwapBuilt,
        epoch: u64,
        at: TimePoint,
    ) -> (Targets, SerikoReplace, SwapFinish) {
        match built {
            SwapBuilt::Shell {
                assets,
                source,
                balloon,
                restored,
                declared,
                natives,
            } => {
                let keep = assets
                    .shells
                    .iter()
                    .map(|s| ActorKey::from(s.scope.to_string()))
                    .collect();
                (
                    assets
                        .shells
                        .into_iter()
                        .map(|s| (s.scope, s.emo_world, s.atlas, assets.author_dpi))
                        .collect(),
                    SerikoReplace::Shell {
                        epoch,
                        at,
                        resolver: assets.resolver,
                        static_binds: assets.static_binds,
                        bind_resolver: assets.bind_resolver,
                        shell_table: assets.loop_table,
                        // 箱の束を後始末へ動かす前に写す（文字の層は同じ束を `hand_to` で受ける）。
                        fallback: areka_seriko::ShellSurfaceFallback {
                            surface_ids: assets.boxes.surface_ids.clone(),
                            candidates: assets.boxes.fallback_candidates.clone(),
                            renumber: assets.boxes.renumber.clone(),
                        },
                        text_routing: assets.boxes.text_routing(),
                        naming_defaults: assets.naming_defaults,
                        keep,
                    },
                    SwapFinish::Shell {
                        source,
                        balloon,
                        restored,
                        boxes: assets.boxes,
                        cursors: assets.cursors,
                        tooltips: assets.tooltips,
                        declared,
                        shell_source: assets.shell_source,
                        natives,
                    },
                )
            }
            SwapBuilt::Balloon { assets, natives } => {
                let mut targets = Vec::new();
                let mut scopes = Vec::new();
                for b in assets.balloons {
                    targets.push((b.scope, b.emo_world, b.atlas, assets.author_dpi));
                    scopes.push((b.scope, b.definitions, b.background_color, b.props));
                }
                (
                    targets,
                    SerikoReplace::Balloon {
                        epoch,
                        at,
                        keep: scopes
                            .iter()
                            .map(|(scope, ..)| ActorKey::from(scope.to_string()))
                            .collect(),
                        balloon_tables: actor_keyed_balloon_tables(assets.loop_tables),
                    },
                    SwapFinish::Balloon {
                        scopes,
                        author_dpi: assets.author_dpi,
                        natives,
                    },
                )
            }
        }
    }
}

/// 待ちの段の 1 フレーム。戻り値は印を残すか。
fn step_waiting(
    flight: &mut SkinSwitchInFlight,
    wiring: &mut RuntimeWiring,
    world: &World,
    seat: GhostSeatId,
) -> bool {
    let kind = flight.kind;
    let to = flight.target.folder.clone();
    let SkinSwitchStage::Waiting {
        gap,
        gap_result,
        build,
        built,
    } = &mut flight.stage
    else {
        return true;
    };

    // 資産を先に見る（同じフレームに切れ目も届いていれば、資産がそろった後に受けた切れ目になる）。
    if built.is_none() {
        match build.try_recv() {
            Ok(Ok(assets)) => {
                *built = Some(assets);
                // 切れ目が資産より先に届いていた: kanade はもう見張っていないので、印なしの待ちを
                // 送り直してその返事で決める（1 度目の返事は印の台詞の終わり方の記録に残す）。
                if gap_result.is_some() {
                    let Some(rx) = await_gap_again(world, seat, kind, &to) else {
                        return false;
                    };
                    *gap = Some(rx);
                }
            }
            Ok(Err(err)) => {
                error!(
                    event = "skin_switch_failed",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    stage = "build",
                    reason = err.to_string().as_str(),
                    ?kind,
                    to = %to,
                    "新しい資産を作れなかった——元のまま続ける（差し替え・イベント・記憶なし）"
                );
                return false;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                error!(
                    event = "skin_switch_failed",
                    seat = %seat,
                    ghost = seat_ghost_name(world, seat),
                    stage = "build",
                    reason = "worker_gone",
                    ?kind,
                    to = %to,
                    "資産づくりのスレッドが結果を返さずに倒れた——元のまま続ける"
                );
                return false;
            }
        }
    }

    let Some(rx) = gap.as_ref() else {
        return true;
    };
    let reply = match rx.try_recv() {
        Ok(None) => return true,
        Ok(Some(reply)) => reply,
        Err(_) => {
            info!(
                event = "skin_switch_dropped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                reason = "kanade_stopped",
                ?kind,
                to = %to,
                "台詞の切れ目の返事の前に kanade が止まった——切替を取りやめた"
            );
            return false;
        }
    };
    *gap = None;
    match reply {
        TalkGap::Reached { marked, .. } => {
            // 印の台詞の終わり方は 1 度目の返事のもの（送り直しの返事は印なし）。
            let first = match gap_result.take() {
                Some(TalkGap::Reached { marked: first, .. }) => first,
                _ => marked,
            };
            match built.take() {
                Some(assets) => commit(flight, assets, first, wiring, world, seat),
                None => {
                    *gap_result = Some(TalkGap::Reached {
                        marked: first,
                        script: None,
                    });
                    true
                }
            }
        }
        TalkGap::CancelledByUser => {
            info!(
                event = "skin_switch_cancelled",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                ?kind,
                to = %to,
                "切り替えの台詞を利用者が中断した——切替を中止した（差し替え・記憶なし）"
            );
            false
        }
        TalkGap::Left { reason } => {
            // 腕は理由ごとに書き切る（理由が増えたらここでコンパイルが止まる）。
            let reason = match reason {
                GapLeft::NotSteady => {
                    warn!(
                        event = "skin_switch_not_steady",
                        seat = %seat,
                        ghost = seat_ghost_name(world, seat),
                        ?kind,
                        to = %to,
                        "切替要求が届いたとき kanade が定常になかった——無視する"
                    );
                    return false;
                }
                GapLeft::Closing => "closing",
                GapLeft::GhostChange => "ghost_change",
            };
            info!(
                event = "skin_switch_dropped",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                reason,
                ?kind,
                to = %to,
                "台詞の切れ目を待つ間に終了かゴースト切替が始まった——切替を取りやめた"
            );
            false
        }
        TalkGap::NotSent { outcome } => {
            warn!(
                event = "skin_switch_not_sent",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                ?outcome,
                ?kind,
                to = %to,
                "切り替え前のイベントを送れなかった——切替を取りやめた"
            );
            false
        }
    }
}

/// 印なしの待ちを送り直す。送れなければ `error!(skin_switch_send_failed)` で `None`。
fn await_gap_again(
    world: &World,
    seat: GhostSeatId,
    kind: SkinKind,
    to: &str,
) -> Option<ReplyReceiver<TalkGap>> {
    let (reply, rx) = reply_channel();
    let sent = seat_kanade(world, seat).is_some_and(|k| {
        k.send(KanadeMsg::AwaitTalkGap { raise: None, reply })
            .is_ok()
    });
    if !sent {
        error!(
            event = "skin_switch_send_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            ?kind,
            to,
            "台詞の切れ目の待ちを送り直せなかった（kanade は止まっている）——切替を取りやめた"
        );
        return None;
    }
    debug!(
        event = "skin_switch_gap_recheck",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        ?kind,
        to,
        "切れ目の返事が資産より先に届いた——資産がそろったので待ちを送り直す"
    );
    Some(rx)
}

/// 資産がそろった後に切れ目を受けた: ゴースト切替が進んでいれば取りやめ、無ければ世代を進め、
/// 荷物を置き場へ置き、返信の受け手を控え、seriko へ差し替えを頼んで頼んだ段へ進む。置き場を
/// 引き上げるのはこの関数の間だけ（戻った後は表示の橋渡しだけが荷物を生かす＝seriko が倒れれば
/// 返信の送り手も消え、頼んだ段が脱落を見て印を消す）。
fn commit(
    flight: &mut SkinSwitchInFlight,
    mut built: SwapBuilt,
    marked: Option<MarkedEnd>,
    wiring: &mut RuntimeWiring,
    world: &World,
    seat: GhostSeatId,
) -> bool {
    let kind = flight.kind;
    let to = flight.target.folder.as_str();
    if in_seat_map::<SwitchInFlight>(world, seat).is_some() {
        info!(
            event = "skin_switch_dropped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "ghost_switch",
            ?kind,
            to,
            "差し替えの前にゴースト切替が進んでいた——切替を取りやめた（ゴースト切替が勝つ）"
        );
        return false;
    }
    let epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
    // 置き場を強く持つのは表示の橋渡しだけ。引き上げられなければ橋渡し（seriko）はもう居ない。
    let Some(swap_slot) = wiring.swap_slot.upgrade() else {
        error!(
            event = "skin_switch_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            stage = "seriko",
            reason = "bridge_gone",
            epoch,
            ?kind,
            to,
            "表示の橋渡しが消えていて差し替えの荷物を置けない（seriko は止まっている）——元のまま続ける"
        );
        return false;
    };
    let Some(at) = resolve_frame_now(None, world) else {
        error!(
            event = "skin_switch_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            stage = "seriko",
            reason = "no_frame_time",
            epoch,
            ?kind,
            to,
            "フレームの時刻が無いので差し替えの時刻を決められない——元のまま続ける"
        );
        return false;
    };
    // 判定の事実は荷物を分ける前に組む（分けると `EmoWorld` は荷物の置き場へ動く）。
    let scopes: Vec<u32> = seat_windows(world, seat)
        .into_iter()
        .flat_map(GhostWindows::scopes)
        .filter_map(window_scope)
        .collect();
    let facts = skin_facts_copy::swapped(wiring.presenter(), &scopes, &built);
    built.carry_numbers_from(&wiring.static_binds);
    let (targets, replace, finish) = split(built, epoch, at);
    let kept = targets.iter().map(|&(scope, ..)| scope).collect();
    // seriko は差し替えの依頼で静的な着せ替えを新しいシェルの既定へ置き直す。結線の写しも依頼が届いた
    // 時点で置き直す（ghost の読み直しで控える着せ替えの基準）。
    let new_static = match &replace {
        SerikoReplace::Shell {
            static_binds,
            bind_resolver,
            ..
        } => Some((static_binds.clone(), bind_resolver.clone())),
        SerikoReplace::Balloon { .. } => None,
    };
    let mut replies = Vec::new();
    let mut receivers = Vec::new();
    for &(scope, ..) in &targets {
        let (tx, rx) = reply_channel::<PresentOutcome>();
        replies.push((scope, tx));
        receivers.push((scope, rx));
    }
    // 鍵を持つのは置く一瞬だけ。毒は前の持ち主の panic で、置き場そのものは壊れていない。
    *swap_slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(SwapPayload {
        epoch,
        targets,
        replies,
    });
    let sent = seat_seriko(world, seat).is_some_and(|sink| sink.send_replace(replace, facts));
    if !sent {
        error!(
            event = "skin_switch_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            stage = "seriko",
            epoch,
            ?kind,
            to,
            "seriko へ差し替えを頼めなかった——元のまま続ける"
        );
        swap_slot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        return false;
    }
    debug!(
        event = "skin_switch_replace_sent",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        epoch,
        at = %at,
        ?kind,
        to,
        "seriko へ差し替えを頼んだ"
    );
    if let Some(new_static) = new_static {
        (wiring.static_binds, wiring.bind_resolver) = new_static;
    }
    flight.stage = SkinSwitchStage::Committed {
        epoch,
        replies: receivers,
        kept,
        finish,
        marked,
        committed_at: Instant::now(),
    };
    true
}

/// 頼んだ段の 1 フレーム。印を残すなら `Some`（返信待ち）、消すなら `None`（完了・失敗）。
fn step_committed(
    flight: SkinSwitchInFlight,
    wiring: &mut RuntimeWiring,
    world: &mut World,
    seat: GhostSeatId,
) -> Option<SkinSwitchInFlight> {
    let SkinSwitchInFlight {
        kind,
        target,
        stage,
    } = flight;
    let SkinSwitchStage::Committed {
        epoch,
        mut replies,
        kept,
        finish,
        marked,
        committed_at,
    } = stage
    else {
        // 待ちの段は `step_waiting` の持ち場（呼び手が振り分け済み）。
        return Some(SkinSwitchInFlight {
            kind,
            target,
            stage,
        });
    };
    match poll_replies(&mut replies) {
        Ok(false) => {
            return Some(SkinSwitchInFlight {
                kind,
                target,
                stage: SkinSwitchStage::Committed {
                    epoch,
                    replies,
                    kept,
                    finish,
                    marked,
                    committed_at,
                },
            });
        }
        Ok(true) => {}
        Err((scope, reason)) => {
            error!(
                event = "skin_switch_failed",
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                stage = "attach",
                epoch,
                scope,
                reason = reason.as_str(),
                ?kind,
                to = %target.folder,
                "新しい装着への置き換えが済まなかった——記憶も通知も書かない"
            );
            return None;
        }
    }

    // UI スレッドを止めた時間 `swap_ms`＝このフレームの drain（置き換えの適用はこの中で返信を
    // そろえた）＋後始末。drain は他の指令も捌くので上限の見積もり（実機サインオフで記録）。
    let started = Instant::now();
    let reason = match kind {
        SkinKind::Shell => "shell_switch",
        SkinKind::Balloon => "balloon_switch",
    };
    // シェルの切り替えは外すスコープの移動も知らせなしで捨てるので、スコープを外すより前に置く。
    if kind == SkinKind::Shell {
        let timed = wiring.timed.get_mut();
        let at = timed.frame_now(world, seat, "shell_switch");
        timed.on_shell_switched(world, seat, at);
    }
    // 見た目の値の入れ直しより前に外す（残る窓だけを入れ直す）。
    scope_add::remove_unkept(wiring, seat, world, &kept, reason);
    let standard_before = standard_sizes_before(world, seat);
    match finish {
        SwapFinish::Shell {
            source,
            balloon,
            restored,
            boxes,
            cursors,
            tooltips,
            declared,
            shell_source,
            natives,
        } => {
            finish_shell(
                wiring, world, seat, &target, &source, &balloon, &restored, boxes, cursors,
                &tooltips,
            );
            write_swapped_standard_sizes(world, seat, SkinKind::Shell, &standard_before, &natives);
            let author_dpi = source.shell_author_dpi();
            wiring
                .scope_adds
                .swap_shell_sources(shell_source, author_dpi);
            scope_add::settle_after_switch(wiring, seat, world, Some(&declared));
        }
        SwapFinish::Balloon {
            scopes,
            author_dpi,
            natives,
        } => {
            finish_balloon(wiring, world, seat, &target, scopes, author_dpi);
            write_swapped_standard_sizes(
                world,
                seat,
                SkinKind::Balloon,
                &standard_before,
                &natives,
            );
            wiring
                .scope_adds
                .swap_balloon_sources(&target.dir, author_dpi);
            scope_add::settle_after_switch(wiring, seat, world, None);
        }
    }
    info!(
        event = "skin_switch_done",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        ?kind,
        to = %target.folder,
        epoch,
        ?marked,
        swap_ms = (wiring.last_drain + started.elapsed()).as_secs_f64() * 1000.0,
        since_commit_ms = committed_at.elapsed().as_secs_f64() * 1000.0,
        "シェル・バルーンの切替を終えた"
    );
    None
}

/// 置き換えの返信を覗く（`try_recv` だけ）。届いた成功は外し、全部そろえば `Ok(true)`、まだ残れば
/// `Ok(false)`。失敗の返信か送り手の脱落があれば、最初のものの (scope, 理由) を `Err` で返す。
fn poll_replies(
    replies: &mut Vec<(u32, ReplyReceiver<PresentOutcome>)>,
) -> Result<bool, (u32, String)> {
    let mut failed = None;
    replies.retain(|(scope, rx)| match rx.try_recv() {
        Ok(None) => true,
        Ok(Some(Ok(()))) => false,
        Ok(Some(Err(err))) => {
            failed.get_or_insert((*scope, err.to_string()));
            false
        }
        Err(err) => {
            failed.get_or_insert((*scope, err.to_string()));
            false
        }
    });
    match failed {
        Some(failure) => Err(failure),
        None => Ok(replies.is_empty()),
    }
}

/// 切り替え後の標準の位置の材料。SHIORI の層は前の材料から引き継ぎ（窓は解き直さない）、
/// descript の値とバルーンの配置の値だけを新しいシェルのものへ替える。
pub(super) fn next_default_basis(
    world: &World,
    seat: GhostSeatId,
    source: DescriptSource,
    balloon: BalloonPlacementInputs,
) -> DefaultPlacementBasis {
    let shiori_kv = seat_state::<DefaultPlacementBasis>(world, seat)
        .map(|b| b.shiori_kv.clone())
        .unwrap_or_default();
    DefaultPlacementBasis {
        source,
        balloon,
        shiori_kv,
    }
}

/// シェルの後始末。順は本体のとおり。
#[allow(clippy::too_many_arguments)] // 後始末の残りの欄をそのまま受ける（箱の束・カーソル・ツールチップの定義リストを足した形）
fn finish_shell(
    wiring: &mut RuntimeWiring,
    world: &mut World,
    seat: GhostSeatId,
    target: &SkinCandidate,
    source: &DescriptSource,
    balloon: &BalloonPlacementInputs,
    restored: &[(PersistKey, String)],
    boxes: ShellBoxAssets,
    cursors: ShellCursorAssets,
    tooltips: &ShellTooltipTable,
) {
    // 新しいシェルの箱の束を文字の層へ渡す: 前の箱の面と
    // 箱の文字を捨て、今のサーフェス番号を保ったまま行き先を新しい表で引き直す（`\s` を書かない
    // 次の台詞が新しいシェルの同じ番号のサーフェスの箱へ入る）。
    wiring.scope_adds.box_markers.clone_from(&boxes.markers);
    boxes.hand_to(&mut wiring.runtime.borrow_mut(), world);
    // seriko は差し替えの依頼を `commit` で先に受けているので、箱の表が効いた時刻は文字の層が
    // 受けたこのフレームの時刻で後から届ける（刻みの境目に寄せると箱の字の切り方が文字の層とずれる）。
    match (resolve_frame_now(None, world), seat_seriko(world, seat)) {
        (Some(at), Some(sink)) => sink.send_text_routing_applied(at),
        (None, _) => error!(
            event = "shell_box_table_no_frame_time",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            "フレームの時刻が無いので、箱の表が効いた知らせを seriko へ送らない"
        ),
        (Some(_), None) => {
            debug!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                "finish_shell: seriko の送り手が無いので、箱の表が効いた知らせを送らない"
            )
        }
    }
    // 新しいシェルのカーソルを入れ、今の状態のまま出し直してから前のを捨てる。
    cursors.hand_to(world, Some(seat));
    // 登録済みの読み手が同じ表を見続けるよう、取っ手は替えない。
    wiring.shell_tooltips.replace_from(tooltips);
    // 配置の解決は窓寸を入力に取るので、drain が置き換えで積んだ窓寸の報告をここで先に窓へ
    // 反映し、新しいシェルの寸法で解かせる（同じフレームの後段の照合は取り出し済みで何もしない）。
    reconcile_reported_sizes(&mut wiring.presenter, seat, world);
    let forced = read_balloon_syncscale(&source.ghost_kv, &source.shell_kv);
    relink_after_shell_switch(
        &mut wiring.presenter,
        &mut wiring.capped,
        seat,
        world,
        forced,
    );
    // 読み込みはバルーンの面 0 の windowposition だけを読むので、今出している面の値へ替えて解く。
    // 作者の DPI も、読み直したファイルではなく、出ているバルーンを読み込んだときの値にする。
    let mut balloon = balloon.clone();
    balloon.author_dpi = wiring.balloon_author_dpi;
    for (&scope, &face) in &wiring.balloon_faces {
        let Some(definitions) = wiring.balloon_definitions.get(&scope) else {
            // 面の書き手は束の無いスコープの面を記録しないので、ふだんは起きない。
            debug!(
                seat = %seat,
                ghost = seat_ghost_name(world, seat),
                scope,
                face,
                "finish_shell: 面の定義の束が無いので、読み込みの面 0 の windowposition で解く"
            );
            continue;
        };
        let model = &definitions.for_face(face).model;
        let wp = (model.windowposition(), model.windowposition_raw().clone());
        balloon.windowpositions.insert(scope as usize, wp);
    }
    // 重なりの基底は新しいシェルの設定から置き直す。
    let placement_cfg = build_placement_config(&source.ghost_kv, &source.shell_kv);
    wiring.reseed_zorder_descript_base(placement_cfg.zorder_raw.as_deref());
    // 窓の組も descript の分だけを新しいシェルの値へ取り替える（台本の組は保つ）。お座りの当て直しが
    // 組の子かを読むので、配置の入れ直しより先に替える。
    replace_sticky_descript(world, seat, placement_cfg.sticky_window_raw.as_deref());
    match seat_windows(world, seat).cloned() {
        Some(windows) => {
            apply_shell_descript(world, &windows, source, &balloon, restored);
            // 動かせない指定は descript の段だけを新しいシェルの値へ取り替える（台本の lock は保つ）。
            let scopes: Vec<usize> = windows.scopes().collect();
            replace_balloon_lock_descript(
                world,
                seat,
                &read_balloon_dontmove(&source.ghost_kv, &source.shell_kv, &scopes),
            );
            // 揃え方が変わっても窓寸が同じだと後段の再スナップは置き直さないので、ここで新しい
            // 揃え方へ置き直す。
            reanchor_char_windows(world, &windows);
        }
        None => warn!(
            event = "reseed_skipped",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            reason = "no_ghost_windows",
            to = %target.folder,
            "reseed: 窓の正本が無いので見た目の値を入れ直さない（古い値のまま）"
        ),
    }
    // 標準の位置の材料は起動の準備と同じ形（descript の値＋走っているバルーンの配置の値）で置き直す。
    let basis = next_default_basis(world, seat, source.clone(), balloon);
    put_seat_state(world, seat, basis);
    if !set_shell_dir(world, seat, target.dir.clone()) {
        warn!(
            event = "skin_shell_dir_not_set",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            to = %target.folder,
            "実行系が無いので今のシェルを書き換えられない（更新の対象とメニューの印は古いシェルのまま）"
        );
    }
    // 読み直しは `LastShell` も `OnShellChanged` も出さない。
    if reload_skin_applied(world, seat, SkinKind::Shell, &target.dir) {
        return;
    }
    record_memory(world, seat, SkinKind::Shell, &target.folder);
    let ghost = seat_ref_name(world, seat);
    raise_changed(
        world,
        seat,
        "OnShellChanged",
        vec![skin_ref_name(target), ghost, skin_ref_path(&target.dir)],
    );
}

/// バルーンの後始末。順は本体のとおり（今の面の定義は書き手 [`select_balloon_face`] で入れる。
/// `LastBalloon` は argv で起きたプロセスでも書く）。
fn finish_balloon(
    wiring: &mut RuntimeWiring,
    world: &mut World,
    seat: GhostSeatId,
    target: &SkinCandidate,
    scopes: Vec<BalloonSwapScope>,
    author_dpi: u16,
) {
    // 面の書き手は windowposition が前と同じだと解き直さないので、作者の DPI が替わったら材料の
    // windowposition を空けて、下の書き手に全 scope を新しい換算で解き直させる。
    let ghost = seat_ghost_name(world, seat).to_owned();
    if let Some(from) = swap_balloon_author_dpi(world, seat, author_dpi) {
        info!(
            event = "balloon_author_dpi_swapped",
            seat = %seat,
            ghost = ghost.as_str(),
            from,
            to = author_dpi,
            "バルーンの切り替えで、標準の位置の材料の作者の DPI を入れ替え、面の windowposition を解き直す"
        );
    }
    wiring.balloon_author_dpi = author_dpi;
    let tools = MeasureTools::default();
    for (scope, definitions, background, props) in scopes {
        // 文字の層は同じフレームの再追従が新しいスロットへ結び直す（そのとき背景色も焼き直り、
        // 警告の名前の欄も新しいバルーンのフォルダ名になる）。
        let actor = ActorKey::from(scope.to_string());
        {
            let mut runtime = wiring.runtime.borrow_mut();
            runtime.set_balloon_label(&actor, target.folder.clone());
            runtime.set_balloon_background(actor, background);
        }
        // 表が選んだ面（頼まれた面 → 前の面 → 0）で定義を選び、seriko が出し直す絵の面と揃える。
        wiring.balloon_definitions.insert(scope, definitions);
        let face = install_scope_props(
            wiring,
            world,
            seat,
            scope,
            &props,
            FaceCause::BalloonSwitch,
            &tools,
        )
        .unwrap_or_else(|| wiring.balloon_faces.get(&scope).copied().unwrap_or(0));
        select_balloon_face(wiring, seat, world, scope, face, FaceCause::BalloonSwitch);
        wiring.balloon_visibility.forget_scope(scope);
    }
    // 読み直しは決め方も `LastBalloon` も `OnBalloonChange` も替えない。
    if reload_skin_applied(world, seat, SkinKind::Balloon, &target.dir) {
        return;
    }
    // 記憶に書くので、これが次の起動の選び方になる（`BalloonRoute` に腕を足さない）。
    if !set_current_balloon(world, seat, target) {
        warn!(
            event = "skin_current_balloon_not_set",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            to = %target.folder,
            "起動の文脈が無いので今のバルーンを書き換えられない（更新の対象は古いバルーンのまま）"
        );
    }
    record_memory(world, seat, SkinKind::Balloon, &target.folder);
    raise_changed(
        world,
        seat,
        "OnBalloonChange",
        vec![skin_ref_name(target), skin_ref_path(&target.dir)],
    );
}

/// 読み直しの差し替えなら済んだ印を付けて真。
fn reload_skin_applied(world: &mut World, seat: GhostSeatId, kind: SkinKind, dir: &Path) -> bool {
    if !skin_is_reload(world, seat, kind, dir) {
        return false;
    }
    skin_applied(world, seat);
    true
}

/// 席の実行系の今のシェルと、シェルの層の記憶の置き場を書き換える。実行系が無ければ偽。
pub fn set_shell_dir(world: &mut World, seat: GhostSeatId, dir: PathBuf) -> bool {
    // 実行系が無ければ使い始めないので、置き場を決めず記録も残さない。
    let Some(memory_root) = seat_ghost(world, seat)
        .filter(|g| g.runtime().is_some())
        .map(|g| shell_memory::layer_root(world, g.ghost_dir(), &dir))
    else {
        return false;
    };
    seat_ghost_mut(world, seat).is_some_and(|g| g.set_shell_dir(dir, memory_root))
}

/// 席の今のバルーンの決めを書き換え、実行系が在ればバルーンの層も付け替える。席の決めが無ければ偽。
///
/// 記憶へは `record_memory` が書くので、経路は `Memory`（`BalloonRoute` に腕を足さない）。
pub fn set_current_balloon(world: &mut World, seat: GhostSeatId, target: &SkinCandidate) -> bool {
    let Some(mut current) = world
        .get_resource::<GhostSeatIndex>()
        .and_then(|index| index.entity(seat))
        .and_then(|entity| world.get_mut::<GhostSeatCurrent>(entity))
    else {
        return false;
    };
    current.0.balloon = BalloonDecision {
        route: BalloonRoute::Memory,
        dir: target.dir.clone(),
        folder: Some(target.folder.clone()),
    };
    if let Some(ghost) = seat_ghost(world, seat) {
        ghost.set_balloon_dir(&target.dir);
    }
    true
}

/// 実行系の記憶の書き手で書く。書き手が無ければ `warn!(skin_memory_not_recorded)` で、切替は
/// 成功として扱う（記憶は縮退する）。
fn record_memory(world: &World, seat: GhostSeatId, kind: SkinKind, folder: &str) {
    let Some(publisher) = seat_ghost(world, seat).and_then(SeatGhost::memory_publisher) else {
        warn!(
            event = "skin_memory_not_recorded",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            ?kind,
            "記憶の書き手が無いので切替の選択を記憶へ書けない（切替は成功として扱う）"
        );
        return;
    };
    match kind {
        SkinKind::Shell => record_last_shell(publisher, folder),
        SkinKind::Balloon => record_last_balloon(publisher, folder),
    }
}

/// 切り替えた後のイベントを汎用の入口で GET・返信なしで送る。送れなければ `warn!`（差し替えは
/// 済んでいるので切替は成功のまま）。
fn raise_changed(world: &World, seat: GhostSeatId, id: &'static str, references: Vec<String>) {
    let sent = seat_kanade(world, seat).is_some_and(|k| {
        k.send(KanadeMsg::RaiseEvent {
            id: id.to_owned(),
            references,
            method: ShioriMethod::Get,
            reply: None,
        })
        .is_ok()
    });
    if !sent {
        warn!(
            event = "skin_switch_event_not_sent",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            id,
            "切り替えた後のイベントを送れなかった（kanade は止まっている）——差し替えは済んでいる"
        );
    }
}

/// 荷物の中身（scope ごとの `EmoWorld`・アトラス・作者の DPI）。
type Targets = Vec<(
    u32,
    areka_emo_compose::EmoWorld,
    areka_emo_atlas::AtlasTable,
    u16,
)>;

#[cfg(any(test, feature = "test-support"))]
#[path = "switch_test_support.rs"]
pub mod test_support;

#[cfg(test)]
#[path = "switch_split_tests.rs"]
mod split_tests;
