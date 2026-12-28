//! 箱の束の受け取りと、箱を隠す印（`actor.rs` の子）。
//!
//! 箱の束（置き場所の表・`\s` の解決の閉包・フォントを探す場所の順）は結線がシェルを読むたびに
//! （装着の相とシェルの切替）渡す。受け取ると前の箱の面を片付け、箱の場所の文字を捨て、
//! 新しい表を純粋状態へ入れる。普通のバルーンの場所には触れない。
//!
//! 毎フレームの箱の同期（`sync_boxes`）は、文字を持つ箱の場所ごとに、結線が渡す「シェルの窓が
//! いま表示している絵の番号」から「あるべき置き場所」を導いて登録（装着先・配置の入力・置き場所）を
//! 合わせる。面そのものは次の提示が作る。台本の `\s` で受け取った番号は文字の行き先だけに使い
//! （`state_route.rs`）、この部品は読まない。
//!
//! 窓の子の entity を消すので `World` に触れる（純粋な走査の外）。

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

use areka_emo_compose::{BoxLayout, BoxName, BoxPlacement};
use areka_emo_present::TextSlotView;
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::World;
use dola::TimePoint;
use dola::cue::ActorKey;
use tracing::{debug, warn};

use super::append::HiddenScope;
use super::present::{MAX_SURFACE_AREA, MAX_SURFACE_SIDE, over_surface_limit};
use super::{
    ResolvedBalloonText, SurfaceKeyResolver, TextLayerRuntime, TextSlotBinding, attach, decoration,
};
use crate::choice::{CursorFallback, HitRectPx};
use crate::draw::DEFAULT_BALLOON_BACKGROUND;
use crate::place::{PlaceKey, TextPlace};
use crate::region::{ImagePx, PhysicalPx, ScaleContract};
use crate::state::{BoxTraits, SurfaceFallback};
use crate::wrap::note_typesetting_declarations;
use crate::writing::note_direction_declarations;

