//! balloon_visibility の子: 待ち時間の設定（既定値と環境変数での短縮）と、会話の後の時間切れの判定。

use std::sync::OnceLock;

use tracing::{info, warn};

use areka_sakura::TalkId;
use dola::{TimePoint, TimeSpan};

use super::decision::hide_reaches_boxes;

use super::{
    BalloonVisibilityState, ContentDecisions, DEFAULT_BALLOON_TIMEOUT, MeasurementDiscardReason,
    MeasurementOrigin, SuppressionKinds, TIMEOUT_ENV_KEY, TalkTimeout, TimeoutSource,
    VisibilityLogEvent, VisibilityObservations, VisibilityTrigger,
};

/// 環境変数の値から短縮指定のミリ秒を長さへ読み取る純関数（環境変数へ触れない・単体テスト可能）。
///
/// - `None`／空／空白のみ → `None`（指定なし＝既定を使う。本番の既定経路なので無音）。
/// - 周辺の空白を落とした**正の**整数 → そのミリ秒の長さ。
/// - `0`・負値・非数・`u64` の範囲超過・長さの型に収まらない値 → `warn!` の上で `None`（既定へ縮退）。
///
/// `0` を受理しないのは、会話の表示終了と同時にバルーンが消えてしまい、実機サインオフで
/// 「既定時間の経過で消える」ことを観測できなくなるためである。`u64::from_str` が負号・小数点・非数字・範囲超過をいずれも `Err`
/// にするため、それらは自然に不正側へ落ちる。
pub(super) fn parse_timeout_ms(value: Option<&str>) -> Option<TimeSpan> {
    let trimmed = value.map(str::trim)?;
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.parse::<u64>().map(TimeSpan::try_from_millis) {
        Ok(Ok(span)) if span > TimeSpan::ZERO => Some(span),
        _ => {
            warn!(
                env = TIMEOUT_ENV_KEY,
                value = trimmed,
                "[balloon-visibility] 待ち時間の指定が不正（正の整数ミリ秒を要する）→ 既定へ縮退"
            );
            None
        }
    }
}

/// 採用する待ち時間とその供給源を決め、1 行記録して返す（環境変数へ触れない）。
///
/// 記録は採用値・供給源・既定値の 3 つを同じ 1 行に載せる。短縮して満了を観測している最中
/// でも「短縮していない既定値が 30 秒であること」を同じ行から確かめられるようにするためである。
pub(super) fn resolve_timeout(value: Option<&str>) -> (TimeSpan, TimeoutSource) {
    let (timeout, source) = match parse_timeout_ms(value) {
        Some(span) => (span, TimeoutSource::Env),
        None => (DEFAULT_BALLOON_TIMEOUT, TimeoutSource::Default),
    };
    info!(
        env = TIMEOUT_ENV_KEY,
        timeout = %timeout,
        source = source.as_str(),
        default = %DEFAULT_BALLOON_TIMEOUT,
        "[balloon-visibility] バルーン非表示までの待ち時間を確定"
    );
    (timeout, source)
}

/// 採用する待ち時間を返す。環境変数はプロセスで**一度だけ**読む。
///
/// 記録もこの初回の解決 1 回きりで、毎フレームの呼び出しでは何も起きない
/// （常時出力でログを埋めない）。
pub fn configured_timeout() -> TimeSpan {
    static RESOLVED: OnceLock<TimeSpan> = OnceLock::new();
    *RESOLVED.get_or_init(|| resolve_timeout(std::env::var(TIMEOUT_ENV_KEY).ok().as_deref()).0)
}

/// このトークの待ち時間を決める。
///
/// 既定は引数で渡された値（30 秒か環境変数。決め方は変えない）。`None` は時間切れで隠さない。
fn talk_timeout(timeout: TalkTimeout, default: TimeSpan) -> Option<TimeSpan> {
    match timeout {
        TalkTimeout::Default => Some(default),
        TalkTimeout::After(span) => Some(span),
        TalkTimeout::Never => None,
    }
}

/// 実効の表示終了と起点の採り方を決める。
///
/// トークの終わりが効くまでは `None`（計測を始めない）。
///
/// - 選択肢つきでないトーク: 占有区間の終端と止まった時刻の早い方で、ちょうど同じなら終端を
///   採る。
/// - 選択肢つきのトーク: 止まった時刻（＝選択の待ちが解けた時刻）をそのまま採り、終端とは
///   比べない——終端は選択肢を出した所なので、比べると待ちの間に待ち時間を使い切った形になる。
fn effective_display_end(
    display_end: TimePoint,
    talk_end: Option<TimePoint>,
    had_choice: bool,
) -> Option<(TimePoint, MeasurementOrigin)> {
    let stopped = talk_end?;
    Some(if had_choice {
        (stopped, MeasurementOrigin::ChoiceWaitEndedAt(stopped))
    } else if stopped < display_end {
        (stopped, MeasurementOrigin::StoppedAt(stopped))
    } else {
        (display_end, MeasurementOrigin::DisplayEnd)
    })
}

