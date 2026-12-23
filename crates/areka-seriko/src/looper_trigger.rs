//! looper の子: 一番上の面の引き金の配線。
//!
//! [`LoopRuntime`](super::LoopRuntime) の刻みと面の切り替えが呼ぶ自由関数を置く: 引き金の状態を構えて
//! 窓の開け閉めを写す（[`arm_slot`]）・一番上の `runonce`／`periodic`／`talk` を判定して再生を始める
//! （[`fire_top_triggers`]）・文字の列と文字の数えの世話（[`observe_talk_cue`]・[`seed_feeds`]・[`rebase_talk_boxes`]・
//! [`revealed_at`]・[`glyph_wall`]・[`settle_talk`]）。「いつ始めるか」の判定は `trigger.rs`、文字が現れる時刻の式は
//! `talk.rs`、始まった再生のコマの進み方は親（抽選の再生と同じ経路）が持ち、ここは配線だけ。
//!
//! # 文字の数えと文字の列の間の決まり
//!
//! 文字の列（スコープごと）の序数は消去と追記の始まりで振り直される（現れなかった文字を末尾から捨て、次の塊が
//! その序数を使う）。そこで、生きている数え（見えている面ごと）はいつも
//! 「列の頭の序数 ≤ 数え済みの序数 ≤ 列の文字の総数」を保つ:
//!
//! - 構える・現すときは、その時刻までに現れた文字の数から数え始める（[`revealed_at`]）。
//! - 刻みの最後に数えを今現れている数まで進め、列はそこまでしか刈り込まない（[`settle_talk`]）。
//! - 消去と追記の始まりの知らせでは、列を切り詰めた直後に、捨てた序数のうち数え済みより前の数だけ数え済みを下げる
//!   （[`observe_talk_cue`]）。数えた字の数は保つ（消去の前に数えた字は、字の時刻が後ろへ動いた後に
//!   捨てられた字も数えたまま）。
//!
//! だから文字の窓が尋ねる序数（前の判定までの数え済み以後・今現れている数より前）は必ず列に在り、
//! 消去や追記の始まりの後に届く文字は必ず「まだ数えていない文字」として数えられる（新しい台詞の頭で口が止まらない）。

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use areka_emo_compose::{PatternState, SurfaceKeyOutcome, TextRoute};
use areka_parsers::sakura::MARKER_COMMAND;
use areka_sakura::contract::APPEND_TAG_CARRIER;
use areka_sakura::{ActorKey, CueCommand, TalkCue};
use dola::TimePoint;

use super::exclusive::{holder_at, settle};
use super::top_calls::{StoppedAlways, push_top, run_top_calls, top_clock};
use super::{Playback, SlotPlayback, TickWork, put_top_play};
use crate::calls::CallOutcome;
use crate::origin::CellHistory;
use crate::pace::Pace;
use crate::resolve::{SurfaceResolver, SurfaceTarget};
use crate::state::{ScopeStates, Slot};
use crate::table::{AnimationTable, LoopAnimation, SlotGates};
use crate::talk::{TalkFeed, TextRouting};
use crate::timeline::{FrameStatus, LoopRng, elapsed_since, frame_at};
use crate::trigger::{Armed, BindsOn, TalkWindow, log_fired};

