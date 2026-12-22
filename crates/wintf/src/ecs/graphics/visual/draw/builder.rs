use super::super::*;
use super::clip_geometry;
use super::command::*;
use crate::bindings::{D2D_RECT_F, D2D1_INTERPOLATION_MODE, ID2D1Factory, ID2D1Geometry};
use crate::com::shared::D2D1Geometry;
use crate::ecs::graphics::clip::ClipShape;
use crate::ecs::graphics::systems::format_entity_name;
use crate::ecs::graphics::visual::placement::invert;
use crate::ecs::layout::Arrangement;
use crate::numerics::*;
use std::hash::{Hash, Hasher};
use tracing::error;
use windows_numerics::*;

/// 平らにする係が 1 つの節から読む部品（`fill_world_visuals` が埋めた後の値）。
/// 可視と持ち主の境は `fill_world_visuals` の訪れた順の列が決めているので読み直さない。
pub(crate) type NodeData = (
    &'static Visual,
    &'static Arrangement,
    &'static WorldVisual,
    Option<&'static VisualDrawContent>,
    Option<&'static VisualVersion>,
    Option<&'static Name>,
    Option<&'static VisualGroup>,
    Has<DrawRangeIndependent>,
);

/// 組む木の枠。今の呼び出しは `Root`。
pub(crate) enum TreeFrame<'a> {
    /// 描画面の持ち主の木（根の自分の中身を先頭の 1 件にする）。
    Root {
        root: Entity,
        root_name: Option<&'a Name>,
    },
    /// 自動で上げた持ち主の部分の列。根の中身は出さず、全部の世界の行列と外接矩形を、親の描画面の
    /// 物理ピクセルへの変換 `to_px` を掛けてから原点 `origin_px`（整数の物理ピクセル）を引いた、自分の描画面の物理ピクセルへ写す。
    Segment {
        owner: Entity,
        owner_name: Option<&'a Name>,
        origin_px: (i32, i32),
        to_px: Matrix3x2,
    },
}

/// 世界の値（DIP）を自分の描画面の物理ピクセルへ写す（拡大と平行移動なので軸に沿うかは変わらない）。
/// 原点は物理で引く: 拡大を掛けた位置から整数を引いた値は（描画面の中の位置なら）f32 で丸まらないので、
/// 装置の座標が親の描画面の中で描くときのちょうど整数ずれた値になる（DIP で `px / 拡大` を引くと割り切れずに 1e-7 ずれ、被覆の標本に
/// ちょうど乗る端数で画素が変わる）。
/// 裏返す軸では `to_px` が平行移動を持つので、`to_px` を掛けた値から原点を引く順を崩さない
/// （先に `to_px` と原点を掛け合わせると丸めが変わり、被覆の標本に乗る端数で画素が変わる）。
fn shift_world(w: &WorldVisual, (to_px, origin): (Matrix3x2, Matrix3x2)) -> WorldVisual {
    WorldVisual {
        world_mat: w.world_mat * to_px * origin,
        axis_aligned: w.axis_aligned,
        content_world_aabb: w.content_world_aabb.transform(to_px).transform(origin),
        subtree_world_aabb: w.subtree_world_aabb.transform(to_px).transform(origin),
    }
}

/// 切り抜きの計画。
// `plan_clip` の戻り値としてすぐ分解する。箱に入れると切り抜きごとに確保が増える。
#[allow(clippy::large_enum_variant)]
enum ClipKind {
    /// 切り抜いた後の有効な矩形が空＝部分木ごと出さない（push も pop も出さない）。
    Culled,
    NoClip,
    Clip {
        push: DrawCommand,
        pop: DrawCommand,
        new_eff: Aabb,
    },
}

