# Brief: balloon-window-keyframe

> 文法の正本は [doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md)。この spec は 5 章の相手 `balloon` を作る。

## Problem

驚いた台詞でバルーンが震える、ふわっと現れる、といった見せ方を、台本から付けたい。今の areka でバルーンを動かせるのは、利用者のドラッグと、正典の位置ずらし（瞬時）だけ。

## Current State

- バルーンの窓の位置は「キャラクターの窓の位置＋恒久のずれ＋途中のずれ」で決まる（`crates/areka-placement/src/follow/drag_follow.rs:363-406`）。恒久のずれ `BalloonFollow.offset` は、ドラッグ・保存・DPI の引き直しが使う。
- 途中のずれを毎フレーム足す口は在る: SERIKO の `move` 用の `MoveShiftBalloon` → `PresentTarget.move_shift` → `apply_balloon_shift`（`crates/areka-placement/src/follow/move_shift.rs:264-310`・`crates/areka-runtime/src/frame/move_shift.rs:48-99`）。値は整数で 1 つの相手に 1 つ＝上書きなので、SERIKO の `move` とキーフレームを足し合わせる場所が無い。ドラッグ中は見送る。
- 透過度: 窓の `Visual.opacity` は画面へ写る作りだが（`crates/wintf/src/ecs/graphics/systems/visual_sync.rs:418`）、書く側が areka に無い。クリックの判定は、窓の透過度を掛ける前の値を読む（`crates/wintf/src/ecs/layout/hit_test/mod.rs:377-415`）。実機では確かめていない。
- 倍率: 窓に変形を付けても画面へ写らない（`visual_sync.rs:384-403` が窓を飛ばす）。窓の直下には、枠の絵・文字・矢印やマーカーの面が別々に付いていて、全体に 1 度で掛けられる中間の節が無い（`crates/areka-emo-present/src/mount.rs:184-203`・`crates/areka-emo-text/src/marker_surface.rs:98-109`）。

## Desired Outcome

`\![keyframe,start,balloon,ふるえる]` で、今のスコープのバルーンが、枠も文字も矢印も一緒に動く。動き終われば元の場所・元の大きさ・元の濃さに戻り、位置の記憶には何も残らない。

## Approach

位置は、途中のずれの口を「出どころごとの値の和」に広げて使う。倍率と透過度は、窓の直下に全体をまとめる節を 1 つ置いて掛ける。窓の大きさは変えず、はみ出した分は `surface-overflow-draw` の余白の口を使う。

## Scope

- **In**: 相手 `balloon`・`translate`・`scaling`・`alpha` の仲間・それ以外の値を無視して記録・SERIKO の `move` との足し合わせ・ドラッグとの関係・透過度 0 でクリックを受けないこと・選択肢とアンカーの当たりが見た目に従うこと・文字の途中の表示と一緒に動くこと・バルーンの切り替えと閉じるとき・シェル内のバルーンの扱い・決定論のテスト・実機の確かめ。
- **Out**: 回転・せん断・切り抜き（窓には当てない決まり）・字ごとの動き（`text-reveal-dance`）・正典の `\![set,balloonoffset]` を時間つきにすること。

## Boundary Candidates

- 途中のずれの足し合わせ（`areka-placement`）。
- バルーン全体をまとめる節（`areka-emo-present`）。

## Out of Boundary

- バルーンの位置の決まり・保存・見える範囲の守り。

## Upstream / Downstream

- **Upstream**: `keyframe-script-control`・`surface-overflow-draw`。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `balloon-directional-offset-keys`・`balloon-markers`・`shell-companion-balloon`・`shell-balloon-scale-setting`・`text-reveal-dance`。

## Constraints

- 位置の記憶・画面の端への寄せに、途中の値を混ぜない。
- 文字の再生を止めない・遅らせない。
- 規模の見立て: 10〜14 タスク。

## 要件の段で決めること

1. 画面の端で、動きがはみ出すとき（推し: 途中のずれには端の寄せを当てない。跳ね返って見えるため）。
2. シェル内のバルーン（窓を持たない）を `balloon` で指したとき（推し: その箱を動かす。できなければ記録して無視）。
3. ドラッグの最中に動いていたとき（推し: 今の `move` と同じく見送る）。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- 前提の変化: 窓の不透明度を書く口ができた（`crates/areka-emo-present/src/presenter/hub.rs` の `EmoPresenter::set_target_opacity`。窓の `Visual.opacity` へ書き、0 に近いときは当たりも切る）。今はキャラクターの窓だけが使い、正典の `\![set,alpha]` はバルーンに掛けない決まり（`completed/window-timed-directives/requirements.md` の 118 行目）。キーフレームの `alpha` はこの口に乗せられる見込み。枠・文字・矢印が一緒に薄くなるかは、設計で節の親子を読んで確かめる。
- 倍率: 横・縦・符号を持つ倍率 `TagScale` もできた（`crates/areka-emo-present/src/tag_scale.rs`）。ただし、窓の大きさと配置も一緒に変わる。窓の大きさを変えないこの spec の決めとは合わないので、「窓の直下に全体をまとめる節を置く」案は残る。
- 触るファイル: `crates/areka-placement/src/follow/move_shift.rs`・`crates/areka-runtime/src/frame/move_shift.rs`・`crates/areka-emo-present/src/{mount.rs 373, presenter/hub.rs}`・`crates/areka-emo-text/src/{marker_surface.rs, surface_window_child.rs 195}`。
- 先に要るもの: `keyframe-script-control`・`surface-overflow-draw`・`element-keyframe-motion` の設計（相手の探し方と台帳・余白の口・重ねる計算）。
- 規模: 10〜14 タスク。優先度の区分: A。要件定義のモデル: Opus。
- 古くなった記述: Current State の「書く側が areka に無い」と行の番号。
