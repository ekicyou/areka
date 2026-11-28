//! viewbox の子: 描き直す範囲の導出（行指紋・逆向きの縮みの判定・露出帯と変化行からのダーティ矩形）と、行の範囲・行の集まり・行の記録の鍵。

use super::{
    CommittedLine, DIRTY_GUARD_IMG_PX, DirtyRect, FramePlan, LineOverhang, PhysicalRect,
    ScrollPlanner, block_axis_vector,
};
use crate::canvas::{ContentCanvas, Resident, ResidentContent, TextEffects};
use crate::layout::VisibleWindow;
use crate::region::ScaleContract;
use crate::writing::WritingMode;

impl ScrollPlanner {
    /// canvas の全住人から行指紋列を作る（純粋・決定論）。
    ///
    /// 住人 index と 1:1。画像/サーフェスのシーム住人も一様に扱う（空 text・零寸の指紋）。位置/寸は
    /// canvas-local ゆえスクロール非依存で、`derive_dirty_with_overhangs` の `prev_lines` として
    /// 次フレームへ渡す。
    pub(crate) fn committed_lines(canvas: &ContentCanvas, mode: WritingMode) -> Vec<CommittedLine> {
        canvas
            .residents
            .iter()
            .map(|resident| line_fingerprint(resident, mode))
            .collect()
    }

    /// 後方縮退（面内 blit＋差分描画で保持できない content 減少）の判定（純粋・決定論）。
    ///
    /// 次のいずれかで true——(a) 行数減少、(b) 共通 prefix の同一 index 行で block 軸位置が動いた
    /// （旧位置のインクを新変化行矩形が覆えない）、(c) 同一 index 行で extent が縮んだ（旧インクの
    /// 退避分を新矩形が覆えない）。前方 typewriter（prefix 伸長・block 不動）では false で、増分描画の
    /// ホットパスを維持する。行内開始位置は指紋に入れない: 同じ index の行の行内開始はその行の最初の
    /// 字の位置で決まり（`\_l` で行ごとに違ってよい）、字送りでも末尾からの縮みでも動かないので、
    /// block 位置＋extent で被覆可否を判定できる。
    pub(super) fn is_backward_shrink(
        prev_lines: &[CommittedLine],
        new_lines: &[CommittedLine],
    ) -> bool {
        if new_lines.len() < prev_lines.len() {
            return true;
        }
        prev_lines.iter().zip(new_lines).any(|(prev, new)| {
            if prev.block_pos_bits != new.block_pos_bits {
                return true;
            }
            let (pw, ph) = (
                f32::from_bits(prev.extent_bits.0),
                f32::from_bits(prev.extent_bits.1),
            );
            let (nw, nh) = (
                f32::from_bits(new.extent_bits.0),
                f32::from_bits(new.extent_bits.1),
            );
            nw < pw || nh < ph
        })
    }

    /// 古い側（行送りの向き）への送りの判定（純粋）。前回の面は可視窓より前の行を描かず
    /// 文字の原点までの余白を空けたままなので、古い側へ blit するとその余白が新しく見える行の上へ写る。
    pub(super) fn is_scroll_toward_older(blit: (i32, i32), mode: WritingMode) -> bool {
        match mode {
            WritingMode::HorizontalTb => blit.1 > 0,
            WritingMode::VerticalRl => blit.0 < 0,
            WritingMode::VerticalLr => blit.0 > 0,
        }
    }

    /// 実測はみ出し無し（em ボックス丈）でダーティ矩形と描画対象行を導出する、測定値を持たない
    /// pure 層 unit 向けの薄いラッパ（[`Self::derive_dirty_with_overhangs`] に空スライスを渡す）。
    #[cfg(test)]
    pub(crate) fn derive_dirty(
        canvas: &ContentCanvas,
        window: &VisibleWindow,
        mode: WritingMode,
        contract: &ScaleContract,
        blit: (i32, i32),
        surface_size: (u32, u32),
        prev_lines: &[CommittedLine],
    ) -> (Vec<DirtyRect>, Vec<usize>) {
        Self::derive_dirty_with_overhangs(
            canvas,
            window,
            mode,
            contract,
            blit,
            surface_size,
            prev_lines,
            &Self::committed_lines(canvas, mode),
            &[],
        )
    }

