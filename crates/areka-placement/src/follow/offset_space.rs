//! バルーン位置オフセットの**単位空間契約の定義元**と、その契約の上で働く変換規則。
//!
//! # 単位空間契約（唯一の権威）
//!
//! **実行時の合流欄と追従オフセットが保持する値は「今の描く倍率（表示倍率 × 表示 DPI）における物理 px」である。**
//!
//! 対象は `ScopeConfig.balloon_offset`／`ScopePlacement.balloon_offset`／
//! 追従 Component が持つオフセットの 3 つで、すべて同じ空間の値として合流する。
//! 作者空間（作者基準 DPI で意味を持つ生値）を持つ供給元は、**合流の前に**本モジュールの
//! [`scale_author_offset`] を通って物理 px へ換算される——換算前の値と換算後の値が同じ欄へ
//! 混ざることは無い。
//!
//! # 供給元ごとの換算軸の割り当て
//!
//! 作者基準 DPI はシェル（`seriko.dpi`）とバルーン（`dpi`）で別々に宣言され得るため、
//! 拡大率は 1 つではなく 2 つある。どちらで換算するかは供給元ごとに一意に定める。
//!
//! | 供給元 | 換算軸 | 出所 |
//! |---|---|---|
//! | `descript` の `balloon.offsetx`／`offsety` | **シェル軸**（`MeasureScaling::shell`） | 語彙がゴースト／シェルの `descript.txt`＝シェル作者の空間 |
//! | `windowposition` 由来の調整量 | **バルーン軸** | バルーン作者の空間 |
//! | 移動台本 `\![move]` の `dx`／`dy` | **シェル軸** | 既存の互換記録どおり |
//!
//! **遷移の追随には軸の選択が生じない**。
//! 描く倍率は `表示倍率（合計の上限で下げた値） × (d ÷ author_dpi_axis)` ゆえ、2 つの描く倍率の比では
//! 作者基準 DPI が約分で消えるからである。[`rescale_follow_offset`] は基準と今の
//! （表示倍率・表示 DPI）の組から共通の関数で描く倍率を引き、その比を組む。
//!
//! # 永続値は契約の明示の例外
//!
//! 永続化されるバルーンオフセットは物理 px の生値と測ったときの表示倍率で、**保存時の表示 DPI を記録しない**。
//! 表示 DPI の違いは直さない（DPI をまたぐ保存位置の追従はしない）。
//! この「どの表示 DPI に属するか分からない」状態は [`OffsetBase::dpi`] の `None`＝**未係留**
//! として表現する。未係留の基準は最初の観測でその時の表示 DPI へ係留され、表示倍率の違いだけが
//! 掛かる（同じ表示倍率なら値は変わらない）。以後は通常の追随規則が効く。
//!
//! # 丸めと記録の規律
//!
//! 本モジュールは**新しい丸め規約を 1 つも導入しない**——大きさの丸めは
//! `ScaleRatio::scale_len`（round half away from zero・非ゼロ長は最小 1px・恒等は素通し）へ、
//! 符号の保存は [`scale_signed`] へ委譲する。
//!
//! また `World`・`Entity`・ログ機構のいずれにも触れない。縮退・飽和は**判定結果の値**として
//! 返し、警告の発行は呼び手の責務である。

// 許可の属性は置かない。配置は lib の crate で、公開の項目の呼び手は追随相
// （`areka_runtime::…` の `balloon_offset_follow`）。結線が減って私有の項目が未使用になったら、
// 属性を貼るのではなく減った理由を先に疑うこと。

use areka_emo_compose::ScaleRatio;
use areka_emo_present::{DEFAULT_AUTHOR_DPI, DisplayZoom, ScalePolicy, derive_scale};
use bevy_ecs::prelude::{Component, Entity};
use wintf::ecs::DPI;

use crate::resolver::{OffsetBase, PointPx};
use crate::scale_signed;

