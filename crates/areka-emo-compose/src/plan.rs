//! `BlitOp`: 正規化定義から、描く計画（[`DrawPlan`](crate::DrawPlan)）の項の元になる命令の列を導出する。
//!
//! element レイヤ順・有効 bind 集合の `animation-sort`→animation ID 順の2段合成規則を確定し、
//! 各命令へ `AtlasTable` 解決結果（`ElementId`・`Placement`）と変換行列を含める。入れ子 surface
//! 参照はオフセット累積で inline 展開（flatten・明示のスタック）し、祖先の列で循環を検出する。
//! キャンバス外形を算出し、同一入力に対して決定的な命令列を生成する。
//!
//! # 層と走査
//!
//! - **層 (i)**: 静的 element（[`push_static_element_ops`]・layer 昇順）。element定義の子の面へは同じ順の
//!   位置で入る。束縛の無い element と `placement` が None の element は命令にしない。
//! - **層 (ii)**: 有効な着せ替え（`BindSet`）・`always`・今のコマを、`animation-sort`→animation ID 順の
//!   2 段規則（descend（既定）は ID 昇順・ascend は ID 降順）で静的層の後（上）へ積む（[`derive_ops`]・
//!   画家のアルゴリズム）。`background` の付いた animation は同じ順で静的層の前（下）へ積む。
//!   コマの無い純 `bind` は読み込みのときに作った手順の全部のコマを描き、
//!   `bind` を含む組み合わせはコマのあるときだけそのコマを描く（`bind+always` は `always` と同じ）。
//! - **入れ子**: 部品の面へ (x,y) を累積して入る（[`flatten_surface`]）。作業場（[`PlanScratch`]）の
//!   明示のスタックで回し、祖先の列で循環を見つけて枝を打ち切り（`debug!`）、合成 1 回の
//!   広がりを予算で打ち切る。
//! - **外形**: 束縛のときに 1 度だけ求めた表（[`build_extents`]・[`EmoWorld::extent`]）から引く。有効 bind に
//!   依存しない静的量で、合成のたびにはたどらない。
//! - **分類**（[`build_plan`]）: 対象 surface 不在→[`ComposeError::SurfaceNotFound`]・外形の幅か高さが 0→
//!   [`ComposeError::EmptyComposition`]・外形が上限（一辺か面積）越え→[`ComposeError::ExtentTooLarge`]・それ以外は
//!   描ける命令がゼロでも `Ok(Extent)`。非パニック・`error` ログ＋`Err`。
//!
//! 作業場は呼び手（Composer）が持ち、走査の入口で空へ戻して使い回す。同じ入力の合成を繰り返すとき、
//! 命令列と作業場の列（祖先・積み荷・層 (ii) の id）の容量が初回から伸びないことを
//! `golden_tests_determinism_budget_tests.rs` が確かめている。それより先（入力が変わるとき・
//! `HashSet` の中身）は確かめていない。

use std::collections::{HashMap, HashSet};

use areka_emo_atlas::{AtlasTable, ElementId};
#[cfg(any(doc, test))]
use areka_parsers::shell::Interval;
use areka_parsers::shell::SortOrder;
use bevy_ecs::entity::Entity;

use crate::bind::BindSet;
use crate::budget::{Budget, VISIT_BUDGET, surface_rows};
use crate::error::ComposeError;
use crate::fit::Fit;
use crate::method::ComposeMethod;
use crate::nesting::PartKey;
use crate::normalized::{SurfaceMaster, Transform};
use crate::origin::{Origin, OriginId, OriginKind};
use crate::pattern::{Cell, PatternState};
use crate::plan_mix::{Mark, MixScratch, NestWord};
use crate::world::{AtlasBinding, EmoWorld, Records, SurfaceIndex};

#[path = "plan_extent.rs"]
mod extent;
pub(crate) use extent::build_extents;
pub use extent::{MAX_AREA, MAX_EXTENT};
#[cfg(test)]
pub(crate) use extent::{build_extents_limited, compute_extent, compute_extent_limited};

#[path = "plan_stage.rs"]
mod stage;
pub(crate) use stage::{Depth, push_bind_layer};

