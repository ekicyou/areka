//! モニタ work area 解決（[`MonitorSnapshot`]・[`work_area_for_window`]・[`WorkAreaResolution`]）。

use bevy_ecs::prelude::*;
use wintf::ecs::RectI;
use wintf::ecs::layout::systems::monitor_systems::{MonitorBounds, monitor_containing};
use wintf::ecs::window::monitor::Monitor;

use super::{PointPx, RectPx};

// =============================================================================
// MonitorSnapshot
// =============================================================================

/// 全モニタの work area 集合（物理 px・**実行時に同期される**）。
///
/// 起動時に seam（main.rs）／example が [`MonitorSources::from_monitors`] で実モニタ
/// から忠実転写して Resource 挿入し、bottom 吸着ドラッグが
/// [`work_area_for_window`] で「窓が現在属するモニタの work area」を引くのに使う。
/// 中身は `RectPx` のみの純粋データで、headless テストは合成値を直接構築して
/// 注入する（偽装境界・wintf に触れるのは挿入サイトだけ）。
///
/// # 実行時に同期される
///
/// 起動時の値をセッション内固定にすると、拡大率を下げたときにタスクバーの物理高が
/// 縮んで実際の作業領域下端は下がるのに、起動時の下端が焼き付いたままキャラ窓が接地し
/// 続ける（実機で 6/6 の遷移が接地点 −48px の浮きを出した）。
/// そこで毎フレーム先頭の同期段（`areka_runtime::frame::work_area_sync`）が実行時のモニタ表
/// から本 Resource を作り直す。**変化したフレームだけ**差し替わり、同じ表なら無操作である
/// （順序の揺れは [`same_monitors`] が吸収する）。
///
/// ただし**保存位置の復元判定は起動時に 1 度だけ読む契約**を維持する（`main.rs` の復元マージ）
/// ——拡大率をまたいで保存位置を追従させることはしない。
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct MonitorSnapshot {
    /// モニタ列挙順の work area（物理 px）。
    pub work_areas: Vec<RectPx>,
}

impl MonitorSnapshot {
    /// 実モニタ列挙結果から全 work area（`RECT`・物理 px）を列挙順のまま
    /// **単位変換なしで忠実転写**する（物理 px 通貨）。0 台は空 snapshot（panic しない・消費側が
    /// [`work_area_for_window`] の `None` で防御）。
    pub fn from_monitors(monitors: &[Monitor]) -> Self {
        Self {
            work_areas: monitors.iter().map(crate::work_area_px).collect(),
        }
    }
}

/// 窓矩形の中心が属するモニタの work area を引く純粋ヘルパ。
///
/// 決定論規則（テストで固定）:
/// - 中心は `((left+right)/2, (top+bottom)/2)`（i64 演算・ゼロ方向切り捨て）
/// - 帰属判定は half-open（`left ≤ cx < right`・`top ≤ cy < bottom`）＝共有辺上の
///   中心は右／下側のモニタへ属する。複数矩形が含む（重複）場合は昇順 index 先勝ち
/// - どのモニタにも属さない場合は最近傍（中心→矩形 clamp 点の自乗距離最小・
///   等距離は昇順 index 先勝ち＝`min_by_key` の先頭優先）
/// - 空 snapshot は `None`（架空の既定矩形を発明しない・resolver と同方針）
///
/// 距離は i128 で自乗和を取り、極端な仮想スクリーン座標でも溢れない
/// （panic しない契約・resolver の saturating 演算と同じ防波堤）。
///
/// # 判別付き版への委譲
///
/// 本関数は [`work_area_for_window_with_origin`] の**戻り値から判別を落とすだけ**の
/// 薄いラッパである（契約不変＝既存呼出元の挙動は 1 bit も変わらない）。
pub fn work_area_for_window(snapshot: &MonitorSnapshot, window: RectPx) -> Option<RectPx> {
    work_area_for_window_with_origin(snapshot, window).map(|(wa, _)| wa)
}

// =============================================================================
// work area 解決の判別
// =============================================================================

/// [`work_area_for_window_with_origin`] が work area を決めた**規則**。
///
/// 最近傍フォールバックは「どのモニタにも属さない」＝モニタ構成情報と実画面の
/// 食い違い／窓が可視領域外という**異常の兆候**でありながら、[`work_area_for_window`]
/// の戻り値だけでは正常な帰属と区別できない。本 enum はその区別を呼出側へ返すためだけに在る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkAreaResolution {
    /// 窓中心がその work area に帰属した（half-open 判定・正常）。
    Contains,
    /// どのモニタにも属さず、最近傍フォールバックで選ばれた（観測点）。
    NearestFallback,
}

