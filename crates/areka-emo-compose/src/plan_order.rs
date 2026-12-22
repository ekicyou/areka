//! 層 (ii) の順と、今のコマ・always の寄与。

use std::collections::HashMap;

use areka_parsers::shell::{Interval, SortOrder};

use super::{Level, PlanScratch, Step};
use crate::method::ComposeMethod;
use crate::nesting::RestTarget;
use crate::normalized::SurfaceMaster;
use crate::origin::OriginId;
use crate::pattern::Cell;
use crate::plan_always::{always_rest_target, import_op};
use crate::plan_mix::NestWord;
#[cfg(doc)]
use {super::push_bind_layer, crate::pattern::PatternState};

/// 層 (ii): 段の有効な着せ替えとコマの描く順（`merged_ids`）と差し込みの決め（`claims`）を作る。
///
/// # 合成合流と method ゲート
///
/// 層(ii) の対象 id 集合へ、この段のコマ（一番上なら [`PatternState`] の今までの欄、部品の段なら
/// 部品の欄の `surface_id` の分）を持つ id を合流する。
/// 合流対象 id 集合 =
/// `{ 今の bind 集合に属する着せ替えの id } ∪ { bind を含まない always の id } ∪ { この段に現在コマを持つ id のうち
/// bind を含む組み合わせでないもの、または現在の bind 集合に属するもの }`（bind 所属条件は下記）。整列は既存の animation-sort 2 段規則を**変更せず**適用する（画家のアルゴリズム）。
/// 各 id で現在コマがあれば**コマが静的な寄与（着せ替えの手順・always の経過 0）を置換**する（各コマは
/// 直前コマをリセットしてベースへ）。コマ・着せ替えの手順・always の経過 0 のいずれも method ゲート
/// （[`ComposeMethod::is_implemented`]）を通し、
/// 描けない語は `debug!`（method 名込み）＋不描画（完全形保持のまま非駆動）。一番上と部品の段は
/// 読む欄だけが違い、規則は同じ 1 本の経路を通る。
///
/// # bind 非所属コマの合流拒否（最後の砦）
///
/// 上記の合流で、**当 surface の `bind` を含む組み合わせ**に属する id のコマは `binds.contains(id)` のときだけ
/// 合流する。`-1` 終端を持たないアニメは末尾到達後に最終コマを保持する仕様ゆえ、着せ替え ID が bind
/// 集合から外れても保持コマが残り得る。上流の掃除が漏れても**外れたパーツが表示に残らない**
/// 不変量を合成計画側でも保証する。**bind に属さないアニメ（純 `random` の `interval` 等）のコマは
/// 無条件で従来どおり合流する**。合成順・重ね順は本ゲートで一切変わらない。
///
/// `binds` は全段で同じものを参照するが、参照先の bind animation は「その surface の `animations` に
/// 定義され `binds` に含まれる」もののみが有効（emo2 の bind パーツ surface は bind を持たない）。
pub(crate) fn order_bind_layer(s: &mut PlanScratch, level: &Level<'_>) {
    let (master, surface_id) = (level.master, level.surface_id);
    // 番号 → 添字の表（同じ番号の animation は畳み込みで 1 つ・先勝ち＝最初の 1 つを指す）。
    s.anims.clear();
    for (i, a) in master.animations.iter().enumerate() {
        s.anims.entry(a.id).or_insert(i);
    }
    // `always` は欄が無くても経過 0 を描くので、いつも重ねる対象に入れる（順は同じ規則）。
    // `bind+always` は着せ替えが有効なときだけ。
    s.merged_ids.clear();
    s.merged_ids.extend(
        master
            .animations
            .iter()
            .filter(|a| {
                if a.interval.needs_bind() {
                    level.binds.contains(a.id)
                } else {
                    a.interval.is_always()
                }
            })
            .map(|a| a.id),
    );
    // 段の欄にコマ（サーフェスを指すコマか取り込んだ絵のコマ）を持つ id を合流（有効な着せ替えでも
    // `always` でもない id も含む）。上で入れた id と重なったものは整列の後に 1 つへ畳む（上で入れた
    // id は有効な着せ替えか `always` なので、下の門は通る）。
    let part = (!level.is_top_level).then_some(surface_id);
    for id in level.pattern.drawn_ids(part) {
        // 最後の砦: `bind` を含む組み合わせのコマは bind 集合に属するときだけ
        // 合流する。純 `bind` のコマは呼ばれて始まったものだけなので、無効でも合流する。bind に属さないアニメは無条件で合流する。
        if is_gated_animation(master, &s.anims, id) && !level.binds.contains(id) {
            tracing::debug!(
                target: "areka_emo_compose",
                surface_id,
                animation_id = id,
                "bind 集合に属さない bind の組み合わせアニメの保持コマ: 合成計画へ合流しない（bindopt 7.1・D9-3）"
            );
            continue;
        }
        s.merged_ids.push(id);
    }

    // 段1/段2: animation-sort の2段規則を**変更せず**合流後 id 集合へ適用する（画家のアルゴリズム写像）。Descend（既定）→ id 昇順に描画（大 id が上）。
    //   Ascend → id 降順に描画（小 id が上）。
    match level.sort {
        SortOrder::Descend => s.merged_ids.sort_unstable(),
        SortOrder::Ascend => s.merged_ids.sort_unstable_by(|a, b| b.cmp(a)),
        // 知らない値（`Other`・`#[non_exhaustive]` の先）は既定 Descend（id 昇順描画）へ倒す。
        // 1 シェル 1 度の warn は読み込み側が `shape_issues` で出す。
        other => {
            tracing::debug!(
                target: "areka_emo_compose",
                surface_id,
                sort = ?other,
                "未知の animation-sort: 既定 Descend（id 昇順描画）として扱う"
            );
            s.merged_ids.sort_unstable();
        }
    }
    s.merged_ids.dedup();

    crate::bind_steps::claim_inserts(s, level);
    s.done.clear();
}