#[path = "plan_order.rs"]
mod order;
pub(crate) use order::{order_bind_layer, push_direct};

#[path = "plan_static.rs"]
mod statics;
use statics::push_static_element_ops;

/// 計画の項の元になる 1 件の命令（[`crate::plan_mix::push_items`] が項へ写す）。
///
/// `element` はアトラス参照（束縛時に `Some(ElementId)` へ解決済みのもののみ命令化される）、
/// `transform` は flatten 済み最終配置（今は平行移動のみ）、`method` は element定義か pattern定義の語。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BlitOp {
    /// アトラス参照（束縛済み `ElementId`）。
    pub element: ElementId,
    /// element定義の行の描く大きさと反転（元の大きさのまま描く行と、取り込んだ絵は `None`）。
    pub fit: Option<Fit>,
    /// flatten 済み最終配置（今は平行移動のみ）。
    pub transform: Transform,
    /// element定義の行の不透明度（0〜1・取り込んだ絵は 1）。
    pub opacity: f32,
    /// element定義か pattern定義の語。
    pub method: ComposeMethod,
    /// 命令を積んだ側（element定義の行か、取り込んだ絵を描く animation）。
    pub origin: OriginId,
}

/// キャンバス外形（合成先1枚物ビットマップの寸法・原点 (0,0) 固定）。
///
/// 全定義層（全 element ＋ `always` と着せ替えの全部のコマ・抽選の語だけの組み合わせは番号の最も小さいコマ）の
/// 「配置オフセット＋原寸」の和集合として束縛のときに 1 度だけ求め、面の表（[`EmoWorld::extent`]）に置く。
/// **有効 bind 集合に依存しない静的量**ゆえ、bind のオン/オフでサイズが変わらず、
/// 下流 emo-present のバッファ再利用・キャッシュ・窓サイズ安定に用いる。負オフセット層は原点でクリップされ、
/// 外形は常に (0,0) を左上とする。[`build_plan`] が `Result<Extent, ComposeError>` として返す。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent {
    /// 幅（px・原点 (0,0) からの右端）。
    pub w: u32,
    /// 高さ（px・原点 (0,0) からの下端）。
    pub h: u32,
}

impl Extent {
    /// 一辺の上限 [`MAX_EXTENT`] か面積の上限 [`MAX_AREA`] を越えるか（越える外形は合成できない）。
    pub fn exceeds_limit(self) -> bool {
        self.w > MAX_EXTENT
            || self.h > MAX_EXTENT
            || u64::from(self.w) * u64::from(self.h) > MAX_AREA
    }
}

