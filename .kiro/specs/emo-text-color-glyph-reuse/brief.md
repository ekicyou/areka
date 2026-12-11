# Brief: emo-text-color-glyph-reuse

## Problem
バルーンの字で色つきの字形（カラー絵文字）を描くと重い。設計の段の測りでは 1 つにつき約 3ms、絵文字 6 つの行で約 19ms かかり、1 コマの予算（16ms）を 1 行だけで超えうる。さらに `text-reveal-fade` が足した行の字の受け手の道（`TranslateColorGlyphRun` → `DrawPaintGlyphRun`）で描くと、今の道（`DrawTextLayout` が自分で描く）より 5〜17% 重い（温まった字形で +60〜150µs、初めての字形で +220〜500µs、拡大率で伸びる、U8 の面）。`text-reveal-fade` はこの足しを受け入れた限界 (e) として記録し、判定から外した。

## Current State
- 色つきの字形は、行を記録し直すたびに DirectWrite と D2D が字形の色の層を解いて描き直す。同じ絵文字を何度描いても、前に描いた結果を使い回さない。
- 根拠の数は `.kiro/specs/completed/text-reveal-fade/research.md` §9.2（予算の測り）と design.md の残る点 (e)。測ったのは Segoe UI Emoji だけ。F16 の面では受け手の道と今の道に差は見えていない。

## Desired Outcome
- 1 回描いた色つきの字形を GPU の絵として覚えておき、次からはその絵を置くだけで描ける。
- 受け手の道の足し（5〜17%）と、今の道の色つきの字形の重さの両方が減る。
- 画素は今の道とバイトで一致する（既存の画素の檻、`text-reveal-fade` の実 GPU の檻を含めて緑のまま）。

## Approach
色つきの字形を、字形（フォントの面・字形の番号・大きさ・拡大率・色の指定）を鍵にして GPU の絵（D2D）として覚え、行の記録ではその絵を置く。描くのは GPU（D2D）のまま。覚えた絵の解放か使い回しの仕組み（上限や世代での回収）を必ず持つ。鍵の取り方、覚える単位（字形ごとか字形の並びごとか）、サブピクセルの位置のずれの扱いは設計の段で測って決める。

## Scope
- **In**: 色つきの字形の絵を覚えて使い回す仕組み、その解放と使い回しの決まり、今の道と受け手の道の両方での使用、画素の一致の檻、前後の時間の測り（`text-reveal-fade` §9.2 と同じ見本で比べる）。
- **Out**: 単色の字の描き方の変更。字の現れ方（フェード）の決まりの変更。CPU で描く案。

## Boundary Candidates
- 覚える場所（鍵・寿命・解放）
- 行の記録の中で覚えた絵を置く所（今の道と受け手の道）

## Out of Boundary
- `text-reveal-fade` の透明度の決まりとフレームの起こし方。
- 字形の配置（DirectWrite の layout・折り返し）。

## Upstream / Downstream
- **Upstream**: `text-reveal-fade`（行の字の受け手・焼き分け・`viewbox_draw_glyphs.rs`／`viewbox_draw_fade.rs`）。その着地の後。
- **Downstream**: `balloon-scroll-fade`・`text-reveal-dance`（色つきの字形を含む行を毎フレーム描く道が軽くなる）。

## Existing Spec Touchpoints
- **Extends**: なし（`text-reveal-fade` の残る点 (e) を引き受ける新しい spec）。
- **Adjacent**: `balloon-scroll-fade`（emo-text の同じ描画のファイルを触るので同じウェーブに置かない）、`emo-text-canon-residue`。

## Constraints
- 描画は GPU（D2D）が前提。CPU で描く案は推奨に出さない。
- 画素は今の道とバイトで一致させる。実 GPU の檻は WARP を使わない。
- 外部クレートはそのまま使う。1 ファイル 1,000 行以下。
- 区分 A（開発者が `text-reveal-fade` の 8.1 の裁定で起票を頼んだ）。段は v0.3.0 を妨げない割り込みの候補（版は次の棚卸で決める）。

## 2026-12-11 棚卸55の再測定（main cf24ffd7）

