# Brief: puppet-hit-id

> 区分 D（夢）。パペットのシェルで、クリックとマウスの重なりをパーツごとの当たり判定にし、collision の名前つきで SHIORI のイベントへ渡す。

## Problem

- **ゴーストの作者**: パペットのシェルでも、頭を撫でる・体をつつくといった反応を書きたい。今の当たり判定は `surfaces.txt` の `collision`／`collisionex` の形で決まり、変形するメッシュに追いつかない。
- nicxlive に当たり判定の API は無い。描画のパケットにパーツの名前も載っていない。

## Current State

- クリックの道: `crates/areka-input/src/click.rs` → `areka-runtime/src/hit_region.rs` の `resolve_hit_region` → `EmoPresenter::hit_region_client`（`areka-emo-present/src/presenter/hit.rs`）→ `HitRegion{scope, region, surface_point}`。イベントは `areka-kanade/src/schedule/mouse_events.rs`・`events.rs` が作り、Reference4 が collision の名前。
- 当たりの ID の絵は GPU にある（完了 spec `hit-id-pass`）: `wintf/src/ecs/graphics/id_target.rs` の `IdTarget`（24 ビットの ID・0 は無し・混ぜない・最近傍）。`areka-emo-present/src/hit_shapes.rs` が形を ID の形にし、`presenter/hit_picture.rs` の `paint_hit` が窓ごとに描く。
- α の決まり: 当たるのは α ≥ 128/255 の画素だけ（`wintf/src/ecs/layout/hit_test/mod.rs` の `surface_alpha_hits`・GPU の読み戻し）。クリック透過も同じ答えに従う。
- 当たり判定の重なりは画家のアルゴリズム（後に描いた物が手前）。

## Desired Outcome

- パペットの頭・体・尻尾などのパーツごとに当たりが返り、透明な所では当たらない。頭を振るなどの変形に追いつく。
- 当たったパーツから collision の名前を引き、今の `OnMouseClick` などのイベントに乗せる。
- 既存のモデル（Midori など）を直さずに使える。

## Approach

- **GPU の ID の絵に描く**: パペットの各パーツを、描画と同じ頂点（`vertex + deform`）とテクスチャの α で `IdTarget` へ描く。パーツごとに ID を振る。描画と同じ三角形を見るので、絵と当たりがずれない。
- **採らない案**: CPU でメッシュの三角形を評価する案（当たり判定は GPU に置く裁定に沿わない）・nicxlive の中の `findSurroundingTriangle` を呼ぶ案。
- **パーツと collision の名前の対応は `surfaces.txt` に書く**（例: `collision,頭,part=Head`）。モデルのノード名に約束（`collision:頭`）を置く案は採らない（既存のモデルが使えない）。書き方の細部は要件の段で決める。
- 描画のパケットにパーツの識別が無いので、`nicxlive-rs` の shim で出してもらう（パーツの番号か名前）。
- α の決まり（α ≥ 0.5）はそのまま使う。マスクで切られた所・DynamicComposite の中のパーツの当たりの扱いは要件の段で決める。

## Scope

- **In**: パーツごとの ID の描画・パーツと collision の名前の対応の書き方・イベントへのつなぎ・変形への追従・マウスの重なりのカーソル。
- **Out**: 描画（`puppet-d3d11-draw`）・シェルの読み込み（`puppet-shell`）・パラメータを当たりに合わせて動かす反応（撫でると目を閉じるなど・SHIORI とキーフレームの仕事）。

## Boundary Candidates

- ID の描画（パペット用の `IdShape` の種類）
- パーツと collision の名前の対応の表

## Out of Boundary

- 当たりの後の反応の書き方（SHIORI の仕事）

## Upstream / Downstream

- **Upstream**: `puppet-shell`・`puppet-d3d11-draw`・`nicxlive-rs`（パーツの識別）・完了 spec `hit-id-pass`
- **Downstream**: なし

## Existing Spec Touchpoints

- **Extends**: なし（`hit-id-pass` の仕組みにパペットの形を足す）
- **Adjacent**: `shell-hover-animation`・`shell-tooltip`（どちらも collision の名前を使う）

## Constraints

- 当たり判定の ID の絵は GPU に持つ。CPU の案は推奨に出さない。
- 当たりは α ≥ 0.5 の画素だけ。
- イベントの形（Reference の並び）は今のまま。