/// タイムアウトの計測・抑止・満了を判定し、満了で非表示にする scope と、そのフレームの
/// 時間切れの知らせ（トークの番号）を返す。
pub(super) fn decide_timeout(
    state: &mut BalloonVisibilityState,
    obs: &VisibilityObservations,
    frame_now: Option<TimePoint>,
    timeout: TimeSpan,
    broken: &[u32],
    content: &ContentDecisions,
    logs: &mut Vec<VisibilityLogEvent>,
) -> (Vec<u32>, Option<TalkId>) {
    // フレームの時刻が無いフレームは計測に一切触れない。抑止の持ち越しも止めるため、時刻が
    // 戻ったフレームで解除エッジが改めて立つ——表示を保持する側の縮退。
    let Some(now) = frame_now else {
        return (Vec::new(), None);
    };
    // 文字の観測が取れなかったフレームも同じく触れない。そのフレームは箱の観測も失っていて
    // （配線は同じ借用から両方を読む）、箱にだけ文字が出ている scope が見えないものに数えられる。
    // そのまま進むと「消す対象が無い」で満了予定を捨て、次のフレームに実効の表示終了から
    // 立て直すので、抑止の解けた縁で測り直した分だけ早く隠れる。
    if obs.scopes.values().any(|o| o.visible_glyphs.is_none()) {
        return (Vec::new(), None);
    }

    // 計測しているトークの後に、もう次の追記が始まっている。始まりの知らせが届けば計測は捨てられるので、
    // それまで満了させない。
    if obs.scopes.values().any(|o| {
        o.append_text
            .is_some_and(|text| state.is_unannounced_append(text.append_at))
    }) {
        return (Vec::new(), None);
    }

    // 本フレームの発行を反映した可視 scope。真実源はあくまで観測値で、そこへ本フレームに
    // 発行した表示・非表示を重ねる（第 2 の可視性帳簿を作らない）。表示は最後の行動なので、
    // 中断や全消去で隠した直後に出し直した scope は可視として数える。
    //
    // 「可視」は窓が見えている、または箱に文字が出ていること。
    // 箱の側は本フレームの隠す発行が箱に届いたときだけ消えたとみなす——全消去は窓だけを隠し、
    // 中断は箱の字が中断した台詞の物のときだけ箱にも届く（`hide_reaches_boxes`）。
    let break_reaches_boxes =
        hide_reaches_boxes(VisibilityTrigger::UserBreak, state.break_covers_boxes);
    let mut visible = std::mem::take(&mut state.phase_buffers.visible);
    visible.clear();
    visible.extend(
        obs.scopes
            .iter()
            .filter(|(scope, observed)| {
                let window = if content.shown.contains(scope) {
                    true
                } else if content.cleared.contains(scope) || broken.contains(scope) {
                    false
                } else {
                    observed.visible
                };
                let boxes =
                    observed.box_showing && !(broken.contains(scope) && break_reaches_boxes);
                window || boxes
            })
            .map(|(&scope, _)| scope),
    );
    let decided = decide_visible_timeout(state, obs, now, timeout, content, logs, &visible);
    state.phase_buffers.visible = visible;
    decided
}

