# Brief: puppet-shell

> 区分 D（夢）。nijilive のパペットをシェルとして読み、`\s[N]` で表情を切り替えられるようにする。

## Problem

- **ゴーストの作者**: nijilive のパペット（`.inp`・`.inx`）をシェルに使いたい。今の areka には、シェルに「種類」という考えが無く、全部が `surfaces.txt` と画像を前提にしている。
- パペットには「サーフェス」が無い。表情はパラメータの値の組で決まる。さくらスクリプトの `\s[N]` をどう読むかを決める必要がある。

## Current State

- シェルの見つけ方: `crates/areka-ghost/src/catalog.rs`（`<ghost>/shell/*` の `descript.txt` があるフォルダ）。起動時の読みは `crates/areka-session/src/boot_resolve.rs`。
- シェルの読み込みは 1 本道: `crates/areka-emo-present/src/shell_target.rs` の `load_shell_target{,_with_limits,_quiet}` が `surfaces*.txt` と画像を読み、`ShellTarget` → `EmoWorld` を作る。呼び手は `crates/areka-runtime/src/assets.rs` の `build_shell_assets_with_limits`（起動と切り替え）・`areka-placement/src/measure.rs`・`areka/src/offline_dump`。
- `ScopeAssets` は `emo_world`・`atlas`・`initial_surface_id` を持つ。パペットはここと presenter で道を分けることになる。
- `composite-shell`（brief だけ）も同じ読み込みの道を触る。

## Desired Outcome

- シェルの `descript.txt` にパペットのファイルを書けば、そのシェルはパペットで描かれる。
- `surfaces.txt` の `surfaceN` に、パラメータの値の組を書ける。`\s[N]` でその組へ切り替わる。
- 例:

```
surface5
{
param,Mouth:: Shape,1.0,0.5
param,Eye:: Left:: Blink,0
}
```

- 知らないパラメータの行は読み飛ばして記録する。台詞は止めない。
- SSP はこのシェルを読めない。ゴーストは普通のシェルも一緒に配れる（areka は何もしない）。

## Approach

- `surfaces.txt` の今の書き方は変えず、`surfaceN` の中に `param` の行を足すだけにする。
- パラメータは名前で書く（nicxlive の UUID は `nicxlive-rs` のパラメータの表で引く）。2 軸のパラメータは値を 2 つ書く。書かないパラメータは既定値。
- 読み込みの道は `build_shell_assets_with_limits` と `load_shell_target_with` で分ける。presenter は、パペットのシェルの窓に `puppet-d3d11-draw` の描画の節を置く。
- 物理（SimplePhysics）を回すため、パペットのシェルは毎フレーム Tick する。Tick には実際の経過時間を渡す。
- サーフェスの切り替えで値を一気に変えるか、間をつなぐかは要件の段で決める（`\![transition]` と重なる）。
- キャラの窓の原点（下端の中央）・DPI の倍率・配置の測り（`areka-placement`）にパペットの大きさをどう渡すかも要件の段で決める。

## Scope

- **In**: `descript.txt` のパペットのキー・`surfaces.txt` の `param` の行・読み込みの道の分かれ目・presenter での描画の節の置き方・Tick の回し方・窓の大きさと原点・配置の測り。
- **Out**: 描画そのもの（`puppet-d3d11-draw`）・当たり判定（`puppet-hit-id`）・キーフレームでパラメータを動かすこと（`puppet-keyframe-param`）・視線のカーソル追従・口パク・nicxlive の内蔵アニメーション。

## Boundary Candidates

- 読み込みの道の分かれ目（種類の判定）
- `surfaceN` の `param` の行の読みとサーフェスの切り替え
- 毎フレームの Tick と描画の節の更新

## Out of Boundary

- `\s` の別名・合成シェルの借り（`composite-shell`）
- 着せ替え（`\![bind]`）とパペットの関係。要るなら後で起票する

## Upstream / Downstream

- **Upstream**: `nicxlive-rs`・`puppet-d3d11-draw`
- **Downstream**: `puppet-hit-id`・`puppet-keyframe-param`

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: `composite-shell`・`shell-multi-compose`（同じ読み込みの道を触る・同じウェーブに置かない）・`crate-tangle-*`

## Constraints

- 既定の動作を変えない。`descript.txt` にパペットのキーが無いシェルは今と 1 つも変わらない。
- 不正な記述は読み飛ばして記録し、台詞は止めない。
- パペットのキーの名前は、正典（ukadoc）のキーとぶつからない名前にする。

## 申し送り（`composite-shell` より・2026-12-28）

- 読み込みの入口は `areka-emo-present/src/shell_target.rs` の `load_shell_target_from(ShellSource, …)`。`ShellSource` に、相手を探す口（`ShellLocator`）が入る。
- 合成シェルは、相手がパペットのシェルのときを扱っていない。借りられないと記録するか、絵として借りるかを、要件で決める。
- 出どころ: `composite-shell/design.md`「変えるファイル」・「取り込み（`shell_weave*.rs`）」、作者向けの文書 `doc/composite-shell.md`。

## 申し送り（`nicxlive-rs` より・2027-01-01）

根拠は `.kiro/specs/completed/nicxlive-rs/tasks.md` の Implementation Notes（括弧の中は項の番号）。

- **読み込めないファイルが在る**: `uuid` の欄が無いノードかパラメータを持つファイル（6.7・9.2）と、自動の動きの sine を普通の形（`"axis":0,"range":[..]`）で持つファイル（7.3）は、上流の読み込みが失敗する。sine の方は上流の誤り（`core/automation/package.cpp` が `range` を `axis` の欄から読む）で、直していない。利用者へどう伝えるかを決める。
- **スレッド**: 全部のパペットを、同じ 1 本のスレッドで読んで進める。別のスレッドから作ると `OtherThread` で断られる。
- **2 体のときの時間**（7.6）: 描く前の Tick と取り出しだけで、2 体の 95% の値が 19.8 ミリ秒だった。60 fps の 1 フレーム（16.7 ミリ秒）を超える。