/// 命令列の走査の作業場（8⑷）。合成器が 1 つ持ち、走査のたびに中身を空へ戻して使い回す
/// （同じ入力の繰り返しで容量が伸びないことは `golden_tests_determinism_budget_tests.rs` が確かめる）。
///
/// 段（1 つの面を 1 つの位置に置く単位）の積み荷は `steps` の 1 本の列に足し、段が尽きたら切り詰める。
/// 層 (ii) の id・挿入の数えの列が 1 本ずつで足りるのは、1 つの段の積み荷を全部作り終えてから子の段へ
/// 入るため（段を作る途中で別の段を作らない）。
#[derive(Debug)]
pub(crate) struct PlanScratch {
    /// 祖先の列（今たどっている面の経路・段を出るときに外す順）。
    pub(crate) visited: Vec<u32>,
    /// 経路にある面の集合（循環の確かめを O(1) にする・`visited` と同じ面を持つ）。
    pub(crate) on_path: HashSet<u32>,
    /// 段の積み荷を足していく 1 本の列。
    pub(crate) steps: Vec<Step>,
    /// 段ごとの印（積み荷の始まりと読み位置）。
    frames: Vec<FrameMark>,
    /// 層 (ii) の描く順の id。
    pub(crate) merged_ids: Vec<u32>,
    /// 段の面の animation の番号 → `SurfaceMaster.animations` の添字（段の頭で作る）。
    pub(crate) anims: HashMap<u32, usize>,
    /// 段の中の差し込みの決め（B → A＝B を A が差し込む）。
    pub(crate) claims: HashMap<u32, u32>,
    /// 段の中で差し込み済みの B。
    pub(crate) done: HashSet<u32>,
    /// 差し込みの数えで手順をたどり済みの着せ替え。
    pub(crate) expanded: HashSet<u32>,
    /// 段の中の着せ替えの手順をたどる小さなスタック（(着せ替え, 手順の読み位置)）。差し込みの数えと
    /// 寄与の積みが順に使う（どちらも終わると空に戻る）。
    pub(crate) chain: Vec<(u32, usize)>,
    /// 入れ子の段の開き・閉じが命令の列のどこに在るか（計画のまとめを組む印）。
    pub(crate) marks: Vec<Mark>,
    /// 画素の上限の数えで開いている入れ子の段の写し。
    nests: Vec<crate::plan_cap::Placed>,
    /// 命令の列から計画の項を作る作業の入れ物。
    pub(crate) mix: MixScratch,
    /// 合成 1 回の広がりの予算（本番は [`VISIT_BUDGET`]）。
    limit: usize,
    /// 予算が尽きたことを記録済みの根の面。同じ根の合成はコマ替えのたびに同じ所で切れるので、
    /// 合成器 1 つにつき根ごとに 1 度だけ記録する。
    reported: HashSet<u32>,
    /// 重ねる画素の上限を越えたことを記録済みの根の面（`reported` と同じ形）。
    pixels_reported: HashSet<u32>,
    /// 合成の失敗（`SurfaceNotFound`・`EmptyComposition`・`ExtentTooLarge`）を記録済みの面（`reported` と
    /// 同じ形）。表示の側は失敗をコマ替えのたびに呼び直すので、`error!` は合成器 1 つにつき面ごとに 1 度。
    failed_reported: HashSet<u32>,
    /// 根の段の層 (i) を置き換えた `base` の面（計画の土台の面の欄）。
    pub(crate) root_base: Option<u32>,
    /// 出どころの表（段に入るとき・行と animation の寄与を積むときに足す）。
    pub(crate) origins: Vec<Origin>,
}

impl Default for PlanScratch {
    fn default() -> Self {
        Self {
            visited: Vec::new(),
            on_path: HashSet::new(),
            steps: Vec::new(),
            frames: Vec::new(),
            merged_ids: Vec::new(),
            anims: HashMap::new(),
            claims: HashMap::new(),
            done: HashSet::new(),
            expanded: HashSet::new(),
            chain: Vec::new(),
            marks: Vec::new(),
            nests: Vec::new(),
            mix: MixScratch::default(),
            limit: VISIT_BUDGET,
            reported: HashSet::new(),
            pixels_reported: HashSet::new(),
            failed_reported: HashSet::new(),
            root_base: None,
            origins: Vec::new(),
        }
    }
}

impl PlanScratch {
    /// 小さな予算を渡す内側の口（テスト用）。
    #[cfg(test)]
    pub(crate) fn with_limit(limit: usize) -> Self {
        Self {
            limit,
            ..Self::default()
        }
    }