    /// 全域の道（前の行が分からない・縮退）: dirty＝面全域 1 枚・描画対象＝可視窓の GlyphRun／Choice 住人
    /// （`first_visible_line` 以降・理由は [`Self::derive_dirty_with_overhangs`] の doc）のうち、
    /// はみ出し込みの矩形が面と重なる行だけ（面の外の行はクリップで捨てるだけなので描かない。
    /// 面のすぐ下の行でも上のはみ出しが面へ入るなら残す）。矩形が 1 枚ゆえ「矩形ごとの交差行」＝
    /// 描画対象＝和集合。
    pub(crate) fn full_domain(
        canvas: &ContentCanvas,
        window: &VisibleWindow,
        mode: WritingMode,
        contract: &ScaleContract,
        surface_size: (u32, u32),
        overhangs: &[LineOverhang],
    ) -> (Vec<DirtyRect>, Vec<usize>) {
        let (w, h) = surface_size;
        let full = PhysicalRect { x: 0, y: 0, w, h };
        let draw_lines: Vec<usize> = glyph_run_indices(canvas)
            .filter(|&i| i >= window.first_visible_line)
            .filter(|&i| {
                resident_rect(
                    &canvas.residents[i],
                    window.block_offset,
                    mode,
                    contract,
                    surface_size,
                    overhangs.get(i).copied().unwrap_or_default(),
                )
                .is_some()
            })
            .collect();
        let dirty = if full.is_empty() {
            Vec::new()
        } else {
            vec![DirtyRect {
                rect: full,
                lines: draw_lines.clone(),
            }]
        };
        (dirty, draw_lines)
    }

    /// [`Self::full_domain`] を `blit=(0,0)` の [`FramePlan::Update`] に包む（計画者の全域の道）。
    pub(crate) fn full_domain_plan(
        canvas: &ContentCanvas,
        window: &VisibleWindow,
        mode: WritingMode,
        contract: &ScaleContract,
        surface_size: (u32, u32),
        overhangs: &[LineOverhang],
    ) -> FramePlan {
        let (dirty, draw_lines) =
            Self::full_domain(canvas, window, mode, contract, surface_size, overhangs);
        FramePlan::Update {
            blit: (0, 0),
            dirty,
            draw_lines,
        }
    }

