//! k の**政策**（`ScalePolicy`・[`derive_scale`]）＝ 作者基準 DPI・表示倍率（[`DisplayZoom`]）と合計の上限・
//! DPI 取得不能時の縮退を、提示段（`presenter`）の外へ純関数として括り出した層。
//!
//! 責務分界: k の**数学**（既約有理表現・寸法の丸め・座標の縮約）は
//! 上流 `areka-emo-compose` の `scale`（[`ScaleRatio`]）が単一権威として持ち、本モジュールは
//! 「どの数を掛けるか」という**政策**のみを決める。k の**適用点**は `presenter` の表示経路 1 箇所、
//! k の**時間軸**（DPI 変化・初期 k₀）は上位アプリ（`areka`）の領分である。
//!
//! - **導出規約**: k ＝ 上限で下げた表示倍率 × `窓 dpi_x ÷ author_dpi`。
//!   整数段階へ量子化せず**連続**（既約有理数）で保持する——125% 表示スケール（120/96＝5/4）が
//!   段階丸めで潰れないため。
//! - **2 因子モデル**: 最終拡大率は表示倍率と DPI 由来 k の**乗算合成**である。表示倍率 × 窓の
//!   DPI 倍率の合計は 400%（`384/96`）を上限とし、超える分は表示倍率の側だけを下げる
//!   （[`DisplayZoom::applied`]）。上限は作者の基準 DPI を見ないので、シェルとバルーンで同じ値に下がる。
//! - **表示を失わない縮退**: DPI 取得不能・窓 DPI 不正・author_dpi 不正のいずれでも
//!   パニックせず、最悪でも `表示倍率 × 1/1` へ落として表示を継続する（表示倍率は下げない）。
//! - **log-first・無言縮退の禁止**: 上記の縮退分岐はすべて
//!   `error!`／`warn!` で観測可能にする。ログ無しで静かに 1.0 へ落ちる経路を作らない。
//!

use areka_emo_compose::ScaleRatio;

/// 作者基準 DPI の既定値（ukadoc 正典）。
///
/// shell は descript の `seriko.dpi`、balloon は descript の `dpi` で宣言する。無宣言・不正・0 は
/// この値を採る（読み取り側＝`areka` の placement source が担い、本モジュールは受け取った値の
/// **最終防衛**として 0 をここへ正規化する）。
pub const DEFAULT_AUTHOR_DPI: u16 = 96;

/// 利用者がゴーストごとに決める表示倍率（％・25〜400）。
///
/// 覚えた値だけを持ち、合計の上限で下げた値は持たない（DPI が分かるたびに [`DisplayZoom::applied`] が決める）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DisplayZoom(u16);

/// 表示倍率 × 窓の DPI の合計の上限（％ × DPI）。400% を 96 DPI で表した値。
const TOTAL_CAP: u32 = 400 * 96;
/// 合計の上限に当たる窓の DPI。これを超える画面では表示倍率を 1 まで下げる（DPI の倍率は下げない）。
const CAP_DPI: u32 = 384;
/// 表示の倍率 × タグの倍率の上限（合計 400%）。
pub(crate) const TAG_CAP: f64 = 4.0;

impl DisplayZoom {
    /// 等倍（100%）。
    pub const FULL: Self = DisplayZoom(100);
    /// 覚えられる最小の％。
    pub const MIN_PERCENT: u16 = 25;
    /// 覚えられる最大の％。
    pub const MAX_PERCENT: u16 = 400;

    /// 25〜400 の％から作る（範囲の外は `None`）。
    pub fn new(percent: u16) -> Option<Self> {
        (Self::MIN_PERCENT..=Self::MAX_PERCENT)
            .contains(&percent)
            .then_some(DisplayZoom(percent))
    }

    /// 覚えた％。
    pub fn percent(self) -> u16 {
        self.0
    }

    /// 合計の上限で下げる前の倍率（`％/100`）。
    fn ratio(self) -> ScaleRatio {
        // 0 は `new` が作らせないので `None` にならない。
        ScaleRatio::new(u32::from(self.0), 100).unwrap_or(ScaleRatio::ONE)
    }

    /// 合計の上限で下げた後の、掛ける表示倍率。
    pub fn applied(self, window_dpi: u32) -> ScaleRatio {
        if !self.is_capped(window_dpi) {
            self.ratio()
        } else if window_dpi > CAP_DPI {
            ScaleRatio::ONE
        } else {
            // 上限に掛かるのは window_dpi > TOTAL_CAP / 400 > 0 のときだけ。
            ScaleRatio::new(CAP_DPI, window_dpi).unwrap_or(ScaleRatio::ONE)
        }
    }