/// キャラ窓に付与するバルーン追従 Component。
///
/// 現在のオフセットと、その値が導かれた**基準対**（[`OffsetBase`]）を 1 つに持つ。
/// どちらも**私有**であり、読取は [`BalloonFollow::offset`]／[`BalloonFollow::base`] に、
/// 書込は次の 4 本だけに閉じる。
///
/// | 種別 | メソッド | 基準対の扱い |
/// |---|---|---|
/// | 確立 | [`BalloonFollow::new`]（配置解決の既定／保存値の復元） | 与えられた基準対を置く |
/// | 確立 | [`BalloonFollow::placed`]（基準と今のずれを分けて置く） | 与えられた基準対を置く |
/// | 確立 | [`BalloonFollow::reestablish`]（ドラッグ結果／キーワード再導出） | 新しい値で焼き直す |
/// | 追随 | [`BalloonFollow::anchor_base_dpi`]（未係留の基準を係留する） | 表示 DPI だけ刻む |
/// | 追随 | [`BalloonFollow::apply_rescaled`]（基準から引き直した値を反映） | **変えない** |
///
/// 欄を私有にする目的は、「基準対の書き手を 1 つでも取りこぼすと基準が古いまま残り、
/// 次の遷移で静かにずれる」危険を**型で潰す**ことである——定義モジュールの外から欄へ
/// 直接代入すると、実行時にずれる代わりにコンパイルエラーになる。
///
/// `offset` の初期値は配置時に確定する暫定 offset（物理 px・
/// `ScopePlacement.balloon_offset` の転写）。バルーン単独ドラッグでユーザーが
/// ずらすと [`super::on_balloon_drag`] が `balloon_pos − char_pos` へ**記憶更新**し、
/// 以後のキャラ窓ドラッグ・[`super::move_window_to`] は調整後 offset で追従する
/// （離したときに `on_balloon_drag_end` が ghost.dat へ保存する）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalloonFollow {
    /// 追従して動かすバルーン窓 entity。
    pub balloon: Entity,
    /// キャラ窓左上からバルーン窓左上への相対 offset（物理 px・配置時確定）。
    /// **私有**——上表の 4 本だけが書ける。
    offset: PointPx,
    /// 基準対（この offset が導かれた元の値と、その値が属する表示 DPI）。**私有**。
    base: OffsetBase,
}

impl BalloonFollow {
    /// **確立点**——基準対を与えて組む（配置解決の既定／保存値の復元）。
    ///
    /// 現在値は基準値そのものから始まる（まだ一度も追随していない状態）。
    pub fn new(balloon: Entity, base: OffsetBase) -> Self {
        Self {
            balloon,
            offset: base.offset,
            base,
        }
    }

    /// **確立点**——基準と、今の描く倍率に直したずれの 2 つから組む（起動・据え直しの共通の口）。
    pub fn placed(balloon: Entity, base: OffsetBase, offset: PointPx) -> Self {
        Self {
            balloon,
            offset,
            base,
        }
    }

    /// 現在の相対位置（キャラ窓左上相対・物理 px・読取専用）。
    pub fn offset(&self) -> PointPx {
        self.offset
    }

    /// 基準対（読取専用・追随ステップと決定論テストが読む）。
    pub fn base(&self) -> OffsetBase {
        self.base
    }

    /// **確立点**——新しい相対位置を基準として焼き直す（ドラッグ結果・キーワード再導出）。
    ///
    /// 現在値と基準値の双方が `offset` になり、基準 DPI はその時点の表示 DPI へ
    /// **係留済み**（`Some(dpi)`）、基準の表示倍率は `zoom` になる。利用者のドラッグ由来にも作者指定と同一の
    /// 追随規則が効くのは、この 1 本が基準を確立するからである。
    pub fn reestablish(&mut self, offset: PointPx, dpi: DPI, zoom: DisplayZoom) {
        self.offset = offset;
        self.base = OffsetBase {
            offset,
            dpi: Some(dpi),
            zoom,
        };
    }