impl TextLayerRuntime {
    /// 箱の束を受け取る（UI スレッドから・装着の相とシェルの切替が呼ぶ）。
    ///
    /// 1. 前の箱の面（シェルの窓の子）を片付け、箱の場所ごとの実行時の表も捨てる。
    /// 2. 箱の名前ごとにブレスの定義を白を混色の相手として 1 度だけ解いて覚え（登録はその複製）、
    ///    既定の 2 層（その `font.looks`・拡大率に依らない）と種類を状態へ渡す。
    ///    解いた直後に書字方向と行の組み方の宣言を前を渡さずに記録する（名前ごとに 1 度）。
    /// 3. 新しい表を状態へ入れる。状態は箱の場所の文字を捨て、各スコープの今のサーフェス番号を保ち、
    ///    行き先を新しい表での既定へ引き直す。種類は 3 の持ち運びの判定が引くので、
    ///    **2 を 3 より先に**行う（`set_box_index` は今ある箱の種類で持ち運びを判定するため）。
    /// 4. `\s` の解決の閉包とフォントを探す場所の順を入れ替える。
    pub fn set_box_layout(
        &mut self,
        world: &mut World,
        layout: BoxLayout,
        resolve: SurfaceKeyResolver,
        font_dirs: Vec<PathBuf>,
    ) {
        let is_box = |key: &PlaceKey| key.place != TextPlace::Balloon;
        let stale: Vec<PlaceKey> = self
            .surfaces
            .keys()
            .filter(|k| is_box(k))
            .cloned()
            .collect();
        for key in &stale {
            if let Some(render) = self.surfaces.remove(key) {
                render.discard(world);
            }
        }
        self.forget_pictures(is_box);
        self.routing.retain(|k, _| !is_box(k));
        self.layout_input.retain(|k, _| !is_box(k));
        self.unresolved_warned.retain(|k| !is_box(k));
        self.choice_hover.retain(|k, _| !is_box(k));
        self.choice_snapshot.retain(|k, _| !is_box(k));
        self.box_sites.clear();
        self.box_shell_size.clear();
        let boxes: Vec<PlaceKey> = self.scrolls.keys().filter(|k| is_box(k)).cloned().collect();
        for key in &boxes {
            self.drop_box_scroll(key);
        }
        self.box_overflow_warned.clear();
        self.box_cut_warned.clear();
        self.box_definition_warned.clear();
        self.box_resolved.clear();
        self.shown_boxes.clear();
        // 箱の場所の区間の全文と数えも捨てる（新しい表では箱の場所が別物になる）。
        self.lookahead.forget_boxes();
        self.lookahead_rev += 1;

        let index = areka_emo_compose::box_index(&layout);
        // 置き場所の表は名前のブレスが採られたものだけを載せる（`fold_boxes`）ので、定義は必ず引ける。
        // 同じ名前が幾つのサーフェスに在っても解くのは 1 度。
        let names: BTreeSet<&BoxName> = index.values().flatten().collect();
        let traits: BTreeMap<BoxName, BoxTraits> = names
            .into_iter()
            .filter_map(|name| {
                let def = layout.def(name);
                if def.is_none() {
                    tracing::warn!(
                        name = name.as_str(),
                        "emo-text: 箱の名前に定義が無いので既定の見た目を作らない"
                    );
                }
                def.map(|def| (name.clone(), def))
            })
            .map(|(name, def)| {
                // 解決の中の作者向けの警告と、書字方向と行の組み方の宣言の記録（前を渡さない）は、ここで名前ごとに 1 度だけ出る。
                let resolved = ResolvedBalloonText::resolve_with_background(
                    &def.model,
                    def.size,
                    DEFAULT_BALLOON_BACKGROUND,
                );
                note_direction_declarations(&def.model, None);
                note_typesetting_declarations(&def.model, None);
                let traits = BoxTraits {
                    looks: resolved.font.looks.clone(),
                    follow: def.follow,
                };
                self.box_resolved.insert(name.clone(), resolved);
                (name, traits)
            })
            .collect();
        debug!(
            dropped_surfaces = stale.len(),
            boxes = traits.len(),
            surfaces = index.len(),
            font_dirs = ?font_dirs,
            "箱の束を受け取った（前の箱の面を片付け、表を差し替える）"
        );
        self.state.set_box_traits(traits);
        self.state.set_box_index(index);
        self.surface_resolver = Some(resolve);
        // 箱の表と解決の閉包が変わった＝空回しの出発点が変わったので、区間の全文を求め直す。
        self.rehearse_again();
        self.box_font_dirs = font_dirs;
        self.box_layout = layout;
    }

    /// シェルの切替: 今の番号を、同じ絵の新しい番号へ替える。[`Self::set_box_layout`] の直前に呼ぶ。
    pub fn renumber_box_surfaces(&mut self, fallback: &SurfaceFallback) {
        self.state.renumber_surfaces(fallback);
    }

    /// シェルの切替: 今の面が新しいシェルに無いスコープを seriko と同じ戻り先へ替える。
    /// [`Self::set_box_layout`] の直後に呼ぶ。替えたスコープがあったときだけ区間の全文を求め直す。
    pub fn fall_back_box_surfaces(&mut self, fallback: &SurfaceFallback) {
        if self.state.fall_back_surfaces(fallback) {
            self.rehearse_again();
        }
    }

    /// 箱の `font.name` のフォントファイルを探す場所の順（シェル → ゴースト）。
    /// 束が来るまでは空。TODO: フォントファイルの読み込みそのもの。本番の呼び手はまだ無い継ぎ目。
    pub fn box_font_dirs(&self) -> &[PathBuf] {
        &self.box_font_dirs
    }