    /// 合計の上限で下げた後の表示の倍率 × `dpi / 96`（タグの倍率の上限の計算に使う）。
    pub fn display_factor(self, window_dpi: u32) -> f64 {
        let (num, den) = self.applied(window_dpi).parts();
        f64::from(num) / f64::from(den) * f64::from(window_dpi) / 96.0
    }

    /// タグの倍率を合計の上限に含めて下げる（下げた軸があれば `true`）。
    pub fn cap_tag(self, window_dpi: u32, tag: crate::TagScale) -> (crate::TagScale, bool) {
        tag.capped(self.display_factor(window_dpi))
    }

    /// この DPI の画面で合計の上限に掛かるか。
    pub fn is_capped(self, window_dpi: u32) -> bool {
        self.0 > 100 && u32::from(self.0).saturating_mul(window_dpi) > TOTAL_CAP
    }
}

/// target（窓）ごとの拡大政策（作者基準 DPI は attach 時に確定・表示倍率は `set_target_zoom` で替わる）。
///
/// 窓ごとに保持される（`presenter` の `PresentTarget`）ので、DPI の異なる複数モニタに窓が同時に存在しても
/// 各窓が自窓の DPI 由来 k で表示される。
///
/// # 不変条件と構築（`author_dpi != 0`）
///
/// `author_dpi == 0` は k の分母ゼロ＝導出不能ゆえ、[`ScalePolicy::new`] が構築時に
/// [`DEFAULT_AUTHOR_DPI`] へ正規化して `warn!` を出す。欄は私有ゆえ、作る口は [`ScalePolicy::new`] と `Default` だけで、
/// どちらも分母を 0 にしない（正規化はこの 1 か所・[`derive_scale`] は正規化し直さない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScalePolicy {
    /// 作者基準 DPI（既定 [`DEFAULT_AUTHOR_DPI`]・k の分母）。
    author_dpi: u16,
    /// 利用者の表示倍率（上限で下げる前）。
    zoom: DisplayZoom,
}

impl Default for ScalePolicy {
    /// 既定政策＝作者基準 DPI 96・表示倍率 100%（＝窓 DPI 96 で恒等 k）。
    fn default() -> Self {
        ScalePolicy {
            author_dpi: DEFAULT_AUTHOR_DPI,
            zoom: DisplayZoom::FULL,
        }
    }
}

impl ScalePolicy {
    /// 政策を構築する（`author_dpi == 0` は [`DEFAULT_AUTHOR_DPI`] へ正規化＋`warn!`）。
    pub fn new(author_dpi: u16, zoom: DisplayZoom) -> ScalePolicy {
        ScalePolicy {
            author_dpi: normalize_author_dpi(author_dpi),
            zoom,
        }
    }

    /// 利用者の表示倍率（上限で下げる前）。
    pub fn zoom(&self) -> DisplayZoom {
        self.zoom
    }

    /// 作者基準 DPI（正規化済み・必ず 0 でない）。
    pub(crate) fn author_dpi(&self) -> u16 {
        self.author_dpi
    }
}

/// `author_dpi` の正規化（0 → [`DEFAULT_AUTHOR_DPI`]・`warn!`）。
///
/// 0 は k の分母として使えない（[`ScaleRatio::new`] が `None` を返す＝導出不能）ため、
/// 既定値へ寄せて表示を失わせない。無言では通さない（log-first）。
fn normalize_author_dpi(author_dpi: u16) -> u16 {
    if author_dpi == 0 {
        tracing::warn!(
            author_dpi,
            normalized = DEFAULT_AUTHOR_DPI,
            "ScalePolicy: author_dpi=0 は k の分母に使えない: 既定 96 へ正規化"
        );
        DEFAULT_AUTHOR_DPI
    } else {
        author_dpi
    }
}

/// [`derive_scale`] の判定結果＝実適用 k ＋**どの縮退分岐を通ったか**。
///
/// ログ発火の判断を [`classify`]（純粋・ログ無し）へ集約し、[`derive_scale`] は
/// このフラグを見て `error!`／`warn!` を出すだけにする。**縮退分岐が実際に選択されたこと**は
/// この構造体を直接検査する in-crate テストで檻に入れる（戻り値だけでは
/// 「正常経路が偶然 1/1 を返した」場合と区別できない）。
///
/// なお `error!`／`warn!` が**実際に発火するか**も、`scale_tests.rs` で共有の
/// `log_capture_kit::capture` を使って別途檻に入れてある。分岐選択とログ発火は独立した
/// 2 つの契約である。
///
/// 各フラグは独立に立ち得る（例: `dpi_x == 0` かつ `dpi_x != dpi_y`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScaleDecision {
    /// 実適用 k（縮退経路でも常に有効値＝表示を失わない）。
    scale: ScaleRatio,
    /// 窓 DPI が取得できなかった（`DPI` component 不在）。
    dpi_missing: bool,
    /// 窓 DPI の値が不正（`dpi_x == 0`＝比を構築できない）。
    window_dpi_invalid: bool,
    /// `dpi_x != dpi_y`（`dpi_x` を採用）。
    anisotropic: bool,
}

