use core::ffi::c_void;

use windows_core::{Error, Interface, PCWSTR, Param, Result, WIN32_ERROR};

#[cfg(test)]
use crate::bindings::DWRITE_OVERHANG_METRICS;
use crate::bindings::{
    DWRITE_CLUSTER_METRICS, DWRITE_FACTORY_TYPE, DWRITE_FONT_STRETCH, DWRITE_FONT_STYLE,
    DWRITE_FONT_WEIGHT, DWriteCreateFactory, E_POINTER, ERROR_INSUFFICIENT_BUFFER, IDWriteFactory2,
    IDWriteFontCollection, IDWriteTextFormat, IDWriteTextLayout,
};
use crate::com::shared::DWriteFactory2;

/// DWriteCreateFactory
pub fn dwrite_create_factory(factorytype: i32) -> Result<DWriteFactory2> {
    create_factory(factorytype).map(DWriteFactory2::new)
}

fn create_factory(factorytype: DWRITE_FACTORY_TYPE) -> Result<IDWriteFactory2> {
    let mut factory: Option<IDWriteFactory2> = None;
    // SAFETY: 出の場所は `Option<IDWriteFactory2>`（null の COM のポインタと同じ表現）で、渡す IID はその型の IID。
    // 成功なら COM が参照 1 つを書き、`Option` が解放を引き受ける。
    unsafe {
        DWriteCreateFactory(
            factorytype,
            &IDWriteFactory2::IID,
            (&mut factory as *mut Option<IDWriteFactory2>).cast::<*mut c_void>(),
        )
        .ok()?;
    }
    factory.ok_or_else(|| Error::from_hresult(E_POINTER))
}

pub(crate) trait DWriteFactoryExt {
    /// CreateTextFormat
    #[allow(clippy::too_many_arguments)]
    fn create_text_format<P0, P1>(
        &self,
        fontfamilyname: P0,
        fontcollection: P1,
        fontweight: DWRITE_FONT_WEIGHT,
        fontstyle: DWRITE_FONT_STYLE,
        fontstretch: DWRITE_FONT_STRETCH,
        fontsize: f32,
        localename: P0,
    ) -> Result<IDWriteTextFormat>
    where
        P0: Param<PCWSTR>,
        P1: Param<IDWriteFontCollection>;

    /// CreateTextLayout
    fn create_text_layout<P0>(
        &self,
        text: P0,
        text_format: &IDWriteTextFormat,
        max_width: f32,
        max_height: f32,
    ) -> Result<IDWriteTextLayout>
    where
        P0: Param<PCWSTR>;
}

impl DWriteFactoryExt for IDWriteFactory2 {
    #[inline(always)]
    fn create_text_format<P0, P1>(
        &self,
        fontfamilyname: P0,
        fontcollection: P1,
        fontweight: DWRITE_FONT_WEIGHT,
        fontstyle: DWRITE_FONT_STYLE,
        fontstretch: DWRITE_FONT_STRETCH,
        fontsize: f32,
        localename: P0,
    ) -> Result<IDWriteTextFormat>
    where
        P0: Param<PCWSTR>,
        P1: Param<IDWriteFontCollection>,
    {
        // SAFETY: 2 つの文字列は null か NUL で終わる UTF-16 で、`family`・`locale` が呼び出しの間生かす。
        // 書体の集まりは呼び出しの間生きている引数で、作った書式は戻りの Result が持つ。
        unsafe {
            let family = fontfamilyname.param();
            let locale = localename.param();
            self.CreateTextFormat(
                family.abi().0,
                fontcollection,
                fontweight,
                fontstyle,
                fontstretch,
                fontsize,
                locale.abi().0,
            )
        }
    }

    fn create_text_layout<P0>(
        &self,
        text: P0,
        text_format: &IDWriteTextFormat,
        max_width: f32,
        max_height: f32,
    ) -> Result<IDWriteTextLayout>
    where
        P0: Param<PCWSTR>,
    {
        // SAFETY: `text` は null か NUL で終わる UTF-16 を指し、`as_wide` は非 null のときだけ読む。
        // 切り出した列と書式は呼び出しの間生きている。
        unsafe {
            let text_param = text.param();
            let text_pcwstr = text_param.abi();

            // null PCWSTR は空文字列として扱う（as_wide は非 null 前提のため事前に分岐）
            let text_slice: &[u16] = if text_pcwstr.is_null() {
                &[]
            } else {
                text_pcwstr.as_wide()
            };

            self.CreateTextLayout(
                text_slice.as_ptr(),
                text_slice.len() as u32,
                text_format,
                max_width,
                max_height,
            )
        }
    }
}