    /// スコープに「箱を隠す印」を立てる（時間切れ・利用者の中断の発行が呼ぶ）。次の台詞の頭
    /// （`ClearAll`）か、追記で字が足されたときに、文字の層が自分で下ろす。すでに立っていれば
    /// 隠した時刻を変えない。今のフレームの追記でもう字が足されていれば立てない。
    /// 返すのは印が立っているか。
    pub fn hide_boxes(&mut self, actor: &ActorKey) -> bool {
        let begun_now = self.append.as_ref().filter(|append| append.begun_now);
        if begun_now.is_some_and(|append| append.added.iter().any(|key| key.actor == *actor)) {
            debug!(actor = %actor, "同じフレームの追記で字が足されたので、箱を隠す印を立てない");
            return false;
        }
        debug!(actor = %actor, "箱を隠す印を立てた（次の台詞の頭まで）");
        let hidden = HiddenScope {
            at: self.last_frame,
            appended: begun_now.is_some(),
        };
        self.hidden_boxes.entry(actor.clone()).or_insert(hidden);
        self.shown_boxes.remove(actor);
        true
    }

    /// 最後に提示したフレームで文字が 1 字以上見えていた箱の四角（手前＝element番号の大きい順・
    /// シェルの窓の物理 px）。`\c`・台詞の頭・箱を隠す印・箱の束の差し替え・絵の切替と非表示
    /// （箱の同期が登録を外す）で出なくなった箱は、次の提示を待たずに外れている。台本の `\s` の
    /// 受け取りだけでは外れない（絵が替わるまで箱は前の絵の置き場所に出ている）。
    pub fn shown_boxes(&self, actor: &ActorKey) -> &[ShownBox] {
        self.shown_boxes.get(actor).map_or(&[], Vec::as_slice)
    }

    /// 普通のバルーンの窓に今出ている文字の数: `shown_surface`（そのスコープの
    /// シェルの窓がいま表示している絵の番号・非表示と未確立は `None`）が箱を持つ面なら 0（窓を
    /// 出さない）、そうでなければ普通のバルーンの場所の見えている文字の数（箱を隠す印が立っている
    /// 間は、隠した時刻の数のまま）。台本の `\s` の受け取り
    /// には従わない。箱の表が空のシェルでは絵の番号に依らない。
    pub fn balloon_shown_glyphs(
        &self,
        actor: &ActorKey,
        shown_surface: Option<u32>,
        frame_now: TimePoint,
    ) -> usize {
        let has_boxes =
            shown_surface.is_some_and(|surface| !self.box_layout.placements(surface).is_empty());
        if has_boxes {
            0
        } else {
            let hidden_at = self.hidden_boxes.get(actor).and_then(|hidden| hidden.at);
            let until = hidden_at.map_or(frame_now, |at| at.min(frame_now));
            self.state.visible_glyphs(actor, until)
        }
    }
}

/// 文字の出ている箱 1 つ（[`TextLayerRuntime::shown_boxes`] の要素）。
#[derive(Clone, Debug, PartialEq)]
pub struct ShownBox {
    /// 箱の名前（`balloon.*`ブレスの名前）。
    pub name: BoxName,
    /// 今のサーフェスでの element番号（大きいほど手前）。
    pub element: u32,
    /// 箱の四角（シェルの窓の物理 px＝`(X, Y, X+幅, Y+高さ) × 拡大率`）。
    pub rect: HitRectPx,
}

impl TextLayerRuntime {
    /// 場所の左上の、窓の中の位置（image px）: 箱は登録済みの置き場所の (X,Y)、普通のバルーンと
    /// 登録の無い場所は (0,0)。面の装着位置と選択肢の当たり行へ足す。
    pub(super) fn box_origin(&self, place: &PlaceKey) -> (f32, f32) {
        self.box_sites
            .get(place)
            .map_or((0.0, 0.0), |site| (site.x as f32, site.y as f32))
    }

    /// 場所の面を切る右と下（場所の左上を原点とする image px）: 普通のバルーンは画像の大きさ、箱は
    /// 箱の大きさと、シェルの画像に右と下の見せている余白を足した範囲の重なり
    /// （`min(箱の幅, シェルの幅 ＋ 余白 − X)`・高さも同じ・`i64` で求める）。
    /// 箱がその範囲の右か下の外なら 0 以下（描かない）。余白で広げた分は面の上限に収まる所まで（[`capped_cut`]）。
    pub(super) fn image_limit(&self, place: &PlaceKey, binding: &TextSlotBinding) -> (f32, f32) {
        self.box_cut(place, binding).0
    }

