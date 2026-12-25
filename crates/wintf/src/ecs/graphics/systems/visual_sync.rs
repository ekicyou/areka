use super::init::format_entity_name;
use crate::bindings::ContainerVisual;
use crate::com::shared::Visual as WucVisual;
use crate::ecs::common::ancestors;
use crate::ecs::graphics::{
    AutoPromotion, ChildClass, GraphicsCommandList, HostAnswer, OwnSurface, OwnerProps, Phase,
    SurfaceInsets, SurfacePlacement, Visual, VisualGraphics, VisualTransform, WorldVisual,
    WucTransform, child_class, owner_props, wuc_children_order, wuc_host_of,
};
use crate::ecs::layout::{Arrangement, GlobalArrangement};
use crate::ecs::types::InsetsPx;
use crate::ecs::window::{Window, WindowInsets};
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::name::Name;
use bevy_ecs::prelude::*;
use tracing::{debug, error, warn};
use windows_core::Interface;
use windows_numerics::{Matrix3x2, Matrix4x4, Vector2, Vector3};

/// 木の同期の係が子として書き換える部品（ChildOf + VisualGraphics を持つ全 Entity）
type SyncChildData = (
    Entity,
    &'static ChildOf,
    &'static mut VisualGraphics,
    Option<&'static Name>,
);

/// 木の同期の係が読むだけの部品（VisualGraphics を持つ全 Entity）
type SyncReadData = (
    Entity,
    &'static VisualGraphics,
    Option<&'static ChildOf>,
    Option<&'static Name>,
);

/// 性質の同期の係が読む部品
type PropertySyncData = (
    Entity,
    &'static Arrangement,
    &'static GlobalArrangement,
    Ref<'static, Visual>,
    &'static VisualGraphics,
    Option<&'static Name>,
    Has<Window>,
    Option<&'static VisualTransform>,
    Option<&'static SurfacePlacement>,
    Option<&'static SurfaceInsets>,
    Option<&'static WindowInsets>,
);

/// 性質の同期の係が見る変化（配置・見た目の部品・見た目の作り直し・変形・置き場・上げ下げの相・余白）
type PropertySyncFilter = Or<(
    Changed<Arrangement>,
    Changed<GlobalArrangement>,
    Changed<Visual>,
    // 見た目が作り直された部品にも写す
    Changed<VisualGraphics>,
    Changed<VisualTransform>,
    Changed<SurfacePlacement>,
    Changed<AutoPromotion>,
    Changed<SurfaceInsets>,
    Changed<WindowInsets>,
)>;

/// 同じ WUC の見た目か（控えは `VisualGraphics::visual()` の複製なので同じポインタになる）。
fn same_visual(a: Option<&WucVisual>, b: &WucVisual) -> bool {
    a.is_some_and(|a| a.get().as_raw() == b.get().as_raw())
}

/// 余白の（左, 上）（物理ピクセル）。
fn top_left(insets: InsetsPx) -> Vector3 {
    Vector3::new(insets.left as f32, insets.top as f32, 0.0)
}

/// 子の種類の決めに読む部品（3 部品・節・手動の目印・上げ下げの相）。
type ClassData = (
    Has<VisualGraphics>,
    Has<WorldVisual>,
    Has<OwnSurface>,
    Has<GraphicsCommandList>,
    Option<&'static AutoPromotion>,
);