/// `fill_world_visuals` の訪れた順の列 `visited`（前順・深さつき・見える節だけ）を画家の順の
/// `DrawCommand` の列にする。再帰しない: 深さが戻ったところで積んだ pop を出す。
///
/// - `out`: 先頭で `clear()` する（容量は使い回す）。
/// - `factory`: 角丸の path geometry を作る工場（`GraphicsCore::d2d_factory()`）。
/// - `unit_rect`: (0,0)-(1,1) の矩形の図形。回転・せん断した矩形の切り抜きを図形へ上げるとき共有する。
/// - `viewport`: 根の `Arrangement.size` の矩形（根からの DIP）。これと切り抜きの外の節は間引く。
///   無限の矩形も渡せる（交わりにだけ使い、変形しない）。
/// - `frame`: 組む木の枠（`TreeFrame`）。`Root` の根が自分の `VisualDrawContent` を持てば
///   （節から昇格した持ち主）、それを先頭の 1 件として恒等の行列（根の局所の DIP）で出す（子より前・間引かない）。
///   `Segment` は根の中身を出さず、`visited` の先頭の自動の持ち主自身から節と同じ命令を出し、
///   全部の世界の行列と外接矩形を自分の描画面の物理ピクセルへ写す。`viewport` は自分の描画面の
///   矩形（物理・原点から）で、列は根の変換を恒等にして再生する（拡大はもう行列に入っている）。
///
/// 不透明度が 1.0 未満の節は、部分木の世界の外接矩形と外側の有効な矩形の交わりを範囲として
/// `PushOpacity` を切り抜きより外側に積み、同じ深さで閉じる。範囲が空なら部分木を間引く。
///
/// まとめの節（`VisualGroup`）は `PushGroup` を不透明度の層の内側・切り抜きの外側に積み、同じ深さで閉じる。
/// 範囲（部分木の世界の外接矩形と切り抜きの後の有効な矩形の交わり）が空か、世界の行列が潰れているか、
/// 不透明度 0 で `SOURCE_OVER` なら部分木を間引く（親の範囲には入ったまま）。
/// 世界の行列が軸に沿わないまとめは、`visited` の続きから中身の矩形を先読みし、1 枚の範囲をそれでも切る。
/// 補間の指定の在るまとめの全部を 1 つの矩形が切り抜くなら、切り抜きの命令を出さず `GroupLayer::crop` へ移す。
///
/// 切り抜きの図形を作れないか外接矩形を取れない節は `error!`（実体・HRESULT）を残し、子孫ごと飛ばす。
///
/// 間引きは性能のため（D2D の切り抜きが既に正しく切る）。間引いた列は viewport に依る。
pub(crate) fn build(
    out: &mut Vec<DrawCommand>,
    factory: &ID2D1Factory,
    unit_rect: &ID2D1Geometry,
    viewport: Aabb,
    nodes: &Query<NodeData>,
    frame: &TreeFrame,
    visited: &[(Entity, usize)],
) {
    out.clear();
    let (root, root_name, shift) = match *frame {
        TreeFrame::Root { root, root_name } => (root, root_name, None),
        TreeFrame::Segment {
            owner,
            owner_name,
            origin_px: (x, y),
            to_px,
        } => (
            owner,
            owner_name,
            Some((to_px, Matrix3x2::translation(-(x as f32), -(y as f32)))),
        ),
    };
    if shift.is_none()
        && let Ok((_, _, _, Some(c), version, _, _, independent)) = nodes.get(root)
    {
        out.push(draw_item(
            root,
            version.map_or(0, |v| v.0),
            c,
            Matrix3x2::identity(),
            c.local_aabb,
            independent,
        ));
    }
    // 開いている切り抜き: (深さ, 閉じる命令, その下の有効な矩形)。
    let mut open: Vec<(usize, DrawCommand, Aabb)> = Vec::new();
    // 間引いた節の深さ。これより深い間は子孫なので飛ばす。
    let mut culled_at: Option<usize> = None;
    // まとめの `crop` へ移した切り抜きを持つ節。
    let mut lifted: Option<Entity> = None;
    for (i, &(entity, depth)) in visited.iter().enumerate() {
        if let Some(d) = culled_at {
            if depth > d {
                continue;
            }
            culled_at = None;
        }
        while open.last().is_some_and(|(d, ..)| *d >= depth) {
            out.push(open.pop().unwrap().1);
        }
        let eff = open.last().map_or(viewport, |(.., e)| *e);
        let Ok((visual, arrangement, world, content, version, name, group, independent)) =
            nodes.get(entity)
        else {
            error!(
                root = %format_entity_name(root, root_name),
                entity = ?entity,
                "[build] 埋めた後に節が消えたので、その部分木を飛ばす"
            );
            culled_at = Some(depth);
            continue;
        };
        if eff.is_empty() {
            culled_at = Some(depth);
            continue;
        }
        // 透明な 1 枚を普通に重ねても下の画素は変わらない。ほかの重ね方は透明な 1 枚でも下を変える。
        if group.is_some_and(|g| g.mix == MixMode::default() && g.clamped_opacity() == 0.0) {
            culled_at = Some(depth);
            continue;
        }
        let world = &match shift {
            Some(o) => shift_world(world, o),
            None => *world,
        };
        let size = &arrangement.size;
        let version = version.map_or(0, |v| v.0);
        let plan = plan_clip(
            factory,
            entity,
            version,
            visual.clip.as_ref(),
            size,
            unit_rect,
            world,
            eff,
        );
        let (clip, new_eff) = match plan {
            Err(e) => {
                error!(
                    root = %format_entity_name(root, root_name),
                    entity = %format_entity_name(entity, name),
                    error = ?e,
                    hresult = format_args!("0x{:08X}", e.code().0),
                    "[build] 切り抜きの図形を作れないか外接矩形を取れないので、その部分木を飛ばす"
                );
                culled_at = Some(depth);
                continue;
            }
            Ok(ClipKind::Culled) => {
                culled_at = Some(depth);
                continue;
            }
            Ok(ClipKind::NoClip) => (None, eff),
            Ok(ClipKind::Clip { push, pop, new_eff }) => {
                ((lifted != Some(entity)).then_some((push, pop)), new_eff)
            }
        };
        // 不透明度の層は切り抜きの外側（根は訪れないので出ない）。
        let opacity = visual.clamped_opacity();
        if opacity < 1.0 {
            let world_aabb = world.subtree_world_aabb.intersect(eff);
            if world_aabb.is_empty() {
                culled_at = Some(depth);
                continue;
            }
            out.push(DrawCommand::PushOpacity(OpacityLayer {
                entity,
                version,
                opacity,
                world_aabb,
            }));
            open.push((depth, DrawCommand::PopOpacity, new_eff));
        }
        if let Some(group) = group {
            let world_aabb = world.subtree_world_aabb.intersect(new_eff);
            let Some(inverse) = invert(world.world_mat).filter(|_| !world_aabb.is_empty()) else {
                culled_at = Some(depth);
                continue;
            };
            let mut sheet = world_aabb.transform(inverse);
            let to_local = shift.map_or(inverse, |(to_px, origin)| to_px * origin * inverse);
            let inner = || visited[i + 1..].iter().take_while(|(_, d)| *d > depth);
            if !world.axis_aligned {
                let own = content.map_or(Aabb::EMPTY, |c| c.local_aabb);
                let inner = inner().map(|(e, _)| *e);
                sheet = sheet.intersect(contents_aabb(own, inner, nodes, to_local));
            }
            let mut opacity = group.clamped_opacity();
            let mut crop = None;
            if group.sampling.is_some() && content.is_none() {
                let children = inner().filter(|(_, d)| *d == depth + 1).map(|(e, _)| *e);
                if let Some((child, rect)) = lone_crop(children, nodes, to_local) {
                    lifted = Some(child);
                    sheet = sheet.intersect(rect);
                    crop = (!sheet.is_empty()).then_some(rect);
                    if crop.is_none() {
                        opacity = 0.0;
                    }
                }
            }
            if sheet.is_empty() {
                // 見える中身が無くても、重ね方によっては透明な 1 枚が下の画素を変える。
                sheet = Aabb::new(0.0, 0.0, 1.0, 1.0);
            }
            let sheet = sheet_aabb(sheet, group.sampling.is_some());
            out.push(DrawCommand::PushGroup(GroupLayer {
                entity,
                version,
                mix: group.mix,
                opacity,
                sampling: group.sampling,
                world_mat: world.world_mat,
                local_aabb: sheet,
                crop: crop.map(|rect| rect.intersect(sheet)),
                world_aabb,
            }));
            open.push((depth, DrawCommand::PopGroup, new_eff));
        }
        if let Some((push, pop)) = clip {
            out.push(push);
            open.push((depth, pop, new_eff));
        }
        if let Some(c) = content
            && !world.content_world_aabb.intersect(new_eff).is_empty()
        {
            out.push(draw_item(
                entity,
                version,
                c,
                world.world_mat,
                world.content_world_aabb,
                independent,
            ));
        }
    }
    while let Some((_, pop, _)) = open.pop() {
        out.push(pop);
    }
}