    /// 実測インクはみ出し（[`LineOverhang`]・住人 index と 1:1）付きでダーティ矩形と描画対象行を
    /// 導出する（純粋・状態不変）。変化行の em ボックスを `overhangs` の実測分だけ外側へ広げる
    /// （`overhangs` が index を欠く／空なら既定 0＝em ボックス丈）。
    ///
    /// dirty ＝（a）露出帯（`blit` の逆側に生じる未保持領域・blit≠0 のとき 1 枚）∪（b）変化行
    /// （`prev_lines` と新 canvas の指紋差分行の物理矩形——新スクロール位置）∪（c）スクロールで
    /// 可視窓の外へ出た行の残滓∪（d）送りの前に面の遠い端へ届いていた行（どちらも下記）。
    /// 各矩形は物理 px 整数格子へ拡張（min を floor・max を ceil）し、ガード余白
    /// `ceil(DIRTY_GUARD_IMG_PX × k)` を全辺へ加えて面寸 `surface_size` へクランプする（退化矩形は除外）。
    ///
    /// `prev_lines` が空なら「何も描いていない」の意味で、住人は全部新しい行として差分に入る
    /// （面全域の描き直しは [`Self::full_domain`] の役目）。行送りの軸で重なる矩形と同じ行がまたぐ
    /// 矩形は 1 枚にまとめ（[`merge_and_assign`]）、各 [`DirtyRect`] はその矩形とブロック軸で交差する
    /// GlyphRun／Choice 住人 index だけを持つ。返り値 `draw_lines` はその和集合（昇順・重複なし）。
    /// 可視窓より前の行（`first_visible_line` 未満）は含めない——全域再描画のオラクル（`DrawExecutor`）が
    /// `skip(first_visible_line)` で描かないため、含めるとスクロールアウトした行の下端インクが画面
    /// 上端へ描き込まれ、両者が食い違う。変化なしは空 dirty・空 draw_lines を返すに留める
    /// （NoChange にするのは計画の役目）。
    ///
    /// **スクロールアウトした行の残滓**（(c)）: 行送りは「字の丈 ＋ 行間 2px」ゆえ行間は 2px しかない。
    /// 下端のはみ出しインクがそれより大きいフォント（Yu Gothic UI 28px は実測 3px）では、可視窓の外へ
    /// 出た行の下端インクが blit 後も面内へ 1px 残る。可視窓の外の行は描かれないので、この残滓は消す側で
    /// 拾う——`blit ≠ 0` のフレームに限り、`first_visible_line` より前の行の矩形もダーティへ入れる
    /// （面内へ届かない行は退化して落ちる）。
    ///
    /// **送りの前に面の遠い端へ届いていた行**（(d)）: 線を面の内側へ寄せた最下行は、寄せた線ごと
    /// 送られる。`blit ≠ 0` のフレームでは、送りの前の位置で矩形（はみ出し込み）が面にかかり行送りの
    /// 向きの遠い端を越えていた行も、変わった行と同じくダーティへ入れ、寄せた線の写り先の帯
    /// （[`shifted_far_edge_band`]・行の矩形より近い側へ出うる）も入れる。
    ///
    /// `new_lines` は `canvas` の [`Self::committed_lines`]（住人 index と 1:1）で、計画が 1 度だけ
    /// 求めた指紋をそのまま受ける。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn derive_dirty_with_overhangs(
        canvas: &ContentCanvas,
        window: &VisibleWindow,
        mode: WritingMode,
        contract: &ScaleContract,
        blit: (i32, i32),
        surface_size: (u32, u32),
        prev_lines: &[CommittedLine],
        new_lines: &[CommittedLine],
        overhangs: &[LineOverhang],
    ) -> (Vec<DirtyRect>, Vec<usize>) {
        let overhang_of = |i: usize| overhangs.get(i).copied().unwrap_or_default();
        let mut rects: Vec<PhysicalRect> = Vec::new();

        // (a) 露出帯: blit の逆側の未保持領域（1 枚）。
        if let Some(band) = exposure_band(blit, surface_size) {
            if let Some(rect) = expand_guard_clamp(
                band.x as f32,
                band.y as f32,
                (band.x + band.w) as f32,
                (band.y + band.h) as f32,
                contract,
                surface_size,
            ) {
                rects.push(rect);
            }
        }

        // (b) 変化行: 指紋差分行の物理矩形（新スクロール位置）。
        // (c) スクロールアウトした行の残滓: blit したフレームでは、可視窓の外の行の下端はみ出し
        //     インク（実測 3px 級）が面内へ残るので、その矩形もダーティへ入れて消す。行送りは行単位
        //     ゆえ可視窓の外の行の em ボックスは面の外にあり、はみ出しが 0 の行は残滓を作らない
        //     （可視窓だけが動いたフレームのダーティは露出帯 1 枚のまま）。
        let block_offset = window.block_offset;
        for (i, (resident, fingerprint)) in canvas.residents.iter().zip(new_lines).enumerate() {
            let changed = match prev_lines.get(i) {
                Some(prev) => prev != fingerprint,
                None => true, // 新規行（prev.len() を超える index）。
            };
            let scrolled_out_residue = blit != (0, 0)
                && i < window.first_visible_line
                && block_axis_overhang(overhang_of(i), mode) > 0.0;
            // (d) 送りの前に面の遠い端へ届いていた行: 線を面の内側へ寄せて描いた最下行は、
            //     寄せた線ごと送られて字の下に残るので描き直す。寄せた線の写り先は行の矩形より
            //     近い側へ出うるので、その帯も描き直す。送りの前に無かった新規行は面に何も描いて
            //     いないので、帯は要らない。
            let pulled_band = if blit != (0, 0) && i < prev_lines.len() {
                shifted_far_edge_band(
                    resident,
                    block_offset,
                    mode,
                    contract,
                    blit,
                    surface_size,
                    overhang_of(i),
                )
            } else {
                None
            };
            if changed || scrolled_out_residue || pulled_band.is_some() {
                if let Some(rect) = resident_rect(
                    resident,
                    block_offset,
                    mode,
                    contract,
                    surface_size,
                    overhang_of(i),
                ) {
                    rects.push(rect);
                }
            }
            if let Some((x0, y0, x1, y1)) = pulled_band
                && let Some(rect) = expand_guard_clamp(x0, y0, x1, y1, contract, surface_size)
            {
                rects.push(rect);
            }
        }

        // 描画対象住人の物理矩形（矩形ごとの割当と和集合の共通入力）。可視窓より前の行は
        // オラクル（DrawExecutor）が描かないので、こちらも描かない。
        let visible_rects: Vec<(usize, PhysicalRect)> = glyph_run_indices(canvas)
            .filter(|&i| i >= window.first_visible_line)
            .filter_map(|i| {
                resident_rect(
                    &canvas.residents[i],
                    block_offset,
                    mode,
                    contract,
                    surface_size,
                    overhang_of(i),
                )
                .map(|rect| (i, rect))
            })
            .collect();

        let dirty = merge_and_assign(rects, &visible_rects, mode);
        let mut draw_lines: Vec<usize> = dirty.iter().flat_map(|d| d.lines.clone()).collect();
        draw_lines.sort_unstable();

        (dirty, draw_lines)
    }
}

