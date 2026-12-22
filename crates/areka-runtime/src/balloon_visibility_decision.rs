//! balloon_visibility の子: 見える・隠すの判断（`decide` と、ライフサイクル信号・利用者の中断・内容の増減の判定）。

use areka_sakura::TalkId;
use dola::{TimePoint, TimeSpan};

use super::super::talk_lifecycle::moved_time;
use super::wait::decide_timeout;
use super::{
    BalloonVisibilityState, ContentDecisions, MeasurementDiscardReason, ScopeVisibility,
    TalkLifecycleSignal, TalkTimeout, VisibilityAction, VisibilityDecision, VisibilityLogEvent,
    VisibilityObservations, VisibilityTrigger,
};

/// 本フレームの可視性遷移を決める（純関数・`World` / GPU / 時計に触れない）。
///
/// 判定は 4 段で、この順に依存する——⑴ 表示ライフサイクル信号の畳み込み（会話の開始・占有
/// 終端・待ち時間の指定・選択肢の表示・置き直し・トークの終わり・利用者の中断）、⑵ 利用者の中断による非表示、⑶ 可視コンテンツ駆動の表示・非表示、
/// ⑷ タイムアウトの計測・抑止・満了。⑵ が ⑶ より前にあるのは、中断で隠した scope を ⑶ 以降が
/// 不可視として扱うためである。⑷ が最後にあるのは、満了で消す対象が「本フレームの発行を
/// 反映したあとに可視である scope」だからである。
///
/// `frame_now` はフレームの時刻（`resolve_frame_now`）。`None`（フレームの時刻が無い世界）の
/// フレームではタイムアウトの評価そのものを行わない——時刻が分からないまま満了を名乗ると、
/// 表示を失う側へ倒れるためである。`obs.lifecycle` は、このフレームで時刻の来た知らせ（届いた順）。
pub(super) fn decide(
    state: &mut BalloonVisibilityState,
    obs: &VisibilityObservations,
    frame_now: Option<TimePoint>,
    timeout: TimeSpan,
) -> VisibilityDecision {
    let mut logs: Vec<VisibilityLogEvent> = Vec::new();

    let user_breaks = apply_lifecycle_signals(state, obs, frame_now, &mut logs);
    let broken = decide_user_break(state, obs, !user_breaks.is_empty(), &mut logs);
    let content = decide_content(state, obs, &broken, &mut logs);
    let (timed_out, timeout_notice) =
        decide_timeout(state, obs, frame_now, timeout, &broken, &content, &mut logs);

    // 並びは「中断の非表示 → 全消去の非表示 → 表示 → 満了の非表示」で固定する。中断と次の会話の
    // 開始が同じフレームに届くと中断で隠した scope を表示し直すので、その組だけは順序に意味がある
    // （古い表示が消えてから新しい会話のバルーンが出る）。残りは別々の scope に限られるが、出力の
    // 並びを入力から一意に決めるために順序を決め打つ。
    let mut actions: Vec<VisibilityAction> = Vec::new();
    if !broken.is_empty() {
        actions.push(VisibilityAction::HideScopes {
            scopes: broken,
            trigger: VisibilityTrigger::UserBreak,
        });
    }
    if !content.cleared.is_empty() {
        actions.push(VisibilityAction::HideScopes {
            scopes: content.cleared,
            trigger: VisibilityTrigger::Clear,
        });
    }
    actions.extend(
        content
            .shown
            .iter()
            .map(|&scope| VisibilityAction::Show { scope }),
    );
    if !timed_out.is_empty() {
        actions.push(VisibilityAction::HideScopes {
            scopes: timed_out,
            trigger: VisibilityTrigger::Timeout,
        });
    }

    VisibilityDecision {
        actions,
        logs,
        timeout_notice,
        user_breaks,
    }
}

/// 隠す発行が箱（シェル内バルーン）の文字にも届くかを決める。
///
/// - 文字が 0 に落ちたことによる非表示（`Clear`）は窓だけ——箱のあるサーフェスへ切り替えて
///   普通のバルーンの文字が 0 になっても、箱の文字は出し続ける。
/// - 時間切れ（`Timeout`）は窓と箱の両方。
/// - 利用者の中断（`UserBreak`）は、箱の文字が中断した台詞のものなら箱も。同じ巡に次の台詞の
///   始まりが届いていれば、箱の文字は新しい台詞のものなので隠さない。その台詞が追記なら、箱の
///   文字は中断した台詞のもののままなので隠す。
///
/// `break_covers_boxes` は信号を畳み込んだ後の値（`BalloonVisibilityState::break_covers_boxes`）を渡す。
/// 表示の契機（`Content`）と判断中核が作らない契機（`Explicit`）は隠す発行ではないので偽。
pub(super) fn hide_reaches_boxes(trigger: VisibilityTrigger, break_covers_boxes: bool) -> bool {
    match trigger {
        VisibilityTrigger::Timeout => true,
        VisibilityTrigger::UserBreak => break_covers_boxes,
        VisibilityTrigger::Clear | VisibilityTrigger::Content | VisibilityTrigger::Explicit => {
            false
        }
    }
}

