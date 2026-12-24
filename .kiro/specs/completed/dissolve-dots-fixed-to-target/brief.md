# Brief: dissolve-dots-fixed-to-target

> 2026-12-23 起票。`element-transform-draw` の実装（タスク 6.3 の画素の比べ）で見つけた。`/kiro-discovery` の Path C。

- 優先度の区分: B（見え方のずれ。登録済みの決めと実装が合わない）。要件定義のモデル: Opus。

## Problem

`blend-dither`（正規の名 `d2d-dissolve`）で半透明の絵を重ねると、絵が点の集まりで描かれる。areka の決めでは、点の並びは描き先の画素の座標で決まる。ところが、大きさも向きも変えずに置く絵では、絵を動かすと点の並びも一緒に動く。`--scaling` で拡大縮小・反転した絵では決めのとおり動かないので、シェルの作者が同じ語を書いても、絵の置き方で点の付き方が変わる。

## Current State

- 決めは `doc/COMPAT_ARCHITECTURE.md` の `blend-dither` の行（「散らし方の座標は描き先の画素の座標で取る」）。今のずれも、同じ行と §8「element定義の `--scaling`・`--alpha`」に書いてある。
- `completed/draw-methods-blend/design.md` の危険 4 は「擬似乱数の座標は描き先の画素の座標と仮定する」と書き、`crates/wintf/src/ecs/graphics/composite_read_damage_tests.rs` のバイト一致で確かめるとした。この試験は同じ置き場所での描き直しを比べるので、絵を動かしたときのずれは映らない。
- 描くのは `crates/wintf/src/ecs/graphics/visual/draw/emit.rs` の `DrawMethod::Blend`（`BlendImage`）。世界の変形を効かせた DC に描く。点が絵と一緒に動く仕組み（平行移動だけのときに D2D が座標をどう取るか）は、まだ調べていない。
- `element-transform-draw` は要件 14.1（`--scaling`・`--alpha` を使わないシェルの画素を変えない）のため、直さずに要件 5.2 の例外とした（開発者の裁き・2026-12-23）。

## Desired Outcome

半透明の絵を `blend-dither` で重ねたとき、点の並びは、絵の位置・大きさ・向きに依らず描き先の画素の座標だけで決まる。同じ大きさの画像ファイルを置いた絵と、`--scaling` でその大きさにした絵で、点の並びが同じになる。

## Approach

推し（未決）: wintf の `DISSOLVE` の描き方を、置き方に依らず 1 つの道にそろえる。`--scaling` の絵が通る描き方（点が描き先に固定される）を、`DISSOLVE` のときだけ等倍の絵にも使う。まず 10 分で終わる WARP の画素の試しで、どの描き方なら点が固定されるかを確かめてから決める。

## Scope

- **In**: `DISSOLVE` の等倍の描き方・絵を動かしても点の並びが動かないことの画素の試験・`--scaling` した絵と画像ファイルを置いた絵の点の並びの比べ（`crates/areka-emo-present/src/element_fit_warp_tests.rs` の `d2d-dissolve` を外している所を戻す）・`doc/COMPAT_ARCHITECTURE.md` の 2 か所の文・`element-transform-draw` の要件 5.2 の例外 (a) が要らなくなったことの記録。
- **Out**: ほかの重ね方・ブレンドの画素・縮小した絵の画素がアトラスの位置で変わること（同じ要件の例外 (b)）。

## Boundary Candidates

- wintf の描き方（`emit.rs`）。
- 文書と比べの試験。

## Out of Boundary

- 点の式そのもの（D2D の `DISSOLVE` のまま）。SSP の点の並びに合わせること。

## Upstream / Downstream

- **Upstream**: `element-transform-draw`・`draw-methods-blend`（どちらも完了）。
- **Downstream**: `element-keyframe-motion`（動く絵で点が揺れるかどうかが、これで決まる）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `wintf-gpu-test-load-flakes`（同じ `visual/draw/` の試験）・`shell-multi-compose`。

## Constraints

- `DISSOLVE` を使わない絵の画素・節の数・描き直しの範囲は変えない。
- 範囲だけの描き直しと全部の描き直しがバイト一致すること、`DISSOLVE` の件を全面の写しの候補から外す扱いを保つ。
- 規模の見立て: 3〜6 タスク。
