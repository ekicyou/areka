//! 行の並べ方を選ぶ（見える数 → 区切り → 配置）。

use crate::cursor_tag::CursorWarnGuard;
use crate::layout::{GlyphMetrics, LayoutEngine, PositionedLine, WrapPlan};
use crate::lookahead::{Basis, TalkLookahead};
use crate::place::PlaceKey;
use crate::state::TextLayerState;
use crate::typeset_plan::{TypesetRule, typeset_plan};
use crate::wrap::WrapMode;

use super::super::{ResolvedBalloonText, decoration};
use super::BreakMemo;

/// 場所 1 つの行の割り当てを作る（「見える数 → 区切り → 配置」の 1 つの手順）。場所に状態が無ければ `None`。
///
/// 本番の提示（[`super::present_actor`]）と検査（`TextLayerRuntime::arrange_for_test`）が同じ関数を呼ぶ。
/// 字幅は引数で受けるので GPU の資源を要らない（検査は決まった字幅を渡す）。
/// 同じ（状態・区間の全文・配置の入力・字幅・時刻）なら同じ行の列を返す（`cursor_warn` は縮退の
/// warn の抑えだけで行の列には効かない）。
///
/// 見える数はいつも届いた内容の表示の時刻から出す（字の表示の時刻を変えない）。文節の
/// 折り返しか、禁則・ぶら下げの設定が在るときに、区間の全文があり、届いた内容がその先頭と
/// 一致するなら、全文の字の列・区切り・装飾で配置する——見えている字の行は
/// 見える数だけで決まり、後から届く字で動かない。
///
/// 字は台本のタグとタグの間のひと続きごとに、それぞれの時刻に分かれて届くので、届いた内容は
/// 台詞の途中までのことが多い。区間の全文は、再生の前に知らされた台本の全部を空回しして作る
/// （持ち主は [`TalkLookahead`]）。全文が無い（先に知らされていない）か、届いた内容が全文の先頭と
/// 食い違うときは、届いた字の列で区切って配置する従来の動きで続ける（記録は持ち主が場所・区間
/// ごとに 1 度だけ出す）。
#[allow(clippy::too_many_arguments)]
pub(in super::super) fn arrange_lines(
    state: &TextLayerState,
    lookahead: &mut TalkLookahead,
    cursor_warn: &mut CursorWarnGuard,
    place: &PlaceKey,
    resolved: &ResolvedBalloonText,
    metrics: &dyn GlyphMetrics,
    breaks: &mut BreakMemo,
    frame_now: dola::TimePoint,
) -> Option<Vec<PositionedLine>> {
    let arrived = state.place_state(place)?;
    let visible = arrived.reveal().visible(frame_now);
    // 配置に使う内容（字の列・装飾）と折返し計画。禁則・ぶら下げが既定なら、1 字ずつ（CharByChar）は
    // 区切りを計算せず、区間の全文にも触れない。文節（BudouxWordWrap）と、禁則・ぶら下げの
    // 設定が在るときは、区間の全文の持ち主に聞き、全文なら全文の側の字の列・区切り・装飾（番号・表）で、
    // そうでなければ届いた字で区切る（warn は持ち主が出す）。字の無い行の丈は今の見た目でなく後ろの字
    // から引く（`Scan::following_glyph_height`・後ろに字が無いときだけ `font_height`）。
    let arrived_plan;
    let (content, wrap) = match resolved.wrap {
        wrap if !resolved.typesetting.is_default() => {
            let rule = TypesetRule {
                wrap,
                typesetting: resolved.typesetting,
            };
            match lookahead.typeset_basis(place, arrived, rule) {
                Some((content, plan)) => (content, WrapPlan::Typeset(plan)),
                None => {
                    arrived_plan = typeset_plan(arrived.items(), rule);
                    (arrived, WrapPlan::Typeset(&arrived_plan))
                }
            }
        }
        WrapMode::CharByChar => (arrived, WrapPlan::CharByChar),
        WrapMode::BudouxWordWrap => match lookahead.basis(place, arrived) {
            Basis::Full { content, plan } => (content, WrapPlan::Segmented(plan)),
            Basis::Arrived => (
                arrived,
                WrapPlan::Segmented(breaks.plan(state.rewrites_at(place), arrived.items())),
            ),
        },
    };
    // `\_l` の座標解決の縮退（`CursorDegrade`）の warn-once を production で有効化する持続 guard を渡す
    // （純挙動は `layout` と完全同一——差は縮退ログの有無のみ）。
    Some(LayoutEngine::layout_styled(
        content.items(),
        visible,
        &resolved.region,
        resolved.mode,
        resolved.font.height,
        metrics,
        wrap,
        decoration::glyph_styles_of(content, resolved),
        &place.actor,
        cursor_warn,
    ))
}
