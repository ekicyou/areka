//! 合成で、動く絵の子と `always` の経過 0 を描く。
//!
//! - 動く絵の子（[`ElementKind::Film`](crate::nesting::ElementKind::Film)）は element を持たず、今の
//!   コマの絵 1 枚だけを、置いた element の位置・描画メソッドで命令にする（下に何も敷かない）。
//! - `always` の animation は、欄が「載っていない」なら経過 0 の pattern を描き、「消えている」なら
//!   何も描かない（[`always_rest_target`]）。経過 0 の求め方は [`always_rest`] の 1 本だけ。
//! - 取り込んだ絵のコマは段の位置＋ X,Y に `overlay` で置く（[`import_op`]）。

use areka_emo_atlas::{AtlasTable, ElementId};
use areka_parsers::shell::Animation;

use crate::atlas_bind::asis_picture;
use crate::import::ImportKey;
use crate::method::{ComposeMethod, is_implemented_name};
use crate::nesting::{FilmId, PartKey, RestTarget, always_rest};
use crate::normalized::Transform;
use crate::origin::OriginId;
use crate::pattern::{Cell, ImportFrame, PatternState};
use crate::plan::{BlitOp, Level};
use crate::world::EmoWorld;

/// 動く絵の子 `film` の今のコマを 1 枚の命令にする。欄が「載っていない」なら経過 0 のコマ、
/// 絵の番号が子のコマに無ければ経過 0 のコマ（`debug!`）、「消えている」なら何も。全透明のコマは
/// `asis` 用の絵が無ければ命令にしない。子の定義が無ければ（起きないはず）描かずに `error!`。
pub(crate) fn film_op(
    world: &EmoWorld,
    atlas: &AtlasTable,
    film: FilmId,
    pattern: &PatternState,
    method: &ComposeMethod,
    transform: Transform,
    origin: OriginId,
) -> Option<BlitOp> {
    let Some(sheet) = world.film_sheet(film) else {
        tracing::error!(
            target: "areka_emo_compose",
            film = film.0,
            "動く絵の子の定義が無い: 描かない"
        );
        return None;
    };
    let rest = sheet.frames[sheet.rest];
    let picture = match pattern.cell(Some(PartKey::Film(film)), 0) {
        Cell::Picture(p) if sheet.frames.contains(&p) => p,
        Cell::Picture(p) => {
            tracing::debug!(
                target: "areka_emo_compose",
                film = film.0,
                picture = p,
                "欄の絵の番号が子のコマに無い: 経過 0 のコマを描く"
            );
            rest
        }
        Cell::Blank => return None,
        Cell::Rest | Cell::Frame(_) | Cell::Imported(_) => rest,
    };
    let element = ElementId(picture);
    if atlas.entry(element).placement.is_none() && asis_picture(world.world(), element).is_none() {
        return None;
    }
    Some(BlitOp {
        element,
        transform,
        method: method.clone(),
        origin,
    })
}

/// 取り込んだ絵のコマ `frame` を段の位置 `offset`＋コマの X,Y に `overlay` で置く命令。全透明の絵は命令に
/// しない。絵の番号が表の外なら（起きないはず）描かずに `debug!`。
pub(crate) fn import_op(
    atlas: &AtlasTable,
    frame: ImportFrame,
    offset: (i64, i64),
    origin: OriginId,
) -> Option<BlitOp> {
    if frame.picture as usize >= atlas.len() {
        tracing::debug!(
            target: "areka_emo_compose",
            picture = frame.picture,
            "取り込んだ絵のコマの絵の番号が表に無い: 描かない"
        );
        return None;
    }
    let element = ElementId(frame.picture);
    atlas.entry(element).placement.as_ref()?;
    Some(BlitOp {
        element,
        transform: Transform::translate(
            offset.0.saturating_add(frame.x),
            offset.1.saturating_add(frame.y),
        ),
        method: ComposeMethod::Overlay,
        origin,
    })
}

/// 着せ替えの段 `BindStep::Import { key, x, y }` の命令: 子の欄が絵ならその絵、欄が空なら子の経過 0 の絵を
/// 段の位置＋ (x, y) に `overlay` で置く。子の無い行（飛ばした行）とどちらの絵も無いときは命令にしない。
pub(crate) fn import_child_op(
    level: &Level<'_>,
    key: ImportKey,
    x: i64,
    y: i64,
    origin: OriginId,
) -> Option<BlitOp> {
    let table = level.world.import_table();
    let child = table.child(key)?;
    let picture = match level.pattern.cell(Some(PartKey::Import(key)), 0) {
        Cell::Picture(p)
            if table
                .sheet(child.sheet)
                .is_some_and(|s| s.frames.contains(&p)) =>
        {
            p
        }
        Cell::Picture(p) => {
            tracing::debug!(
                target: "areka_emo_compose",
                surface = key.surface,
                animation = key.animation,
                position = key.position,
                picture = p,
                "欄の絵の番号が取り込んだ絵の子のコマに無い: 経過 0 のコマを描く"
            );
            child.rest?
        }
        _ => child.rest?,
    };
    import_op(
        level.atlas,
        ImportFrame { picture, x, y },
        (level.offset_x, level.offset_y),
        origin,
    )
}

/// `always` の animation `anim`（面 `surface_id`）の欄が `cell` のとき、経過 0 として描くもの。
/// 「載っていない」ときだけ `Some`。pattern定義は番号が u32 に収まり・描画メソッドが動くときだけ
/// （見える部品の辺と同じ）。
pub(crate) fn always_rest_target<'a>(
    world: &EmoWorld,
    anim: &'a Animation,
    cell: Cell<'_>,
    surface_id: u32,
) -> Option<RestTarget<'a>> {
    if cell != Cell::Rest {
        return None;
    }
    let p = match always_rest(world, surface_id, anim)? {
        RestTarget::Pattern(p) => p,
        picture @ RestTarget::Picture(_) => return Some(picture),
    };
    // 負の番号（何も描かない）と u32 に収まらない番号は、見える部品の辺と同じく先が無い。
    if u32::try_from(p.surface_id).is_err() {
        return None;
    }
    if !is_implemented_name(p.method.as_str()) {
        tracing::debug!(
            target: "areka_emo_compose",
            surface_id,
            animation_id = anim.id,
            method = p.method.as_str(),
            "always の経過 0 の pattern の描画メソッドが動かない: 描かない"
        );
        return None;
    }
    Some(RestTarget::Pattern(p))
}

#[cfg(test)]
#[path = "plan_always_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "plan_import_tests.rs"]
mod import_tests;

#[cfg(test)]
#[path = "plan_bind_import_tests.rs"]
mod bind_import_tests;

#[cfg(test)]
#[path = "film_zero_delay_tests.rs"]
mod zero_delay_tests;