    /// [`image_limit`](Self::image_limit) の値と、面の上限のために見える所を失ったか。
    fn box_cut(&self, place: &PlaceKey, binding: &TextSlotBinding) -> ((f32, f32), bool) {
        let (w, h) = (
            i64::from(binding.image_size.0),
            i64::from(binding.image_size.1),
        );
        let (Some(site), Some(&(sw, sh))) =
            (self.box_sites.get(place), self.box_shell_size.get(place))
        else {
            return ((w as f32, h as f32), false);
        };
        let cut = |(right, bottom): (u32, u32)| {
            (
                w.min((i64::from(sw) + i64::from(right)).saturating_sub(site.x)) as f32,
                h.min((i64::from(sh) + i64::from(bottom)).saturating_sub(site.y)) as f32,
            )
        };
        match self.box_revealed.get(&place.actor) {
            None => (cut((0, 0)), false),
            Some(&revealed) => capped_cut(
                cut((0, 0)),
                cut(revealed),
                &ScaleContract::new(binding.scale),
            ),
        }
    }

    /// 余白まで広げた箱が面の上限で切れたことを、箱ごとに状態の変わり目に 1 回だけ警告する。
    fn note_box_cuts(&mut self) {
        if self.box_revealed.is_empty() && self.box_cut_warned.is_empty() {
            return;
        }
        let mut warned = std::mem::take(&mut self.box_cut_warned);
        for key in self.box_sites.keys() {
            let Some(binding) = self.routing.get(key) else {
                continue;
            };
            let (cut, lost) = self.box_cut(key, binding);
            if !lost {
                warned.remove(key);
            } else if !warned.contains(key) {
                warned.insert(key.clone());
                warn!(
                    actor = %key.actor,
                    place = ?key.place,
                    ?cut,
                    k = binding.scale,
                    max_side = MAX_SURFACE_SIDE,
                    max_area = MAX_SURFACE_AREA,
                    "余白まで広げた箱の面が上限を越える——上限に収まる所で切り、残りは見えない"
                );
            }
        }
        self.box_cut_warned = warned;
    }

    /// 提示のたびに写しを作り直す（`present_frame` の最後）。`presented` はこのフレームで提示に
    /// 成功した場所。箱の場所で、今も出ていてよく（[`box_still_shown`](Self::box_still_shown)）、
    /// 文字が 1 字以上見えているものだけを、スコープごとに手前から並べる。
    pub(super) fn refresh_shown_boxes(&mut self, presented: &[PlaceKey], frame_now: TimePoint) {
        let mut shown: HashMap<ActorKey, Vec<ShownBox>> = HashMap::new();
        for key in presented {
            let TextPlace::Box(name) = &key.place else {
                continue;
            };
            let visible = self
                .state
                .place_state(key)
                .map_or(0, |s| s.reveal().visible(frame_now));
            if visible == 0 || !self.box_still_shown(key) {
                continue;
            }
            // `box_still_shown` が登録（置き場所）を確かめ済み。装着先と定義は登録と対で在る。
            let (Some(site), Some(binding), Some(def)) = (
                self.box_sites.get(key),
                self.routing.get(key),
                self.box_layout.def(name),
            ) else {
                warn!(
                    name = name.as_str(),
                    "登録済みの箱の装着先か定義が無い（構造不変の破れ）——写しに載せない"
                );
                continue;
            };
            let contract = ScaleContract::new(binding.scale);
            let at = |v: i64| contract.to_physical(ImagePx(v as f32)).0;
            shown.entry(key.actor.clone()).or_default().push(ShownBox {
                name: name.clone(),
                element: site.element,
                rect: HitRectPx {
                    left: at(site.x),
                    top: at(site.y),
                    right: at(site.x.saturating_add(i64::from(def.size.0))),
                    bottom: at(site.y.saturating_add(i64::from(def.size.1))),
                },
            });
        }
        for boxes in shown.values_mut() {
            boxes.sort_by_key(|b| std::cmp::Reverse(b.element));
        }
        self.shown_boxes = shown;
    }

