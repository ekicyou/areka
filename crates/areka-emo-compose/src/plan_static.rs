//! 層 (i)（静的 element）の積み荷。

use super::{BlitOp, Level, PlanScratch, Step};
use crate::atlas_bind::asis_picture;
use crate::nesting::ElementKind;
use crate::normalized::Transform;
use crate::origin::{OriginId, OriginKind};
use crate::plan_always::film_op;
use crate::plan_mix::NestWord;

/// 層 (i): 段の面の静的 element を、layer 昇順（同 layer は登場順）で積み荷にする。
///
/// 束縛が `Some(ElementId)` の画像だけを命令にし、`None`（画像の解決に失敗・bind 時に debug 済み）と
/// `placement` が None（全透明）で `asis` 用の絵も無いものは飛ばす。位置は段の位置＋ element の X,Y。
///
/// # element定義の子
///
/// 欄がサーフェスの番号（[`ElementKind::Surface`]）の element定義は、同じ順の位置に子の段へ入る
/// 積み荷を置く（位置は段の位置＋ element定義の X,Y）。子が先祖（`visited`）に在る・面の表に無い・
/// 範囲を超える数のときは、その element定義だけを飛ばして `debug!` を 1 行出す（警告は読み込みの
/// ときに出ている）。動く絵の子は今のコマ 1 枚の命令を置く。
pub(super) fn push_static_element_ops(s: &mut PlanScratch, level: &Level<'_>) {
    let (master, surface_id) = (level.master, level.surface_id);
    // layer 昇順・同 layer は登場順。畳み込み（`fold.rs`）が element番号の昇順に安定ソート済み
    // （不変条件）なので、並べ直さずに記述の順で読む。
    debug_assert!(master.elements.is_sorted_by_key(|e| e.layer));
    let mut nth = 0;
    for (i, element) in master.elements.iter().enumerate() {
        let number = element.layer;
        let repeated = i > 0 && master.elements[i - 1].layer == number;
        nth = if repeated { nth + 1 } else { 0 };
        let kind = OriginKind::Element { number, nth };
        let origin = OriginId::push(&mut s.origins, Some(level.origin), kind);
        let (ex, ey) = element.transform.offset();
        let (x, y) = (
            level.offset_x.saturating_add(ex),
            level.offset_y.saturating_add(ey),
        );
        let skip_reason = match element.kind {
            ElementKind::Image => None,
            ElementKind::SurfaceOutOfRange => Some("番号として扱える範囲を超える数"),
            ElementKind::Film(film) => {
                let transform = Transform::translate(x, y);
                let (world, atlas, pattern) = (level.world, level.atlas, level.pattern);
                let op = film_op(
                    world,
                    atlas,
                    film,
                    pattern,
                    &element.method,
                    transform,
                    origin,
                );
                s.steps.extend(op.map(Step::Op));
                continue;
            }
            ElementKind::Surface(child) if level.world.surface(child).is_none() => {
                Some("面の表に無い番号")
            }
            ElementKind::Surface(child) if s.on_path.contains(&child) => {
                Some("先祖へ戻る参照（循環）")
            }
            ElementKind::Surface(child) => {
                s.steps.push(Step::Enter {
                    surface: child,
                    x,
                    y,
                    word: NestWord::of(&element.method),
                    origin,
                    nth: 0,
                });
                continue;
            }
        };
        if let Some(reason) = skip_reason {
            tracing::debug!(
                target: "areka_emo_compose",
                surface_id,
                element = element.layer,
                child = element.path.as_str(),
                reason,
                "element定義の子のサーフェスを置かない（読み込みのとき warn 済み）"
            );
            continue;
        }
        // 束縛が Some の画像のみ命令化する。None（画像の解決に失敗・bind 時に debug・脱落は読み込みの error 済み）はスキップ。
        let Some(element_id) = level.binding.0.get(i).copied().flatten() else {
            tracing::trace!(
                target: "areka_emo_compose",
                surface_id,
                layer = element.layer,
                path = element.path.as_str(),
                "未束縛の画像 element を静的命令からスキップ（画像の解決に失敗・bind 時 debug 済み）"
            );
            continue;
        };
        // placement None（全透明＝空エントリ）の element は命令化せずスキップ。原寸は
        // 既知ゆえ外形（外形の表）へは寄与するが、転写命令には現れない（通常系・warn しない）。
        // `asis` 用の絵が在る絵は `asis` なら描くので残す（CPU の転写は置き場の無い命令を描かない）。
        if level.atlas.entry(element_id).placement.is_none()
            && asis_picture(level.world.world(), element_id).is_none()
        {
            tracing::trace!(
                target: "areka_emo_compose",
                surface_id,
                layer = element.layer,
                path = element.path.as_str(),
                "placement None（全透明）element を命令からスキップ（外形へは寄与）"
            );
            continue;
        }
        s.steps.push(Step::Op(BlitOp {
            element: element_id,
            transform: Transform::translate(x, y),
            method: element.method.clone(),
            origin,
        }));
    }
}