/// ダーティ矩形を組にまとめ、描く行を組へ割り当てる（純粋）。
///
/// 行送りの軸で重なる矩形と、同じ行がまたぐ矩形は、それらを囲む 1 枚にまとめる（囲んだ分も
/// そこにかかる行を全部描くので、画素は全域で描き直した絵と変わらない）。まとめた後の組は
/// 同じ行を共有しないので、矩形ごとの交差行の和は可視の行の数を超えない——同じ位置に重なる
/// N 行が全部変わっても N 枚 × N 行の描画にならない。並べ替えと二分探索で、手間も N² にしない。
/// 返す矩形の並びは、組の中で最も早く積まれた矩形の順（まとまらない矩形の並びは元のまま）。
fn merge_and_assign(
    rects: Vec<PhysicalRect>,
    lines: &[(usize, PhysicalRect)],
    mode: WritingMode,
) -> Vec<DirtyRect> {
    let span = |r: &PhysicalRect| r.block_span(mode);
    // 行の区間を始まりの順に並べ、そこまでの終わりの最大を持つ（`reach` の引き当て用）。
    let mut by_start: Vec<(u32, u32)> = lines.iter().map(|(_, r)| span(r)).collect();
    by_start.sort_unstable();
    let ends_max: Vec<u32> = by_start
        .iter()
        .scan(0, |m, &(_, end)| {
            *m = end.max(*m);
            Some(*m)
        })
        .collect();
    // 終わりが `end` の組に届く先: `end` より前に始まる行のどれかが `end` を越えれば、その終わりまで。
    let reach = |end: u32| match by_start.partition_point(|&(start, _)| start < end) {
        0 => end,
        n => end.max(ends_max[n - 1]),
    };

    let mut order: Vec<usize> = (0..rects.len()).collect();
    order.sort_by_key(|&i| span(&rects[i]).0);
    // (組の中で最も早く積まれた矩形の番号, 囲む矩形)。始まりの順で、互いに重ならない。
    let mut groups: Vec<(usize, PhysicalRect)> = Vec::new();
    for i in order {
        let rect = rects[i];
        match groups.last_mut() {
            Some((first, hull)) if span(&rect).0 < reach(span(hull).1) => {
                *first = (*first).min(i);
                *hull = bounding(hull, &rect);
            }
            _ => groups.push((i, rect)),
        }
    }

    // 行は高々 1 つの組にかかる（次の組は前の組に届く先より後ろで始まる）——終わりより前に
    // 始まる最後の組だけを見る。行は住人 index の順に見るので、組ごとの行は昇順。
    let mut assigned: Vec<Vec<usize>> = vec![Vec::new(); groups.len()];
    for (index, rect) in lines {
        let (start, end) = span(rect);
        let n = groups.partition_point(|(_, g)| span(g).0 < end);
        if n > 0 && span(&groups[n - 1].1).1 > start {
            assigned[n - 1].push(*index);
        }
    }
    let mut dirty: Vec<(usize, DirtyRect)> = groups
        .into_iter()
        .zip(assigned)
        .map(|((first, rect), lines)| (first, DirtyRect { rect, lines }))
        .collect();
    dirty.sort_by_key(|(first, _)| *first);
    dirty.into_iter().map(|(_, d)| d).collect()
}