/// `key` の面の引き金の状態を返す。無ければ `at` を見え始めの時刻として構え（面に入った）、在れば
/// 窓の開け閉めだけを写す: 閉じたら隠し、開いたら `at` を新しい起点にして現す（`runonce` の印は
/// 残るので開き直しでは鳴らない）。
///
/// `revealed` は `at` までにそのスコープで現れた文字の数（[`revealed_at`]）で、`talk` はその次の
/// 文字から数える（面に入るたび・窓が開くたびに数え直す）。文字を数えない面（表に `talk` が
/// 無い・窓が閉じている）では `None` を渡す。
///
/// 呼ぶのは構える条件（一番上に 3 語が在る、または表に `talk` が在る）を満たす面でだけ。
pub(super) fn arm_slot<'a>(
    armed: &'a mut HashMap<(ActorKey, Slot), Armed>,
    key: &(ActorKey, Slot),
    surface_id: u32,
    open: bool,
    at: TimePoint,
    revealed: Option<u64>,
) -> &'a mut Armed {
    match armed.entry(key.clone()) {
        Entry::Occupied(entry) => {
            let state = entry.into_mut();
            state.follow(open, at, revealed);
            state
        }
        Entry::Vacant(entry) => {
            tracing::debug!(
                scope = key.0.as_str(),
                slot = ?key.1,
                surface_id,
                %at,
                "seriko: trigger 面に入った（引き金を構えた）"
            );
            entry.insert(Armed::arm(at, open, revealed))
        }
    }
}

/// 一番上の 3 語の animation `anims` の、`now` までの開始の時刻を `work.due` に (時刻, 排他のアニメーションでない,
/// ID) の昇順で並べる（同じ時刻は排他のアニメーション、次に番号の順）。`talk` は文字の窓 `talk` が在るときだけ
/// 判定され、着せ替えが要る animation は、控え `binds_on` に在る間だけ、有効になった時刻を起点に含めて判定する。
pub(super) fn plan_top_triggers<'a>(
    state: &Armed,
    anims: impl Iterator<Item = &'a LoopAnimation>,
    now: TimePoint,
    talk: Option<&TalkWindow<'_>>,
    (binds_on, hovered): (Option<&BindsOn>, Option<TimePoint>),
    work: &mut TickWork,
) {
    let TickWork { due, starts, .. } = work;
    due.clear();
    for anim in anims {
        state.next_starts_into(anim, now, talk, (binds_on, hovered), starts);
        let tail = anim.options.exclusive.is_none();
        due.extend(starts.iter().map(|&at| (at, tail, anim.id)));
    }
    due.sort_unstable();
}

