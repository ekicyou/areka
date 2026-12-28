# Brief: text-ruby

> 2026-10-01 `/kiro-discovery`（シェル内バルーン）で起票。roadmap「シェル内バルーン」節。**正典に無い areka 独自の機能**だが、普通のバルーンにも効く。本文の file:line は起票時（main `35209987`）の実測＝着手時に引き直すこと。

## Problem

- **台詞にふりがなを振りたい作者**（参考ゴースト「窓際のぱすたさん」の「命（ひととき）」「永久（とわ）」のような当て読み）: 伺かには書き方も描き方も無い（ukadoc で「ルビ」「ふりがな」とも 0 件）。
- 参考資料の列の間隔（本文 27px・列ピッチ 48px＝本文＋ルビ＋字間、字送り約 29px＝字間 0.08em）を指定する手段も無い。

## Current State

- ルビの実装は 0。行（縦書きなら列）の間隔は「文字の高さ＋`line_gap`（既定 2px）」で、バルーンのキーで変えられない（`crates/areka-emo-text/src/state.rs` の行送り）。字間のキーも無い。台本の `\n[比率]` と `\_l` の `lh` 単位はある。

## Desired Outcome（2026-10-01 開発者確定）

- **台本 `\![text,ruby,親文字,ルビ]`**（例 `\![text,ruby,命,ひととき]`）。`\![text,…]` は areka の文字組みの指示の入り口（縦中横の `\![text,combine-upright,…]` と同じ枠）。親文字やルビに `,` を含むときは正典の決まりどおり `"…"` で囲む。青空文庫式（`｜命《ひととき》`）と新しいタグは採らない。
- **バルーンのキー `line_height`**（CSS と同じ: 数字だけなら文字の大きさの倍率〔参考資料は `1.9`〕・`px` 付きなら絶対値）と **`letter_spacing`**（CSS と同じ・参考資料は `0.08em`）。
- **ルビは行の間隔の内側に置く**＝列の幅は一定で、ルビのある列だけ広がることはない。収まらないほど狭いときははみ出させてログに 1 行残す。
- 縦書きではルビは列の右側、横書きでは上側（CSS `ruby-position` の既定と同じ）。
- 1 字ずつの表示では、ルビは親文字と同時に現れる（参考資料 §4）。

## Approach

- 親文字の並びを 1 つの配置単位とし、ルビを付属の小さな文字列として layout に持たせる（`TextItem` に注釈の項目を足す）。親文字はルビの単位の中で折り返さない（禁則の単位をまたがない）。
- ルビの文字の大きさは本文の半分（CSS の既定に合わせる）。キーで変えるかは要件で決める。

## Scope

- **In**: `\![text,ruby,…]` の転記と配置・描画、`line_height`・`letter_spacing`、縦書きと横書きの両方、1 字ずつの表示との合わせ、選択肢（`\q`）の中のルビ、決定論テスト、`doc/compat-architecture.md` §8 への登記。
- **Out**: 圏点（将来の `\![text,emphasis,…]`）・ルビの肩付き／中付きの細かい揃え（要件で要否）・熟語ルビの自動分割。

## Boundary Candidates

- 台本の転記（`areka-sakura` の `\!` の受け取り＝汎用の入れ物から `text` を名前で選ぶ）と、配置（`layout`）と、描画（`draw`）。

## Out of Boundary

- 禁則と縦中横の規則（`text-typesetting`）。本 spec はそれを前提に、ルビの単位を禁則の判定へ渡すだけ。

## Upstream / Downstream

- **Upstream**: `text-typesetting`（同じ `layout.rs` を触る＝直列）。ルビのフォントは `balloon-font-file` の読み手を通る（機能の前提ではない）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `text-align-shadow-canon`（行の幅の判定）・`emo-text-canon-residue`。

## Constraints

- `line_height` の既定は今の行送り（文字の高さ＋2px）と同じ結果になること＝既存の決定論テストが無改変で緑。
- 1 ファイル 1,000 行。決定論テスト網羅は必達。

## 申し送り（text-reveal-fade より）

- ルビの字は親文字の序数の不透明度（`RevealSchedule::opacity_of`）を読み、親文字と同じ字の絵に描く（ルビの区間に親文字と同じ見分けの筆を差す）。
- 行の TextLayout に効果を差すと DirectWrite が効果の境でカーニングを切る。text-reveal-fade はこれを字の位置の戻し（`MarkShift`）で戻している。ルビで効果を足して字の位置が動くなら同じ戻しを通す。
- 根拠は `.kiro/specs/completed/text-reveal-fade/design.md` の Revalidation Triggers。

## 申し送り（text-reveal-dance より）

- 字が跳ねる・揺れるようになった。字に付くもの（下線・打ち消し線・印）は字と同じ絵に焼かれて一緒に動く。論点: ルビを親文字と一緒に動かすか、ルビを途中の字として数えるか。
- 動いている字の枠は「送りの幅と測ったインクの和 × 行の範囲の全部」で作る（`viewbox_draw_pose.rs` の `glyph_cell`）。ルビを行の範囲の中に描くなら、親文字の枠に入るかを確かめる。傾きの中心は、横書きでは行の下端から字の大きさの半分だけ上なので、行の高さがルビで変わっても軸は動かない。
- 根拠は `.kiro/specs/completed/text-reveal-dance/design.md` の Revalidation Triggers と `tasks.md` の Implementation Notes。

