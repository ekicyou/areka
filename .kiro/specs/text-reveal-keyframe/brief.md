# Brief: text-reveal-keyframe

> キーフレームの文法の正本は [doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md)。この spec は、その文法で書いた動きを「字が現れる瞬間」に当てられるようにする。

## Problem

字の現れ方の動き（`text_reveal` と `\![text,reveal,…]` の `hop`・`swing`）で、作者が決められるのは長さだけ。跳ねる量・傾く角度・往復の数・動きの形（イージング）は areka の中の固定の式で、バルーンやゴーストの雰囲気に合わせられない。作者の好みは分かれる（emo2 では、最初の既定が「跳ねすぎ」だった）。

## Current State

- 動きは `crates/areka-emo-text/src/reveal_motion.rs` の `pose(motion, elapsed) -> Pose` の 1 か所。`hop` は字の大きさの 1 割 5 分まで放物線で上がって戻る（既定 200ms）。`swing` は 15 度から小さくなりながら 2 往復する（既定 300ms）。
- 描く側（`viewbox_*`）は `Pose`（横と縦のずれ＝字の大きさに対する割合・傾き＝度）だけを見る。動きの種類を知らない。経過 0 と長さの終わりの姿を 0 にする決まりも `pose` の 1 か所に在る。
- 値の読みは `reveal_fade.rs` の `parse_reveal`。名前と長さ（と、前に置くフェード）だけを読み、余分な引数は読めない値として断る。
- 文字の領域の外へ出る余白は、動きの大きさでなく画像の範囲で決まる。振れを大きくしても切れない（画像の外だけは描かない）。
- キーフレームの文法には、最初から使える名前 `hop`・`swing` が在る。値は別（`hop` は `-0.3em`・300ms、`swing` は 13 度から）で、字の既定とは揃っていない。
- 文法の当て先は element・アニメーション・サーフェス・バルーンの窓で、字は無い。定義を書ける場所も surfaces.txt だけで、バルーンの `descript.txt` には書けない。

## Desired Outcome

- 作者が、跳ねる量・傾く角度・形（イージング）・長さを決めた動きを、字が現れる瞬間に当てられる。
- 何も足さなければ、今の `hop`・`swing`・`fade` の見え方は変わらない。
- CSS の `@keyframes` の知識で書ける。シェルの絵に使う書き方と、語・単位・形の読み方が同じ。

## Approach

**推し: 名前つきのキーフレームを字に当てる。** `text_reveal` と `\![text,reveal,…]` の動きの名前の欄に、作者が定義したキーフレームの名前も書けるようにする。長さは今と同じく名前の後ろで上書きできる。点の並びと形の計算は `dola` の口（`dola-keyframe-playback`）を使い、`pose` に枝を 1 つ足して、経過から姿を返す。描く側は変えない。

比べた案:

| 案 | 内容 | 判断 |
|---|---|---|
| **名前つきのキーフレームを当てる（推し）** | 定義は文法のブレス。字には名前で当てる | 量・角度・形・往復を 1 つの書き方で決められ、シェルと同じ知識で書ける |
| 引数を足す（`hop,200,0.15,ease-out` など） | `hop`・`swing` に量と形の引数を足す | 小さく早い。ただし動きごとに引数の意味が違い、後でキーフレームを足すと書き方が 2 通り残る |
| キーを足す（`text_reveal.hop.height` など） | バルーンのキーだけを増やす | 台本から変えられず、新しい動きも作れない |

引数を足す案は、キーフレームより先に量だけを早く出したいときの控えとして残す。要件の段で、要るかどうかを決める。

## Scope

- **In**: 字に当てられる `target`（`translate` の仲間と `rotate` は必須。`alpha`・`scaling` の仲間を入れるかは要件で決める）・名前の引き方・バルーンの側の定義の置き場・長さの上書き・読めない名前と使えない `target` の扱いと記録・`doc/keyframe-grammar.md` と `doc/compat-architecture.md` §8 への書き足し・台本の検査（`check_script`）の見本。
- **Out**: 現れた後も続く動き（`iteration-count,infinite`）・押し出される行の動き・字の大きさを変えて配置まで動かすこと・キーフレームの文法そのものの変更・シェルの絵の動き。

## Boundary Candidates

- 定義の読み取りと検証（`keyframe-definition` が作る読み手を使う。バルーンの `descript.txt` から呼ぶ所だけを足す）。
- 点の並びから、その経過の値を求める所（`dola`）。
- 値から字の姿への読み替え（`em` と `%` を字の大きさへ・`reveal_motion.rs`）。

## Out of Boundary

- 途中の字の選び方・フレームの起こし方・文字の領域の外の余白・字の絵の焼き分け（`text-reveal-dance` の決まりのまま使う）。
- 台本からの `\![keyframe,start,…]`（`keyframe-script-control`）。

## Upstream / Downstream

- **Upstream**: `keyframe-definition`（ブレスと値の読み手）・`dola-keyframe-playback`（点の並びの再生）・✅ `text-reveal-dance`（`Pose` と描き方）。
- **Downstream**: `text-ruby`（ルビを字と一緒に動かすか）。

## Existing Spec Touchpoints

- **Extends**: なし（完了した `text-reveal-dance` の続き）。
- **Adjacent**: `emo-text-color-glyph-reuse`・`talk-fast-forward`・`text-ruby`（emo-text の同じクレート）・`keyframe-definition`・`balloon-window-keyframe`。