/// 2 枚を囲む矩形（物理 px 整数）。
fn bounding(a: &PhysicalRect, b: &PhysicalRect) -> PhysicalRect {
    let (x0, y0) = (a.x.min(b.x), a.y.min(b.y));
    let (x1, y1) = ((a.x + a.w).max(b.x + b.w), (a.y + a.h).max(b.y + b.h));
    PhysicalRect {
        x: x0,
        y: y0,
        w: x1 - x0,
        h: y1 - y0,
    }
}

/// グリフ描画対象住人の index を昇順で返す（描画対象・全域ダーティの draw_lines 共通口）。
/// Choice 住人は内包 `run` を GlyphRun と同格に素描画するため同じく対象に含める。
fn glyph_run_indices(canvas: &ContentCanvas) -> impl Iterator<Item = usize> + '_ {
    canvas
        .residents
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            matches!(
                r.content,
                ResidentContent::GlyphRun(_) | ResidentContent::Choice(_)
            )
        })
        .map(|(i, _)| i)
}

/// 住人 1 行の行指紋（内容文字列・ブロック軸位置・行寸・hover 印・装飾番号列）を作る（canvas-local）。
pub(super) fn line_fingerprint(resident: &Resident, mode: WritingMode) -> CommittedLine {
    let (text, styles, extent) = match &resident.content {
        ResidentContent::GlyphRun(run) => (
            run.glyphs.iter().map(|g| &*g.text).collect::<String>(),
            run.glyphs.iter().map(|g| g.style.0).collect::<Vec<u32>>(),
            run.size,
        ),
        // Choice 住人は内包 run から GlyphRun と同一の指紋を作る（hover は `choice_marker` が表す）。
        ResidentContent::Choice(choice) => (
            choice
                .run
                .glyphs
                .iter()
                .map(|g| &*g.text)
                .collect::<String>(),
            choice
                .run
                .glyphs
                .iter()
                .map(|g| g.style.0)
                .collect::<Vec<u32>>(),
            choice.run.size,
        ),
        // 画像/サーフェスのシーム住人は空 text・空番号列・零寸。
        ResidentContent::Image(_) | ResidentContent::Surface(_) => {
            (String::new(), Vec::new(), (0.0, 0.0))
        }
    };
    let (dx, dy) = resident.transform.offset();
    // ブロック軸位置: 横書き＝dy・縦書き＝dx（canvas-local・スクロール非依存）。
    let block_pos = match mode {
        WritingMode::HorizontalTb => dy,
        WritingMode::VerticalRl | WritingMode::VerticalLr => dx,
    };
    // hover 印: Choice 行のみ非 0（非 hover=0・hover ordinal o は o+1 で 0 と衝突させない）。
    // hover の付与/切替/解除で当該 Choice 行の指紋だけが変わる。
    let choice_marker = match &resident.content {
        ResidentContent::Choice(choice) => choice.hovered.map_or(0, |o| o as u32 + 1),
        ResidentContent::GlyphRun(_) | ResidentContent::Image(_) | ResidentContent::Surface(_) => 0,
    };
    CommittedLine {
        text,
        block_pos_bits: block_pos.to_bits(),
        extent_bits: (extent.0.to_bits(), extent.1.to_bits()),
        choice_marker,
        styles,
    }
}

