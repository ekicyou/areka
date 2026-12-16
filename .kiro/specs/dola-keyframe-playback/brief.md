# Brief: dola-keyframe-playback

> 文法の正本は [doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md)。この spec は 2 章（時刻・形・繰り返し）と 6 章（割り込み）のうち、値を時間で変える所だけを dola に作る。

## Problem

シェルの絵を動かす側（areka）は、「点の並び・点ごとの形・繰り返しと間・遅れ・速さ」を持つ動きを再生したい。値を時間で変える仕組みと式は dola に 1 つだけ置く決まりなのに、dola の直接の口はそれを受け取れない。無いまま進めると、areka の側に経過時間や補間の計算が生まれる。

## Current State

- 直接の口 `start_direct`（`crates/dola/src/runtime/facade_direct.rs` 261 行）が受けるのは、始まり・終わり・形 1 つ・印（`tag: u64`）・数の的だけ（`crates/dola/src/runtime/types.rs:81-101`）。倍率は `ONE`・回数は 1・間は無しに固定（`facade_direct.rs:197-238`）。文書が `Object` と定めた変数は拒む（`:180-192`）。1 つの変数に動く変化は 1 つで、次を始めると前を切って途中の値から続ける（`runtime/conflict_resolver.rs:115-129`）。
- 文書（storyboard）の側には、`time_scale`・`loop_count`（-1 が無限）・`loop_offset`（最小と最大の間で無作為の待ち）・区間ごとの形・`Object` の変数が既に在る（`crates/dola/src/storyboard.rs`・`compile/types.rs`）。下流の `begin_instance` もそれを受ける（`runtime/facade.rs:135-208`）。足りないのは主に頼みの型の欄。
- 周回の間の待ちでは、前の周の最後の値を保つ（`runtime/timeline_manager/mod.rs:291-306`）。文法は「当てていないときの値」なので逆。
- 無限の 1 周は 100 ミリ秒以上、という検査は文書の側だけに在り、直接の口は通らない（`runtime/facade.rs:575-596`）。
- 終わった後は最後の値を保つのが今の既定（`facade.rs:547-557`）。元へ戻す側が無い。
- `conclude_tagged(tag)`・`stop_variable`・`value` は在る。CSS の形 `CssEasing` は `FromStr` で読める。
- wintf の `DolaAnimator`（`crates/wintf/src/ecs/dola/mod.rs` 626 行）は同じ 4 つの口を委譲する。areka の使い手は 0。
- 過去の始まり・長さ 0 の区間の列・`Object` の列は、コードを読んだだけで動かして確かめていない。

## Desired Outcome

1 つの頼みで、次を全部指定して再生できる: 点の並び（割合と値）・点ごとの形・1 回の長さ・倍率・遅れ（負も）・回数か無限・次の回までの間（固定か範囲）・遅れの間に最初の値を見せるか・終わった後に保つか戻すか（CSS の `fill-mode` の 4 つ。周回の間は終わった後と同じ）・始めた側の印。値は数と、つながずに切り替わる値の両方。呼び手は毎フレーム「今の値」か「今は当てていない」を受け取る。

## Approach

直接の口の仲間に、点の並びを受ける頼みを 1 つ足す。下流の再生（区間の列・周回・倍率・無作為の待ち）は今ある物を使う。「当てていない」（遅れの間で `none`・`forwards`、周回の間と終わった後で `none`・`backwards`）を、値ではなく状態として返す。「当てていないときの値」が何かは dola は知らず、重ねる側が決める。

- 途中の値からゆっくり戻すのは、今の直接の口（`from` を省く＝今の値から）で書けるかを先に確かめ、書けるなら新しい口を足さない。
- dola は公開の crate だが使い手は areka だけなので、破壊的な変更は気にしない。使い勝手とコンパイラの検査を優先する。

## Scope

- **In**: 点の並びの頼みの型と口・点ごとの形・倍率・遅れ（負も）・回数と無限・間（固定と範囲）・`fill-mode` の 4 つ・「当てていない」の状態・数の束（2 値・4 値）・つながない値・始め直し・印で終わりの姿へ飛ばす・止める・無限の 1 周の長さの下限・wintf の `DolaAnimator` への委譲・README・時刻を注入する決定論のテスト。
- **Out**: 重ね方（`add`・`replace`）・合成の名前の解き方・単位の換算・割合の読み・surfaces.txt と台本の読み取り・描画。

## Boundary Candidates

- 頼みの型と口（`types.rs`・`facade_direct.rs`）。
- 周回の間と終わった後の状態（`timeline_manager`・`loop_controller`）。
- wintf への委譲（`ecs/dola/mod.rs`）。

## Out of Boundary

- 同じ値にいくつも重なった動きの計算。dola は 1 つの変数を 1 つの動きが持つので、動き 1 つごとに別の変数を持たせ、重ねる計算は `element-keyframe-motion` が持つ。
- element・サーフェス・スコープの知識。

## Upstream / Downstream

- **Upstream**: `element-animation-easing`（着地済み・CSS の形と直接の口 4 つ）。
- **Downstream**: `element-keyframe-motion`・`element-keyframe-image`・`keyframe-script-control`・`balloon-window-keyframe`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `window-timed-directives`（同じ直接の口の、行き先へ変える側を使う）・`text-reveal-dance`（字の動きは別の式を持つ。後で寄せる候補）。

## Constraints

- 値を時間で変える式を dola の外に作らない。
- 時刻は呼び手が渡す。1 フレーム遅らせない。長さと終わりの時刻は正確に（刻みの遅れで動かさない）。
- 何も動いていないとき（遅れ・間の待ちを含む）に、毎フレームの起床を続けない。次に起きる時刻を答えられること。
- Windows Animation Manager はシングルスレッドでしか使えないので使わない。
- 規模の見立て: 12〜16 タスク。areka のクレートには触らない。

## 要件の段で決めること

1. 間の待ちの間に起床を止める方法（次に変わる時刻を返す口の形）。まばたきは 1 回 150 ミリ秒・間が 2〜6 秒なので、ここを外すと待機の負荷が増える。
2. 無限で `time` が極端に短いときの扱い（推し: 文書の側と同じ 100 ミリ秒の下限を当て、記録は呼び手が出す）。
3. 無作為の種の持ち方（テストで決まった値にする口）。
