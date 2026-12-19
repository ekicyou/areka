//! 窓ごとの当たり判定の出入りの状態と、出入りを決める純関数。
//!
//! 状態の置き場所は `MouseWiring.hover`（鍵＝窓の entity）。結線は `char_watch`。

use areka_kanade::HoverEdge;

/// 窓 1 つの見張りの状態。表に在る＝カーソルがその窓の上に居る。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HoverState {
    pub scope: u32,
    /// 前に見た位置（窓 client 物理 px・動いたかの比べに使う）。
    pub client: (i64, i64),
    /// 前に見た位置（縮約後サーフェス px・Reference に載せる）。
    pub surface: (i64, i64),
    pub region: Option<String>,
    /// seriko へ最後に送った乗っている名前（`region` とは別に持つ）。
    pub anim_region: Option<String>,
    /// 動いたときに見た画面座標（物理 px・面が替わった後の解き直しの元）。
    pub screen: (i64, i64),
    /// この滞在の止まりの時計（名前が替わる・窓の外へ出ると初期値へ戻る）。
    pub rest: RestClock,
}

/// 今の見え方: 窓の上（その位置の当たり判定つき）か、窓の外か。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum HoverSighting {
    Over {
        scope: u32,
        client: (i64, i64),
        surface: (i64, i64),
        region: Option<String>,
    },
    Away,
}

/// 送る出入り 1 つ（Reference0／1＝`surface`・Reference4＝`region`〔無ければ空〕）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HoverSend {
    pub edge: HoverEdge,
    pub surface: (i64, i64),
    pub region: Option<String>,
}

/// 前の状態と今の見え方から、次の状態と送る出入り（送る順）を返す。
pub(super) fn plan_hover(
    prev: Option<&HoverState>,
    now: HoverSighting,
) -> (Option<HoverState>, Vec<HoverSend>) {
    match now {
        HoverSighting::Away => {
            let Some(p) = prev else {
                return (None, Vec::new());
            };
            // 座標は窓の中で最後に見た位置。
            let mut sends = Vec::new();
            if p.region.is_some() {
                sends.push(HoverSend {
                    edge: HoverEdge::Leave,
                    surface: p.surface,
                    region: p.region.clone(),
                });
            }
            sends.push(HoverSend {
                edge: HoverEdge::LeaveAll,
                surface: p.surface,
                region: p.region.clone(),
            });
            (None, sends)
        }
        HoverSighting::Over {
            scope,
            client,
            surface,
            region,
        } => {
            let mut sends = Vec::new();
            match prev {
                None => {
                    sends.push(HoverSend {
                        edge: HoverEdge::EnterAll,
                        surface,
                        region: region.clone(),
                    });
                    if region.is_some() {
                        sends.push(HoverSend {
                            edge: HoverEdge::Enter,
                            surface,
                            region: region.clone(),
                        });
                    }
                }
                Some(p) if p.region != region => {
                    if p.region.is_some() {
                        sends.push(HoverSend {
                            edge: HoverEdge::Leave,
                            surface,
                            region: p.region.clone(),
                        });
                    }
                    if region.is_some() {
                        sends.push(HoverSend {
                            edge: HoverEdge::Enter,
                            surface,
                            region: region.clone(),
                        });
                    }
                }
                Some(_) => {}
            }
            let rest = prev
                .filter(|p| p.region == region)
                .map_or_else(RestClock::default, |p| p.rest);
            let next = HoverState {
                rest,
                scope,
                client,
                surface,
                region,
                anim_region: prev.and_then(|p| p.anim_region.clone()),
                screen: prev.map_or((0, 0), |p| p.screen),
            };
            (Some(next), sends)
        }
    }
}

/// アニメーション向けの名前の見え方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AnimSighting {
    /// 動いた・窓の外・隠れた（同じ名前なら送らない）。
    Seen(Option<String>),
    /// 面が替わった・また見えた後の解き直し（同じ名前でも送る）。
    Rechecked(Option<String>),
}

/// アニメーション向けの名前の次の値と、seriko へ送るか。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AnimPlan {
    pub next: Option<String>,
    pub send: bool,
}

/// 最後に送った名前と今の見え方から、次の名前と送るかを返す。
pub(super) fn plan_anim(prev: Option<&str>, now: AnimSighting) -> AnimPlan {
    match now {
        AnimSighting::Seen(next) => AnimPlan {
            send: next.as_deref() != prev,
            next,
        },
        AnimSighting::Rechecked(next) => AnimPlan { next, send: true },
    }
}

/// 滞在 1 つの止まりの時計。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct RestClock {
    /// この滞在の 1 回を使い切ったか（送った・ボタンを押した）。
    pub spent: bool,
    pub phase: RestPhase,
    /// この滞在で使う止まったと見なす時間（滞在で初めて数え始めるときに 1 回だけ読む）。
    pub hover_ms: Option<u64>,
}

/// 止まりの時計の進み具合。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum RestPhase {
    /// 数えていない（次に動くまで待つ）。
    #[default]
    Settled,
    /// 送れない場面の間（場面が終わった刻みから数え直す）。
    Paused,
    /// 期限（`now_ms` の物差しの ms）。
    Counting { due_ms: u64 },
}

/// 1 刻みぶんの止まりの見え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RestSighting {
    pub now_ms: u64,
    /// この刻みに窓の client 物理 px が 1 でも変わった（控えが無かった刻みも含む）。
    pub moved: bool,
    /// この刻みに押しが届いた、または OS のボタンの今の状態でどれかが押されている。
    pub held: bool,
    /// 送りの門が閉じている（メニュー・muted）か、窓が隠れている。
    pub closed: bool,
}

/// 止まりの時計の 1 刻みですること。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RestPlan {
    Idle,
    /// 期限まで待つ（呼び手が起こしを預ける）。
    Wait {
        due_ms: u64,
    },
    /// 期限が来た（呼び手が送る時点の当たり判定を解いて送る）。
    Due,
}

/// 前の時計と今の見え方から、次の時計とすることを返す。`hover_ms` は滞在で初めて数え始めるときだけ呼ぶ。
pub(super) fn plan_rest(
    prev: RestClock,
    in_region: bool,
    seen: RestSighting,
    hover_ms: impl FnOnce() -> u64,
) -> (RestClock, RestPlan) {
    let settled = RestClock {
        phase: RestPhase::Settled,
        ..prev
    };
    if !in_region || prev.spent {
        return (settled, RestPlan::Idle);
    }
    if seen.held {
        return (
            RestClock {
                spent: true,
                ..settled
            },
            RestPlan::Idle,
        );
    }
    if seen.closed {
        let paused = RestClock {
            phase: RestPhase::Paused,
            ..prev
        };
        return (paused, RestPlan::Idle);
    }
    if seen.moved || prev.phase == RestPhase::Paused {
        let h = prev.hover_ms.unwrap_or_else(hover_ms);
        let due_ms = seen.now_ms + h;
        let next = RestClock {
            spent: false,
            phase: RestPhase::Counting { due_ms },
            hover_ms: Some(h),
        };
        return (next, RestPlan::Wait { due_ms });
    }
    match prev.phase {
        RestPhase::Counting { due_ms } if seen.now_ms >= due_ms => (settled, RestPlan::Due),
        RestPhase::Counting { due_ms } => (prev, RestPlan::Wait { due_ms }),
        _ => (prev, RestPlan::Idle),
    }
}

#[path = "cursor_pick.rs"]
pub(super) mod cursor_pick;

#[cfg(test)]
#[path = "hover_region_tests.rs"]
mod tests;
