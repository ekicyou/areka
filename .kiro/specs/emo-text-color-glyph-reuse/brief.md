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