    /// 出なくなった箱を写しからその場で外す（cue の適用のたび）。
    pub(super) fn prune_shown_boxes(&mut self) {
        let mut shown = std::mem::take(&mut self.shown_boxes);
        for (actor, boxes) in shown.iter_mut() {
            boxes.retain(|b| {
                self.box_still_shown(&PlaceKey {
                    actor: actor.clone(),
                    place: TextPlace::Box(b.name.clone()),
                })
            });
        }
        shown.retain(|_, boxes| !boxes.is_empty());
        self.shown_boxes = shown;
    }

    /// 箱の場所が今も描かれたままでよいか: 登録があり、隠す印が無く、文字を持つ。登録は直近の
    /// 同期が絵の番号から導いた置き場所で、絵はフレームの外では替わらないので、登録があること
    /// 自体が「絵と合っている」ことを表す。台本の `\s` の受け取り（行き先だけが替わる）と
    /// `\b[名前]`では外さない。`\c`・台詞の頭は文字が無くなるので外れ、絵の切替・
    /// 非表示は次の同期が登録を外す（`unregister_box`）ので外れる。
    pub(super) fn box_still_shown(&self, key: &PlaceKey) -> bool {
        self.box_sites.contains_key(key)
            && !self.hidden_boxes.contains_key(&key.actor)
            && self
                .state
                .place_state(key)
                .is_some_and(|s| !s.items().is_empty())
    }
}

/// 余白 0 の切る端 `base` から余白込みの `wide` までのうち、物理寸が面の上限に収まる最大の端と、見える所を
/// 失ったか。面積の上限では幅を先に広げ、残りで高さを広げる。`base` が既に越えるなら `base` のまま
/// （面は作られず、その記録は上限の `error!` が出すので、失ったとは答えない）。
///
/// 余白は原寸へ切り上げて届くので、失った幅が原寸 1px 未満なら窓の外の丸めの分とみなす。
pub(super) fn capped_cut(
    base: (f32, f32),
    wide: (f32, f32),
    contract: &ScaleContract,
) -> ((f32, f32), bool) {
    let extents = |(w, h): (f32, f32)| {
        (
            contract.physical_extent(ImagePx(w)),
            contract.physical_extent(ImagePx(h)),
        )
    };
    let image = |px: f32| contract.to_image(PhysicalPx(px)).0;
    let (small, large) = (extents(base), extents(wide));
    if !over_surface_limit(large) {
        return (wide, false);
    }
    if over_surface_limit(small) {
        return (base, false);
    }
    let w = largest(small.0, large.0, |w| !over_surface_limit((w, small.1)));
    let h = largest(small.1, large.1, |h| !over_surface_limit((w, h)));
    // 物理 px の端ちょうどへ戻すと、寸を測り直す切り上げが f32 の誤差で 1px 増えうるので、半 px 内側を採る。
    let edge = |px: u32, large: u32, base: f32, wide: f32| {
        if px == large {
            wide
        } else {
            image(px as f32 - 0.5).max(base)
        }
    };
    let cut = (
        edge(w, large.0, base.0, wide.0),
        edge(h, large.1, base.1, wide.1),
    );
    let lost = image(w as f32) <= wide.0 - 1.0 || image(h as f32) <= wide.1 - 1.0;
    (cut, lost)
}