/// 描く 1 件。
fn draw_item(
    entity: Entity,
    version: u64,
    c: &VisualDrawContent,
    world_mat: Matrix3x2,
    world_aabb: Aabb,
    range_independent: bool,
) -> DrawCommand {
    DrawCommand::Draw(DrawItem {
        hash: hash_draw(
            entity,
            version,
            c.interpolation_mode,
            c.mix_mode,
            &world_mat,
        ),
        entity,
        version,
        world_mat,
        world_aabb,
        command_list: c.command_list.clone(),
        interpolation_mode: c.interpolation_mode,
        mix_mode: c.mix_mode,
        range_independent,
    })
}

/// `own` と、節の列 `inner` の描く中身を世界の行列と `to_local` で写した矩形を、全部囲む矩形。
/// 有限でない中身は写すと NaN になり得るので、囲めない（無限の矩形）と答える。
fn contents_aabb(
    own: Aabb,
    inner: impl Iterator<Item = Entity>,
    nodes: &Query<NodeData>,
    to_local: Matrix3x2,
) -> Aabb {
    let mut all = own;
    for entity in inner {
        let Ok((_, _, world, Some(content), ..)) = nodes.get(entity) else {
            continue;
        };
        let c = content.local_aabb;
        if c.width() == f32::INFINITY || c.height() == f32::INFINITY {
            return Aabb::new(
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::INFINITY,
            );
        }
        all = all.union(c.transform(world.world_mat * to_local));
    }
    all
}