- 前提の変化: 上流の `text-reveal-fade` は着地した（PR#593）＝待つものは無い。色つきの字形を描く所は 2 つ: 受け手の道＝`crates/areka-emo-text/src/viewbox_draw_glyphs.rs` の `translate`（`TranslateColorGlyphRun`）と `color_part`（`DrawColorBitmapGlyphRun`・`DrawPaintGlyphRun`・`DrawSvgGlyphRun`）、今の道＝`viewbox_draw_record.rs` の `DrawTextLayout`（色つきの字のオプションつき）。
- 触るファイル: `viewbox_draw_glyphs.rs`（941 行＝上限に近い・覚えた絵を置く所は兄弟のファイルへ）・`viewbox_draw_record.rs`（497）・`viewbox_draw_fade.rs`（798・焼き分けの道で使うなら）・覚える場所の新しいファイルと試験の兄弟・`lib.rs` の純粋な一覧（**emo-text の席**）。束縛は `crates/tool-bindings/src/areka-emo-text.txt` に `CreateBitmap`・`CreateCommandList`・`DrawImage` が在る＝足りなければ足して `bindings.rs` を作り直す。依存のクレートは足さない。
- 規模: M（10〜16 タスク）。分割の案: なし。畳む候補: なし。
- 先に要るもの: 無し。重なり: v0.3.0 の `balloon-scroll-fade` とは `lib.rs` と emo-text の新しいファイルの席を分け合う（同じウェーブに置かない・描画の字のファイルは分け合わない見込み）。`panic-report-log-reentry`・`taskbar-button` とは 0。文字とバルーンの列の `text-reveal-dance`・`talk-fast-forward`・`text-ruby` とも emo-text を分け合う。
- 本体の性質: 正しさは決定論（今の道とバイトで一致する画素の檻・覚えた絵の上限と回収の檻）。採る理由は速さで、前後の時間を実 GPU で測る（`text-reveal-fade` の research.md §9.2 と同じ見本）。測りは 1 つの実行体の中で入り替えに比べる短い形にし、長い負荷の走りと静かな机は使わない＝測ることが本体の spec にしない。
- 版の推奨: **v0.4.0**（使い手の `text-reveal-dance` が v0.4.0。v0.3.0 の `balloon-scroll-fade` は行の節の不透明度で薄れさせる見込みで、毎フレーム字を描き直さない＝待たない）。
- 優先度の区分: A（開発者が `text-reveal-fade` の 8.1 の裁定で起票を頼んだ）。
- 要件定義のモデル: Opus（覚える場所は emo-text の UI スレッドの中・新しいクレートの境界も並行の保証も無い）。
- 見つけた穴: 無し。

## 申し送り（balloon-scroll-fade より）

- 件 1（`idle-talk-growth-followup` から `balloon-scroll-fade` へ申し送られ、`balloon-scroll-fade` では行の記録を範囲の外に置いたので直していない）: トークを重ねると、行の記録の閉包の下の `CreateBitmap` から確保される GPU ドライバの 87 B の対と D2D の 224 B が解放されずに増える。場所は `viewbox_draw_record.rs` の `bake_tile`・`dot_bitmap`、`viewbox_draw_fade.rs` の `bake_fade_tile`、`viewbox_draw_glyphs.rs` の `to_art`、それに `marker_surface.rs` の `MarkerSurface::draw` が呼ぶ `marker_bitmap`。この spec の「絵を覚えて使い回す」と同じファイル・同じ形なので、ここで一緒に見る論点として渡す。
- 見直しが要る論点: 記録し直しの回数そのものを減らせるか。減らせなければ、捨てた行の絵・フェードの絵を寸ごとの上限つきの控えへ戻して使い回すか。矢印は同じ `Arc<MarkerImage>` の絵を持ち続けるか（行の側の `marker_bitmap_for` と同じ形）。
- 檻の形の案: 温めの後の同じトークで `CreateBitmap` を呼ぶ回数を明示の数で固定し、1 つ足すと赤になる較正を持たせる。効きは経路つきのヒープの記録（`tools/perf/talk-rig.ps1 -WithStack`）で 87 B と 224 B の生き残りの数を比べて決める。
- 根拠: `.kiro/specs/completed/balloon-scroll-fade/brief.md` の「申し送り（idle-talk-growth-followup より）」、`.kiro/specs/completed/idle-talk-growth-followup/results/record.md` の 4 節の項目 1・5 節の判定表の 87 B と 224 B の行・6 節の直す相手の一覧の 1。
- `balloon-scroll-fade` で変わった事実: 押し出された行は行の節ごと「薄れの台帳」へ移り、命令の列を凍らせたまま節の不透明度だけで薄れる（記録し直さない）。押し出された行の絵の寿命は台帳の期限まで延びる（`viewbox_draw_scroll_fade.rs`）。
