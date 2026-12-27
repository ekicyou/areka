# Brief: text-combine-upright

> 2026-12-23 に `text-typesetting` の要件の討議で切り出した（開発者承認）。元の資料は同 spec の `brief.md`。`roadmap.md` への登記は次の棚卸で行う。正典（ukadoc）に無い areka 独自の組版である。

## Problem

- 縦書きで台詞を書く作者（参考のゴーストは「窓際のぱすたさん」）: `12` のような半角数字が横倒しになる。字の向きを選べない。
- 縦書きの「」→っ」の間が、游ゴシック 20px で 15px 空く（2026-10-24 の実測）。行の途中の全角の括弧を詰めずに組んでいるためである。

## Current State

- 縦中横は無い。`text_combine_upright`・`text_orientation` は、キーの名前の予約だけが `crates/areka-emo-text/src/writing.rs` に在る。
- 縦書きの字の向きは DirectWrite の既定のままである。
- DirectWrite の TextLayout は括弧を詰めない（送り幅は全部 20.0）。`IDWriteTypography` で `vchw`・`vhal`・`vpal`・`halt` を当てても 20.0 のままだった（2026-10-24 の実測）。
- 開き括弧の墨の位置は、完了済みの `emo-text-dwrite-fidelity` が直した。

## Desired Outcome

- **縦中横**: 台本 `\![text,combine-upright,12]`（指定した字をまとめて横に並べ、1 字分に収める。CSS `text-combine-upright: all`）と、バルーンのキー `text_combine_upright,digits 2`（半角数字が 2 桁までなら自動。CSS Writing Modes Level 4 の `digits`）。既定は `none`。
- **字の向き**: バルーンのキー `text_orientation`（`mixed`／`upright`／`sideways`）。既定は `mixed`。
- **括弧の詰め**: 行頭・括弧の連続・行の途中で括弧を半分に詰めるかを決める（CSS `text-spacing-trim` の `normal`／`trim-start`／`space-all` が参考）。

前の 2 つは 2026-10-01 に開発者が確定した。括弧の詰めのキーの名前と既定は、要件で決める。

## Approach

- 縦中横は、範囲の字を 1 字分の配置単位として配置へ渡し、横組みの小さな塊として描く。
- 括弧の詰めは areka が送り幅を決め、1 字の計測（`draw_metrics.rs`）と行の TextLayout（`draw_line_store.rs`）の両方に同じ値を効かせる。

## Scope

- **In**: 上の 3 つ、決定論テスト、`doc/compat-architecture.md` §8 への登記。
- **Out**: 禁則・ぶら下げ・空白と英数字の並び・縦書きの字形の見張り（`text-typesetting`）、ルビ・行間・字間（`text-ruby`）、圏点、寄せと影（`text-align-shadow-canon`）。

## 要件で決めること

1. 縦中横を自前で描く方式。
2. 押せる範囲（選択肢・アンカー）の中に縦中横があるときの当たりと下線（`state.rs` の `ChoiceSpan`・`choice.rs` の `glyph_cells`）。
3. 1 字ずつの表示で、縦中横の塊を 1 つの単位として一度に出すか。
4. 縦中横の塊の前後で行を分けてよいか（`text-typesetting` の切れ目の決まりに足す）。
5. `\C` のつなぎ目（`TextItem::Seam`）が縦中横の塊をどう切るか。
6. 括弧の詰めの値・既定と、書き足しで隣の字が変わったときに残った字を動かさない約束（`balloon-append-tags`）との関係。

## Upstream / Downstream

- **Upstream**: `text-typesetting`（切れ目の決まり・縦書きの字形の見張り）。
- **Adjacent**: `text-ruby`・`balloon-inline-image`（同じ字の項目 `TextItem` を扱う）。

## Constraints

- 既定値で今の出力と同じになること。1 ファイル 1,000 行まで。
- 触る見込みのファイル（2026-12-07 の測り）: `areka-emo-text` の `state.rs`・`lookahead.rs`・`layout_scan_glyph.rs`・`writing.rs`・`draw*.rs`・`viewbox_draw_render.rs`・`lib.rs`、`areka-parsers` の `balloon/{model,parse}.rs`、`\!` の名前の表 `crates/areka-runtime/src/consumer_ledger.rs` と一致の検査 `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`。
- 規模は未見積もり（全体 20〜26 から前半 15〜17 を引くと 5〜9 だが、描画の測りを含めて引き直す）。

## 申し送り（`emo-text-color-glyph-reuse` より・2026-12-25）

- `design.md` が名指す `draws_bitmap_glyphs` は、`row_faces`（答えは `RowFaces`）に替わった。
- 重ねて描く小さな字も、`LineDraw::needs_exact`・`LineKey`・先に在るインクの列に入るかを見直す。
- `viewbox_draw_underline.rs` は 966 行で、1,000 行の上限に近い。
- 参照: `.kiro/specs/completed/emo-text-color-glyph-reuse/design.md` の「Revalidation Triggers」。

## 申し送り（`script-impact-tiers` より）

- `script-impact-tiers` が先に着地していたら、`crates/areka-runtime/src/impact_table.rs` の段の表と `doc/impact-tiers.md` のタグの段の表に、`\![text,combine-upright,…]` の行を低で足し、`impact_table_tests.rs` の `each_tier_has_the_expected_number_of_rows` の低の行の数を直す。足さないと `every_command_with_a_consumer_has_a_row` が赤になる。
- 出どころ: `completed/script-impact-tiers/design.md`「設計済みの spec との着地の順」。

## 申し送り（`balloon-break-position` より）

- `balloon-break-position` が先に着地した（2026-12-27）。中断位置の控えは `crates/areka-sakura/src/break_position.rs`（`ReachMark`・`BreakTrail`・`glyphs_of`）と `compile.rs` の `scan` に在る。合わせるのは本 spec の側になる。
- することは、本 spec の `design.md`「着地の順と重なり」の `balloon-break-position` の行のとおり。`GenericCommand` は `glyphs_of` で 0 字になるので、足し忘れてもコンパイルは止まらない。
- 位置の答えは UTF-16 のコードユニットで数える（SSP の測りに合わせた）。控えと `glyphs_of` は字（`clusters`）で数え、`BreakTrail::position` の最後の 1 か所だけで UTF-16 に直す。
- 出どころ: `completed/balloon-break-position/design.md` と `doc/compat-architecture.md` §8 の「Reference2（中断位置）の数え方」。

## 申し送り（text-typesetting より）

- 前提の `text-typesetting` が着地した。本 spec の `design.md` と実際が違う所を挙げる。
  - `lib.rs` の純粋な層の数は、今は 135 である（設計は 131）。12 本足すと 147 になる。
  - 切れ目の判定は `kinsoku::may_break(&[CharTraits], at, rule)` で、字の間の「切らない」印を受け取る引数は無い。印を `CharTraits` に持たせるか、`typeset_plan.rs` の `GlyphRun::may_break` で見るかを決める。`anywhere` のときは `typeset_plan` がどちらも呼ばずに 1 字ずつ切るので、塊の中を切らない判定はその手前にも要る。
  - ひと続きの頭の空白は、いつも空白だけの単位（`body` が 0）になり、次の字から新しい単位が始まる。
  - `actor_present.rs` は 932 行、`lookahead.rs` は 448 行である。
- 参照先: `completed/text-typesetting/tasks.md` の Implementation Notes の 4.2・4.4。