    /// 作業場の全部の列と集合の容量（テスト用・繰り返しの合成で増えないことを見る）。
    #[cfg(test)]
    pub(crate) fn capacities(&self) -> [(&'static str, usize); 20] {
        let [m0, m1, m2, m3] = self.mix.capacities();
        [
            m0,
            m1,
            m2,
            m3,
            ("visited", self.visited.capacity()),
            ("on_path", self.on_path.capacity()),
            ("steps", self.steps.capacity()),
            ("frames", self.frames.capacity()),
            ("merged_ids", self.merged_ids.capacity()),
            ("anims", self.anims.capacity()),
            ("claims", self.claims.capacity()),
            ("done", self.done.capacity()),
            ("expanded", self.expanded.capacity()),
            ("chain", self.chain.capacity()),
            ("marks", self.marks.capacity()),
            ("nests", self.nests.capacity()),
            ("reported", self.reported.capacity()),
            ("pixels_reported", self.pixels_reported.capacity()),
            ("failed_reported", self.failed_reported.capacity()),
            ("origins", self.origins.capacity()),
        ]
    }
}

/// 段の積み荷。
#[derive(Debug, Clone)]
pub(crate) enum Step {
    /// 命令をそのまま積む。
    Op(BlitOp),
    /// 部品の段（`is_top_level=false`）へ、面 `surface` を位置 (x, y) に置いて入る。`word` は入れ子を指す語、
    /// `fit` と `opacity` は置いた element定義の行の値（ほかが置く面は `None` と 1）、`origin` は置いた側、
    /// `nth` は置いた着せ替えの手順の中の位置（ほかは 0）。
    Enter {
        surface: u32,
        x: i64,
        y: i64,
        word: NestWord,
        fit: Option<Fit>,
        opacity: f32,
        origin: OriginId,
        nth: u32,
    },
    /// 背面の塊の後で前面の層（層 (i)＋前面の塊）を開く。閉じは段の終わりで積む。
    Front {
        surface: u32,
        x: i64,
        y: i64,
        origin: OriginId,
    },
}

/// 段の印: 積み荷の始まりと、次に読む位置と、前面の層を開いたか。
#[derive(Debug)]
struct FrameMark {
    start: usize,
    read: usize,
    front: bool,
}

/// 走査 1 回の入力（どの段でも同じ）。
#[derive(Clone, Copy)]
struct Walk<'a> {
    world: &'a EmoWorld,
    atlas: &'a AtlasTable,
    binds: &'a BindSet,
    pattern: &'a PatternState,
    /// 走査の頭で 1 度だけ読んだ、シェル自身の animation-sort。
    sort: &'a SortOrder,
}

impl<'a> Walk<'a> {
    /// 面 `surface_id`（定義と束縛は `found`）を (x, y) に置く段。`origin` は置いた面の出どころ。
    fn level(
        self,
        found: (&'a SurfaceMaster, &'a AtlasBinding),
        surface_id: u32,
        (x, y): (i64, i64),
        is_top_level: bool,
        origin: OriginId,
    ) -> Level<'a> {
        let (master, binding) = found;
        Level {
            world: self.world,
            atlas: self.atlas,
            master,
            binding,
            surface_id,
            binds: self.binds,
            pattern: self.pattern,
            sort: self.world.lenders().animation_sort(surface_id, self.sort),
            offset_x: x,
            offset_y: y,
            is_top_level,
            origin,
        }
    }
}

/// 合成対象 surface の静的 element 層＋有効な着せ替え・コマの層の転写命令を `out_ops` へ導出する。
///
/// 次の層列挙規則に厳密に従う:
///
/// 1. **静的 element 層**（i）: 合成対象 surface 自身の element を layer 昇順・同 layer は登場順で
///    先頭へ積む（**下＝基底層**・[`push_static_element_ops`]）。
/// 2. **着せ替え・コマの層**（ii）: 合成対象 surface の `SurfaceMaster.animations` のうち、
///    interval が着せ替えの種類（[`Interval::needs_bind`]）**かつ** 着せ替えの鍵が
///    `binds` に含まれる animation を「有効 bind」とし、`always` と今のコマとともに
///    **2 段ソート順**で静的層の**後（＝上）**へ積む。コマの無い純 [`Interval::Bind`] は読み込みのときに
///    作った手順の全部のコマを描き、`bind` を含む組み合わせはコマがあるとき
///    だけそのコマを描く（`bind+always` はコマが無ければ経過 0 を描く）。
///    - **段1（animation-sort）**: 段の面を書いたシェルの値（自前なら [`EmoWorld::animation_sort`]）が
///      [`SortOrder::Descend`]（既定）→ animation id **昇順**に描画（大 id が上）。[`SortOrder::Ascend`]
///      → id **降順**に描画（小 id が上）。これが画家のアルゴリズムの画素積層写像。
///    - **段2**: 上記方向の中で animation id をキーに整列する。
///
/// pattern の `surface_id >= 0` は**入れ子 surface 参照**として、参照先の面を部品の段として pattern の
/// (x,y) をオフセット**累積**して inline 展開する（多段 flatten）。部品の段も同じ 2 層を
/// 積み、コマは部品の欄から読む。`surface_id < 0` はレイヤ
/// クリア/停止センチネル＝**非描画 skip**（非パニック）。
///
/// # 循環検出と広がりの予算
///
/// 入れ子は明示のスタック（[`PlanScratch`]）で回す（[`flatten_surface`]）。既に**現在の祖先経路**に
/// 存在する surface へ入ろうとすると（自己参照・相互参照の循環）、`debug!` の上その枝のみを打ち切って
/// 部分結果を残す。祖先は段を出るときに外すので、非循環の重複参照（DAG の共有子）は各経路で正しく
/// 展開される。合成 1 回に予算 1 つを渡し、入る面と、子の段の面の行の全部（[`surface_rows`]）と、子の段の
/// 積み荷を数えて、尽きたらまだ積んでいない積み荷とまだ入っていない枝を捨てる（根の面の自分の層は予算に
/// 切られず必ず描く・ただし重ねる画素の上限（[`build_plan`]）は根の層も切る・`error!` は合成器 1 つにつき
/// 根ごとに 1 度だけ）。
///
/// # 決定性
///
/// 静的層は安定順、bind 層は (animation id → 昇/降順) の全順序で整列し、入れ子も同一走査順で
/// 決定的ゆえ、同一入力（World／surface_id／binds）に対し毎回同一命令列を append する（循環入力でも
/// 有界かつバイト等価）。`out_ops` は clear しない（追記のみ・clear は [`build_plan`]）。
pub(crate) fn derive_ops(
    out_ops: &mut Vec<BlitOp>,
    scratch: &mut PlanScratch,
    world: &EmoWorld,
    atlas: &AtlasTable,
    surface_id: u32,
    binds: &BindSet,
    pattern: &PatternState,
) {
    let walk = Walk {
        world,
        atlas,
        binds,
        pattern,
        sort: world.animation_sort(),
    };
    flatten_surface(out_ops, scratch, walk, surface_id);
}