/// 住人の描画面矩形（新スクロール位置・物理 px 整数・ガード＋クランプ済み）を返す。
///
/// canvas-local 位置 `transform.offset` にブロック軸の `block_offset` を加算し × k した float
/// 矩形を [`expand_guard_clamp`] へ通す。非グリフ住人（シーム）は描画実体を持たないため `None`。
fn resident_rect(
    resident: &Resident,
    block_offset: f32,
    mode: WritingMode,
    contract: &ScaleContract,
    surface_size: (u32, u32),
    overhang: LineOverhang,
) -> Option<PhysicalRect> {
    let (x0, y0, x1, y1) = resident_ink_rect(resident, block_offset, mode, contract, overhang)?;
    expand_guard_clamp(x0, y0, x1, y1, contract, surface_size)
}

/// 送りの前の位置（今の位置 − `blit`）で、住人の矩形（はみ出し込み）が面にかかり、かつ行送りの
/// 向きの遠い端（横書き＝下・vertical_lr＝右・vertical_rl＝左）を越えていた行なら、その行が面の
/// 内側へ寄せて描いた線の送った後の写り先を含む帯を返す（純粋）。
///
/// 寄せた線は送りの前に遠い端から内側へ線の太さ t の帯 `[端 − t, 端]` にあり、送ると `blit` だけ
/// 動く。t は行の矩形の丈を越えないので、帯は「送った後の遠い端から行の矩形の丈ぶん内側まで」
/// （物理 px・float・行内の軸は行の矩形のまま・ガードとクランプの前）。越えていない行は `None`。
pub(super) fn shifted_far_edge_band(
    resident: &Resident,
    block_offset: f32,
    mode: WritingMode,
    contract: &ScaleContract,
    blit: (i32, i32),
    surface_size: (u32, u32),
    overhang: LineOverhang,
) -> Option<(f32, f32, f32, f32)> {
    let (x0, y0, x1, y1) = resident_ink_rect(resident, block_offset, mode, contract, overhang)?;
    let (bx, by) = (blit.0 as f32, blit.1 as f32);
    let (w, h) = (surface_size.0 as f32, surface_size.1 as f32);
    match mode {
        WritingMode::HorizontalTb => {
            (y0 - by < h && y1 - by > h).then(|| (x0, h + by - (y1 - y0), x1, h + by))
        }
        WritingMode::VerticalLr => {
            (x0 - bx < w && x1 - bx > w).then(|| (w + bx - (x1 - x0), y0, w + bx, y1))
        }
        WritingMode::VerticalRl => {
            (x1 - bx > 0.0 && x0 - bx < 0.0).then(|| (bx, y0, bx + (x1 - x0), y1))
        }
    }
}

/// 住人のはみ出し込みの矩形（物理 px・float・新スクロール位置・ガードとクランプの前）。
/// 非グリフ住人は `None`。
fn resident_ink_rect(
    resident: &Resident,
    block_offset: f32,
    mode: WritingMode,
    contract: &ScaleContract,
    overhang: LineOverhang,
) -> Option<(f32, f32, f32, f32)> {
    let run = match &resident.content {
        ResidentContent::GlyphRun(run) => run,
        ResidentContent::Choice(choice) => &choice.run,
        // 非グリフ住人（シーム）は描画実体を持たない＝ダーティにも描画対象にも寄与しない。
        ResidentContent::Image(_) | ResidentContent::Surface(_) => return None,
    };
    let (dx, dy) = resident.transform.offset();
    let (w, h) = run.size;
    let k = contract.scale;
    // em ボックス（image px・validrect-local + block_offset）をブロック軸の実測はみ出し
    // （[`LineOverhang`]）だけ外側へ広げ、はみ出しインクをダーティに含める。行内軸は em 寸
    // （run.size）のまま（行内軸のはみ出しはこの汚れた矩形では使わない）。
    let (ix0, iy0, ix1, iy1) = match mode {
        WritingMode::HorizontalTb => {
            let (x0, y0) = (dx, dy + block_offset);
            (x0, y0 - overhang.top, x0 + w, y0 + h + overhang.bottom)
        }
        WritingMode::VerticalRl | WritingMode::VerticalLr => {
            let (x0, y0) = (dx + block_offset, dy);
            (x0 - overhang.left, y0, x0 + w + overhang.right, y0 + h)
        }
    };
    Some((ix0 * k, iy0 * k, ix1 * k, iy1 * k))
}

