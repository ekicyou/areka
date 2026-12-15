# Brief: puppet-sample-shell

> 区分 D（夢）。公開されているモデル Midori をそのまま取り込み、パペットのシェルの見本を作る。パペットのシェルの一揃い（`puppet-*`）の働きを、本物のモデルで通して見せる。

## Problem

- **ゴーストの作者**: パペットのシェルの書き方（`descript.txt` のキー・`surfaceN` の `param` の行・当たり判定の対応・キーフレーム）を、動く実物で知りたい。
- **areka の開発者**: `puppet-*` の各 spec はそれぞれの範囲で確かめるが、読み込み・描画・表情の切り替え・当たり・時間での動きを 1 つのシェルで通して見る物が無い。実機の走りで使う物も無い。

## Current State

- Midori は Inochi2D の公式の見本（https://github.com/Inochi2D/example-models ・Git LFS）。**CC BY 4.0**（Design & Rigging: seagetch・クレジット必須・改変して配ってよい）。
- 形式は INP のバイナリ（v0.7.2 系・20,585,829 バイト）。パラメータ 35・バインディング 416・Part 81・MeshGroup 8・Composite 3・SimplePhysics 20・テクスチャ 81 枚。パラメータのグループがある。目の物理（`Eye Size:: Physics`・`Eye Light:: Physics`）まで入っている。
- パラメータの名前の例: `Head:: Yaw-Pitch`（2 軸）・`Head:: Roll`・`Body:: Yaw-Pitch`・`Body:: Roll`・`Eye:: Left/Right:: Blink`・`Eye:: Left/Right:: Move`・`Mouth:: Shape`（2 軸: 開き × 形）・`Mouth:: Width`。
- 開発者の側で、既定・両目を閉じる・表情と姿勢を変える、の 3 状態を描けることを確かめている（`puppet-d3d11-draw` の brief）。
- 見本のゴーストやバルーンは `vendors/sample_ghost/` に .nar のまま置いている前例がある。

## Desired Outcome

- Midori を無改変のまま入れた見本のシェルがリポジトリにある。areka で選ぶと Midori が描かれる。
- `\s[N]` で表情が変わる（通常・目を閉じる・笑う・驚くなど。サーフェスの番号は正典の慣わしに合わせる）。
- 頭・体・尻尾などを触ると、collision の名前つきでイベントが出る。
- 瞬きと呼吸がキーフレームで動く。
- クレジット（Midori・Design & Rigging: seagetch・CC BY 4.0・元の場所）が、シェルの readme と配る物の著作権の表示に載っている。

## Approach

- モデルのファイルは無改変のまま入れる。areka の側で書くのは `descript.txt`・`surfaces.txt`（`param` の行・パーツと collision の名前の対応・キーフレーム）・readme だけ。
- 書く物は `puppet-shell`・`puppet-hit-id`・`puppet-keyframe-param` で決まった書き方に従う。見本を作る中で書き方の穴が見つかったら、その spec へ戻す。
- 実機の走り（MCP の `dump_surface` など）で、表情の切り替えと当たりを確かめる。

## Scope

- **In**: Midori の取り込み・`descript.txt`・`surfaces.txt`・readme とクレジット・実機での確かめ。
- **Out**: モデルの改変・新しいモデルの作成・SHIORI の台詞・パペットのシェルの仕組みそのもの（`puppet-*`）。

## Boundary Candidates

- モデルの置き場とクレジット
- 表情（サーフェス）・当たり・キーフレームの定義

## Out of Boundary

- `puppet-*` の各働きの実装

## Upstream / Downstream

- **Upstream**: `puppet-shell`・`puppet-hit-id`・`puppet-keyframe-param`（`puppet-blend-full` は要らない・Midori は 4 種のブレンドしか使わない）
- **Downstream**: なし

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: `freeshell-install`（フリーシェルの形で置くなら）・`nicxlive-rs`（テストで同じ Midori を使う・置き場を共有する）

## Constraints

- 要件の段で決めること:
  - **どこに置くか**: フリーシェル（最上位の `shell/`・どのゴーストも着られる）か、見本のゴーストの中のシェルか。
  - **配る物に入れるか**: リリースの zip に入れると約 20 MB 増える。入れないなら、リポジトリと実機の走りだけで使う。
  - **リポジトリへの置き方**: 約 20 MB のバイナリを git にそのまま置くか、Git LFS か、取り寄せる段にするか。`nicxlive-rs` のテストの置き方と揃える。
- クレジットの表示は CC BY 4.0 の条件（作者・ライセンス・元の場所・改変の有無）を満たす。
