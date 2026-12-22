# Brief: element-transform-draw

> 文法の正本は [doc/keyframe-grammar.md](../../../../doc/keyframe-grammar.md)。この spec は 3 章の変形と透過度を「止まった絵で」描けるようにする土台。時間で動かす所は作らない。

## Problem

areka がサーフェスの中の絵にできるのは、場所をずらすことだけ。回転・拡大縮小・せん断・透過度つきでは描けない。キーフレームで絵を回したくても、描く側に受け口が無い。正典の element のオプション `--scaling`・`--alpha` を書いたシェルも、警告が出るだけで原寸・不透明のまま出る。

## Current State

- 合成の計画の `Transform` は平行移動だけ。2x2 部は「予約の口」で単位に固定（`crates/areka-emo-compose/src/normalized.rs:15-41`・整数）。`Eq` を導出し、`BlitOp`・`PlanItem`・`DrawPlan` も `Eq`（小数を入れると崩れる）。読む所はどれも `offset()` だけで、入れ子は位置の足し算で畳む（`plan.rs:275-279`・`plan_mix.rs:164`・`plan_cap.rs:49`・`plan_extent.rs:140`・`plan_bounds.rs:126`・`hit_import.rs:197`・`crates/areka-emo-present/src/draw_nodes.rs:416`）。
- 描画の節へは、位置が `Arrangement.offset` に入るだけ（`draw_nodes.rs:238-256, 425-437`）。不透明度は 1、変形は切り抜きの節に既定値で付くだけ（`:356-370`）。
- **計画の項に element の身元が無い**（`draw_plan.rs:54-82`）。節は並びの位置で使い回すので、表情が替わると同じ節が別の絵を持つ（`draw_nodes.rs:123-176, 221-228`）。
- wintf の側は受けられる: `VisualTransform`（2 次元の行列）は描くときにそのまま使われ、節の不透明度は層になる。`Visual.transform_origin` の欄は在るが計算に使われていないので、中心は行列に畳む必要がある。
- `--scaling`・`--alpha`・`--source` は原文を運ぶだけで警告になる（`crates/areka-parsers/src/shell/element_options.rs:47-97`・`doc/COMPAT_ARCHITECTURE.md` 658 行）。`element-clipping-option` が「別に起票する」と書き、持ち主が居ない。
- 当たり: クリックが当たるかは、描いた面の α を 1 点読む（`crates/wintf/src/ecs/layout/hit_test/mod.rs`）ので、変形に自然に従う。当たった場所の名前（collision）は、サーフェスの座標で塗った別の絵を読む（`presenter/hit_picture.rs`）ので、絵の変形には従わない。

## Desired Outcome

element 1 枚・アニメーションのまとまり・サーフェス全体を、位置のずれ・回転・倍率・せん断・透過度・変形の中心・その場の切り抜きつきで描ける。正典の `--scaling`・`--alpha` が ukadoc のとおりに見える。動かす側の spec は、「どの絵に、この行列とこの透過度と、この切り抜きを」と渡すだけで済む。

## Approach

2 つに分けて作る。

1. **静的な分**: `--scaling`・`--alpha` を計画の項に持たせる。
2. **後から当てる分**: 計画を作り直さず、節に直に当てる口を作る。合成のメモの鍵は面・着せ替え・コマなので、動く値を計画に入れると毎フレーム外れる。そのために、計画の項へ「どのサーフェスの・どの element か」の身元を足し、節からたどれるようにする。アニメーションのまとまりにも、必要なときだけ掛けられる節を作る。

## Scope

- **In**: 計画の項の身元・節に行列と透過度と切り抜きを当てる口（element・アニメーションのまとまり・サーフェス全体）・変形の中心・掛ける順（絵から見て 倍率 → せん断 → 回転 → 位置。正本の 3 章）・親子の掛け算・`--scaling` の 2 つの形（縦横・基準辺）と負の反転・`--alpha`（0〜255）・`--clipping` との順（切り抜いてから拡大）・外形への数え方・当たり（α が従うこと・透過度 0 はクリックを受けない）・画面の外の書き出し（MCP の dump）でも同じに見えること・何も当てていないときに描画の費用と見え方が変わらないこと・網羅台帳と §8・決定論のテストと画素の読み戻しのテスト。
- **Out**: 時間で動かすこと・外形からはみ出した分（`surface-overflow-draw`）・`--source`（画像の中の層やページを選ぶ）・色と明るさ・3 次元の回転・描画メソッド `scaling`。

## Boundary Candidates

- 計画の身元と静的な変形（`areka-emo-compose`）。
- 節に当てる口（`areka-emo-present` の `draw_nodes.rs` ほか）。
- オプションの読み（`areka-parsers` の `element_options.rs`）。

## Out of Boundary

- どの絵をどう動かすかの判断。値の重ね方。

## Upstream / Downstream

- **Upstream**: なし。
- **Downstream**: `element-keyframe-motion`・`element-keyframe-image`。`shell-multi-compose`（場面転換・揺れ）も同じ口を使える見込み。

## Existing Spec Touchpoints

- **Extends**: なし（`element-clipping-option` の宿題 `--alpha`・`--scaling` を引き取る）。
- **Adjacent**: `keyframe-definition`（`element_options.rs` を触る）・`surface-overflow-draw`（外形の数え方の境目）・`seriko-interval-combinations`・`seriko-animation-options`（合成の計画を触る）・`draw-methods-glow`（重ね方の語）。