/// ECS の ChildOf/Children の木を WUC の見た目の木へ写すシステム
///
/// 未同期の見分けは「控えの親（`parent_visual`）が、いま居るべき親と違う」。居るべき親は
/// [`wuc_host_of`]（節と用意中の自動の持ち主を通り抜けた、いちばん近い祖先の持ち主）で決め、
/// - 祖先の持ち主が見た目を持つ: その見た目
/// - 祖先の持ち主の見た目がまだ無い: 保留（何もしない）
/// - 繋ぐ親が無い（LayoutRoot など・用意中か戻した自動の持ち主）: 根（自分自身の見た目を控えに置く）
///
/// 付け替え（居るべき親の変化）では、古い親の子から外してから新しい親を同期し直す。
/// 親が後から見た目を持てば、根の印と違うので同期し直される。
///
/// 親の持ち主の子は、居るべき親と控えが違う子が出た・親の持ち主かその下で通り抜ける節の
/// `Children` が変わった（並びだけの変化も）・その下の節の相が変わった、のどれかで並べ直す。
/// 並びは [`wuc_children_order`]（節を通り抜けた前順・自動で上げた持ち主は一番下）。
///
/// 重要: 親→子の順序で挿入する必要がある。深さでソートして親が先に処理されるようにする。
///
/// 係には `Err` を返す先が無いので、失敗は記録だけにする（外す失敗は親が先に消えた場合が
/// あるので `debug!`、子の全部を外す失敗は `error!`）。
pub fn visual_hierarchy_sync_system(
    mut vg_queries: ParamSet<(Query<SyncChildData>, Query<SyncReadData>)>,
    child_of_query: Query<&ChildOf>,
    // Children コンポーネント（兄弟順序の権威的ソース）
    children_query: Query<&Children>,
    classes: Query<ClassData>,
    reordered: Query<Entity, Changed<Children>>,
    rephased: Query<Entity, Changed<AutoPromotion>>,
) {
    let parent_of = |e: Entity| child_of_query.get(e).ok().map(|c| c.parent());
    let class_of = |e: Entity| {
        classes
            .get(e)
            .map_or(ChildClass::Other, |(g, node, own, list, auto)| {
                let phase = auto.map_or(Phase::Node, |a| a.rule.phase());
                child_class(g, node, own || list, phase)
            })
    };
    // 節 `e` の子を並びに含める親の持ち主（`e` 自身は通り抜ける側として見る）。
    let passing_host = |e: Entity| {
        let class = |x: Entity| {
            if x == e {
                ChildClass::Node
            } else {
                class_of(x)
            }
        };
        match wuc_host_of(e, parent_of, class) {
            HostAnswer::Host(h) => Some(h),
            HostAnswer::Detached => None,
        }
    };

    let mut affected_parents = std::collections::HashSet::new();
    // (古い親の見た目, 子の見た目)
    let mut detach: Vec<(WucVisual, WucVisual)> = Vec::new();
    let mut roots: Vec<Entity> = Vec::new();
    {
        let query = vg_queries.p1();
        for (entity, child_vg, child_of, _name) in query.iter() {
            let (Some(_), Some(own)) = (child_of, child_vg.visual()) else {
                continue;
            };
            let host = wuc_host_of(entity, parent_of, class_of);
            let expected = match host {
                HostAnswer::Host(h) => {
                    match query.get(h).ok().and_then(|(_, v, _, _)| v.visual()) {
                        Some(v) => v,
                        None => continue,
                    }
                }
                HostAnswer::Detached => own,
            };
            let cached = child_vg.parent_visual();
            if same_visual(cached, expected) {
                continue;
            }
            if let Some(old) = cached.filter(|old| !same_visual(Some(own), old)) {
                detach.push((old.clone(), own.clone()));
            }
            match host {
                HostAnswer::Host(h) => {
                    affected_parents.insert(h);
                }
                HostAnswer::Detached => roots.push(entity),
            }
        }
    }
    for e in reordered.iter() {
        match class_of(e) {
            ChildClass::Owner | ChildClass::AttachedAuto => {
                affected_parents.insert(e);
            }
            ChildClass::Node | ChildClass::DetachedAuto => {
                affected_parents.extend(passing_host(e));
            }
            ChildClass::Other => {}
        }
    }
    affected_parents.extend(rephased.iter().filter_map(passing_host));

    if affected_parents.is_empty() && detach.is_empty() && roots.is_empty() {
        return;
    }
    let depth_of = |e: Entity| ancestors(e, parent_of).count();

    // 付け替えた子を古い親の子から外す（親が先に消えた場合があるので debug!）
    for (old_parent, child) in &detach {
        if let Err(e) = old_parent
            .get()
            .cast::<ContainerVisual>()
            .and_then(|cv| cv.Children())
            .and_then(|c| c.Remove(child.get()))
        {
            debug!(error = ?e, "[visual_hierarchy_sync] Remove from old parent failed");
        }
    }

    for entity in roots {
        let depth = depth_of(entity);
        let mut child_query = vg_queries.p0();
        let Ok((_, _, mut child_vg, child_name)) = child_query.get_mut(entity) else {
            continue;
        };
        let Some(child_visual) = child_vg.visual().cloned() else {
            continue;
        };
        let child_name_str = child_name.map(|n| n.to_string());
        let child_fallback = format!("Entity({:?})", entity);
        let child_display = child_name_str.as_deref().unwrap_or(&child_fallback);
        debug!(
            name = %child_display,
            depth = depth,
            "[visual_hierarchy_sync] Visual hierarchy root"
        );
        child_vg.set_parent_visual(Some(child_visual));
    }

    let mut sorted_parents: Vec<(Entity, usize)> = affected_parents
        .into_iter()
        .map(|e| (e, depth_of(e)))
        .collect();
    sorted_parents.sort_by_key(|&(_, depth)| depth);

    debug!(
        count = sorted_parents.len(),
        "[visual_hierarchy_sync] Processing affected parents (sorted by depth)"
    );

    let children_of = |e: Entity| {
        children_query
            .get(e)
            .map(|c| c.iter().collect())
            .unwrap_or_default()
    };

    for (parent_entity, parent_depth) in sorted_parents {
        let (parent_visual, parent_name) = {
            let parent_query = vg_queries.p1();
            match parent_query.get(parent_entity) {
                Ok((_, pv, _, name)) => match pv.visual() {
                    Some(v) => (v.clone(), name.map(|n| n.to_string())),
                    None => continue,
                },
                Err(_) => continue,
            }
        };
        let parent_fallback = format!("Entity({:?})", parent_entity);
        let parent_display = parent_name.as_deref().unwrap_or(&parent_fallback);

        // 親の VisualCollection を取得（基底 Visual は Children を持たないため
        // ContainerVisual へ cast する）。
        let parent_children = match parent_visual
            .get()
            .cast::<ContainerVisual>()
            .and_then(|cv| cv.Children())
        {
            Ok(c) => c,
            Err(e) => {
                error!(
                    parent = %parent_display,
                    error = ?e,
                    "[visual_hierarchy_sync] Children() failed"
                );
                continue;
            }
        };

        if let Err(e) = parent_children.RemoveAll() {
            error!(
                parent = %parent_display,
                error = ?e,
                "[visual_hierarchy_sync] RemoveAll failed"
            );
            continue;
        }

        // DComp の `add_visual(insertabove=false, ref=None)` を [A,B,C] の順に繰り返すと
        // 下から C,B,A に積まれる。同じ積みは InsertAtBottom を同じ順に呼ぶと得られる
        // （InsertAtTop だと逆順になる）。
        let order = wuc_children_order(parent_entity, children_of, class_of);
        let mut child_query = vg_queries.p0();
        for child_entity in order {
            let Ok((_, _, mut child_vg, child_name)) = child_query.get_mut(child_entity) else {
                continue;
            };
            let child_visual = match child_vg.visual() {
                Some(v) => v.clone(),
                None => continue,
            };
            let child_name_str = child_name.map(|n| n.to_string());
            let child_fallback = format!("Entity({:?})", child_entity);
            let child_display = child_name_str.as_deref().unwrap_or(&child_fallback);

            if let Err(e) = parent_children.InsertAtBottom(child_visual.get()) {
                error!(
                    child = %child_display,
                    depth = parent_depth + 1,
                    parent = %parent_display,
                    error = ?e,
                    "[visual_hierarchy_sync] InsertAtBottom failed"
                );
            } else {
                debug!(
                    child = %child_display,
                    depth = parent_depth + 1,
                    parent = %parent_display,
                    "[visual_hierarchy_sync] InsertAtBottom success"
                );
            }

            // 控えが同じなら書かない（変化の印を立てない）
            if !same_visual(child_vg.parent_visual(), &parent_visual) {
                child_vg.set_parent_visual(Some(parent_visual.clone()));
            }
        }
    }
}