/// [`work_area_for_window`] の判別付き版。
///
/// 解決規則そのものは [`work_area_for_window`] の doc が定める決定論規則と**完全に
/// 同一**（中心の半開帰属・昇順 index 先勝ち・最近傍は clamp 点自乗距離最小・空
/// snapshot は `None`）。違いは「どちらの規則で決まったか」を
/// [`WorkAreaResolution`] として併せて返す点だけである。
///
/// # 消費側
///
/// 判別を消費するのは [`super::visibility::evaluate_visibility_guard`] **1 箇所だけ**で、
/// そこが `NearestFallback` を非ドラッグ経路でのみ `warn!` へ昇格させる（ドラッグ経路は
/// そもそも本関数を通らないので、毎イベント発火の spam にならない）。昇格は**2 つの矩形**に
/// 対して別々に行う——射影が**決めた位置**（`[visibility-guard] NearestFallback`）と、
/// 射影の**入力**＝Y を決めるのに使った矩形（`[visibility-guard] OffscreenPull`）である。
/// 後者が要るのは、入力が帰属しない窓でも決めた位置がモニタ内へ収まれば前者の腕に入らず、
/// **画面外から最近傍モニタへ引き寄せられた事実が無観測で消える**ためである。
///
/// # 帰属できない窓の**位置**
///
/// 本関数は空でない snapshot に対して `None` を返さない——どの矩形にも属さない中心は
/// 必ず最近傍へ寄せられる（`None` になるのは `work_areas` が空のときだけ）。
/// **この挙動が正しい**: 副モニタを引き抜いたときに現状維持を選ぶと、ゴーストは画面外に
/// 取り残されて見えず触れなくなる。主モニタへ引き寄せられる方が安全である。
///
/// ゆえに `NearestFallback` は「解決できなかった」ではなく「**最近傍で解決した**」であり、
/// 位置を変更せずに現状を維持するのは**モニタ表が空のときに限る**。
/// 記録だけは残す（上の警告）——勝手に飛んだことを後から追えるようにするためで、位置は
/// 変えない。
pub fn work_area_for_window_with_origin(
    snapshot: &MonitorSnapshot,
    window: RectPx,
) -> Option<(RectPx, WorkAreaResolution)> {
    let cx = (window.left as i64 + window.right as i64) / 2;
    let cy = (window.top as i64 + window.bottom as i64) / 2;

    // 帰属（half-open）・昇順 index 先勝ち
    if let Some(wa) = snapshot.work_areas.iter().find(|wa| {
        (wa.left as i64) <= cx
            && cx < (wa.right as i64)
            && (wa.top as i64) <= cy
            && cy < (wa.bottom as i64)
    }) {
        return Some((*wa, WorkAreaResolution::Contains));
    }

    // どこにも属さない → 最近傍（clamp 点との自乗距離最小・等距離は先勝ち）
    snapshot
        .work_areas
        .iter()
        .min_by_key(|wa| {
            // `i64::clamp` は逆転区間（万一の退化矩形）で panic するため min/max で書く
            // （resolver `clamp_axis` と同じ非 panic 流儀）
            let px = cx.min(wa.right as i64).max(wa.left as i64);
            let py = cy.min(wa.bottom as i64).max(wa.top as i64);
            let dx = (cx - px) as i128;
            let dy = (cy - py) as i128;
            dx * dx + dy * dy
        })
        .copied()
        .map(|wa| (wa, WorkAreaResolution::NearestFallback))
}

// =============================================================================
// モニタ別拡大率表と 2 源の同時構築
// =============================================================================

/// モニタ 1 台ぶんの拡大率と画面矩形（物理 px・列挙順のまま忠実転写）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorDpiEntry {
    /// モニタの矩形（`work_area` ではなく `bounds`＝タスクバーを含む全体）。
    pub bounds: RectPx,
    /// モニタの拡大率。
    pub dpi: u32,
    /// モニタの HMONITOR（同じ矩形で入れ替わった構成を見分ける）。
    pub handle: isize,
    /// 主モニタか。
    pub is_primary: bool,
}

/// モニタの同一性（HMONITOR）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MonitorId(pub isize);