/// 根の面 `root` から段を明示のスタックで回し、積み荷の順に命令を `out_ops` へ積む。
///
/// 積み荷を取り出す時点で、入る面が祖先に在れば循環として捨て（`debug!`）、予算が尽きていれば
/// 捨てる。先に取り出した兄弟の段は取り出す前に全部終わって祖先から外れているので、祖先の列は
/// 今の段までの経路そのものになり、命令は深さ優先の順に並ぶ。
fn flatten_surface(out_ops: &mut Vec<BlitOp>, s: &mut PlanScratch, walk: Walk<'_>, root: u32) {
    s.visited.clear();
    s.on_path.clear();
    s.steps.clear();
    s.frames.clear();
    s.marks.clear();
    s.root_base = None;
    s.origins.clear();
    let records = if s.reported.contains(&root) {
        Records::Quiet
    } else {
        Records::Emit
    };
    let mut budget = Budget::with_records(s.limit, records);
    // 根の面は予算に数えない（自分の層は必ず描く。ただし重ねる画素の上限は `build_plan` が根の層も含めて切る）。一番上は今までの欄のコマを層 (ii) へ合流させる。
    if let Some(found) = surface_and_binding(walk.world, root) {
        let kind = OriginKind::surface(walk.world, root, 0, (0, 0));
        let origin = OriginId::push(&mut s.origins, None, kind);
        s.open(&walk.level(found, root, (0, 0), true, origin));
    }
    while let Some(frame) = s.frames.last_mut() {
        let (surface, x, y, word, fit, opacity, placer, nth) = match s.steps.get(frame.read) {
            None => {
                s.steps.truncate(frame.start);
                if frame.front {
                    s.marks.push(Mark::Close { at: out_ops.len() });
                }
                if s.frames.len() > 1 {
                    s.marks.push(Mark::Close { at: out_ops.len() });
                }
                s.frames.pop();
                let popped = s.visited.pop();
                debug_assert!(popped.is_some(), "visited は祖先スタック（LIFO）");
                if let Some(surface) = popped {
                    s.on_path.remove(&surface);
                }
                continue;
            }
            Some(Step::Op(op)) => {
                out_ops.push(op.clone());
                frame.read += 1;
                continue;
            }
            Some(&Step::Front {
                surface,
                x,
                y,
                origin,
            }) => {
                let (at, word) = (out_ops.len(), NestWord::Front);
                s.marks.push(Mark::Open {
                    at,
                    surface,
                    x,
                    y,
                    word,
                    fit: None,
                    opacity: 1.0,
                    origin,
                });
                frame.front = true;
                frame.read += 1;
                continue;
            }
            Some(&Step::Enter {
                surface,
                x,
                y,
                word,
                fit,
                opacity,
                origin,
                nth,
            }) => (surface, x, y, word, fit, opacity, origin, nth),
        };
        frame.read += 1;
        // 循環検出: 現在の祖先経路に既出なら打ち切り（非パニック）。定義だけで決まる
        // 誤りなので、組むたびの知らせは debug（warn は読み込みが `shape_issues` で 1 度だけ出す）。
        if s.on_path.contains(&surface) {
            tracing::debug!(
                target: "areka_emo_compose",
                surface_id = surface,
                "入れ子参照の循環を検出・枝を打ち切り"
            );
            continue;
        }
        // 部品の段（element定義の子・pattern定義の先）は部品の欄を読む。段を開くとなめる面の行の全部も
        // 入る 1 と一緒に先に予算から引き、足りなければ開かない（積み荷を作らない行も仕事）。
        let found = surface_and_binding(walk.world, surface);
        let rows = found.map_or(0, |(master, _)| surface_rows(master));
        if !budget.enter(rows, "plan", root) {
            continue;
        }
        if let Some(found) = found {
            let kind = OriginKind::surface(walk.world, surface, nth, (x, y));
            let origin = OriginId::push(&mut s.origins, Some(placer), kind);
            s.marks.push(Mark::Open {
                at: out_ops.len(),
                surface,
                x,
                y,
                word,
                fit,
                opacity,
                origin,
            });
            let start = s.steps.len();
            s.open(&walk.level(found, surface, (x, y), false, origin));
            // 段の積み荷（命令と子へ入る印）も予算から引き、足りない分は積まない。
            let kept = budget.take_up_to(s.steps.len() - start, "plan", root);
            s.steps.truncate(start + kept);
        }
    }
    if records.emits() && budget.reported() {
        s.reported.insert(root);
    }
}