/// 表示ライフサイクル信号を会話単位の状態へ畳み込み、**本フレームの利用者の中断ごとの、そのとき
/// 出ていた台詞のトークの番号**を返す（空なら中断は無い）。
///
/// 占有終端だけでは計測は立たない——トークの終わり（`TalkEnded`）を畳み込んで初めて計測の
/// 成立条件がそろう（`decide_timeout`）。
///
/// 信号の受け取りは配線層の仕事だが、受け取った信号が計測へ及ぼす作用は判断である。
/// 畳み込みは**線の上の到着順どおり**に進める——同じフレームに中断と次の会話の開始が届いた
/// 場合、掛け金の最終値は後から届いた側で決まる。
fn apply_lifecycle_signals(
    state: &mut BalloonVisibilityState,
    obs: &VisibilityObservations,
    frame_now: Option<TimePoint>,
    logs: &mut Vec<VisibilityLogEvent>,
) -> Vec<Option<TalkId>> {
    let mut breaks = Vec::new();
    for signal in &obs.lifecycle {
        match *signal {
            TalkLifecycleSignal::TalkStarted { at, talk_id }
            | TalkLifecycleSignal::TalkAppended { at, talk_id } => {
                // 追記は前のトークの待ち時間を引き継ぎ、箱の字も前の台詞の物のまま。
                if matches!(signal, TalkLifecycleSignal::TalkStarted { .. }) {
                    state.talk_timeout = TalkTimeout::Default;
                    state.break_covers_boxes = false;
                }
                state.talk_id = talk_id;
                state.talk_start = Some(at);
                state.talk_end = None;
                state.talk_had_choice = false;
                if let Some(deadline) = state.deadline.take() {
                    logs.push(VisibilityLogEvent::MeasurementDiscarded {
                        reason: MeasurementDiscardReason::TalkStarted,
                        deadline,
                    });
                }
                state.display_end = None;
                state.signal_gap_warned = false;
                state.break_latch = false;
                // `per_scope.last_glyphs` は**保持する**。直後に届く全消去の観測がゼロへの
                // 下降エッジとして読まれ、会話冒頭の全非表示を導く。
            }
            TalkLifecycleSignal::UserBreak { .. } => {
                // 本フレームで出ているバルーンをすべて隠し、次の会話が始まるまで内容では
                // 出し直さない。
                breaks.push(state.talk_id);
                state.break_latch = true;
                state.break_covers_boxes = true;
            }
            TalkLifecycleSignal::DisplayEndAt { end, .. } => {
                let raised = state.display_end.is_none_or(|known| end > known);
                if !raised {
                    continue;
                }
                state.display_end = Some(end);

                // 満了予定はトークの終わりの後にしか立たず、`talk_lifecycle.rs` の約束では終わりの後に
                // 占有終端は届かない。約束に反して届いたときに黙って延ばさず、破棄して立て直させる。
                if let Some(now) = frame_now
                    && end > now
                    && let Some(deadline) = state.deadline.take()
                {
                    logs.push(VisibilityLogEvent::MeasurementDiscarded {
                        reason: MeasurementDiscardReason::DisplayEndAdvanced,
                        deadline,
                    });
                }
            }
            TalkLifecycleSignal::BalloonTimeout { timeout, .. } => {
                // 待ち時間の指定は到着順に上書きし、最後に届いた値が残る。計測は
                // トークの終わりの後にしか立たず、終わりの後には指定が届かないので、立っている
                // 計測を捨てる相手は構造上無い。
                state.talk_timeout = timeout;
            }
            TalkLifecycleSignal::ChoiceShown { .. } => {
                state.talk_had_choice = true;
            }
            TalkLifecycleSignal::OriginMoved(notice) => {
                // 動かすのは表示の終わりだけ。期限はトークの終わりの後にだけ在り、置き直しの知らせは
                // トークが終わる前にしか届かない。
                state.display_end = state.display_end.map(|end| moved_time(&notice, end));
            }
            TalkLifecycleSignal::TalkEnded { at } => {
                state.talk_end = Some(at);
            }
        }
    }
    breaks
}

