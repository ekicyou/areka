//! element定義の `--clipping` で切り抜いた絵のエントリを作る。

use areka_parsers::shell::{AppendTarget, ElementClip};

use std::collections::{BTreeSet, HashMap};

use crate::{
    AtlasEntry, AtlasKey, ElementId, PictureKind, Placement, Point, Records, Rect, SetId, Size,
    SurfaceSet,
};

pub(crate) struct ClipUse<'a> {
    pub(crate) set: u32,
    pub(crate) rel_path: &'a str,
    pub(crate) clip: ElementClip,
    pub(crate) heading: String,
    pub(crate) element: u32,
}

/// 全部の組の面の element定義のうち、空でない切り抜きの矩形を持つ行（組・面・element の順）。
pub(crate) fn clip_uses<'a>(sets: &'a [SurfaceSet<'a>]) -> Vec<ClipUse<'a>> {
    let mut uses = Vec::new();
    for (set, surfaces) in sets.iter().enumerate() {
        for surface in surfaces.surfaces {
            for element in &surface.elements {
                let Some(clip) = element.options.clipping().filter(|c| !c.is_empty()) else {
                    continue;
                };
                uses.push(ClipUse {
                    set: set as u32,
                    rel_path: element.path.as_str(),
                    clip,
                    heading: heading(&surface.targets),
                    element: element.layer,
                });
            }
        }
    }
    uses
}

fn heading(targets: &[AppendTarget]) -> String {
    let descriptors: Vec<String> = targets
        .iter()
        .map(|target| match target {
            AppendTarget::Single(id) => id.to_string(),
            AppendTarget::Range { start, end } => format!("{start}-{end}"),
            AppendTarget::Exclude(id) => format!("!{id}"),
            AppendTarget::ExcludeRange { start, end } => format!("!{start}-{end}"),
            other => format!("{other:?}"),
        })
        .collect();
    format!("surface{}", descriptors.join(","))
}

/// 切り抜いた絵のエントリを `keys`・`entries` の末尾へ足し、`(親, 矩形) → 切り抜いた絵` を返す。
///
/// 番号は `(親の番号, 矩形)` の昇順に振る。画像と重ならない使い場所は作らず、`records` が出すときだけ
/// 使い場所ごとに `warn!` を 1 件出す。親が焼けていない使い場所は何もしない。
pub(crate) fn append_views(
    sets: &[SurfaceSet<'_>],
    uses: &[ClipUse<'_>],
    keys: &mut Vec<AtlasKey>,
    entries: &mut Vec<AtlasEntry>,
    records: Records,
) -> Vec<((ElementId, ElementClip), ElementId)> {
    let mut parent_of: HashMap<&AtlasKey, ElementId> = HashMap::new();
    for (i, key) in keys.iter().enumerate() {
        parent_of.entry(key).or_insert(ElementId(i as u32));
    }
    let mut views: BTreeSet<(u32, ElementClip)> = BTreeSet::new();
    for u in uses {
        let parents: Vec<ElementId> = [PictureKind::Normal, PictureKind::Asis]
            .into_iter()
            .filter_map(|kind| {
                let key = AtlasKey {
                    set: SetId(u.set),
                    rel_path: u.rel_path.to_owned(),
                    kind,
                };
                parent_of.get(&key).copied()
            })
            .collect();
        let Some(&first) = parents.first() else {
            continue;
        };
        let image = entries[first.0 as usize].original;
        if view_entry(&entries[first.0 as usize], u.clip).is_none() {
            if records.emits() {
                tracing::warn!(
                    target: "areka_emo_atlas",
                    dir = %sets[u.set as usize].base_dir.display(),
                    heading = u.heading.as_str(),
                    element = u.element,
                    clip = ?u.clip,
                    image_w = image.w,
                    image_h = image.h,
                    "bake: surfaces.txt の element定義の --clipping の矩形が画像と重ならないので描きません"
                );
            }
            continue;
        }
        views.extend(parents.into_iter().map(|p| (p.0, u.clip)));
    }
    views
        .into_iter()
        .filter_map(|(parent, clip)| {
            let parent = ElementId(parent);
            let entry = view_entry(&entries[parent.0 as usize], clip)?;
            let id = ElementId(keys.len() as u32);
            keys.push(keys[parent.0 as usize].clone());
            entries.push(entry);
            Some(((parent, clip), id))
        })
        .collect()
}

/// 親のエントリを矩形で切り抜いたエントリ（頁の画素は親と共有）。画像と重ならなければ `None`。
pub(crate) fn view_entry(parent: &AtlasEntry, clip: ElementClip) -> Option<AtlasEntry> {
    let image = Span2 {
        x: (0, i64::from(parent.original.w)),
        y: (0, i64::from(parent.original.h)),
    };
    let inside = image.meet(Span2 {
        x: (clip.left, clip.right),
        y: (clip.top, clip.bottom),
    })?;
    let placement = parent.placement.as_ref().and_then(|p| {
        let (tx, ty) = (i64::from(p.trim_offset.x), i64::from(p.trim_offset.y));
        let drawn = Span2 {
            x: (tx, tx + i64::from(p.uv_rect.w)),
            y: (ty, ty + i64::from(p.uv_rect.h)),
        };
        let shown = drawn.meet(inside)?;
        Some(Placement {
            page: p.page,
            uv_rect: Rect {
                x: (i64::from(p.uv_rect.x) + shown.x.0 - tx) as u32,
                y: (i64::from(p.uv_rect.y) + shown.y.0 - ty) as u32,
                w: shown.width() as u32,
                h: shown.height() as u32,
            },
            trim_offset: Point {
                x: (shown.x.0 - inside.x.0) as i32,
                y: (shown.y.0 - inside.y.0) as i32,
            },
        })
    });
    Some(AtlasEntry {
        original: Size {
            w: inside.width() as u32,
            h: inside.height() as u32,
        },
        placement,
    })
}

/// 右・下の端を含まない矩形。
#[derive(Clone, Copy)]
struct Span2 {
    x: (i64, i64),
    y: (i64, i64),
}

impl Span2 {
    fn meet(self, other: Span2) -> Option<Span2> {
        let met = Span2 {
            x: (self.x.0.max(other.x.0), self.x.1.min(other.x.1)),
            y: (self.y.0.max(other.y.0), self.y.1.min(other.y.1)),
        };
        (met.width() > 0 && met.height() > 0).then_some(met)
    }

    fn width(self) -> i64 {
        self.x.1 - self.x.0
    }

    fn height(self) -> i64 {
        self.y.1 - self.y.0
    }
}

#[cfg(test)]
#[path = "clip_tests.rs"]
mod clip_tests;
