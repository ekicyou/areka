# Brief: shell-descript-default-surface

## Problem
ukadoc は、既定の面の番号 `sakura.`・`kero.`・`char*.seriko.defaultsurface` をシェルの `descript.txt` のキーとして載せ、「ゴースト側のdescript.txtにも書ける。シェル側に書かれていればシェル側が優先され、書かれていなければゴースト側の値が使われる。」と書いている（2026-12-23 に確かめた）。areka はゴーストの `descript.txt` からだけ読む。シェルごとに既定の面を書いた作者の指定が効かない。

## Current State
- 完了 `descript-window-keys` の要件 1.6 が「ゴーストの descript からだけ読み、シェルの descript の同じ名前のキーを使わない」と決めた。その要件の段で読んだ ukadoc では、この 3 つはゴーストの descript のキーだった。
- 読み取りと既定の面の並び（descript の面 → 組み込みの面）は `crates/areka-placement/src/descript_window_keys.rs` の `DefaultSurfaces` が持つ。窓の大きさの測り・読み直しとシェルの切り替えの戻り先・3 人目以降の名指しで使う。
- `seriko-missing-surface-default` は、台本の `\s` が無い面を指したときも同じ並びを使う。シェルの `descript.txt` を読むことは、同 spec の裁定 5 でここへ切り出した。
- 網羅台帳の 3 行は `descript_ghost:` の鍵のまま（`doc/ukadoc-coverage/ledger/assets.toml`）。

## Desired Outcome
- シェルの `descript.txt` に書かれた既定の面が、ゴーストの値より先に使われる。書かれていなければ今と同じ。
- シェルを切り替えると、既定の面も新しいシェルの値に替わる。
- `descript-window-keys` の要件 1.6 を改めたことと根拠が、互換の対応表 §8 と網羅台帳に載る。

## Approach
`DefaultSurfaces` を作る所で、シェルの値・ゴーストの値・組み込みの値の順に重ねる。使う側は並びを受け取るだけなので変えない。シェルの切り替えで並びも作り直す。

## Scope
- **In**: 3 つのキーをシェルの `descript.txt` から読むこと、優先の順、シェルの切り替えでの作り直し、決定論のテスト、§8 と網羅台帳の行。
- **Out**: バルーンの既定の面（`*.balloon.defaultsurface`・`balloon-canon-residue`）。プロパティ `seriko.defaultsurface` の読み書き（`currentghost-property-others`）。無い面の `\s` の扱いそのもの（`seriko-missing-surface-default`）。

## Boundary Candidates
- `descript.txt` を読む所と、値を重ねる所
- シェルの切り替えで並びを渡し直す所

## Upstream / Downstream
- **Upstream**: `descript-window-keys`（完了）、`seriko-missing-surface-default`（並びを seriko へ渡す道を作る）
- **Downstream**: なし

## Constraints
- 区分 C（ukadoc の拾い残し）。版の割り当てとロードマップへの登記は次の棚卸で決める。
- 起動の窓の大きさの測りが変わるので、シェルに書いたゴーストでは起動の位置が今と変わりうる。
- SSP の測りは要件の段で要るかを決める。測るなら開発者に許しを取る。