fn decide_visible_timeout(
    state: &mut BalloonVisibilityState,
    obs: &VisibilityObservations,
    now: TimePoint,
    timeout: TimeSpan,
    content: &ContentDecisions,
    logs: &mut Vec<VisibilityLogEvent>,
    visible: &[u32],
) -> (Vec<u32>, Option<TalkId>) {
    let suppression = observe_suppression(obs, visible);
    let suppressed = suppression.any();

    // 表示終了信号の欠落: 可視コンテンツが現れたのに信号が 1 件も無い。
    // 本番では占有終端の信号が当の cue の配信時点で送られるため、コンテンツより先に届く
    // （`talk_lifecycle.rs` の Ordering 契約）。ここへ来るのは信号が失われた場合である。
    if state.display_end.is_none() && !content.shown.is_empty() && !state.signal_gap_warned {
        state.signal_gap_warned = true;
        logs.push(VisibilityLogEvent::DisplayEndSignalMissing);
    }

    // 消す対象が 1 つも無くなったら計測は意味を失う（満了で消した直後もここを通る）。
    if visible.is_empty()
        && let Some(deadline) = state.deadline.take()
    {
        logs.push(VisibilityLogEvent::MeasurementDiscarded {
            reason: MeasurementDiscardReason::NoVisibleScope,
            deadline,
        });
    }

    // 計測が成り立つ条件: 占有終端が確立し、トークの終わりが届き、このトークの待ち時間が
    // 「なし」でなく、現在時刻が実効の表示終了に達し、消す対象が居ること。占有終端かトークの
    // 終わりが未着の間は計測を始めない＝表示を保持する。
    let wait = talk_timeout(state.talk_timeout, timeout);
    let eligible = match (state.display_end, wait) {
        (Some(end), Some(wait)) if !visible.is_empty() => {
            effective_display_end(end, state.talk_end, state.talk_had_choice)
                .filter(|&(effective, _)| now >= effective)
                .map(|(effective, origin)| (end, effective, origin, wait))
        }
        _ => None,
    };

    let released = state.prev_suppressed && !suppressed;
    state.prev_suppressed = suppressed;

    if released {
        // 抑止が全て解けた。計測が立っていれば、このトークの待ち時間を**現在時刻起点で改めて**
        // 計り直す（抑止前の残り時間は再開しない）。まだ立っていなければ測り直す相手が無いので、
        // 下の初期確立に任せる。
        state.suppress_logged = false;
        if let Some((_, _, _, wait)) = eligible
            && state.deadline.is_some()
        {
            let deadline = now + wait;
            state.deadline = Some(deadline);
            logs.push(VisibilityLogEvent::MeasurementRestarted { now, deadline });
        }
    }
    if let Some((display_end, effective, origin, wait)) = eligible
        && state.deadline.is_none()
    {
        // 初期確立の起点は**実効の表示終了**＝占有終端と止まった時刻の早い方である（選択肢つきの
        // トークは止まった時刻そのもの・`effective_display_end`）。正典の起点は「スクリプトの表示が終わってから」。
        // 「計測が成り立った最初のフレームの現在時刻 + 待ち時間」ではない——観測はフレーム単位で
        // 飛び飛びに入るため、そちらを採ると観測の遅れがそのまま満了のずれになる。中断で終わった
        // トークは止まった時刻が占有終端より早いので、止まった時刻が起点になる。
        // 中断のみを理由とする即時非表示の経路はこの段には無い。利用者のダブルクリックによる
        // 中断だけは例外で、[`decide`] の別の段（[`decide_user_break`]）が計測を待たずに隠す。
        // 起点の採り方は 1 件記録する（毎フレームは記録しない）。
        let deadline = effective + wait;
        state.deadline = Some(deadline);
        logs.push(VisibilityLogEvent::MeasurementStarted {
            origin,
            display_end,
            deadline,
        });
    }

    let Some(deadline) = state.deadline else {
        return (Vec::new(), None);
    };
    let expired = now >= deadline;
    if !expired {
        return (Vec::new(), None);
    }

    if suppressed {
        // 抑止中の超過は保留し続ける。満了予定は消さず、解除エッジで
        // 取り直す。記録は 1 回の抑止につき 1 件。
        if !state.suppress_logged {
            state.suppress_logged = true;
            logs.push(VisibilityLogEvent::TimeoutSuppressed {
                kinds: suppression,
                deadline,
            });
        }
        return (Vec::new(), None);
    }

    // 満了。本フレームに表示したばかりの scope は対象から外す——出してすぐ消す行動の対を
    // 同じフレームで作らないための縮退で、表示を保持する側へ倒れる。満了予定は残すので、外した
    // scope は次のフレームでその満了予定のまま改めて満了する（消えないまま固着はしない）。
    // なお本番では、コンテンツを運ぶ cue そのものが配信時点で占有終端を先へ
    // 押し出すため、この分岐は信号を失ったときにしか通らない。
    let targets: Vec<u32> = visible
        .iter()
        .copied()
        .filter(|scope| !content.shown.contains(scope))
        .collect();
    if targets.is_empty() {
        return (Vec::new(), None);
    }

    state.deadline = None;
    for &scope in &targets {
        if let Some(previous) = state.per_scope.get_mut(&scope) {
            previous.prev_visible = false;
        }
        logs.push(VisibilityLogEvent::Transition {
            scope,
            trigger: VisibilityTrigger::Timeout,
            visible: false,
        });
    }
    // 隠す対象が居たフレームにだけ、いま出ている台詞のトークの番号を知らせに載せる。
    // 番号が無ければ載せず警告の事象を積む。
    if state.talk_id.is_none() {
        logs.push(VisibilityLogEvent::TimeoutNoticeWithoutTalkId);
    }
    (targets, state.talk_id)
}

/// 本フレームに成立している抑止条件を数える。
///
/// 抑止はドラッグ中と可視のバルーンへの滞在の 2 つだけで、選択肢の行が残っていることは数えない
/// （選択を待つ間はトークの終わりが届かないので、待ちは計測の手前で止まる）。観測が取れなかった
/// 滞在（`None`）は成立しない側へ倒す（消えないまま固着する側へ倒さない）。ポインタの滞在は**可視である scope に限って**効かせる——
/// 不可視の間は離脱の通知が届かず、滞在の記録が残ったままだと恒久的な抑止に固着するためである。
fn observe_suppression(obs: &VisibilityObservations, visible: &[u32]) -> SuppressionKinds {
    SuppressionKinds {
        dragging: obs.dragging,
        hover: obs
            .scopes
            .iter()
            .any(|(scope, observed)| observed.hover == Some(true) && visible.contains(scope)),
    }
}