/// 段の入力（層 (i)・層 (ii) の積み荷を作る口が共有する）。
pub(crate) struct Level<'a> {
    pub(crate) world: &'a EmoWorld,
    pub(crate) atlas: &'a AtlasTable,
    pub(crate) master: &'a SurfaceMaster,
    pub(crate) binding: &'a AtlasBinding,
    pub(crate) surface_id: u32,
    pub(crate) binds: &'a BindSet,
    pub(crate) pattern: &'a PatternState,
    pub(crate) sort: &'a SortOrder,
    pub(crate) offset_x: i64,
    pub(crate) offset_y: i64,
    pub(crate) is_top_level: bool,
    /// 段の面の出どころ。
    pub(crate) origin: OriginId,
}

impl Level<'_> {
    /// この段の欄の鍵（一番上は `None`、部品の段は部品の欄）。
    pub(crate) fn part_key(&self) -> Option<PartKey> {
        (!self.is_top_level).then_some(PartKey::Surface(self.surface_id))
    }

    /// この段の animation `id` の着せ替えが有効か（集合は鍵で引く）。
    pub(crate) fn worn(&self, id: u32) -> bool {
        self.binds
            .contains(self.world.lenders().gate(self.surface_id, id))
    }

    /// この段の animation `id` の欄の読み。
    pub(crate) fn cell(&self, id: u32) -> Cell<'_> {
        self.pattern.cell(self.part_key(), id)
    }

    /// 面 `surface` をこの段の位置＋ (x, y) に、語 `word` で置く部品の段へ入る積み荷。`origin` は置く animation、
    /// `nth` は着せ替えの手順の中の位置（ほかは 0）。
    pub(crate) fn enter(
        &self,
        surface: u32,
        x: i64,
        y: i64,
        word: NestWord,
        origin: OriginId,
        nth: u32,
    ) -> Step {
        Step::Enter {
            surface,
            x: self.offset_x.saturating_add(x),
            y: self.offset_y.saturating_add(y),
            word,
            fit: None,
            opacity: 1.0,
            origin,
            nth,
        }
    }
}