## Constraints

- 描画と当たりの絵は GPU（D2D）。CPU で絵を作る案は採らない。
- 1 フレーム遅らせない。
- 今あるシェルで見え方・費用・記録の差が 0（`--scaling`・`--alpha` を書いたシェルを除く）。
- `plan.rs` は 891 行。足す前に分ける。
- 規模の見立て: 20〜26 タスク。

## 要件の段で決めること

1. 当たった場所の名前（collision）を、絵の変形に従わせるか（推し: 従わせない。collision はサーフェスの持ち物で、element の持ち物ではない。クリックが当たるかどうかだけが見た目に従う）。
2. `--scaling` で大きくなった止まった絵を、外形（＝窓の大きさ）に数えるか（推し: 数える。SSP の見え方を測ってから決める）。
3. 透過度と、`overlay` でない描画メソッドを組み合わせたときの見え方（透過度の層の中だけで重ね方が効く。SSP を測る）。
4. 拡大縮小したときの補間（今は線形に固定）。

## 申し送り（`seriko-animation-options` より・2026-12-20 の実装の検証）

- 段を開く所は `crates/areka-emo-compose/src/plan_stage.rs` の `open` に移り、「背面の塊 → 前面の開き（`Step::Front`）→ 静的層 → 前面の塊」に積む。前面の閉じは段の印（`FrameMark.front`）に持たせて段の終わりで積む。走査は前面の開きを `NestWord::Front`（`plan_mix.rs`）の入れ子に写し、中に `SOURCE_OVER` でない項があるときだけまとめにする。変換を足すときは、背面の塊と前面の入れ子の両方を通ることを確かめる。
- `base` の置き換え（`plan_base.rs` の `replace_root`）は、背面の塊の始め・静的層の始め・前面の塊の始めの 3 つの境で読む。`plan.rs` の行番号は変わっている。

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）
- 前提の変化: `seriko-animation-options` が着地し、段を開く所が新しい `plan_stage.rs` に移った（中身は上の申し送り）。`window-timed-directives` が、窓ごとの倍率・反転・不透明度（`crates/areka-emo-present/src/tag_scale.rs`・`presenter/`）を入れた。負の倍率はその軸で裏返す・0 の軸は描かない・不透明度 0.5% 未満はクリックを受けない（`HIT_OPACITY_MIN`）と決まったので、element の `--scaling`・`--alpha` も同じ答えにそろえる（SSP を測って違えば別にする）。
- 当たり: 見えない節の下の当たりは引かなくなった（`crates/wintf/src/ecs/layout/hit_test/mod.rs`）。element の透過度は描いた面の α に入るので、このファイルは触らずに済む見込み。
- 触るファイル: `crates/areka-emo-compose/src/{normalized.rs 127, plan.rs 893, plan_stage.rs 58, plan_base.rs 117, plan_mix.rs 341, plan_cap.rs 95, plan_extent.rs 270, plan_bounds.rs 170, hit_import.rs 315, draw_plan.rs 208}`（`plan.rs` は足す前に分ける）・`crates/areka-emo-present/src/draw_nodes.rs`（457）と、節に当てる口を出す所・`crates/areka-parsers/src/shell/element_options.rs`（99）・台帳と §8。画面の外の書き出し（`offscreen.rs`）は同じ `DrawNodes` を使うので、静的な分は追わずに同じ見え方になる。
- `window-snap-other-windows` と同じウェーブに置くときの約束: `shell/{model.rs, decode.rs}` に触らない。読み取りは `element_options.rs` の `impl ElementOptions` に口を足し（`clipping()` と同じ形）、読めない値は今ある「使わない欄」（`ElementOptionFault::NotDrawn`）のまま警告に残す。`--scaling`・`--alpha` 専用の警告の種類を足すと `model.rs` の列挙と文言に触るので、足すならあちらの着地の後。新しい公開の型を足さず、値の組で返せば `shell/mod.rs` も触らない。
- 1 本だけの席: 依存の足し外しは無い。emo-text の新しいファイルは無い。先に要るもの: 無し。
- 規模: 20〜26 タスク。分割の案: なし。畳む候補: なし。
- 同じウェーブに置けない: `keyframe-definition`（`element_options.rs`・`normalized.rs`）。v0.4.0 の残り 4 本とは、上の約束で重なり 0（`parallel-visual-script` が触るのは seriko の側で、emo-compose と emo-present には触らない）。`flele`・reactor の 2 本とも 0。
- 優先度の区分: A。要件定義のモデル: Opus（計画から描画の節への受け渡しは今の境界の続き）。
- 見つけた穴・古くなった記述: ⑴ サーフェスの番号を置く element（入れ子の面）に `--scaling`・`--alpha` を書いたときを、要件で決める（`--clipping` は使わずに置く決まり）。⑵ Constraints の「`plan.rs` は 891 行」は 893 行。Current State の行の番号は古く、`offset()` を読む所は `plan.rs:268`・`plan_mix.rs:166` に動いた（ほかの 5 か所は合う）。§8 の `--alpha`・`--scaling` の行は 764 行目（658 行は古い）。⑶ Adjacent の `seriko-interval-combinations`・`seriko-animation-options` は着地済み。