// ============================================================
// DWriteTextLayoutExt - クラスタメトリクス取得API
// ============================================================

pub(crate) trait DWriteTextLayoutExt {
    /// クラスタメトリクス取得
    fn get_cluster_metrics(&self) -> Result<Vec<DWRITE_CLUSTER_METRICS>>;

    /// レイアウトボックス各辺からのインクはみ出し量（[`DWRITE_OVERHANG_METRICS`]）を返す。
    ///
    /// 正の値＝レイアウトボックスの外側へインクがはみ出している量（DIP）、負の値＝内側に
    /// 余りがある。descent 側のはみ出し・イタリック右張り出し・アクセント・合字・装飾スワッシュ
    /// 等、em/レイアウトボックスからはみ出す実インク境界を得るのに用いる。**注意**: 値は
    /// レイアウトボックス基準ゆえ、`SetMaxWidth`/`SetMaxHeight` が巨大値（f32::MAX 等）のままだと
    /// 対応する辺のはみ出しが巨大な負値になる——タイトなインク境界が要る場合は先に `GetMetrics`
    /// の width/height を Max に設定すること（ブロック軸だけ欲しい場合は当該軸の箱寸のみ確定で足りる）。
    #[cfg(test)]
    fn get_overhang_metrics(&self) -> Result<DWRITE_OVERHANG_METRICS>;
}

impl DWriteTextLayoutExt for IDWriteTextLayout {
    fn get_cluster_metrics(&self) -> Result<Vec<DWRITE_CLUSTER_METRICS>> {
        // まず大きさだけを問い合わせる（塊があれば「入れ物が足りない」が返る）
        let mut actual_count = 0u32;
        // SAFETY: 入れ物なし・最大 0 で数だけを `actual_count` へ書かせる。
        let sizing = unsafe { self.GetClusterMetrics(None, 0, &mut actual_count) };
        if !sizing_outcome(sizing.ok())? || actual_count == 0 {
            return Ok(Vec::new());
        }

        let mut metrics = vec![DWRITE_CLUSTER_METRICS::default(); actual_count as usize];
        // SAFETY: `metrics` は `metrics.len()` 個の要素を持ち、その数を最大として渡す。
        unsafe {
            self.GetClusterMetrics(
                Some(metrics.as_mut_ptr()),
                metrics.len() as u32,
                &mut actual_count,
            )
        }
        .ok()?;
        metrics.truncate(actual_count as usize);

        Ok(metrics)
    }

    #[cfg(test)]
    fn get_overhang_metrics(&self) -> Result<DWRITE_OVERHANG_METRICS> {
        let mut overhangs = DWRITE_OVERHANG_METRICS::default();
        // SAFETY: GetOverhangMetrics は out 構造体を書き込むだけ（レイアウトは内部で確定される）。
        unsafe { self.GetOverhangMetrics(&mut overhangs) }.ok()?;
        Ok(overhangs)
    }
}

/// 大きさだけの GetClusterMetrics の結果を読む。
/// Ok(false) = 塊が 0（空を返して終わる）。Ok(true) = 入れ物が足りない（続けて取る）。
/// それ以外の失敗は error! を 1 行残して Err を返す。
fn sizing_outcome(r: Result<()>) -> Result<bool> {
    match r {
        Ok(()) => Ok(false),
        Err(e) if e.code() == WIN32_ERROR(ERROR_INSUFFICIENT_BUFFER as u32).to_hresult() => {
            Ok(true)
        }
        Err(e) => {
            tracing::error!(error = %e, "GetClusterMetrics の大きさの問い合わせが失敗した");
            Err(e)
        }
    }
}

#[cfg(test)]
#[path = "dwrite_cluster_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "dwrite_ext_tests.rs"]
mod ext_tests;
