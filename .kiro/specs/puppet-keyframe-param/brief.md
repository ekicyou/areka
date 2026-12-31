# Brief: puppet-keyframe-param

> 区分 D（夢）。キーフレームの文法の `target` に、パペットのパラメータを動かす `param` を足し、パペットのシェルを時間で動かせるようにする。

## Problem

- **ゴーストの作者**: パペットのシェルで、振り向き・瞬き・口の開け閉め・呼吸を時間で動かしたい。パペットの形（パラメータ 1 つでメッシュがどう歪むか）はモデルが持つが、時間（いつ・どれだけ・どう変わるか）を書く所が無い。
- nicxlive の内蔵アニメーションは中身が無い（`njgPlayAnimation` はフレームを数えるだけ）。動かすにはホストがパラメータを動かすしかない。

## Current State

- キーフレームの文法の正本は `doc/keyframe-grammar.md`。`surfaces.txt` の `keyframe.名前 { … }` に、`target`（1 つのキーフレームに 1 つ）・`composition,add|replace`（既定 `add`）・`time`・`rate`・`delay`・`iteration-count`・`iteration-delay`・`fill-mode`・`easing`・`frame,割合,値[,easing]` を書く。当て方は element の行・サーフェスの行・アニメーションの行・台本（`\![keyframe,start|stop,…]`・`\![transition,…]`）。
- 文法は SSP に採られる可能性があり、公開の頁に areka の内輪の話は載せない。
- 実装はまだ無い（`keyframe-definition`・`dola-keyframe-playback` ほか、brief だけ）。時刻と値の補間は `crates/dola` が一手に持つ。

## Desired Outcome

- `target,param,名前` のキーフレームで、パペットのパラメータを動かせる。例:

```
keyframe.振り向き
{
target,param,Head:: Yaw-Pitch
time,800ms
frame,0%,0
frame,100%,0.8,ease-out
}
```

- Midori で、キーフレームから頭の向き・瞬き・口の開け閉めを動かす小さな見本が動く。
- そのパラメータを持たないパペットや、パペットでないシェルでは、そのキーフレームだけを読み飛ばして記録する。台詞は止めない。

## Approach

- 値の評価は `dola` に任せる。この spec は評価の結果（名前・値）を受け、`nicxlive-rs` のパラメータの表で UUID に直して、Tick の前に渡す。
- 2 軸のパラメータ（視線の XY・頭の Yaw-Pitch）は `-x`・`-y` の 2 つの target に分ける（`translate-x`・`translate-y` と同じ形）。重ね方は加算を既定にする（呼吸に台詞中の揺れを足す）。
- `puppet-shell` の `surfaceN` の `param` の行の値を土台にし、キーフレームはその上に重なる。
- **文法の第 20 版に入れるかは、要件の段で開発者が決める**。入れても入れなくても壊れない形にする（入れない場合は areka の拡張として扱う）。
- パラメータの範囲（min〜max）の外の値の扱いは、`nicxlive-rs` で確かめた結果に合わせる。

## Scope

- **In**: `target,param` の読み・`dola` の評価の結果からパラメータへの受け渡し・2 軸の分け方・重ね方・読めない時の扱い・Midori の見本。
- **Out**: キーフレームの文法の基本と再生（`keyframe-definition`・`dola-keyframe-playback`）・視線のカーソル追従（外の入力からパラメータへの写し）・口パク（音声）・nicxlive の内蔵アニメーション。

## Boundary Candidates

- `target,param` の文法の読み
- 評価の結果 → パラメータの更新（Tick の前）

## Out of Boundary

- キーフレームの時間の意味（文法の正本と `dola`）

## Upstream / Downstream

- **Upstream**: `puppet-shell`・`nicxlive-rs`・`keyframe-definition`・`dola-keyframe-playback`
- **Downstream**: なし（視線の追従などは要るとき起票する）

## Existing Spec Touchpoints

- **Extends**: `doc/keyframe-grammar.md`（`target` の表に足すかは要件の段で決める）
- **Adjacent**: `keyframe-script-control`（台本からの開始と停止）・`element-keyframe-motion`

## Constraints

- 時刻は正確に扱う。待ちを丸めない。
- 文法の書き方は CSS の知識で読めるものにする。独自の考えを先に作らない。
- 公開の頁（`doc/keyframe-grammar.md`）に areka の内輪の話を書かない。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- 前提の変化: `dola-keyframe-playback` は着地した（`completed/`・実装は `crates/dola/src/runtime/` の `facade_keyframe*` と `timeline_manager/keyframe.rs`）。Current State の「実装はまだ無い」が当たるのは、読み取りの `keyframe-definition` と、動かす側の `element-keyframe-motion` だけ。
- 先に要るもの: `puppet-shell`・`nicxlive-rs`・`keyframe-definition` に加えて `element-keyframe-motion`。動きの台帳（始まり・引き継ぎ・頭からのやり直し）と重ね方（`add`・`replace`・当てた順）はこの spec が決める。パラメータの動きも同じ台帳に載せないと、同じ決まりを 2 か所に持つことになる。Upstream にこの名前が抜けていた。
- 触るファイル: `keyframe-definition` が作る `target` の読み手・`element-keyframe-motion` が作る台帳・`puppet-shell` が作る Tick の前の口。どれもまだ無い。
- 規模: 8〜14 タスク。分割の案: なし。
- 優先度の区分: D。要件定義のモデル: Opus。

## 申し送り（`nicxlive-rs` より・2027-01-01）

根拠は `.kiro/specs/completed/nicxlive-rs/tasks.md` の Implementation Notes（括弧の中は項の番号）。

- パラメータの更新は次の Tick から効く。拡大率と平行移動は Tick の前に渡す（5.5。`nicxlive` が預かって渡す）。
- Tick がパラメータの値を書き換えることがある。物理・つながれた別のパラメータと、混ぜ方が `Forced` のときの自動の動きの 3 つ（6.7）。キーフレームで動かす値とぶつかったときの扱いを決める。
- 範囲の外の値は丸めずに残り、変形だけが範囲の端と同じになる（7.5）。
