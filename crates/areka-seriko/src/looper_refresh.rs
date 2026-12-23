//! looper の子: 台本の合図の後の作り直し（[`LoopRuntime::refresh`]）。

use areka_emo_compose::PatternState;
use areka_sakura::ActorKey;
use dola::TimePoint;

use super::bind_clock::renew_dressed;
use super::hover_renew::renew_hovered;
use super::top_calls::{push_top, put_visible, run_top_calls, start_top_always, top_clock};
use super::{
    LoopRuntime, SerikoLoopConfig, advance_top_anchors, advance_top_plays, arm_slot, glyph_wall,
    note_binds, part_gates, settle, slot_binds, start_top_at, talk_bounds, talk_window, top_gates,
    top_kinds,
};
use crate::origin::CellClock;
use crate::output::DisplayCommand;
use crate::parts::TopOrigin;
use crate::state::{PatternApplyOutcome, ScopeStates, Slot};
use crate::table::LoopTrigger;
use crate::timeline::{FrameStatus, elapsed_since, frame_at};

impl LoopRuntime {
    /// 面の切り替え・着せ替えの変化の直後に呼ぶ。
    ///
    /// 繰り返しの経路を通す表（[`AnimationTable::is_continuous`]）で、`scope` の `slot` の面が
    /// 進行の対象（[`ScopeStates::stage_slots`]・バルーンは知らせの面も）なら、保持している
    /// [`PatternState`] の写しを出来事の時刻 `at` で作り直す: 一番上の `always` の再生が無ければその時刻で作って欄を置き、部品の欄は
    /// [`PartClocks::refresh`]（見えている `always` の時計を作る・回数つきの見えなくなった時計を捨てる・
    /// 抽選の時計と抽選の乱数は触らない（働きのコマの始め・止めと選びの乱数を除く））で作り直す。
    /// `commit_pattern` が変化を返したらその `Show` を返す。
    /// 面が無い（`\s[-1]`・`\b[-1]` の後）なら、その面の回数つきの時計と、部品の 3 語の時計・引き金の
    /// 状態を捨てて何も返さない（[`PartClocks::drop_hidden`]）。
    /// バルーンの窓が閉じていれば時計を作らない（回数つきは捨てる）。
    /// 出来事の時刻は刻みの単調性の番人（`last_seen`）に入れない。始めた再生と時計の始まりは `at` だが、
    /// 欄に置くコマは `at` と直前の刻みの遅い方の時刻の絵（遅れて処理した合図でも、今あるべき絵を出す）。
    ///
    /// 着せ替えの組み合わせを持つ表では、面が見つかったらまず新しく有効になった番号の時刻を控え、古い印と時計を
    /// 捨てる（[`renew_dressed`]）。
    ///
    /// 引き金: 構える条件を満たす面に
    /// 引き金の状態が無ければ（＝[`LoopRuntime::on_surface_changed`] が捨てた後＝面に入った）出来事の
    /// 時刻で構え、一番上の `runonce` をその時刻で鳴らして頭のコマを載せる。状態が在れば（着せ替え・
    /// 窓の知らせ）構え直さず、窓の開け閉めだけを写す。どちらでも 3 語を刻みと同じ形（文字の窓も）で
    /// 出来事の時刻まで判定してから働きのコマを当て、終わりに文字の数えを出来事の時刻まで進める。
    pub(crate) fn refresh(
        &mut self,
        scope: &ActorKey,
        slot: Slot,
        at: TimePoint,
        states: &mut ScopeStates,
    ) -> Option<DisplayCommand> {
        let now = self.last_seen.map_or(at, |last| last.max(at));
        let LoopRuntime {
            config,
            playback,
            warned_negative,
            parts,
            armed,
            feeds,
            stopped_always,
            shifts,
            histories,
            entered_faces,
            binds_on,
            hover_seen,
            work,
            carry,
            ..
        } = self;
        let carried = carry.claim(scope, slot, at);
        let entered = entered_faces.remove(&(scope.clone(), slot));
        let history = histories.entry((scope.clone(), slot)).or_default();
        history.clear();
        let SerikoLoopConfig {
            shell_table,
            balloon_tables,
            pick_rng,
            wait_rng,
            ..
        } = config;
        let table = match slot {
            Slot::Shell => &*shell_table,
            Slot::Balloon => balloon_tables.get(scope)?,
        };
        if !table.is_continuous() {
            return None;
        }
        let Some((_, _, sid, open)) = states
            .stage_slots()
            .into_iter()
            .find(|(s, sl, ..)| s == scope && *sl == slot)
        else {
            parts.drop_hidden(scope, slot, table);
            return None;
        };
        let key = (scope.clone(), slot);
        renew_dressed(
            binds_on,
            armed,
            stopped_always,
            parts,
            &key,
            table,
            states,
            at,
        );
        let hover_lent = renew_hovered(
            hover_seen,
            armed,
            stopped_always,
            parts,
            playback,
            &key,
            table,
            states,
            at,
        );
        let mut pattern = states.current_pattern(scope, slot).clone();
        let (_, has_trigger) = top_kinds(table, sid);
        let talks = table.has_talk();
        // 引き金: 構える条件を満たす面でだけ構える（面に入った）。文字はこの出来事の時刻までに現れた数の
        // 次から数える。
        let revealed = (talks && open).then(|| {
            feeds
                .get(scope)
                .map_or(0, |feed| feed.revealed_at_event(at))
        });
        let state = (has_trigger || talks).then(|| arm_slot(armed, &key, sid, open, at, revealed));
        if carried && let Some(plays) = playback.get_mut(&key) {
            let gates = top_gates(states, scope, slot);
            carry.place(&key, plays, (table, &gates, sid), at, wait_rng, history);
        }
        // 文字の窓（刻みと同じ形・部品も借りる）。
        let bounds = talk_bounds(state.as_deref(), revealed);
        let wall = |glyph| glyph_wall(feeds.get(scope), glyph, at);
        let window = talk_window(bounds, &wall);
        // 置くのは `now` の絵なので、周の錨も `now` まで進めてから読む。
        advance_top_anchors(playback, &key, table.animations(sid), now);
        // 頭のコマを置く `always` 以外の再生（鳴らした引き金と呼び出しで始まったもの）。
        let mut heads = Vec::new();
        // 3 語と排他のアニメーションを刻みと同じ順で出来事の時刻まで決め、働きのコマを合図の時刻まで当てる
        // （頭のコマはこの評価の絵に載せる・待ちの在る頭は次の刻みが置く）。
        let (fired, early, called) = start_top_at(
            state.filter(|_| has_trigger),
            playback,
            &mut pattern,
            warned_negative,
            &key,
            at,
            window.as_ref(),
            (binds_on.get(scope), states.hover_since(scope)),
            (
                stopped_always,
                (table, &top_gates(states, scope, slot), sid),
                pick_rng,
                wait_rng,
            ),
            (open, None),
            history,
            work,
        );
        heads.extend(fired.iter().map(|(anim, _)| anim.id).chain(called));
        let mut shift = early;
        // 残りの `always` を始め、置く `now` の絵まで働きのコマを当てる（遅れて処理した合図）。頭のコマが
        // 排他のアニメーションを止めて門が開いた `always` は、止めた時刻に始めてその頭も当てる。
        if open {
            for round in 0..=table.animations(sid).len() {
                let begun = start_top_always(
                    playback,
                    stopped_always,
                    table,
                    (&top_gates(states, scope, slot), states.hover_since(scope)),
                    scope,
                    slot,
                    sid,
                    if round == 0 { at } else { now },
                    wait_rng,
                    history,
                );
                if round > 0 && !begun {
                    break;
                }
                if let Some(plays) = playback.get_mut(&key) {
                    let gates = top_gates(states, scope, slot);
                    settle(
                        plays,
                        &mut pattern,
                        history,
                        &key,
                        (table, &gates),
                        sid,
                        now,
                    );
                }
                let (top, called) = run_top_calls(
                    playback,
                    &mut pattern,
                    stopped_always,
                    &key,
                    (table, &top_gates(states, scope, slot), sid),
                    now,
                    (pick_rng, wait_rng),
                    history,
                );
                shift = shift.then(top);
                heads.extend(called);
            }
        }
        // 着せ替えが無効の間に呼ばれた再生は頭のコマを置かず、下の進行で止める。
        heads.retain(|&id| {
            table.animations(sid).iter().any(|a| {
                a.id == id
                    && !matches!(a.trigger, LoopTrigger::Always { .. })
                    && a.may_continue(&top_gates(states, scope, slot))
            })
        });
        for anim in table
            .animations(sid)
            .iter()
            .filter(|a| heads.contains(&a.id))
        {
            let Some(p) = playback.get(&key).and_then(|pb| pb.get(&anim.id)) else {
                continue;
            };
            // 刻みの進行と同じく、先頭の待ちの前と止まった頭は前の再生の残りのコマを外す。
            match frame_at(&anim.frames, &p.pace, elapsed_since(now, p.started_at)) {
                FrameStatus::Active(i) | FrameStatus::FinishedResidual(i) => {
                    put_visible(&mut pattern, anim, i);
                }
                FrameStatus::Pending | FrameStatus::Stopped => {
                    pattern.remove(anim.id);
                    let (started_at, pace) = (p.started_at, p.pace);
                    push_top(
                        history,
                        anim.id,
                        Some(CellClock::Play { started_at, pace }),
                        now,
                    );
                }
            }
        }
        if let Some(plays) = playback.get_mut(&key) {
            let gates = top_gates(states, scope, slot);
            settle(
                plays,
                &mut pattern,
                history,
                &key,
                (table, &gates),
                sid,
                now,
            );
        }
        // 前から再生中の欄も、部品と同じく `now` のコマにする（次の刻みを待たない）。
        advance_top_plays(
            &mut pattern,
            playback,
            warned_negative,
            &key,
            (table.animations(sid), &top_gates(states, scope, slot)),
            &heads,
            (now, &hover_lent),
            history,
            &mut work.ids,
        );
        // 部品は面の種類を問わない（バルーンの面の着せ替えの集合は空）。
        if table.has_animated_parts() {
            let plays = playback.get(&key);
            let clock = |id, p: &PatternState| {
                top_clock(
                    table.animations(sid),
                    id,
                    plays.and_then(|pb| pb.get(&id)),
                    p,
                )
            };
            let binds = slot_binds(states, scope, slot);
            let top = TopOrigin {
                clock: &clock,
                binds_on: note_binds(binds_on, armed, &key, binds, at),
                hovered: states.hover_since(scope),
                hover_lent: &hover_lent,
            };
            shift = shift.then(parts.refresh(
                scope,
                slot,
                sid,
                &part_gates(states, scope, slot),
                table,
                (at, now),
                open,
                window.as_ref(),
                (pick_rng, wait_rng),
                &top,
                entered,
                history,
                &mut pattern,
            ));
        }
        // 一番上も部品も窓を読み終えた: この面の数えを出来事の時刻まで進める（同じ区切りを次の刻みで
        // 2 度鳴らさない。文字の列の刈り込みは刻みの最後だけ）。
        if let Some(now_seen) = revealed
            && let Some(state) = armed.get_mut(&key)
        {
            state.advance_talk(now_seen);
        }
        let shown = states.commit_pattern(scope, slot, pattern);
        shifts.apply(scope, slot, shift);
        match shown {
            PatternApplyOutcome::Changed(cmd) => Some(cmd),
            PatternApplyOutcome::Unchanged => None,
        }
    }

    /// 姿を変える前に呼ぶ: `scope` の `slot` の今の面を、出来事の時刻 `at` まで [`LoopRuntime::refresh`]
    /// で進める（文字の区切りを含む引き金の判定と働きのコマ）。`at` が直前の刻みより後でなければ、その刻みが
    /// 済ませているので何もしない。返す指令は、続く処理がこの面の指令を出さない時に呼び手が出す。
    pub(crate) fn catch_up(
        &mut self,
        scope: &ActorKey,
        slot: Slot,
        at: TimePoint,
        states: &mut ScopeStates,
    ) -> Option<DisplayCommand> {
        if self.last_seen.is_some_and(|last| last >= at) {
            return None;
        }
        self.refresh(scope, slot, at, states)
    }
}