/// 合成の失敗の記録: 面で初めてなら `error!`、2 度目からは `debug!`（[`PlanScratch`] の `failed_reported`）。
macro_rules! log_failure {
    ($first:expr, $($arg:tt)+) => {
        if $first {
            tracing::error!($($arg)+);
        } else {
            tracing::debug!($($arg)+);
        }
    };
}

/// plan 段の公開ファサード: 命令列を導出し、失敗の分類を確定して外形を返す。
///
/// [`derive_ops`]（有効 bind 依存の命令列）と外形の表（[`EmoWorld::extent`]・有効 bind 非依存の静的外形）を
/// wrap し、3 状態と外形の上限越えを厳密に区別する:
///
/// 1. **対象 surface 不在**（[`EmoWorld::surface`] が `None`）→ `error` ログ＋
///    [`ComposeError::SurfaceNotFound`]。命令/外形の算出**前**に返す。
/// 2. **surface 存在 & 外形非ゼロ**（描画可能命令ゼロでも可）→ `Ok(extent)`。全 element 全透明・
///    空の有効 bind 集合などで `out_ops` が空でも、これは**正常系**であり `Err` にしない。非ゼロの静的外形と（空かもしれない）命令列を返す。
/// 3. **外形の幅か高さが 0**（surface は存在するが表の外形が `Extent{0,0}`＝定義層皆無か束縛の前、または片方の辺だけ 0）→
///    `error` ログ＋[`ComposeError::EmptyComposition`]（これが唯一の真の
///    失敗となる退化ケース）。
/// 4. **外形が一辺の上限 [`MAX_EXTENT`] か面積の上限 [`MAX_AREA`] を越える** → `error` ログ＋
///    [`ComposeError::ExtentTooLarge`]。命令を積まず、絵も確保させない。
///
/// 1・3・4 の `error` ログは合成器（`scratch`）1 つにつき面ごとに初めの 1 度だけで、2 度目からは `debug`。
///
/// `out_ops` は呼び手のスクラッチ Vec を再利用する意図ゆえ、**エントリで `clear`**
/// してから命令を積む（前回内容のゴミが混ざらない）。どの `Err` 時も `out_ops` は空である
/// （どの失敗も命令を積む前に返す）。
///
/// # 決定性
///
/// [`derive_ops`] と外形の表がともに決定的ゆえ、同一入力（World／atlas／surface_id／
/// binds）に対し毎回同一の `(out_ops, Extent)` または同一 `Err` を返す。
///
/// # 非パニック
///
/// 全経路で `panic!` せず、失敗は `error` ログ＋`Err` で表現する（[`crate::error`] 規律）。
///
/// # 作業場（buffer 再利用形）
///
/// `scratch` は呼び手（Composer ファサード）が保持する走査の作業場（[`PlanScratch`]）を借用する。
/// 命令走査（[`derive_ops`]）は作業場の全部を入口で空へ戻して使う。外形は表から引くだけで走査しない。
pub(crate) fn build_plan(
    out_ops: &mut Vec<BlitOp>,
    scratch: &mut PlanScratch,
    world: &EmoWorld,
    atlas: &AtlasTable,
    surface_id: u32,
    binds: &BindSet,
    pattern: &PatternState,
) -> Result<Extent, ComposeError> {
    out_ops.clear();
    scratch.marks.clear();

    if world.surface(surface_id).is_none() {
        let first = scratch.failed_reported.insert(surface_id);
        log_failure!(
            first,
            target: "areka_emo_compose",
            surface_id,
            "合成対象 surface が存在しない: SurfaceNotFound"
        );
        return Err(ComposeError::SurfaceNotFound(surface_id));
    }

    // 静的外形（有効 bind 非依存）は束縛のときに求めた表から引く。幅か高さが 0 なら定義層皆無か
    // 束縛の前か、描ける画素の無い退化データ。
    let extent = world.extent(surface_id);

    // 分類3: 外形の幅か高さが 0（定義層皆無か、どの層も原点の左か上にしか無い）の退化データのみ真の失敗。描ける画素が無いので out_ops は空のまま返す。
    if extent.w == 0 || extent.h == 0 {
        let first = scratch.failed_reported.insert(surface_id);
        log_failure!(
            first,
            target: "areka_emo_compose",
            surface_id,
            w = extent.w,
            h = extent.h,
            "外形の幅か高さが 0 の退化データ: EmptyComposition"
        );
        return Err(ComposeError::EmptyComposition(surface_id));
    }

    // 外形が GPU の面の最大寸か面積の上限を越える → 命令を積まず、絵も確保させずに失敗を返す（壊れた
    // シェルで巨大な確保を試みて落ちない）。
    if extent.exceeds_limit() {
        let first = scratch.failed_reported.insert(surface_id);
        log_failure!(
            first,
            target: "areka_emo_compose",
            surface_id,
            w = extent.w,
            h = extent.h,
            max = MAX_EXTENT,
            max_area = MAX_AREA,
            "外形が GPU の面の最大寸か面積の上限を越える: ExtentTooLarge"
        );
        return Err(ComposeError::ExtentTooLarge {
            surface: surface_id,
            w: extent.w,
            h: extent.h,
        });
    }

    derive_ops(out_ops, scratch, world, atlas, surface_id, binds, pattern);
    // 重ねる画素の数も抑える（命令の数は予算の内でも、大きな絵を何枚も重ねられる）。記録は合成器
    // 1 つにつき根ごとに 1 度（予算と同じ形）。
    let empty = std::collections::HashMap::new();
    let asis = world
        .world()
        .get_resource::<crate::atlas_bind::AsisPictures>()
        .map_or(&empty, |a| &a.0);
    let dropped = crate::plan_cap::cap_pixels(
        out_ops,
        &scratch.marks,
        &mut scratch.nests,
        extent,
        atlas,
        asis,
    );
    if dropped > 0 {
        // 切った所から始まる入れ子は中身を捨てたので開かない（閉じていない段は計画の終わりで閉じる）。
        let kept = out_ops.len();
        scratch.marks.retain(|m| m.at() < kept);
    }
    if dropped > 0 && scratch.pixels_reported.insert(surface_id) {
        tracing::error!(
            target: "areka_emo_compose",
            surface_id,
            dropped,
            factor = crate::plan_cap::PIXEL_FACTOR,
            "重ねる画素の数が外形の面積の上限を越えた: 残りの命令を捨てる"
        );
    }

    // 分類2: surface 存在＋外形非ゼロ → 正常系。out_ops が空でも（全透明・空 bind 集合）Err に
    // しない（静的外形どおりの空命令列＝全透明返却）。
    Ok(extent)
}