/// 利用者の中断で非表示にする scope を返す。
///
/// 対象は**現に出ているバルーンすべて**で、中断の合図が起きた scope だけではない。窓が
/// 見えている scope に加え、隠す発行が箱に届く巡（[`hide_reaches_boxes`]）なら箱に文字が出ている scope も載せる。
/// 窓が隠れていて箱にも届かない scope は載せない（隠す指示を重ねて出さない）。
/// 抑止（ドラッグ・ポインタの滞在）は**見ない**——抑止はタイムアウトだけの規則であり、ダブルクリックした利用者は必ず
/// バルーンの上に居るためである。
fn decide_user_break(
    state: &mut BalloonVisibilityState,
    obs: &VisibilityObservations,
    broke: bool,
    logs: &mut Vec<VisibilityLogEvent>,
) -> Vec<u32> {
    if !broke {
        return Vec::new();
    }

    let mut hidden: Vec<u32> = Vec::new();
    for (&scope, observed) in &obs.scopes {
        let box_text = observed.box_showing
            || observed
                .append_text
                .is_some_and(|text| text.in_box && state.is_broken_append(text.append_at));
        if !observed.visible
            && !(box_text
                && hide_reaches_boxes(VisibilityTrigger::UserBreak, state.break_covers_boxes))
        {
            continue;
        }
        // 初見の scope でも遷移は成立する（装着直後に外から出ているバルーンを隠す形）。
        state
            .per_scope
            .entry(scope)
            .or_insert(ScopeVisibility {
                last_glyphs: 0,
                last_clear_count: 0,
                prev_visible: false,
            })
            .prev_visible = false;
        hidden.push(scope);
        logs.push(VisibilityLogEvent::Transition {
            scope,
            trigger: VisibilityTrigger::UserBreak,
            visible: false,
        });
    }
    hidden
}

/// 可視コンテンツの増減から表示・非表示を導く。
///
/// `broken` は本フレームに利用者の中断で隠した scope（scope 昇順）。ここから先は**隠した後の
/// 姿**で判断する——観測値に本フレームの発行を重ねる既存の流儀と同じである。
fn decide_content(
    state: &mut BalloonVisibilityState,
    obs: &VisibilityObservations,
    broken: &[u32],
    logs: &mut Vec<VisibilityLogEvent>,
) -> ContentDecisions {
    let mut shown: Vec<u32> = Vec::new();
    let mut cleared: Vec<u32> = Vec::new();

    // 走査は scope 昇順（`BTreeMap`）。行動とログの並びが観測可能である以上、走査順そのものを
    // 決定論の一部として固定する。
    for (&scope, observed) in &obs.scopes {
        let visible = observed.visible && !broken.contains(&scope);
        let latched = observed.append_text.map_or(state.break_latch, |text| {
            state.is_broken_append(text.append_at)
        });

        // 初見の scope は「まだ 1 文字も置かれていない」ところから始める。装着直後の観測が
        // ゼロなら以後もエッジは立たず、そのまま不可視で据え置かれる。
        let previous = state.per_scope.entry(scope).or_insert(ScopeVisibility {
            last_glyphs: 0,
            last_clear_count: 0,
            prev_visible: visible,
        });

        let Some(observed_glyphs) = observed.visible_glyphs else {
            // 観測が取れなかったフレーム。増加とも下降とも読まず、`last_glyphs`・
            // `last_clear_count` も据え置く——観測できないことを「消えた」と読むと表示を失う側へ倒れる。
            previous.prev_visible = visible;
            continue;
        };
        let glyphs = observed_glyphs.count;

        let last_glyphs = previous.last_glyphs;
        // 表示の比べる相手: 前に見た後でこの scope の内容が消去されていれば、消去の後に置かれた
        // 文字は空の状態（0）からの増加として数える（同じフレームの全消去＋1 文字でも縁が立つ）。
        let show_baseline = if observed_glyphs.clear_count == previous.last_clear_count {
            last_glyphs
        } else {
            0
        };
        previous.last_glyphs = glyphs;
        previous.last_clear_count = observed_glyphs.clear_count;

        if glyphs > show_baseline && !visible && !latched {
            // 中断の掛け金が掛かっている間は見送る——止めた台本の文字は再生を止めた後も時刻の
            // 進行だけで増えうる。見送りでは記録を作らない（毎フレームの判定は無音）。中断の後に始まった
            // 追記の字は、始まりの知らせがまだ届いていなくても見送らない。
            previous.prev_visible = true;
            shown.push(scope);
            logs.push(VisibilityLogEvent::Transition {
                scope,
                trigger: VisibilityTrigger::Content,
                visible: true,
            });
        } else if glyphs == 0 && last_glyphs > 0 && visible {
            // 部分消去（ゼロ以外への下降）は契機にしない。
            previous.prev_visible = false;
            cleared.push(scope);
            logs.push(VisibilityLogEvent::Transition {
                scope,
                trigger: VisibilityTrigger::Clear,
                visible: false,
            });
        } else {
            // 何も積まないことで毎フレームの判定は無音になる。
            previous.prev_visible = visible;
        }
    }

    ContentDecisions { shown, cleared }
}