## Constraints

- 経過 0 と終わりで姿が 0 でない定義も書ける。その時は、現れる瞬間と落ち着く瞬間に字が跳ぶ。許すか、端を 0 に直すかを決める。
- 字は最後に必ず定位置へ落ち着き、動きなしと同じ画素になる（`text-reveal-dance` の決まり）。`fill-mode,forwards` は字には効かせない（`both` は `backwards` として読む）。
- `alpha` を入れるなら、`fade` と掛け合わせるか、どちらかを勝たせるかを決める。`scaling` を入れるなら、`Pose` と置き方に倍率を足す。
- 途中の字が在る間は毎フレーム描く。`time` と `delay` の和が途中の字の期限になる。
- SSP は `text_reveal` と `\![text,reveal,…]` を読み飛ばす扱い（互換の登記）。新しい書き方も、知らない SSP を壊さない形にする。
- 優先度の区分: A（開発者が起票を頼んだ）。
- 規模の見立て: 10〜16 タスク。

## 要件の段で決めること

1. バルーンの側の定義の置き場（推し: バルーンの `descript.txt` に `keyframe.名前{…}` のブレスを書けるようにする。面ごとの設定と `balloon.*` ブレスからは名前で指す）。ゴーストのシェルの surfaces.txt の定義も字から引けるようにするか。
2. 同じ名前が両方に在るとき、どちらを使うか（推し: バルーンの物が先）。
3. 最初から使える `hop`・`swing` を、文法の定義（`-0.3em`・300ms／13 度から）と字の今の式（1 割 5 分・200ms／15 度から）のどちらに揃えるか（推し: 字の見え方は変えず、字から `hop`・`swing` を引いたときは今の式を使う。文法の側の値を字に合わせるかは、文法の議論の相手にも諮る）。
4. 字に当てられる `target` の範囲（推し: `translate`・`rotate`・`scaling`・`alpha` の仲間。`clipping`・`skew`・`image`・`offset-distance` は使えないと記録する）。
5. 量だけを変えたい作者のための短い書き方が、別に要るか。

## 申し送り（`emo-text-color-glyph-reuse` より・2026-12-25）

- 行の見た目を変える入力を足したら、行の鍵 `LineKey` にも入れる。入れないと、台詞の切れ目で残した行が古い見た目のまま出る。
- 縁の画素が描き先の絵の寸で変わる描き（字より先に塗る帯・細い線・大きい字など）を足したら、`LineDraw::needs_exact` に入れる。絵は控えから借りるので、寸の違う絵に描くと縁の画素が変わりうる。
- 参照: `.kiro/specs/completed/emo-text-color-glyph-reuse/design.md` の「Revalidation Triggers」。

## 申し送り（`keyframe-definition` より・2026-12-31）

- 設計が当てにしている口は、設計のとおりの名前で在る。`KeyframeTable::{read, get, expand}`・`KeyframeTable` の `Default`・`ShellTarget::keyframes()` である。
- `lex_with_lines` と、ブレスを写す `keyframe_brace`（`shell/keyframe_lines.rs`）は `areka-parsers` の中だけの公開（`pub(crate)`）である。`split_keyframes` を同じクレートに置けば、そのまま呼べる。
- `KeyframeIssue::message_in(file, surface)` の文は、今も頭が `shell: ` で始まる。作者の定義の `KeyframeOrigin` も `Shell` のままである。
- 記録に載せる名前は、頭の 64 文字で切って `…` を付ける。
- 出どころ: `completed/keyframe-definition/design.md`「issue」。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: 上流の `keyframe-definition` は着地した。設計の「上流は実装が無い」は古い。頼みの 2 つは採られなかったので、設計の「そのまま着地したとき、この spec がすること」のとおりに進める。
- `ShellBoxAssets` の欄を全部書いているテストは、今も設計の挙げた 3 か所だけ（ほかの組み立ては `..default()`）。
- 先に要るもの: `crate-tangle-tests-home` の着地。直す 3 つのテストと、新しい `switch_keyframe_tests.rs` の置き場（`runtime_tests/frame/`）が、同 spec で動く。着手のときに、移った先を探して合わせる。
- `choice-marker-styling` が `actor*.rs`・`state.rs`・`viewbox_draw_pose.rs`・`lib.rs` を変えるので、行の番号と `resolve_with_background` の呼び方を引き直す。純粋層の数の期待は 135 のまま。
- 順: `element-keyframe-motion` とは dola の `timeline_manager/keyframe.rs`・`facade_keyframe.rs` と `keyframe/{mod,stack}.rs` が重なる。先に着地した側の `stack` を、後の側が使う。
- 規模: 31 タスク。

## 申し送り（`element-keyframe-motion` より・2027-01-02）

- 値を重ねる関数は `areka-emo-compose/src/keyframe/stack.rs` に在る。横と縦の振り分けは呼び手が行う。当て具合 1 の `replace` も `under + (value - under)` で求めるので、2 進で割り切れない値のテストは許容差で比べる。
- dola の `timeline_manager/keyframe.rs` に、値が変わらない区間の終わりを答える `holds_until` が増え、`next_change` は、その間「次の時刻」を返す。`KeyframeTrack` はまだ無いので、2 つの口の答えを比べるテストは、この spec で足す。