/// モニタ 1 台の枠（全体の矩形・作業領域・拡大率・同一性・主モニタの印）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorFrame {
    /// HMONITOR。
    pub id: MonitorId,
    /// モニタ全体の矩形（物理 px）。
    pub bounds: RectPx,
    /// 作業領域（物理 px）。
    pub work_area: RectPx,
    /// 拡大率。
    pub dpi: u32,
    /// 主モニタか。
    pub is_primary: bool,
}

/// 同じ順の作業領域の写しと拡大率の表を 1 台ずつ組にして枠の列を作る。
pub fn monitor_frames(snapshot: &MonitorSnapshot, table: &MonitorDpiTable) -> Vec<MonitorFrame> {
    snapshot
        .work_areas
        .iter()
        .zip(table.entries.iter())
        .map(|(work_area, entry)| MonitorFrame {
            id: MonitorId(entry.handle),
            bounds: entry.bounds,
            work_area: *work_area,
            dpi: entry.dpi,
            is_primary: entry.is_primary,
        })
        .collect()
}

impl MonitorBounds for MonitorFrame {
    fn monitor_bounds(&self) -> RectI {
        RectI {
            left: self.bounds.left,
            top: self.bounds.top,
            right: self.bounds.right,
            bottom: self.bounds.bottom,
        }
    }
}

/// 点を含むモニタの枠（表示基盤側の [`monitor_containing`] と同じ半開区間・先勝ち）。
pub(crate) fn frame_containing(frames: &[MonitorFrame], point: PointPx) -> Option<&MonitorFrame> {
    monitor_containing(frames, (point.x, point.y))
}

/// モニタ別の拡大率表（[`MonitorSnapshot`] と対になる実行時同期の Resource）。
///
/// 作業領域源が「どこに置けるか」を答えるのに対し、本表は「そこはどの拡大率か」を答える。
/// 2 つは**同一の `Monitor` 列から同時に**作られる（[`MonitorSources::from_monitors`]）——
/// 別々に作ると、片方だけが古い運転が生まれる。
///
/// # 引き当ての規則は表示基盤側と**同一の関数**である
///
/// 窓中心からモニタを引き当てる規則は表示基盤側の [`monitor_containing`] をそのまま呼ぶ
/// （[`MonitorDpiTable::dpi_for_point`]）。areka 側に同規則の述語を置くと、「両者が同一判定を
/// 返す」ことを実行テストで確かめる術が無く、規則の写しが 2 つある状態を散文でしか守れない。
/// ゆえに wintf 側で当該関数をクレート外へ開き、行の型の違いは [`MonitorBounds`] 実装 1 つで吸収する。
#[derive(Resource, Debug, Clone, PartialEq, Eq, Default)]
pub struct MonitorDpiTable {
    /// モニタ列挙順の拡大率と矩形。
    pub entries: Vec<MonitorDpiEntry>,
}

/// 帰属判定の入力（表示基盤側の [`monitor_containing`] へ渡すための実装）。
///
/// 読むのは **`bounds`**（モニタ全体）であって `work_area` ではない——`Monitor` 側の実装と
/// 同じ成分でなければ、同じ点に対して 2 つの答えが出る。両者が同一判定を返すことは
/// `follow_work_area_tests.rs` の対比テストが実行で固定する。
impl MonitorBounds for MonitorDpiEntry {
    fn monitor_bounds(&self) -> RectI {
        RectI {
            left: self.bounds.left,
            top: self.bounds.top,
            right: self.bounds.right,
            bottom: self.bounds.bottom,
        }
    }
}

impl MonitorDpiTable {
    /// 点（窓矩形の中心）が属するモニタの拡大率。
    ///
    /// 帰属規則は表示基盤側の [`monitor_containing`] **そのもの**（半開区間・昇順先勝ち）で
    /// あり、ここには規則が 1 行も無い。どのモニタにも属さない点と、表そのものが空の場合は
    /// いずれも `None`——整合ゲートはこれを「表を引けない」として素通しする（待ちに入れると
    /// 引けない窓が毎回上限まで待つ）。最近傍フォールバック（[`work_area_for_window`]）は
    /// 規則が違うので流用しない。
    pub fn dpi_for_point(&self, cx: i32, cy: i32) -> Option<u32> {
        monitor_containing(&self.entries, (cx, cy)).map(|entry| entry.dpi)
    }