/// 層 (ii) の animation `id` の寄与のうち、手順の展開の要らないもの（今のコマ・`always` の経過 0）を
/// 積む。今のコマは静的な寄与を置き換える。コマの無い有効な着せ替えで描く手順があるなら、
/// 積まずに `true` を返す（呼び手が [`crate::bind_steps::push_bind_contribution`] で手順をたどる）。
///
/// `anims` は段の面の animation の番号 → 添字の表（[`PlanScratch`] の `anims`）。`origin` は animation `id` の出どころ。
pub(crate) fn push_direct(
    steps: &mut Vec<Step>,
    anims: &HashMap<u32, usize>,
    level: &Level<'_>,
    id: u32,
    origin: OriginId,
) -> bool {
    let surface_id = level.surface_id;
    let offset = (level.offset_x, level.offset_y);
    let cell = level.cell(id);
    if let Cell::Imported(frame) = cell {
        steps.extend(import_op(level.atlas, frame, offset, origin).map(Step::Op));
        return false;
    }
    if let Cell::Frame(frame) = cell {
        if frame.method.is_implemented() {
            // 描ける語: frame.surface_id へ (x,y) 累積で入る（循環は取り出すときの visited 判定）。
            let word = NestWord::of(&frame.method);
            steps.push(level.enter(frame.surface_id, frame.x, frame.y, word, origin, 0));
        } else {
            // 描けない語: 完全形は保持しつつ非駆動＝当該コマ不描画。組むたびの
            // 知らせは debug（warn は読み込みが `shape_issues` で 1 度だけ出す）。
            tracing::debug!(
                target: "areka_emo_compose",
                surface_id,
                animation_id = id,
                method = ?frame.method,
                "描けない語の現在コマ: 不描画 skip（完全形保持・非駆動）"
            );
        }
        return false;
    }
    // 同 id の animation は fold 段で単一化済み（先勝ち）ゆえ表の 1 つで足りる。
    let Some(anim) = anims.get(&id).map(|&i| &level.master.animations[i]) else {
        return false;
    };
    if anim.interval.is_always() {
        match always_rest_target(level.world, anim, cell, surface_id) {
            Some(RestTarget::Pattern(p)) => {
                let word = NestWord::of(&ComposeMethod::from_name(p.method.as_str()));
                steps.push(level.enter(p.surface_id as u32, p.x, p.y, word, origin, 0));
            }
            Some(RestTarget::Picture(frame)) => {
                steps.extend(import_op(level.atlas, frame, offset, origin).map(Step::Op));
            }
            None => {}
        }
        return false;
    }
    // コマ無しの有効な着せ替え: 読み込みのときに作った手順を積む（合成のたびに語を引き直さない）。
    if level.world.bind_steps(surface_id, id).is_empty() {
        // `bind` を含む組み合わせ（コマが無いあいだは描かない）か、描くコマが無い: 静的な寄与は無い（再生は seriko の領分）。
        tracing::debug!(
            target: "areka_emo_compose",
            surface_id,
            animation_id = id,
            "有効な着せ替えに描く手順が無い: 静的合成へ寄与なし"
        );
        return false;
    }
    true
}

/// 指定 animation id が当 surface の **`bind` を含む組み合わせ**のアニメか。
///
/// [`push_bind_layer`] の層(ii) 合流条件が「組み合わせのコマは bind 集合に属することを要求する」
/// ための判定。当 surface の `animations` から id を番号 → 添字の表 `anims` で引き、interval が
/// 純 `bind` でない着せ替えの種類なら真。**当 surface に定義の無い id・純 `bind`・bind 種でない id（純 `random` の `interval` 等）は
/// 偽**で、追加ゲートを受けず無条件に合流する。
///
/// 判定は `emo-compose` が既に持つ [`Interval`]（転記層由来）だけで閉じており、bind 種の語彙を
/// 求めて seriko へ依存を逆流させない（依存の向きは parsers → areka → seriko →
/// emo-compose で、逆流させない）。同 id の animation は fold 段で単一化済みゆえ表の 1 つで足りる。
fn is_gated_animation(
    master: &SurfaceMaster,
    anims: &HashMap<u32, usize>,
    animation_id: u32,
) -> bool {
    anims
        .get(&animation_id)
        .map(|&i| &master.animations[i].interval)
        .is_some_and(|interval| interval.needs_bind() && !matches!(interval, Interval::Bind))
}