/// まとめのすぐ下の節 `children` が 1 つだけで、まとめの軸に沿う矩形の切り抜きを持てば、その節と、まとめの局所での
/// 矩形。
///
/// 切り抜いた 1 枚を補間で広げると、外の透明な画素や端数で薄まった縁の画素が混ざり、切り抜きの外へ出る。切らずに
/// 描いた 1 枚を載せるときに切れば、どちらも起きない。
fn lone_crop(
    mut children: impl Iterator<Item = Entity>,
    nodes: &Query<NodeData>,
    to_local: Matrix3x2,
) -> Option<(Entity, Aabb)> {
    let child = children.next().filter(|_| children.next().is_none())?;
    let (visual, arrangement, world, ..) = nodes.get(child).ok()?;
    let size = &arrangement.size;
    let m = world.world_mat * to_local;
    // 逆行列の誤差で残る傾きは、縁を 1/256 画素も動かさない。
    let straight =
        (m.m12 * size.width).abs() <= 1.0 / 256.0 && (m.m21 * size.height).abs() <= 1.0 / 256.0;
    let rect = Aabb::new(0.0, 0.0, size.width, size.height).transform(m);
    let framed = matches!(visual.clip, Some(ClipShape::Rectangle)) && straight;
    (framed && !rect.is_empty()).then_some((child, rect))
}

/// まとめの 1 枚の範囲。局所へ写した矩形 `local` を整数へ外向きに丸める。`snap` なら、整数から 1/256 画素の
/// 内の辺は先にその整数へ寄せる（行列の誤差で足した透明な 1 列は、補間で縁の画素を薄める）。
/// 寄せて空になる細い矩形は寄せない（大きさ 0 の絵は作れない）。
fn sheet_aabb(local: Aabb, snap: bool) -> Aabb {
    let near = |v: f32| {
        if (v - v.round()).abs() <= 1.0 / 256.0 {
            v.round()
        } else {
            v
        }
    };
    let snapped = Aabb::new(
        near(local.left()),
        near(local.top()),
        near(local.right()),
        near(local.bottom()),
    );
    let l = if snap && !snapped.is_empty() {
        snapped
    } else {
        local
    };
    Aabb::new(
        l.left().floor(),
        l.top().floor(),
        l.right().ceil(),
        l.bottom().ceil(),
    )
}