/// ブロック軸のインクはみ出し量（両端の大きい方・image px）を返す（純粋）。
///
/// 横書きはブロック軸が Y ゆえ `top`／`bottom`、縦書きは X ゆえ `left`／`right` を見る
/// （行内軸のはみ出しは見ない）。0 なら
/// その行のインクは em ボックスの外へ出ない＝スクロールアウトしても残滓を作らない。
fn block_axis_overhang(overhang: LineOverhang, mode: WritingMode) -> f32 {
    match mode {
        WritingMode::HorizontalTb => overhang.top.max(overhang.bottom),
        WritingMode::VerticalRl | WritingMode::VerticalLr => overhang.left.max(overhang.right),
    }
}

/// スクロール blit の逆側に生じる露出帯（未保持領域・物理 px 整数・ガード前）を返す。
///
/// 横書き（blit=y）＝内容が上（by<0）で下端露出・内容が下（by>0）で上端露出。
/// 縦書き（blit=x）＝vertical_lr の内容が左（bx<0）で右端露出・vertical_rl の内容が右（bx>0）で
/// 左端露出。blit=0（露出なし）は `None`。帯幅は面寸でクランプ（`|blit| ≥ 面寸`は全域）。
fn exposure_band(blit: (i32, i32), surface_size: (u32, u32)) -> Option<PhysicalRect> {
    let (w, h) = surface_size;
    let (bx, by) = blit;
    if by != 0 {
        let mag = by.unsigned_abs().min(h);
        if mag == 0 {
            return None;
        }
        return Some(if by < 0 {
            PhysicalRect {
                x: 0,
                y: h - mag,
                w,
                h: mag,
            } // 内容が上へ → 下端露出
        } else {
            PhysicalRect {
                x: 0,
                y: 0,
                w,
                h: mag,
            } // 内容が下へ → 上端露出
        });
    }
    if bx != 0 {
        let mag = bx.unsigned_abs().min(w);
        if mag == 0 {
            return None;
        }
        return Some(if bx < 0 {
            PhysicalRect {
                x: w - mag,
                y: 0,
                w: mag,
                h,
            } // 内容が左へ → 右端露出
        } else {
            PhysicalRect {
                x: 0,
                y: 0,
                w: mag,
                h,
            } // 内容が右へ → 左端露出
        });
    }
    None
}

/// float 矩形を物理 px 整数格子へ拡張（min を floor・max を ceil）し、ガード余白
/// `ceil(DIRTY_GUARD_IMG_PX × k)` を全辺へ加えて面寸へクランプする（退化は `None`）。
fn expand_guard_clamp(
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    contract: &ScaleContract,
    surface_size: (u32, u32),
) -> Option<PhysicalRect> {
    let (w, h) = (surface_size.0 as i64, surface_size.1 as i64);
    // ガード余白（物理 px・全辺）。負や面外は i64 で扱ってから 0..面寸へクランプする。
    // ±inf・巨大値は `as` で i64::MIN/MAX へ飽和するので、余白の足し引きも飽和させる。
    let guard = (DIRTY_GUARD_IMG_PX * contract.scale).ceil() as i64;
    let x0 = (min_x.floor() as i64).saturating_sub(guard).clamp(0, w);
    let y0 = (min_y.floor() as i64).saturating_sub(guard).clamp(0, h);
    let x1 = (max_x.ceil() as i64).saturating_add(guard).clamp(0, w);
    let y1 = (max_y.ceil() as i64).saturating_add(guard).clamp(0, h);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some(PhysicalRect {
        x: x0 as u32,
        y: y0 as u32,
        w: (x1 - x0) as u32,
        h: (y1 - y0) as u32,
    })
}