    /// **係留**——未係留の基準へ現在の表示 DPI を刻む。
    ///
    /// 基準値も現在値も **1 bit も変えない**。永続値の腕が「どの表示 DPI に属するか
    /// 分からない」状態から通常の追随規則へ入る唯一の口である。
    pub fn anchor_base_dpi(&mut self, dpi: DPI) {
        self.base.dpi = Some(dpi);
    }

    /// **追随**——基準から引き直した値を反映する。
    ///
    /// **基準対は変えない**。出力を入力へ戻さないので誤差が連鎖せず、拡大率が往復して
    /// 元へ戻れば同じ値へ戻る（[`rescale_follow_offset`] の純関数性がここで守られる）。
    pub fn apply_rescaled(&mut self, offset: PointPx) {
        self.offset = offset;
    }
}

/// 換算の 1 軸ぶんの結果（飽和したかを呼び手へ伝える）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaledAxis {
    /// 換算後の値（物理 px・飽和時は `±i32::MAX`）。
    pub value: i32,
    /// `i32` 域を超えて飽和したか（回り込みは起こさない）。
    pub saturated: bool,
}

/// 拡大率を解決できなかった理由（縮退は必ず語を持つ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnresolvedScale {
    /// 基準 DPI が 0（構築子を通れば起きないが、発明せず縮退する）。
    ZeroBaseDpi,
    /// 現在 DPI が 0。
    ZeroCurrentDpi,
}

/// 追随の判定結果。呼び手はこの 4 腕を網羅して書込と記録を決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetRescale {
    /// 未係留の基準を現在の DPI へ係留した。値は表示倍率の違いだけが掛かる。
    Anchored {
        /// 係留した表示 DPI（＝観測した現在値）。
        base_dpi: DPI,
        /// その DPI で計算したずれ（表示倍率が基準と同じなら基準値のまま）。
        offset: PointPx,
        /// いずれかの軸が飽和したか。
        saturated: bool,
    },
    /// 描く倍率の比が恒等。呼び手は [`BalloonFollow::apply_rescaled`] で
    /// `base.offset` を書き戻す（144→192→144 で高い DPI の値が残らないように）。
    Unchanged,
    /// 追随した。
    Rescaled {
        /// 追随後のオフセット（物理 px）。
        offset: PointPx,
        /// いずれかの軸が飽和したか。
        saturated: bool,
    },
    /// 拡大率を解決できない——値も基準も変えない。
    Unresolved {
        /// 解決できなかった理由。
        reason: UnresolvedScale,
    },
}

/// 遷移時の唯一の変換規則（純関数）。
///
/// 入力は**基準と今の表示 DPI・今の表示倍率だけ**であり、前回の結果を入力にしない。出力が入力へ
/// 戻らないため誤差が連鎖せず、一度訪れた表示 DPI と表示倍率へ戻れば常に同じ値になる（往復無誤差）。
///
/// 比は軸ごとに「今の描く倍率 ÷ 基準の描く倍率」。描く倍率は共通の関数（[`derive_scale`]）が
/// 合計の上限まで含めて決め、作者基準 DPI は比で約分して消えるので、シェル軸／バルーン軸の選択が
/// 生じない。表示倍率が同じで上限に掛からなければ、比は表示 DPI の比と同じになる。
///
/// 未係留の基準は今の表示 DPI を基準の DPI とみなし（DPI の違いは直さない）、表示倍率の違いだけを掛ける。
///
/// `base` は変更しない（純関数）。基準が変わるのは確立点と係留だけである。
pub fn rescale_follow_offset(
    base: &OffsetBase,
    current: DPI,
    current_zoom: DisplayZoom,
) -> OffsetRescale {
    let Some(base_dpi) = base.dpi else {
        if base.zoom == current_zoom {
            return OffsetRescale::Anchored {
                base_dpi: current,
                offset: base.offset,
                saturated: false,
            };
        }
        if current.dpi_x == 0 || current.dpi_y == 0 {
            return OffsetRescale::Unresolved {
                reason: UnresolvedScale::ZeroCurrentDpi,
            };
        }
        let (offset, saturated) = scale_point(
            base.offset,
            draw_ratio(base.zoom, current.dpi_x, current_zoom, current.dpi_x),
            draw_ratio(base.zoom, current.dpi_y, current_zoom, current.dpi_y),
        );
        return OffsetRescale::Anchored {
            base_dpi: current,
            offset,
            saturated,
        };
    };
    if base_dpi == current && base.zoom == current_zoom {
        // 比が恒等。呼び手は `apply_rescaled` で `base.offset` を書き戻す。
        return OffsetRescale::Unchanged;
    }
    if base_dpi.dpi_x == 0 || base_dpi.dpi_y == 0 {
        return OffsetRescale::Unresolved {
            reason: UnresolvedScale::ZeroBaseDpi,
        };
    }
    if current.dpi_x == 0 || current.dpi_y == 0 {
        return OffsetRescale::Unresolved {
            reason: UnresolvedScale::ZeroCurrentDpi,
        };
    }
    let kx = draw_ratio(base.zoom, base_dpi.dpi_x, current_zoom, current.dpi_x);
    let ky = draw_ratio(base.zoom, base_dpi.dpi_y, current_zoom, current.dpi_y);
    if kx.is_identity() && ky.is_identity() {
        return OffsetRescale::Unchanged;
    }
    let (offset, saturated) = scale_point(base.offset, kx, ky);
    OffsetRescale::Rescaled { offset, saturated }
}

