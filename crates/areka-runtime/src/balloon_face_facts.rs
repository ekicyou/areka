//! バルーンの読み込みで面ごとに数える事実（面の原寸・最も多い色・画像の数）。

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use areka_emo_atlas::{AtlasTable, SetId};
use areka_emo_compose::{BindSet, Composer, EmoWorld, PatternState};
use areka_emo_present::balloon::ResolvedFace;
use tracing::{debug, warn};

use crate::balloon_props::BalloonNames;

/// 面 1 つの事実。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceFact {
    /// 面の原寸（幅, 高さ・画像の画素）。
    pub extent: (u32, u32),
    /// α が 255 の画素で最も多い色（無ければ透明でない画素で数える）。透明でない画素が無ければ None。
    pub dominant_color: Option<(u8, u8, u8)>,
}

/// バルーンのスコープ 1 つの面ごとの事実。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BalloonFaceFacts {
    pub faces: BTreeMap<u32, FaceFact>,
    pub image_count: u32,
}

/// BalloonScopeAssets と SwapFinish::Balloon が運ぶ 1 スコープぶんの材料。
#[derive(Clone, Debug, Default)]
pub struct BalloonPropsSource {
    pub facts: BalloonFaceFacts,
    pub names: Arc<BalloonNames>,
}

/// 面ごとに、合成の計画の外形と画像の最も多い色を数える。計画が作れない面は表示も出さないので入れない。
pub(crate) fn collect_face_facts(
    world: &EmoWorld,
    atlas: &AtlasTable,
    faces: &[ResolvedFace],
) -> BalloonFaceFacts {
    let mut composer = Composer::new();
    let (binds, pattern) = (BindSet::default(), PatternState::default());
    let mut facts = BalloonFaceFacts::default();
    for face in faces {
        let plan = match composer.plan(world, atlas, face.surface_id, &binds, &pattern) {
            Ok(plan) => plan,
            Err(e) => {
                debug!(
                    surface_id = face.surface_id,
                    error = ?e,
                    "balloon_face_facts: 面の計画が作れないので事実に入れない"
                );
                continue;
            }
        };
        facts.faces.insert(
            face.surface_id,
            FaceFact {
                extent: (plan.extent.w, plan.extent.h),
                dominant_color: face_color(atlas, face),
            },
        );
    }
    facts.image_count = facts.faces.len() as u32;
    facts
}

/// 面の画像の焼かれた範囲の画素を、アトラスの頁から 1 回なめて数える。
fn face_color(atlas: &AtlasTable, face: &ResolvedFace) -> Option<(u8, u8, u8)> {
    let (surface_id, file_name) = (face.surface_id, face.file_name.as_str());
    let no_visible_pixel = || {
        debug!(
            surface_id,
            file = file_name,
            "balloon_face_facts: 面に透明でない画素が無いので色は無し"
        );
        None
    };
    let Some(id) = atlas.resolve(SetId(0), file_name) else {
        warn!(
            surface_id,
            file = file_name,
            "balloon_face_facts: 面の画像がアトラスに無いので色を数えない"
        );
        return None;
    };
    // 全透明の画像は焼かれず配置を持たない。
    let Some(placement) = atlas.entry(id).placement.as_ref() else {
        return no_visible_pixel();
    };
    let rect = placement.uv_rect;
    let Some(page) = atlas.page(placement.page) else {
        warn!(
            surface_id,
            file = file_name,
            page = placement.page,
            "balloon_face_facts: 面の配置が頁を指し損ねたので色を数えない（焼く段の契約違反）"
        );
        return None;
    };
    let stride = page.stride as usize;
    let (x, w) = (rect.x as usize * 4, rect.w as usize * 4);
    let rows = (rect.y as usize..(rect.y + rect.h) as usize)
        .filter_map(|y| page.bytes.get(y * stride + x..y * stride + x + w));
    match dominant_color(rows) {
        (None, _) => no_visible_pixel(),
        (color, true) => {
            debug!(
                surface_id,
                file = file_name,
                "balloon_face_facts: 面に α が 255 の画素が無いので、透明でない画素を割り戻して色を数えた"
            );
            color
        }
        (color, false) => color,
    }
}

/// premultiplied BGRA の画素の行の列から、α が 255 の画素で最も多い色を採る（同数は `(R,G,B)` の小さい方）。
/// α が 255 の画素が無ければ、透明でない画素を α で割り戻して同じ決まりで数える（2 つ目が true）。
fn dominant_color<'a>(rows: impl Iterator<Item = &'a [u8]>) -> (Option<(u8, u8, u8)>, bool) {
    let mut counts = Counts::default();
    // バルーンの絵は同じ色が長く続くので、続いた数をまとめて表へ足す。
    let mut run: Option<([u8; 4], u32)> = None;
    for &pixel in rows.flat_map(|row| row.as_chunks::<4>().0) {
        match &mut run {
            Some((last, n)) if *last == pixel => *n += 1,
            _ => {
                if let Some((last, n)) = run.replace((pixel, 1)) {
                    counts.add(last, n);
                }
            }
        }
    }
    if let Some((last, n)) = run {
        counts.add(last, n);
    }
    let translucent = counts.opaque.is_empty();
    let table = if translucent {
        counts.translucent
    } else {
        counts.opaque
    };
    let color = table
        .into_iter()
        .max_by_key(|&(rgb, n)| (n, Reverse(rgb)))
        .map(|(rgb, _)| ((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8));
    (color, translucent)
}

#[derive(Default)]
struct Counts {
    opaque: HashMap<u32, u32>,
    translucent: HashMap<u32, u32>,
}

impl Counts {
    fn add(&mut self, [b, g, r, a]: [u8; 4], n: u32) {
        match a {
            0 => {}
            255 => *self.opaque.entry(pack(r, g, b)).or_default() += n,
            _ if self.opaque.is_empty() => {
                let un =
                    |c: u8| ((u16::from(c) * 255 + u16::from(a) / 2) / u16::from(a)).min(255) as u8;
                *self
                    .translucent
                    .entry(pack(un(r), un(g), un(b)))
                    .or_default() += n;
            }
            _ => {}
        }
    }
}

fn pack(r: u8, g: u8, b: u8) -> u32 {
    u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
}

#[cfg(test)]
#[path = "balloon_face_facts_tests.rs"]
mod tests;