/// 行の範囲（送りを含まない区画の座標・整数の物理ピクセル・面で切らない）。
// まだ結線しない（区画の描き先を描画の木へ替えるときに使い手が付く）。
#[cfg_attr(not(test), expect(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PxRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[cfg_attr(not(test), expect(dead_code))]
impl PxRect {
    pub(crate) fn translate(self, dx: i32, dy: i32) -> PxRect {
        PxRect {
            left: self.left.saturating_add(dx),
            top: self.top.saturating_add(dy),
            right: self.right.saturating_add(dx),
            bottom: self.bottom.saturating_add(dy),
        }
    }

    fn meets(&self, surface_size: (u32, u32)) -> bool {
        let (w, h) = (surface_size.0 as i64, surface_size.1 as i64);
        (self.left as i64) < w && self.right > 0 && (self.top as i64) < h && self.bottom > 0
    }
}

/// 行の記録の鍵（同じ鍵なら同じ命令の列になる）。
///
/// 字・書式・行の中の印・ホバーと帯・装飾は住人の中身ごと比べ、原点と k はビットで比べる。
/// 書体や印の見た目など住人の外の入力が変わったときは、覚えた鍵を呼び手が全部忘れる。
#[cfg_attr(not(test), expect(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineKey {
    index: usize,
    content: ResidentContent,
    effects: TextEffects,
    origin_bits: (u32, u32),
    k_bits: u32,
}

#[cfg_attr(not(test), expect(dead_code))]
impl LineKey {
    pub(crate) fn new(index: usize, resident: &Resident, k: f32) -> LineKey {
        let (dx, dy) = resident.transform.offset();
        LineKey {
            index,
            content: resident.content.clone(),
            effects: resident.effects,
            origin_bits: (dx.to_bits(), dy.to_bits()),
            k_bits: k.to_bits(),
        }
    }
}

/// 区画に置く 1 行（行の番号・記録の鍵・範囲）。
#[cfg_attr(not(test), expect(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LineSpec {
    pub index: usize,
    pub key: LineKey,
    pub range: PxRect,
}

/// 行の範囲＝字の箱 ∪ 測ったはみ出し（下線・帯の広げを合わせた値）を ×k して外向きに丸めた矩形。
///
/// 守りの余白を足さず、面でも行の帯でも切らない（隣の行との重なりは許す）。字を持たない住人は `None`。
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) fn line_range(resident: &Resident, k: f32, overhang: LineOverhang) -> Option<PxRect> {
    let run = match &resident.content {
        ResidentContent::GlyphRun(run) => run,
        ResidentContent::Choice(choice) => &choice.run,
        ResidentContent::Image(_) | ResidentContent::Surface(_) => return None,
    };
    if run.glyphs.is_empty() {
        return None;
    }
    let (dx, dy) = resident.transform.offset();
    let (w, h) = run.size;
    let range = PxRect {
        left: ((dx - overhang.left) * k).floor() as i32,
        top: ((dy - overhang.top) * k).floor() as i32,
        right: ((dx + w + overhang.right) * k).ceil() as i32,
        bottom: ((dy + h + overhang.bottom) * k).ceil() as i32,
    };
    (range.right > range.left && range.bottom > range.top).then_some(range)
}

/// 送りの位置 `committed` で範囲が区画の描画面と交わる行を、行の番号の昇順に集める（純粋）。
///
/// `overhangs` は住人と 1:1（足りない行は 0）。
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) fn collect_lines(
    canvas: &ContentCanvas,
    k: f32,
    overhangs: &[LineOverhang],
    committed: i32,
    mode: WritingMode,
    surface_size: (u32, u32),
) -> Vec<LineSpec> {
    let (sx, sy) = block_axis_vector(mode, committed);
    canvas
        .residents
        .iter()
        .enumerate()
        .filter_map(|(index, resident)| {
            let overhang = overhangs.get(index).copied().unwrap_or_default();
            let range = line_range(resident, k, overhang)?;
            range
                .translate(sx, sy)
                .meets(surface_size)
                .then(|| LineSpec {
                    index,
                    key: LineKey::new(index, resident, k),
                    range,
                })
        })
        .collect()
}