/// Visual プロパティ同期システム
///
/// 配置・不透明度・変形・置き場・上げ下げの相の変化、置き場か変形の外れ、または見た目の作り直しを
/// 検知して Visual のプロパティを同期する。写す値は [`owner_props`] が決める。
/// - 置き場が無い持ち主: 局所の行列 `VisualTransform × 平行移動(Arrangement.offset)`。
///   平行移動だけなら `SetOffset`（`TransformMatrix` は恒等）、ほかは `TransformMatrix`（`Offset` は 0）
/// - 節の下の手動の持ち主: 局所 × 親の節の世界の行列と、自分の不透明度 × 祖先の積（見えなければ 0）
/// - 自動で上げた持ち主: 整数の原点と大きさだけ（行列は恒等・不透明度は 1）
/// - 余白のある持ち主: 位置から [`SurfaceInsets`] の（左, 上）を引く
/// - 窓の根: [`WindowInsets`] の（左, 上）だけ。部品の無い窓の位置には触らない
///
/// WUC の Visual の Offset は物理ピクセル単位で指定する必要がある。
/// DIP の行列の平行移動に GlobalArrangement.transform の拡大（累積DPIスケール）を掛けて物理座標に変換。
/// 版（`VisualVersion`）には触らない（持ち主の変形の変化で版を上げない）。
///
/// Compositionスケジュールで実行。
pub fn visual_property_sync_system(
    changed: Query<Entity, PropertySyncFilter>,
    mut removed_placement: RemovedComponents<SurfacePlacement>,
    mut removed_transform: RemovedComponents<VisualTransform>,
    owners: Query<PropertySyncData>,
) {
    let mut targets: Vec<Entity> = changed.iter().collect();
    targets.extend(removed_placement.read());
    targets.extend(removed_transform.read());
    targets.sort_unstable();
    targets.dedup();
    for (
        entity,
        arrangement,
        global_arrangement,
        visual_component,
        vg,
        name,
        is_window,
        transform,
        placement,
        surface_insets,
        window_insets,
    ) in owners.iter_many(targets).matched()
    {
        let Some(visual_com) = vg.visual().map(|v| v.get()) else {
            continue;
        };

        // 名前は失敗の記録のときだけ作る（位置が動くたびに全部の見た目が通る道）
        let entity_name = || format_entity_name(entity, name);

        // 欄へ直に書かれた NaN の記録。持ち主は fill_world_visuals が訪れないのでここで残す。
        // Visual が変わったときだけ出し、位置が動くたびには繰り返さない。
        if visual_component.is_changed() && visual_component.opacity.is_nan() {
            warn!(
                entity = %entity_name(),
                "[visual_property_sync] 描画面の持ち主の不透明度が NaN なので、1.0 として写す"
            );
        }
        let own_opacity = if !visual_component.is_visible {
            0.0
        } else {
            visual_component.clamped_opacity()
        };
        let local = transform.map_or(Matrix3x2::identity(), |t| t.to_affine())
            * Matrix3x2::from(arrangement.offset);
        let OwnerProps {
            transform: wuc,
            opacity,
            size_px,
        } = owner_props(
            local,
            own_opacity,
            global_arrangement.scale_x(),
            placement.map(|p| &p.0),
        );

        // WindowエンティティはWin32がCompositionTargetを通じて位置を管理するため、
        // 配置の位置を設定すると二重にオフセットが適用されてしまう。根へ写すのは余白だけにする。
        if is_window {
            if let Some(&WindowInsets(insets)) = window_insets {
                let offset = top_left(insets);
                if visual_com.Offset().ok() != Some(offset)
                    && let Err(e) = visual_com.SetOffset(offset)
                {
                    error!(
                        entity = %entity_name(),
                        error = ?e,
                        "[visual_property_sync] SetOffset failed"
                    );
                }
            }
        } else {
            let insets = top_left(surface_insets.copied().unwrap_or_default().0);
            // TransformMatrix と Offset を掛ける順は文書に無いので、片方だけを使う
            let (offset, matrix) = match wuc {
                WucTransform::Offset(o) => (o - insets, Matrix4x4::translation(0.0, 0.0, 0.0)),
                WucTransform::Matrix(m) => (Vector3::zero(), m),
            };
            if let Err(e) = visual_com.SetOffset(offset) {
                error!(
                    entity = %entity_name(),
                    error = ?e,
                    "[visual_property_sync] SetOffset failed"
                );
            }
            if let Err(e) = visual_com.SetTransformMatrix(matrix) {
                error!(
                    entity = %entity_name(),
                    error = ?e,
                    "[visual_property_sync] SetTransformMatrix failed"
                );
            }
            if let Some((w, h)) = size_px
                && let Err(e) = visual_com.SetSize(Vector2 {
                    x: w as f32,
                    y: h as f32,
                })
            {
                error!(
                    entity = %entity_name(),
                    error = ?e,
                    "[visual_property_sync] SetSize failed"
                );
            }
        }

        if let Err(e) = visual_com.SetOpacity(opacity) {
            error!(
                entity = %entity_name(),
                error = ?e,
                "[visual_property_sync] SetOpacity failed"
            );
        }
    }
}

#[cfg(test)]
#[path = "visual_sync_tests.rs"]
mod visual_sync_tests;