/// 政策と窓 DPI から k と縮退分岐を決める**ログ無しの純粋関数**。
///
/// 縮退の事後条件: どの分岐でも `scale` は有効な有理数であり、最悪でも
/// 下げない表示倍率（DPI 由来 k は 1/1）へ落ちる。表示は失われない。
fn classify(policy: ScalePolicy, dpi: Option<(u16, u16)>) -> ScaleDecision {
    let Some((dpi_x, dpi_y)) = dpi else {
        // DPI component 不在＝取得不能: DPI 由来 k を 1/1 とみなす。
        return ScaleDecision {
            scale: policy.zoom.ratio(),
            dpi_missing: true,
            window_dpi_invalid: false,
            anisotropic: false,
        };
    };

    // 単一スカラー規約: 軸ごとに DPI が異なる環境では dpi_x を採用する。
    let anisotropic = dpi_x != dpi_y;

    match ScaleRatio::new(dpi_x as u32, policy.author_dpi as u32) {
        // 正常経路: 最終拡大率＝上限で下げた表示倍率 × DPI 由来 k。
        Some(k) => ScaleDecision {
            scale: policy.zoom.applied(u32::from(dpi_x)).mul(k),
            dpi_missing: false,
            window_dpi_invalid: false,
            anisotropic,
        },
        // 分母は `new` で正規化済みゆえ非ゼロ——ここへ来るのは dpi_x == 0（窓 DPI の値そのものが不正）。
        // 比を構築できないため DPI 不在と同じ縮退（表示倍率 × 1/1）を採る。
        None => ScaleDecision {
            scale: policy.zoom.ratio(),
            dpi_missing: false,
            window_dpi_invalid: true,
            anisotropic,
        },
    }
}

/// 実適用 k を導出する（表示 show 適用ごとに呼ぶ・数命令）。
///
///
/// - **正常**: `zoom.applied(dpi_x) × ScaleRatio::new(dpi_x, author_dpi)`。
/// - **`dpi == None`**（`DPI` component 不在＝窓 DPI 取得不能）: `error!` ＋ `表示倍率 × 1/1`
///   （DPI 由来 k=1.0 の縮退・表示倍率は下げない・表示を失わない）。
/// - **`dpi_x != dpi_y`**: `warn!` ＋ `dpi_x` 採用（単一スカラー規約）。
/// - **`dpi_x == 0`**（窓 DPI の値が不正）: `error!` ＋ `表示倍率 × 1/1`。
///
/// # 不変条件
///
/// - **純関数**: 同一入力→同一出力。内部に可変状態を持たない（ログ抑止のための静的カウンタ等も
///   持たない。`dpi_x != dpi_y` の `warn!` を初回だけにすると抑止状態が
///   純関数性と両立しないため**毎回警告する**。異軸 DPI は稀環境ゆえ実害は小さく、
///   「無言で dpi_y を捨てた」痕跡が必ず残る方が log-first に適う）。
/// - **恒等**: `author_dpi == dpi_x` かつ表示倍率 100% なら
///   [`ScaleRatio::is_identity`] が真（＝既存の等倍表示と同一寸・同一バイト）。
/// - **非パニック**: あらゆる入力（0・`u16::MAX`）でパニックしない。
pub fn derive_scale(policy: ScalePolicy, dpi: Option<(u16, u16)>) -> ScaleRatio {
    let decision = classify(policy, dpi);

    if decision.dpi_missing {
        tracing::error!(
            author_dpi = policy.author_dpi,
            app_scale = policy.zoom.ratio().as_f32(),
            k = decision.scale.as_f32(),
            "derive_scale: 窓 DPI を取得できない（DPI component 不在）: k=表示倍率×1/1 へ縮退して表示を継続"
        );
    }
    // 以降の 2 分岐は窓 DPI が存在するときにのみ立つ（`classify` の `Some` 経路）。
    if let Some((dpi_x, dpi_y)) = dpi {
        if decision.window_dpi_invalid {
            tracing::error!(
                dpi_x,
                dpi_y,
                author_dpi = policy.author_dpi,
                k = decision.scale.as_f32(),
                "derive_scale: 窓 DPI が不正（0）で比を構築できない: k=表示倍率×1/1 へ縮退して表示を継続"
            );
        }
        if decision.anisotropic {
            tracing::warn!(
                dpi_x,
                dpi_y,
                "derive_scale: dpi_x != dpi_y（異軸 DPI）: 単一スカラー規約により dpi_x を採用"
            );
        }
    }

    decision.scale
}

#[cfg(test)]
#[path = "scale_tests.rs"]
mod tests;
