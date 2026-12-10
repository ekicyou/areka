//! バルーンのプロパティの読み手。
//!
//! `currentghost.balloon.scope(ID).` の面に依る 13 項目と `currentghost.balloon.` の名前の値 6 つを、
//! 読まれた時にバルーンのプロパティの表から答える（プル）。値は表だけが持ち、保存に載せない。

use std::sync::Arc;

use areka_runtime::balloon_props::{BalloonNameKey, BalloonPropsTable, BalloonQuantity};
use areka_sylphya::{PropPath, PullShape, PullSource, SylphyaReader};

use crate::ghost_session::ghost_session_scope_rect::{ScopeSelector, scope_selector};

/// スコープごとの量の読み手（13 の形で 1 つずつ登録する）。
pub(crate) struct BalloonPropSource {
    quantity: BalloonQuantity,
    table: BalloonPropsTable,
}

impl PullSource for BalloonPropSource {
    fn read(&self, path: &PropPath) -> Option<String> {
        let ScopeSelector::Index(scope) = scope_selector(path)? else {
            return None;
        };
        self.table
            .scope_text(u32::try_from(scope).ok()?, self.quantity)
    }
}

/// 今のバルーンの名前の値の読み手（6 つの形で 1 つずつ登録する）。
pub(crate) struct BalloonNameSource {
    key: BalloonNameKey,
    table: BalloonPropsTable,
}

impl PullSource for BalloonNameSource {
    fn read(&self, _path: &PropPath) -> Option<String> {
        self.table.name_text(self.key)
    }
}

/// 13＋6 の形を実行系の読み口へ登録する（`rewire_runtime_consumers` から・同期）。
/// `None`（毎フレームの配線が無い起動）は空の表で登録する＝どの名前も値なし。
pub(crate) fn wire(reader: &SylphyaReader, table: Option<BalloonPropsTable>) {
    let table = table.unwrap_or_else(|| {
        tracing::debug!(
            event = "balloon_props_no_wiring",
            "毎フレームの配線が無いので空のバルーンのプロパティの表で登録した"
        );
        BalloonPropsTable::default()
    });
    for (quantity, pattern) in [
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.num:1
        (BalloonQuantity::Num, "currentghost.balloon.scope(*).num"),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.count:1
        (
            BalloonQuantity::Count,
            "currentghost.balloon.scope(*).count",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.validwidth:1
        (
            BalloonQuantity::ValidWidth,
            "currentghost.balloon.scope(*).validwidth",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.validwidth.initial:1
        (
            BalloonQuantity::ValidWidthInitial,
            "currentghost.balloon.scope(*).validwidth.initial",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.validheight:1
        (
            BalloonQuantity::ValidHeight,
            "currentghost.balloon.scope(*).validheight",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.validheight.initial:1
        (
            BalloonQuantity::ValidHeightInitial,
            "currentghost.balloon.scope(*).validheight.initial",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.lines:1
        (
            BalloonQuantity::Lines,
            "currentghost.balloon.scope(*).lines",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.lines.initial:1
        (
            BalloonQuantity::LinesInitial,
            "currentghost.balloon.scope(*).lines.initial",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.basepos.x:1
        (
            BalloonQuantity::BaseposX,
            "currentghost.balloon.scope(*).basepos.x",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.basepos.y:1
        (
            BalloonQuantity::BaseposY,
            "currentghost.balloon.scope(*).basepos.y",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.char_width:1
        (
            BalloonQuantity::CharWidth,
            "currentghost.balloon.scope(*).char_width",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.background.color:1
        (
            BalloonQuantity::BackgroundColor,
            "currentghost.balloon.scope(*).background.color",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon.scope_28ID_29.vertical:1
        (
            BalloonQuantity::Vertical,
            "currentghost.balloon.scope(*).vertical",
        ),
    ] {
        let shape = PullShape::parse(pattern).expect("固定の形は読める");
        let source = BalloonPropSource {
            quantity,
            table: table.clone(),
        };
        reader.register_pull(shape, Arc::new(source));
    }
    for (key, pattern) in [
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon._6c4e_7528_30d7_30ed_30d1_30c6_30a3_540d:1
        (BalloonNameKey::Name, "currentghost.balloon.name"),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon._6c4e_7528_30d7_30ed_30d1_30c6_30a3_540d:1
        (BalloonNameKey::Path, "currentghost.balloon.path"),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon._6c4e_7528_30d7_30ed_30d1_30c6_30a3_540d:1
        (BalloonNameKey::Craftman, "currentghost.balloon.craftman"),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon._6c4e_7528_30d7_30ed_30d1_30c6_30a3_540d:1
        (BalloonNameKey::Craftmanw, "currentghost.balloon.craftmanw"),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon._6c4e_7528_30d7_30ed_30d1_30c6_30a3_540d:1
        (
            BalloonNameKey::Craftmanurl,
            "currentghost.balloon.craftmanurl",
        ),
        // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html#currentghost.balloon._6c4e_7528_30d7_30ed_30d1_30c6_30a3_540d:1
        (BalloonNameKey::Homeurl, "currentghost.balloon.homeurl"),
    ] {
        let shape = PullShape::parse(pattern).expect("固定の形は読める");
        let source = BalloonNameSource {
            key,
            table: table.clone(),
        };
        reader.register_pull(shape, Arc::new(source));
    }
}

#[cfg(test)]
#[path = "ghost_session_balloon_props_tests.rs"]
mod tests;