/// 切り抜きを計画する。どの分岐でも切り抜きの世界の外接矩形を `eff` と交え、空なら `Culled`。
/// 切り抜きの無い節は `Culled` にしない（自分が見えなくても子は見え得る）。
///
/// 矩形は世界の行列が軸に沿えば `PushClipRect`、回転・せん断なら単位矩形＋実効の変換の
/// `PushClipGeometry` へ上げる（図形は `unit_rect` を共有する）。角丸は `size` の path geometry、
/// 任意の図形はそのまま `PushClipGeometry`。図形の作成と外接矩形の失敗は `Err`（0 の矩形に化かさない）。
#[allow(clippy::too_many_arguments)]
fn plan_clip(
    factory: &ID2D1Factory,
    entity: Entity,
    version: u64,
    clip: Option<&ClipShape>,
    size: &crate::ecs::Size,
    unit_rect: &ID2D1Geometry,
    world: &WorldVisual,
    eff: Aabb,
) -> windows_core::Result<ClipKind> {
    let Some(clip) = clip else {
        return Ok(ClipKind::NoClip);
    };
    let clip_rect = Aabb::new(0.0, 0.0, size.width, size.height);
    let geometry_push = |geometry: ID2D1Geometry, world_mat: Matrix3x2| {
        let world_aabb = geometry_bounds(&geometry, &world_mat)?;
        windows_core::Result::Ok((
            DrawCommand::PushClipGeometry(ClipGeometry {
                entity,
                version,
                world_mat,
                world_aabb,
                geometry: D2D1Geometry::new(geometry),
            }),
            DrawCommand::PopClipGeometry,
            world_aabb,
        ))
    };
    let rounded = |tl: f32, tr: f32, br: f32, bl: f32| {
        let g = clip_geometry::rounded_rect(factory, size.width, size.height, tl, tr, br, bl)?;
        geometry_push(g, world.world_mat)
    };
    let (push, pop, world_aabb) = match clip {
        ClipShape::RoundedRectangle { radius: r } => rounded(*r, *r, *r, *r)?,
        &ClipShape::RoundedRectangleIndividual {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        } => rounded(top_left, top_right, bottom_right, bottom_left)?,
        ClipShape::Rectangle => {
            if world.axis_aligned {
                let world_aabb = clip_rect.transform(world.world_mat);
                (
                    DrawCommand::PushClipRect(ClipRect {
                        entity,
                        version,
                        world_aabb,
                    }),
                    DrawCommand::PopClipRect,
                    world_aabb,
                )
            } else {
                geometry_push(
                    unit_rect.clone(),
                    unit_to_rect(&clip_rect) * world.world_mat,
                )?
            }
        }
        ClipShape::Geometry(g) => geometry_push(g.get().clone(), world.world_mat)?,
    };
    let new_eff = eff.intersect(world_aabb);
    if new_eff.is_empty() {
        return Ok(ClipKind::Culled);
    }
    Ok(ClipKind::Clip { push, pop, new_eff })
}

/// 図形を `m` で置いた世界の外接矩形。
fn geometry_bounds(g: &ID2D1Geometry, m: &Matrix3x2) -> windows_core::Result<Aabb> {
    let mut bounds = D2D_RECT_F::default();
    // SAFETY: Windows API 境界。生きている図形の外接矩形を読むだけ。
    unsafe { g.GetBounds(Some(m as *const _), &mut bounds) }.ok()?;
    Ok(Aabb::new_rect(from_rect_f(bounds)))
}

/// 描く 1 件の同一性。実体・見た目の版・補間・混ぜ方（種類と値）・世界の行列から取り、COM の番地は使わない。
/// 小数は `CalcHash` で正規化する。`DefaultHasher::new()` は鍵が固定なので回をまたいで同じ値になる。
pub(crate) fn hash_draw(
    entity: Entity,
    version: u64,
    interpolation: D2D1_INTERPOLATION_MODE,
    mix: MixMode,
    world: &Matrix3x2,
) -> u64 {
    let mut state = std::collections::hash_map::DefaultHasher::new();
    entity.hash(&mut state);
    version.hash(&mut state);
    interpolation.hash(&mut state);
    // 種類を先に混ぜる（重ね方とブレンドは同じ数値を持ち得る）。
    match mix {
        MixMode::Composite(c) => (0u8, c).hash(&mut state),
        MixMode::Blend(b) => (1u8, b).hash(&mut state),
        MixMode::BlendAtop(b) => (2u8, b).hash(&mut state),
    }
    world.calc_hash(&mut state);
    state.finish()
}

/// 単位矩形 (0,0)-(1,1) を局所の矩形 `r` へ写す変換。
pub(crate) fn unit_to_rect(r: &Aabb) -> Matrix3x2 {
    Matrix3x2 {
        m11: r.width(),
        m12: 0.0,
        m21: 0.0,
        m22: r.height(),
        m31: r.left(),
        m32: r.top(),
    }
}