## 申し送り（`text-combine-upright` より・2026-12-24）

- 縦中横は `text-combine-upright` が作り、設計は `main` に在る。親文字とルビの中で縦中横を使えるかは、この spec が決める。
- 字間は、`form_width`（`layout_form.rs`）が返す送り幅に、塊を 1 字として 1 回だけ足す。塊の 2 字目からは送り幅が 0 なので、足さない。
- 親文字の途中でつなぎ目が切れるときの印は、`Seam.tail` の型を広げずに、`FormMarks` と同じ形の列で持てる。
- 出どころ: `text-combine-upright/design.md`「次の棚卸へ渡すこと」と「着地の順と重なり」。

## 申し送り（text-typesetting より）

- `text-typesetting` が着地した。折り返しの計画は `crates/areka-emo-text/src/typeset_plan.rs` が作る。`TextItem` の種類ごとの扱いを決める所は `collect_run` の 1 か所で、`_` を使わない場合分けなので、種類を足すとコンパイルが止まる。決めることは同 spec の `design.md`「後の spec が使う口」に 5 つある。
- **見直しが要る論点: 長い台詞の折り返しの重さ**。改行の無い 1,000 字を表示しながら、箱の違う絵を 50 往復すると、行の並べ方 1 回に最大 47 ms かかり、1 フレームを超える（release の測り）。`line_break` を書かない今までの折り返しでも同じで、`text-typesetting` の前からの重さである。
  - つなぎ目（`TextItem::Seam`）は、残りの字をひと続きの終わりまで持つ。文節の終わりで切ると残った字が動きうるので、`text-typesetting` は短くしなかった。
  - 区間の全文が無いときは、字が増えるたびに計画を全部作り直す。
  - ルビがつなぎ目の持ち方か計画の作り方を変えるなら、この重さも合わせて決める。測り方は `completed/text-typesetting/verification/wrap-time.md` に在る。
- 参照先: `completed/text-typesetting/design.md` の「`tail` の長さと計算の重さ」。

## 2026-12-28 棚卸67の再測定（main 13ced3d8c）

- 前提の変化: `text-typesetting` が着地した。ルビは、その設計の「後の spec が使う口」（`completed/text-typesetting/design.md`）に従う。`TextItem` に種類を足すと、`typeset_plan.rs` の `collect_run` で腕が要る。親文字の間は切れない印を付け、`\C` のつなぎ目（`TextItem::Seam`）が親文字をどう切るかも設計に書く。
- 前提の変化: `line_height`・`letter_spacing` はバルーンごとの値なので、`line_break`・`hanging_punctuation` と同じ道（`balloon/model.rs` → `ResolvedBalloonText`）に載せる。シェル内の箱も同じ `balloon::parse` を通るので、箱にも書ける。
- 行送りを使う所: `state.rs` の `TextLayerConfig::line_pitch`・`draw_metrics.rs`・`layout_styled.rs` の `line_pitch_of`・`choice.rs`・`cursor_tag.rs`（`lh`）・`layout_scan.rs`。式は 1 つのまま、全部を一緒に替える。
- 前提の変化: `balloon-break-position` が着地した。`areka-sakura` の `break_position.rs` は、汎用のコマンドを字数に数えない。親文字の字数を数えるように足さないと、中断した位置がずれる。先読み（`lookahead.rs`）の合図の見分けにも、ルビを入れる。
- `composite-shell` から取り込む物: ほぼ無い（重なるのは `actor_box.rs`・`state_route.rs` だけで、場所は別）。
- 触るファイル: `crates/areka-emo-text/src/{state 806, layout 648, layout_styled, layout_scan, layout_scan_glyph, layout_scan_typeset, typeset_plan, actor 952, actor_arrange, draw_metrics, choice 794, cursor_tag, lookahead, viewbox_draw_render 780, viewbox_diff, lib 763}.rs`・新しいファイル（ルビの配置）・`crates/areka-parsers/src/balloon/{model 862, parse}.rs`・`crates/areka-sakura/src/{break_position, compile 911}.rs`・`crates/areka-runtime/src/{consumer_ledger, consumer_ledger_test_support, impact_table, impact_table_tests}.rs`・`doc/`（`compat-architecture.md` §8・`impact-tiers.md`）。kanade・`main.rs`・`Cargo.lock` には触らない。
- 規模: 15〜18（つなぎ目と禁則の計画の分で増えた）。分割の案: なし。先に要るもの: 無し（`text-typesetting` は着地済み）。
- 優先度の区分: A（開発者の確定 7「ルビ」）。要件定義のモデル: Opus（`text-typesetting` に手本が在る）。
- 議題: `line_height` を入れたとき、選択肢の強調の帯（`choice.rs` の `highlight_band_extent`）を本文の高さに合わせるか、行送り全体に合わせるか。帯がルビに重なるかが変わる。
- 同じウェーブに置かない相手: `click-wait-tag`・`text-combine-upright`・`balloon-inline-image`（emo-text）・`actor-enter`・`timer-raise-directives`（`consumer_ledger.rs`・`impact_table.rs`）。
- 古くなった記述: 受け取り手の表は `crates/areka-runtime/src/consumer_ledger.rs`（464 行）。`(text, reveal)` の行が手本になる。純粋な層の数は 135。