/// [`plan_top_triggers`] が並べた開始 `due` を順に、その時刻までの働きのコマを当ててから判定し、始まるものを
/// `playback` に入れる（開始の時刻は判定が返した時刻＝`runonce` は見え始め・`periodic` は周の境目・`talk` は
/// 区切りの文字が現れた時刻で、`now` ではない）。文字の数えはここでは進めない（進めるのは刻みの最後の
/// [`settle_talk`]）。
///
/// 返すのは 3 つ: 始まった（animation, 開始の時刻）の列・当てた働きのコマの結果（[`CallOutcome`]）・
/// 呼び出しで始まった animation の番号の列。
///
/// 「再生中か」は刻みの時刻でなく開始の時刻で測る: `playback` に在って、その時刻のコマがまだ終わり
/// （負の番号で停止・末尾）でないこと。開始の時刻には終えていて、まだ片付けて
/// いない再生は、その時刻まで進めて片付けてから（終わりの記録は刻みの進行と同じ 1 件）入れ替える。
/// 始める前に、面の段の働きのコマを開始の時刻まで当てる（前の再生の終わりのコマを落とさない・部品と
/// 同じ順）。
///
/// 同じ時刻 T の中の順: 今ある再生の T の働きのコマ → 引き金 A の開始 → A の T の働きのコマ → 引き金 B
/// の開始 → …（最後の引き金の T の働きのコマは、呼び手が後で回す `run_top_calls` が当てる）。
///
/// 時機の時刻に排他の門に当たる引き金は再生中として消費して始めず（止めていた間の時機をためない）、排他のアニメーションを始めたらその時刻に相手を止める。
///
/// 判定に乱数は引かない（引くのは、当てる働きのコマが相手を 1 つ選ぶときの `pick` だけ）。始めない
/// 経路（隠れている・再生中・境目の前）は記録しない。始まった後の進み方は抽選の
/// 再生と同じ（`playback` に入るだけ）。`talk` の開始は文字の到着ごとに起きうるので
/// `debug!` に留める。
///
/// 終えた再生と、入れ替えた前の時計（無ければ末尾で保っているコマ）は `history` に足す。
#[allow(clippy::too_many_arguments)]
pub(super) fn fire_top_triggers<'a>(
    state: &mut Armed,
    playback: &mut HashMap<(ActorKey, Slot), SlotPlayback>,
    pattern: &mut PatternState,
    warned_negative: &mut HashSet<(ActorKey, Slot, u32)>,
    key: &(ActorKey, Slot),
    due: &[(TimePoint, bool, u32)],
    binds_on: Option<&BindsOn>,
    (stopped, face, pick, wait): (
        &mut StoppedAlways,
        (&'a AnimationTable, &SlotGates<'_>, u32),
        &mut LoopRng,
        &mut LoopRng,
    ),
    history: &mut CellHistory,
) -> (Vec<(&'a LoopAnimation, TimePoint)>, CallOutcome, Vec<u32>) {
    let (table, gates, surface_id) = face;
    let all = table.animations(surface_id);
    let mut fired = Vec::new();
    let (mut outcome, mut called) = (CallOutcome::default(), Vec::new());
    for &(started_at, _, id) in due {
        let Some(anim) = all.iter().find(|a| a.id == id) else {
            continue;
        };
        let (early, started) = run_top_calls(
            playback,
            pattern,
            stopped,
            key,
            face,
            started_at,
            (&mut *pick, &mut *wait),
            history,
        );
        outcome = outcome.then(early);
        called.extend(started);
        let prev = playback.get(key).and_then(|pb| pb.get(&anim.id)).copied();
        // 呼び出しがちょうど開始の時刻に始めた再生は、鳴らした扱いで入れ替えない（頭のコマを当て済み）。
        let playing = prev.is_some_and(|p| {
            p.started_at != started_at
                && matches!(
                    frame_at(
                        &anim.frames,
                        &p.pace,
                        elapsed_since(started_at, p.started_at)
                    ),
                    FrameStatus::Pending | FrameStatus::Active(_)
                )
        });
        let held = playback
            .get(key)
            .and_then(|pb| holder_at(pb, (table, gates), surface_id, anim, started_at));
        if let Some(by) = held {
            tracing::debug!(
                scope = key.0.as_str(),
                slot = ?key.1,
                animation_id = anim.id,
                by,
                %started_at,
                "seriko: 排他のアニメーションの再生中ゆえ始めない（引き金）"
            );
        }
        let Some(word) = state.commit(anim, started_at, playing || held.is_some(), binds_on) else {
            continue;
        };
        if prev.is_none_or(|p| p.started_at != started_at) {
            if let Some(p) = prev {
                put_top_play(
                    pattern,
                    playback,
                    warned_negative,
                    key,
                    anim,
                    p,
                    started_at,
                    history,
                );
            }
            let prev = playback.get(key).and_then(|pb| pb.get(&anim.id));
            let prior = top_clock(all, anim.id, prev, pattern);
            push_top(history, anim.id, prior, started_at);
            playback.entry(key.clone()).or_default().insert(
                anim.id,
                Playback {
                    started_at,
                    acts_through: None,
                    pace: Pace::start(anim, started_at, wait),
                },
            );
        }
        if anim.options.exclusive.is_some()
            && let Some(plays) = playback.get_mut(key)
        {
            settle(
                plays,
                pattern,
                history,
                key,
                (table, gates),
                surface_id,
                started_at,
            );
        }
        log_fired(anim.id, word, started_at, &key.0, key.1, None);
        fired.push((anim, started_at));
    }
    (fired, outcome, called)
}

/// スコープ `scope` で時刻 `at` までに現れた文字の数（序数で数える）。文字がまだ 1 つも届いて
/// いないスコープは 0（届いた最初の文字が序数 0 になる）。
pub(super) fn revealed_at(
    feeds: &HashMap<ActorKey, TalkFeed>,
    scope: &ActorKey,
    at: TimePoint,
) -> u64 {
    feeds.get(scope).map_or(0, |feed| feed.revealed_until(at))
}

/// 序数 `glyph` の文字が現れた時刻。文字の窓の「序数 → 時刻」の写しの中身。
///
/// 窓が尋ねる序数は必ず列に在る（モジュールの doc の決まり）。万一無ければ決まりの破れなので、
/// `warn!` を残して刻みの時刻 `now` で代える（落とさない・黙って時刻を作らない）。開発の
/// ビルドでも同じ道を通る（止めない）。
pub(super) fn glyph_wall(feed: Option<&TalkFeed>, glyph: u64, now: TimePoint) -> TimePoint {
    let at = feed.and_then(|feed| feed.time_of(glyph));
    at.unwrap_or_else(|| {
        tracing::warn!(
            glyph,
            %now,
            "seriko: trigger talk の区切りの文字が文字の列に無い（刻みの時刻で代える）"
        );
        now
    })
}

/// 合図 1 件を種類で振り分け、`cue.actor` の字の行き先と字の列へ当てる（文字の層と同じ順と見分け）。
///
/// `\s` は文字の層の規則の答えで行き先を動かし、名前の形の `\b` は今の面の箱を選び（無い名前でも
/// 記録しない）、字・選択肢・印は行き先の場所へ積む。消去と追記の始まりは現れなかった字を捨て（`\c` は行き先の場所、
/// 全消去と追記の始まりは全部のスコープの全部の場所・行き先を戻すのは全消去だけ）、捨てた序数でそのスコープの全部の数えを揃える。字の列は
/// 行き先か字が初めて届いたときに作る。
pub(super) fn observe_talk_cue(
    feeds: &mut HashMap<ActorKey, TalkFeed>,
    armed: &mut HashMap<(ActorKey, Slot), Armed>,
    routing: &TextRouting,
    cue: &TalkCue,
    resolver: &SurfaceResolver,
) {
    let (scope, at) = (&cue.actor, cue.fire_time);
    match &cue.command {
        CueCommand::Emote { key } => {
            let outcome = resolver.resolve(scope, key).for_text(&routing.surface_ids);
            feed_of(feeds, scope).follow_surface(routing, outcome);
        }
        CueCommand::ShowSurface { id } => {
            let outcome = SurfaceTarget::Show(*id).for_text(&routing.surface_ids);
            feed_of(feeds, scope).follow_surface(routing, outcome);
        }
        CueCommand::BalloonSurface { key } if TextRoute::is_box_key(key) => {
            feed_of(feeds, scope).select_box(routing, key);
        }
        CueCommand::Text(text) | CueCommand::Choice { text, .. } => {
            feed_of(feeds, scope).push_text(at, cue.duration, text);
        }
        CueCommand::Custom { .. } if matches!(cue.command.as_command_carrier(), Some((name, _)) if name == MARKER_COMMAND) =>
        {
            feed_of(feeds, scope).push_mark(at, cue.duration);
        }
        CueCommand::Custom { .. }
            if matches!(
                cue.command.as_command_carrier(),
                Some((APPEND_TAG_CARRIER, _))
            ) =>
        {
            for (scope, feed) in feeds.iter_mut() {
                realign_scope(armed, scope, &feed.cut_unrevealed(at));
            }
        }
        CueCommand::Clear => {
            if let Some(feed) = feeds.get_mut(scope) {
                realign_scope(armed, scope, &feed.restart_chain(at));
            }
        }
        CueCommand::ClearAll => {
            for (scope, feed) in feeds.iter_mut() {
                realign_scope(armed, scope, &feed.restart_all(at, routing));
            }
        }
        _ => {}
    }
}

/// パラレルの流れの合図 1 件を当てる: `\s` だけが、字の行き先と、まだ現れていない字を動かす
/// （[`TalkFeed::follow_flow_surface`]）。ほかの合図は主のトークの字の列に触らない。
pub(super) fn observe_flow_cue(
    feeds: &mut HashMap<ActorKey, TalkFeed>,
    routing: &TextRouting,
    cue: &TalkCue,
    resolver: &SurfaceResolver,
) {
    let target = match &cue.command {
        CueCommand::Emote { key } => resolver.resolve(&cue.actor, key),
        CueCommand::ShowSurface { id } => SurfaceTarget::Show(*id),
        _ => return,
    };
    let outcome = target.for_text(&routing.surface_ids);
    feed_of(feeds, &cue.actor).follow_flow_surface(cue.fire_time, routing, outcome);
}

/// 門が開いた直後に、控えた `\s` の答えの在るスコープの行き先を決め直す（控えの無いスコープは
/// 普通のバルーンのまま＝字の列を作らない）。
pub(super) fn seed_feeds(
    feeds: &mut HashMap<ActorKey, TalkFeed>,
    routing: &TextRouting,
    states: &ScopeStates,
) {
    for (scope, _) in states.current_surfaces(Slot::Shell) {
        let surface = match states.text_surface(&scope) {
            Some(SurfaceKeyOutcome::Show(id)) => Some(id),
            Some(SurfaceKeyOutcome::Hide) => None,
            Some(SurfaceKeyOutcome::Unresolved) | None => continue,
        };
        feed_of(feeds, &scope).seed_surface(routing, surface);
    }
}

/// シェルの切替: 各スコープで箱の場所の `at` より後の字を捨て、新しい表で行き先を決め直し（今の番号が
/// 新しいシェルに無ければ戻り先へ）、捨てた序数でそのスコープの全部の数えを揃える。
pub(super) fn rebase_talk_boxes(
    feeds: &mut HashMap<ActorKey, TalkFeed>,
    armed: &mut HashMap<(ActorKey, Slot), Armed>,
    routing: &TextRouting,
    at: TimePoint,
    fallback: &crate::ShellSurfaceFallback,
) {
    for (scope, feed) in feeds.iter_mut() {
        let candidates = fallback
            .candidates
            .get(scope)
            .map_or(&[][..], Vec::as_slice);
        realign_scope(armed, scope, &feed.rebase_boxes(at, routing, candidates));
    }
}

fn feed_of<'a>(feeds: &'a mut HashMap<ActorKey, TalkFeed>, scope: &ActorKey) -> &'a mut TalkFeed {
    feeds.entry(scope.clone()).or_default()
}