/// 指定 surface id の [`SurfaceMaster`] と [`AtlasBinding`] を同時に読む（本 module 内補助）。
///
/// `SurfaceIndex`（疎 id→Entity・O(1)）で entity を引き、`SurfaceMaster` と `AtlasBinding` を
/// 併せて借用する。いずれか（surface 不在・binding 未挿入）が欠けると `None`。既存の公開
/// `world()` アクセサ経由で読むため、公開 API を広げない。
///
/// 命令列（[`push_static_element_ops`]／[`derive_ops`]）と外形（`plan_extent`）・シェルの外形（`plan_bounds`）が使う補助。
pub(crate) fn surface_and_binding(
    world: &EmoWorld,
    surface_id: u32,
) -> Option<(&SurfaceMaster, &AtlasBinding)> {
    let w = world.world();
    let entity: Entity = *w.resource::<SurfaceIndex>().0.get(&surface_id)?;
    let master = w.get::<SurfaceMaster>(entity)?;
    let binding = w.get::<AtlasBinding>(entity)?;
    Some((master, binding))
}

#[cfg(test)]
#[path = "plan_ops_tests.rs"]
mod ops_tests;

#[cfg(test)]
#[path = "plan_frame_merge_tests.rs"]
mod frame_merge_tests;

#[cfg(test)]
#[path = "plan_nesting_tests.rs"]
mod nesting_tests;

#[cfg(test)]
#[path = "plan_bind_tests.rs"]
mod bind_tests;

#[cfg(test)]
#[path = "plan_background_tests.rs"]
pub(crate) mod background_tests;
