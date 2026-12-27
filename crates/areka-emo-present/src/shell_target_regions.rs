//! シェルの読み込みで `region` の画像を読み、読めなかったファイルを記録する。

use std::sync::Arc;

use areka_emo_atlas::ElementDecoder;
use areka_emo_compose::{EmoWorld, RegionMasks};
use areka_parsers::shell::{CollisionShape, ElementPath, LenderId};

use crate::load_records::LoadRecords;
use crate::shell_weave::SetDir;
use crate::shell_weave::sets::set_of;

/// 面の表の全サーフェスの当たり判定の並び（持ち込みを含む）の `region` から、マスクの集まりを作る。
/// 画像は借り口の絵の組のフォルダ（`dirs` の添字は `SetId`）から読む。
/// `records` が出すときだけ、読めなかったファイルごとに `warn!` を 1 件残す。
pub(super) fn load_region_masks(
    world: &EmoWorld,
    dirs: &[SetDir],
    decoder: &impl ElementDecoder,
    records: LoadRecords,
) -> Arc<RegionMasks> {
    let regions = world
        .surface_ids()
        .flat_map(|id| world.hit_regions(id).unwrap_or_default())
        .filter_map(|c| match &c.shape {
            CollisionShape::Region(region) => Some(region),
            _ => None,
        });
    let dir_of = |lender| {
        let set = set_of(world.lenders(), lender);
        dirs[set.0 as usize].dir.as_path()
    };
    let masks = RegionMasks::load(regions, dir_of, decoder);
    if records.emits() {
        // 相手の絵の失敗は、相手ごとの記録が出す。
        let own = |(file, _): &&(ElementPath, String)| file.lender() == LenderId::default();
        for (file, reason) in masks.unreadable().iter().filter(own) {
            tracing::warn!(
                target: "areka_emo_present::shell_target",
                file = file.as_str(),
                reason = reason.as_str(),
                "shell: region の画像が読めないので、その当たり判定を塗らない"
            );
        }
    }
    Arc::new(masks)
}

#[cfg(test)]
#[path = "shell_target_regions_tests.rs"]
mod tests;
