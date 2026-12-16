# Brief: puppet-blend-full

> 区分 D（夢）。nijilive のブレンドの残り 15 種と、多段のブレンド、emission と bump を描く。

## Problem

- `puppet-d3d11-draw` は固定機能で写せる 4 種（Normal・Multiply・LinearDodge・ClipToLower）だけを描く。Midori はこの 4 種しか使わないが、ほかのモデルは残りを使いうる。
- 残りは固定機能のブレンドでは出せない。nicxlive にブレンド用の描き先（blend の RT）があるのはこのため。

## Current State

- ブレンドは 19 種（nicxlive `core/nodes/common.hpp` の `BlendMode`）: Normal・Multiply・Screen・Overlay・Darken・Lighten・ColorDodge・LinearDodge・AddGlow・ColorBurn・HardLight・SoftLight・Difference・Exclusion・Subtract・Inverse・DestinationIn・ClipToLower・SliceFromLower。数の割り当ては `common.hpp` の現物で決める。
- パケットには `useMultistageBlend`・`hasEmissionOrBumpmap`・`emissionStrength` と、テクスチャ 3 枚（albedo・emissive・bump）がある。
- 公開のモデルで、残りのブレンド・多段のブレンド・emission と bump・Mask の種類のマスク（`NjgMaskDrawPacket`）・dodge のマスク・`usesStencil=false` の区間を使う物は見つかっていない。

## Desired Outcome

- 19 種のブレンドが、D 版の nijilive と参照のホストと同じ意味で描ける。
- 多段のブレンド、emission と bump の合成、Mask の種類のマスク、dodge のマスク、ステンシルを使わないマスクの区間が描ける。
- 自作の小さいテスト用のパペット（色違いの四角を種類の数だけ重ねる等）で、種類ごとに描けたことを確かめている。

## Approach

- 固定機能で出せる物は固定機能で、出せない物はブレンド用の描き先を読んでシェーダーで合成する 2 段で描く。
- 意味の正は D 版の nijilive（`doc/compat-*.md` で対応を引く）。参照のホスト（Unity・WebGL）が割れたら D 版に合わせる。
- テスト用のパペットは nijigenerate で作り、ライセンスを決めてリポジトリに置く（大きさは小さく保つ）。

## Scope

- **In**: 残りのブレンド 15 種・多段のブレンド・emission と bump・Mask の種類のマスク・dodge のマスク・`usesStencil=false` の区間・テスト用のパペット。
- **Out**: 4 種のブレンドと基本のマスク（`puppet-d3d11-draw`）。

## Boundary Candidates

- シェーダーでの合成（ブレンドの種類ごとの式）
- 多段のブレンドと emission・bump の合成

## Out of Boundary

- 描き先の作り方と D2D への合成（`puppet-d3d11-draw`）

## Upstream / Downstream

- **Upstream**: `puppet-d3d11-draw`
- **Downstream**: なし

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: `puppet-shell`（並べて走れる・触るファイルが別）

## Constraints

- 描画は GPU。
- 種類ごとの試しは、画素の値を比べる決定論のテストにする。