/// 捨てた序数の列 `dropped` で `scope` の全部の数えを揃える（捨てた序数は次の塊の字に振り直される）。
fn realign_scope(armed: &mut HashMap<(ActorKey, Slot), Armed>, scope: &ActorKey, dropped: &[u64]) {
    for ((_, _), state) in armed.iter_mut().filter(|((s, _), _)| s == scope) {
        state.realign_talk(dropped);
    }
}

/// 刻みの最後に呼ぶ: 一番上も部品も文字の窓を読み終えたので、各スコープの数えを今現れている数まで
/// 進め、そこまでの文字を列から刈り込む（序数は変わらない）。
///
/// 数えを進めるのを判定より前に置くと、後から読む側（部品）が同じ区切りを見落とす。隠れた面
/// （閉じたバルーンの窓）は数えを持たないので、刈り込みを止めない。数えが今現れている数より先に
/// 在る間（数えた字の時刻が後ろへ動いた直後）は、その分の文字を列に残す（刈り込みはどの数え済みも
/// 越えない）。
pub(super) fn settle_talk(
    feeds: &mut HashMap<ActorKey, TalkFeed>,
    armed: &mut HashMap<(ActorKey, Slot), Armed>,
    now: TimePoint,
) {
    for (scope, feed) in feeds.iter_mut() {
        let now_seen = feed.revealed_until(now);
        for ((_, _), state) in armed.iter_mut().filter(|((s, _), _)| s == scope) {
            state.advance_talk(now_seen);
        }
        feed.prune_before(now_seen);
    }
}