/// 1 軸の描く倍率の比（`from` の描く倍率から `to` の描く倍率へ）。DPI は 0 でないこと。
fn draw_ratio(
    from_zoom: DisplayZoom,
    from_dpi: u16,
    to_zoom: DisplayZoom,
    to_dpi: u16,
) -> ScaleRatio {
    let draw_scale =
        |zoom, dpi| derive_scale(ScalePolicy::new(DEFAULT_AUTHOR_DPI, zoom), Some((dpi, dpi)));
    let (num, den) = draw_scale(from_zoom, from_dpi).parts();
    // 既約の比は 0 を持たないので逆数は必ず組める。
    let inverse = ScaleRatio::new(den, num).unwrap_or(ScaleRatio::ONE);
    draw_scale(to_zoom, to_dpi).mul(inverse)
}

/// 点を軸ごとの比で換算し、いずれかの軸が飽和したかと一緒に返す。
fn scale_point(p: PointPx, kx: ScaleRatio, ky: ScaleRatio) -> (PointPx, bool) {
    let x = scale_axis(p.x, kx);
    let y = scale_axis(p.y, ky);
    (
        PointPx {
            x: x.value,
            y: y.value,
        },
        x.saturated || y.saturated,
    )
}

/// 作者空間のオフセットを合流欄の空間（物理 px）へ換算する。
///
/// `k` は供給元の作者空間に対応する軸の表示スケール。`balloon.offsetx`／`offsety` は
/// シェル作者の空間ゆえ [`MeasureScaling::shell`](crate::measure::MeasureScaling)
/// を渡す（上表「供給元ごとの換算軸の割り当て」）。
///
/// 恒等比（`ScaleRatio::ONE`）では生値がそのまま返る。
pub fn scale_author_offset(raw: (i32, i32), k: ScaleRatio) -> (ScaledAxis, ScaledAxis) {
    (scale_axis(raw.0, k), scale_axis(raw.1, k))
}

/// 1 軸ぶんの符号付き換算＋飽和の判定。
///
/// 値は [`scale_signed`]（既存の単一権威）が出す。飽和の判定だけを本層が足す——
/// `scale_len` は `u32` 域で答えるので、物理 px 通貨（`i32`）へ収まらなかったことは
/// 同じ権威の出力に符号を戻した答えが `i32` へ収まるかで判る。**新しい丸めは 1 つも導入しない。**
fn scale_axis(v: i32, k: ScaleRatio) -> ScaledAxis {
    let m = i64::from(k.scale_len(v.unsigned_abs()));
    ScaledAxis {
        value: scale_signed(v, k),
        saturated: i32::try_from(if v < 0 { -m } else { m }).is_err(),
    }
}