    /// 実モニタ列挙結果から拡大率と矩形を列挙順のまま忠実転写する
    /// （[`MonitorSnapshot::from_monitors`] と同じ U 契約＝物理 px・単位変換なし）。
    pub fn from_monitors(monitors: &[Monitor]) -> Self {
        Self {
            entries: monitors
                .iter()
                .map(|m| MonitorDpiEntry {
                    bounds: RectPx {
                        left: m.bounds.left,
                        top: m.bounds.top,
                        right: m.bounds.right,
                        bottom: m.bounds.bottom,
                    },
                    dpi: m.dpi,
                    handle: m.handle,
                    is_primary: m.is_primary,
                })
                .collect(),
        }
    }
}

/// モニタ表から作られる 2 つの源（作業領域源＋モニタ別拡大率表）の組。
///
/// **起動時（`areka-session` の `boot_seam.rs`）も実行時の同期（`areka_runtime::frame::work_area_sync`）も
/// この 1 つの構築関数を通る**（二重権威にならない）。
/// 起動時だけが別の作り方をすると、同期が入った後も起動時の値だけが違う形になり得る。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorSources {
    /// 全モニタの作業領域集合。
    pub snapshot: MonitorSnapshot,
    /// モニタ別の拡大率表。
    pub dpi_table: MonitorDpiTable,
}

impl MonitorSources {
    /// 実モニタ列挙結果から 2 源を**同時に**作る（列挙順は両者で一致する）。
    pub fn from_monitors(monitors: &[Monitor]) -> Self {
        Self {
            snapshot: MonitorSnapshot::from_monitors(monitors),
            dpi_table: MonitorDpiTable::from_monitors(monitors),
        }
    }

    /// 台数（両源で同じ＝同一の列から作られる）。
    // `is_empty` はテストのビルドでだけ在る（本番の使い手が 0 のため）。
    #[cfg_attr(
        not(any(test, feature = "test-support")),
        allow(clippy::len_without_is_empty)
    )]
    pub fn len(&self) -> usize {
        self.snapshot.work_areas.len()
    }

    /// 1 台も無い（列挙異常・[`MonitorSnapshot::from_monitors`] の 0 台契約と同義）。
    // 同期段は 0 台を `Monitor` 列の側で弾く（表を作る前に警告して現状維持する）ので、
    // 本判定を名前で呼ぶのは今のところ檻だけである。`len` を持つ型に `is_empty` が無いのは
    // API として不自然なので残す（配置は lib の crate なので `pub` の項目は未使用の警告にならない）。
    #[cfg(any(test, feature = "test-support"))]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 比較用の正規形——**台ごとの (作業領域, 矩形, 拡大率, HMONITOR, 主モニタの印) を昇順に並べた列**。
    ///
    /// `RectPx` は順序を持たないので、成分をそのまま組にして並べる（型へ `Ord` を足すと
    /// 矩形に「大小」という意味を与えることになり、幾何の型としては誤解を招く）。
    fn normalized(&self) -> Vec<NormalizedRow> {
        let mut rows: Vec<_> = self
            .snapshot
            .work_areas
            .iter()
            .zip(self.dpi_table.entries.iter())
            .map(|(wa, entry)| {
                (
                    wa.left,
                    wa.top,
                    wa.right,
                    wa.bottom,
                    entry.bounds.left,
                    entry.bounds.top,
                    entry.bounds.right,
                    entry.bounds.bottom,
                    entry.dpi,
                    entry.handle,
                    entry.is_primary,
                )
            })
            .collect();
        rows.sort_unstable();
        rows
    }
}

type NormalizedRow = (i32, i32, i32, i32, i32, i32, i32, i32, u32, isize, bool);

/// 2 つのモニタ源が**順序に依らず**同じ内容か。
///
/// 実行時のモニタ表（`Monitor` entity 群）の走査順は列挙順と一致する保証が無く、
/// 素の `==` で比べると**中身が同じなのに毎フレーム作り直す**運転が生まれ得る
/// （定常フレームの窓書込ゼロという契約を、順序という無関係な理由で壊す）。
/// ゆえに比較は台の集合として行い、順序の揺れをここで吸収する。
///
/// 比べるのは台ごとの (作業領域, 矩形, 拡大率, HMONITOR, 主モニタの印) の全成分である——作業領域だけを比べると、
/// 拡大率だけが変わった構成変更（表の値が変わって作業領域は同じ）を取りこぼす。
pub fn same_monitors(a: &MonitorSources, b: &MonitorSources) -> bool {
    a.len() == b.len() && a.normalized() == b.normalized()
}
