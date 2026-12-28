//! element定義の `--clipping` で切り抜いた絵のエントリを作る。

use areka_parsers::shell::{AppendTarget, ElementClip, Surface};

use std::collections::{BTreeSet, HashMap};

use crate::{
    Animation, AtlasEntry, AtlasKey, ElementId, PictureKind, Placement, Point, Records, Rect,
    SetId, Size, SurfaceSet,
};

pub(crate) struct ClipUse<'a> {
    pub(crate) set: u32,
    pub(crate) rel_path: &'a str,
    pub(crate) clip: ElementClip,
    /// 書いた面と、それが `surface.append` のブレスか。見出しの字は [`Self::heading`] が作る。
    pub(crate) brace: (&'a Surface, bool),
    pub(crate) element: u32,
}

impl ClipUse<'_> {
    /// 番号の多い見出しの字を element の数だけ持たないよう、記録するときに作る。
    pub(crate) fn heading(&self) -> String {
        let (surface, append) = self.brace;
        let word = if append { "surface.append" } else { "surface" };
        heading(word, &surface.targets)
    }
}

/// 全部の組の面の element定義のうち、空でない切り抜きの矩形を持つ行（組・面・element の順）。
pub(crate) fn clip_uses<'a>(sets: &'a [SurfaceSet<'a>]) -> Vec<ClipUse<'a>> {
    let mut uses = Vec::new();
    for (set, surfaces) in sets.iter().enumerate() {
        for (face, surface) in surfaces.surfaces.iter().enumerate() {
            let brace = (surface, surfaces.appends.contains(&face));
            for element in &surface.elements {
                let Some(clip) = element.options.clipping().filter(|c| !c.is_empty()) else {
                    continue;
                };
                uses.push(ClipUse {
                    set: set as u32,
                    rel_path: element.path.as_str(),
                    clip,
                    brace,
                    element: element.layer,
                });
            }
        }
    }
    uses
}

fn heading(brace: &str, targets: &[AppendTarget]) -> String {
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
    format!("{brace}{}", descriptors.join(","))
}

pub(crate) struct ClipViews {
    /// `(親, 矩形) → 0 番のコマの切り抜いた絵`（静止画の親ならその切り抜いた絵）。
    pub(crate) index: Vec<((ElementId, ElementClip), ElementId)>,
    /// 切り抜いた動く絵の `Animation`（鍵は 0 番のコマの切り抜いた絵）。
    pub(crate) animations: Vec<(ElementId, Animation)>,
}

/// 切り抜いた絵のエントリ（動く絵はコマごと）を `keys`・`entries` の末尾へ足す。
///
/// 番号は `(親の番号, 矩形)` の昇順に、0 番のコマの切り抜いた絵、続けて 1 番以降のコマの切り抜いた絵の
/// 順に振る。`animations` は `append_frames` が返した動く絵の親の並び。画像と重ならない使い場所は
/// 作らず、`records` が出すときだけ使い場所ごとに `warn!` を 1 件出す
/// （組 0 だけ。借りたサーフェスの番号は割り当てたもので、作者の番号を知る読み手が記録する）。親が焼けていない使い場所は
/// 何もしない。
pub(crate) fn append_views(
    sets: &[SurfaceSet<'_>],
    uses: &[ClipUse<'_>],
    keys: &mut Vec<AtlasKey>,
    entries: &mut Vec<AtlasEntry>,
    animations: &[(ElementId, Animation)],
    records: Records,
) -> ClipViews {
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
            if records.emits() && u.set == 0 {
                tracing::warn!(
                    target: "areka_emo_atlas",
                    dir = %sets[u.set as usize].base_dir.display(),
                    heading = u.heading(),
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
    let animation_of: HashMap<ElementId, &Animation> =
        animations.iter().map(|(parent, a)| (*parent, a)).collect();
    let mut clipped = ClipViews {
        index: Vec::new(),
        animations: Vec::new(),
    };
    for (parent, clip) in views {
        let parent = ElementId(parent);
        let Some(entry) = view_entry(&entries[parent.0 as usize], clip) else {
            continue;
        };
        let id = push_view(keys, entries, parent, entry);
        clipped.index.push(((parent, clip), id));
        let Some(source) = animation_of.get(&parent) else {
            continue;
        };
        let mut frames = vec![id];
        for &frame in &source.frames[1..] {
            // コマの原寸は 0 番と同じ（`animated::load` が確かめる）ので交わりも同じで、空にならない。
            let entry = view_entry(&entries[frame.0 as usize], clip)
                .expect("animation frames share the parent's original size");
            frames.push(push_view(keys, entries, parent, entry));
        }
        clipped.animations.push((
            id,
            Animation {
                frames,
                delays_ms: source.delays_ms.clone(),
                loop_count: source.loop_count,
            },
        ));
    }
    clipped
}

fn push_view(
    keys: &mut Vec<AtlasKey>,
    entries: &mut Vec<AtlasEntry>,
    parent: ElementId,
    entry: AtlasEntry,
) -> ElementId {
    let id = ElementId(keys.len() as u32);
    keys.push(keys[parent.0 as usize].clone());
    entries.push(entry);
    id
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