/// `fits` を満たす `low..=high` の最大（`low` は満たし、満たすのは続きの 1 区間）。
fn largest(mut low: u32, mut high: u32, fits: impl Fn(u32) -> bool) -> u32 {
    while low < high {
        let mid = high - (high - low) / 2;
        if fits(mid) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}

/// 箱の場所の「あるべき置き場所」（登録と比べる値・はみ出しの判定の材料）。
struct DesiredBox {
    /// 装着先（シェルの窓・差し込み口・拡大率。画像の大きさは箱の大きさ）。
    binding: TextSlotBinding,
    /// シェルの窓がいま表示している絵での置き場所。
    site: BoxPlacement,
    /// シェルの窓がいま表示している絵のサーフェス番号（はみ出しの警告の鍵）。
    surface: u32,
    /// シェルの窓のサーフェスの画像の大きさ（native 原寸）。
    surface_size: (u32, u32),
}

impl TextLayerRuntime {
    /// 毎フレームの箱の同期（UI スレッドから・結線のテキストの拡大率の相が呼ぶ）。
    ///
    /// `shell_views` はスコープごとの「シェルの窓がいま表示している絵」＝差し込み口の
    /// [`TextSlotView`] と絵のサーフェス番号の組（絵が非表示・窓が未確立なら `None`・渡されない
    /// スコープも `None` と同じ）。文字を持つ箱の場所すべてについて、その絵の番号だけから
    /// 「あるべき置き場所」を導き（台本の `\s` で受け取った番号は読まない）、登録済みと違えば
    /// 面を片付けて登録し直し（文字の進み具合は保つ）、同じなら何もしない。窓の余白の変化では登録し直さず、
    /// 面を切る端だけを変える（[`image_limit`](Self::image_limit)）。
    pub fn sync_boxes(
        &mut self,
        world: &mut World,
        shell_views: &[(ActorKey, Option<(TextSlotView, u32)>)],
    ) {
        let no_box_text = !self
            .state
            .places()
            .any(|(key, state)| key.place != TextPlace::Balloon && !state.items().is_empty());
        if self.box_sites.is_empty() && no_box_text {
            self.inline_marker_changed.clear();
            return;
        }
        self.box_revealed.clear();
        for (actor, shown) in shell_views {
            if let Some((view, _)) = shown
                && view.revealed_beyond() != (0, 0)
            {
                self.box_revealed
                    .insert(actor.clone(), view.revealed_beyond());
            }
        }
        let mut shells = std::mem::take(&mut self.box_shells);
        shells.clear();
        shells.extend(shell_views.iter().map(|(actor, shown)| {
            (
                actor.clone(),
                shown
                    .as_ref()
                    .map(|(view, surface)| (TextSlotBinding::from_view(view), *surface)),
            )
        }));
        self.sync_box_bindings(world, &shells);
        self.box_shells = shells;
    }

    /// [`sync_boxes`](Self::sync_boxes) の内側（view を binding に読み替えた後）。`TextSlotView` は
    /// emo-present の私有の欄の型でクレートの中の檻から作れないので、判断をこの層で檻に入れる。
    pub(super) fn sync_box_bindings(
        &mut self,
        world: &mut World,
        shells: &[(ActorKey, Option<(TextSlotBinding, u32)>)],
    ) {
        let stale: Vec<PlaceKey> = self
            .box_sites
            .keys()
            .filter(|key| {
                // 印の絵が変わった actor の箱も登録し直して押し直す。
                self.inline_marker_changed.contains(&key.actor)
                    || !self
                        .state
                        .place_state(key)
                        .is_some_and(|s| !s.items().is_empty())
                    || self.desired_view(key, shells).is_none_or(
                        |(binding, site, _, surface_size)| {
                            self.routing.get(*key) != Some(&binding)
                                || self.box_sites.get(*key) != Some(site)
                                || self.box_shell_size.get(*key) != Some(&surface_size)
                        },
                    )
            })
            .cloned()
            .collect();
        self.inline_marker_changed.clear();
        for key in &stale {
            self.unregister_box(world, key);
        }
        let fresh: Vec<(PlaceKey, DesiredBox)> = self
            .state
            .places()
            .filter(|(key, state)| {
                key.place != TextPlace::Balloon
                    && !state.items().is_empty()
                    && !self.box_sites.contains_key(*key)
            })
            .filter_map(|(key, _)| Some((key.clone(), self.desired_box(key, shells)?)))
            .collect();
        for (key, want) in fresh {
            self.register_box(key, want);
        }
        self.note_box_cuts();
    }

    fn desired_box(
        &self,
        key: &PlaceKey,
        shells: &[(ActorKey, Option<(TextSlotBinding, u32)>)],
    ) -> Option<DesiredBox> {
        let (binding, site, surface, surface_size) = self.desired_view(key, shells)?;
        Some(DesiredBox {
            binding,
            site: site.clone(),
            surface,
            surface_size,
        })
    }

    /// あるべき置き場所（装着先・置き場所・絵の番号・絵の大きさ）: シェルの窓が絵を表示していて
    /// （絵の番号が渡され）、名前がその絵の箱の列にあり、箱を隠す印が立っていないときだけ在る。
    fn desired_view(
        &self,
        key: &PlaceKey,
        shells: &[(ActorKey, Option<(TextSlotBinding, u32)>)],
    ) -> Option<(TextSlotBinding, &BoxPlacement, u32, (u32, u32))> {
        let TextPlace::Box(name) = &key.place else {
            return None;
        };
        if self.hidden_boxes.contains_key(&key.actor) {
            return None;
        }
        let (shell, surface) = shells
            .iter()
            .find(|(actor, _)| *actor == key.actor)
            .and_then(|(_, shown)| *shown)?;
        let site = self
            .box_layout
            .placements(surface)
            .iter()
            .find(|p| p.name == *name)?;
        let size = self.box_layout.def(name)?.size;
        let contract = ScaleContract::new(shell.scale);
        let physical = (
            contract.physical_extent(ImagePx(size.0 as f32)),
            contract.physical_extent(ImagePx(size.1 as f32)),
        );
        Some((
            TextSlotBinding {
                compose: shell.compose,
                ..TextSlotBinding::new(shell.slot, shell.window, shell.scale, physical, size)
            },
            site,
            surface,
            shell.image_size,
        ))
    }

    /// 箱の場所を登録する。配置の入力は普通のバルーンと同じ式で、箱の大きさを画像の大きさとし、
    /// 背景は白を混色の相手とする。はみ出す置き場所は採ったうえで、
    /// （サーフェス番号, 名前）ごとに 1 度だけ警告する。定義の 3 つの警告（折り返しの基準・無視した
    /// 書き出し位置・選択肢の飾りの縮退）は名前の欄を
    /// `balloon.*`ブレスの名前にして、箱の名前ごとに 1 度だけ出す
    /// （登録し直しには前の配置の入力が無いので、毎回出さないよう名前で覚える）。
    /// 描画範囲の潰れは場所の記憶と突き合わせて状態の変わり目に 1 回だけ記録する。
    fn register_box(&mut self, key: PlaceKey, want: DesiredBox) {
        let Some(def) = self.box_layout.def(&want.site.name) else {
            // `desired_box` が定義の在る名前だけを通すので構造上起こらない。
            warn!(
                name = want.site.name.as_str(),
                "箱の定義が無いので登録しない（構造不変の破れ）"
            );
            return;
        };
        // 箱もそのスコープの普通のバルーンの印を使う。表を入れたときの覚えを複製して押す。
        let Some(memo) = self.box_resolved.get(&want.site.name) else {
            // 覚えは表に載る名前ごとに入るので構造上起こらない。
            warn!(
                name = want.site.name.as_str(),
                "箱の解決の覚えが無いので登録しない（構造不変の破れ）"
            );
            return;
        };
        let resolved = self.stamped(&key.actor, memo.clone());
        if self.box_definition_warned.insert(want.site.name.clone()) {
            let name = want.site.name.as_str();
            attach::warn_coarse_wrap_threshold(name, &resolved, None);
            decoration::warn_ignored_origin(name, &resolved, None);
            decoration::warn_clipped_near_edges(name, &resolved, None);
            decoration::warn_cursor_fallback(name, &CursorFallback::of(def.model.cursor()), None);
        }
        let (w, h) = (i64::from(def.size.0), i64::from(def.size.1));
        // 潰れの記録。`def` の借用が切れた後に呼ぶ。
        self.note_region_collapse(&key, want.site.name.as_str(), &resolved);
        let (sw, sh) = (
            i64::from(want.surface_size.0),
            i64::from(want.surface_size.1),
        );
        let site = &want.site;
        let overflows = site.x < 0
            || site.y < 0
            || site.x.saturating_add(w) > sw
            || site.y.saturating_add(h) > sh;
        if overflows
            && self
                .box_overflow_warned
                .insert((want.surface, site.name.clone()))
        {
            warn!(
                surface = want.surface,
                name = site.name.as_str(),
                rect = ?(site.x, site.y, w, h),
                surface_size = ?want.surface_size,
                "箱がサーフェスの画像からはみ出している——採ったうえで、はみ出した部分は窓の端まで（余白が在ればその内側まで）見える"
            );
        }
        debug!(
            actor = %key.actor,
            name = site.name.as_str(),
            surface = want.surface,
            element = site.element,
            x = site.x,
            y = site.y,
            k = want.binding.scale,
            "箱の置き場所を登録した（面は次の提示で作る）"
        );
        self.routing.insert(key.clone(), want.binding);
        self.layout_input.insert(key.clone(), resolved);
        self.box_shell_size.insert(key.clone(), want.surface_size);
        self.box_sites.insert(key, want.site);
    }

    /// 箱の場所の登録を外し、面があれば窓の子ごと片付ける（純粋状態の文字には触れない）。
    fn unregister_box(&mut self, world: &mut World, key: &PlaceKey) {
        self.routing.remove(key);
        self.layout_input.remove(key);
        self.box_sites.remove(key);
        self.box_shell_size.remove(key);
        self.drop_box_scroll(key);
        // 見えない箱の当たり行を残さない（次の提示で再び導く）。
        self.choice_snapshot.remove(key);
        if let (Some(boxes), TextPlace::Box(name)) =
            (self.shown_boxes.get_mut(&key.actor), &key.place)
        {
            boxes.retain(|b| b.name != *name);
        }
        if let Some(render) = self.surfaces.remove(key) {
            render.discard(world);
        }
        debug!(actor = %key.actor, place = ?key.place, "箱の置き場所の登録を外した（文字は保つ）");
    }

    /// 箱の面を窓の `Children`（`children`）のどこへ挿すか: 差し込み口の直後から、element番号の
    /// 大きい順（絵より前＝手前）。同じスコープで面を持つ、より大きい element番号の
    /// 箱の面の数（文字の面と印の面の両方）だけ後ろへずらす。差し込み口が子に無い・登録されていない
    /// 箱は `None`。
    pub(super) fn box_child_index(&self, children: &[Entity], place: &PlaceKey) -> Option<usize> {
        let element = self.box_sites.get(place)?.element;
        let slot = self.routing.get(place)?.slot;
        let slot_at = children.iter().position(|child| *child == slot)?;
        let in_front: usize = self
            .box_sites
            .iter()
            .filter(|(key, site)| key.actor == place.actor && site.element > element)
            .filter_map(|(key, _)| self.surfaces.get(key))
            .map(|render| 1 + usize::from(render.markers.is_some()))
            .sum();
        Some(slot_at + 1 + in_front)
    }

    /// 印の面を窓の `Children` のどこへ挿すか: その場所の文字の面（普通のバルーンは差し込み口・箱は
    /// 箱の文字の面）の位置＝文字の面の直前（先頭ほど手前）。文字の面がまだ無い・子に無ければ `None`。
    pub(super) fn marker_child_index(
        &self,
        children: &[Entity],
        place: &PlaceKey,
    ) -> Option<usize> {
        let text = match &place.place {
            TextPlace::Balloon => self.routing.get(place)?.slot,
            TextPlace::Box(_) => self.surfaces.get(place)?.surface.window_child()?,
        };
        children.iter().position(|child| *child == text)
    }
}
