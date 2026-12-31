# Brief: pattern-scaling-alpha

> 2026-12-31 `/kiro-discovery` で起票。ゴースト「梵鐘2.0/MMOBPG」（https://github.com/ponapalt/bonsyou ）の辞書とシェルを areka と突き合わせ、担当の無いものから起票した 3 本の 3 本目。開発者が 3 本の起票を承認した。

## Problem

- **利用者**: 「梵鐘2.0」で撞いたとき、鐘が震えない。「ごーん゛」などの演出は、薄れて消えずに濃いまま上へ動き、最後に突然消える。
- **シェルの作者**: アニメーションのコマに `--alpha` を書いても効かず、記録も出ない。描画メソッド `scaling` のコマは描かれない。

「梵鐘2.0」の `shell/master/surfaces.txt` での使われ方:

- 鐘の震え: `animation200.pattern0,scaling,0,0,100,100` から `pattern422` まで、423 コマ。横の倍率を 95〜105 の間で、ほとんどは 20〜160 ミリ秒の間隔で変え、最後に 100 へ戻す。縦は 100 のまま。
- 薄れる演出: `animation2001.pattern3,overlay,2001,2000,0,24,--alpha,210` のように、55 コマで `--alpha` を使う。

## Current State

起票のときの実測（main `fcbdb80a9`）:

- **コマの `--alpha`**: 読み手 `crates/areka-parsers/src/shell/decode.rs` は、コマの行から描画メソッド・サーフェス番号・待ち・X・Y だけを取り、残りの欄を記録なしで捨てる。型 `Pattern`（`model.rs`）にオプションの欄は無い。`Pattern { … }` を直に書いているファイルは 23。
- **element定義の `--alpha`** は描ける（完了 `element-transform-draw`）。計画の命令 `crates/areka-emo-compose/src/plan.rs` は不透明度 `opacity` を持つが、コマの分は 1.0 に固定している。
- **描画メソッド `scaling`**: 合成の語の表に無く、読み込みのときに「areka が描けない描画メソッドの pattern を描かない」と 1 行の警告を出して捨てる。網羅台帳は `absent`・担当なし・優先度 A15。`element-transform-draw` は範囲の外にした。
- `Pattern` の X・Y は整数（`i64`）で、小数を持てない。

正典（ukadoc を 2026-12-31 に引いた・要旨）:

- `animation*.pattern*` のオプション（https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html ）: `--alpha,値(0-255)`。0 で完全透明、255 で完全不透明（SSP 2.8.37 以降）。複数のオプションを続けて書ける。
- 描画メソッド `scaling`（同・SSP 2.7.28）: キャラクターの窓を、指定した倍率で拡大・縮小して見せる。X・Y の欄が倍率（百分率）で、この描画メソッドだけ小数を書ける。
- 倍率は「利用者の倍率 × `\![scaling]` の指定 × 実行中の scaling のアニメーション 1 × 同 2 …」で求める。
- 注意書き: 費用が大きいので濫用しないこと。アニメーションの最後で 100% に戻すこと。`move` を切る機能を有効にしていると `scaling` も動かない。

## Desired Outcome

- 「梵鐘2.0」で撞くと鐘が横に震え、最後に元の大きさへ戻る。演出の絵は薄れて消える。
- `--alpha` は、重ねる・置き換えるなど、コマが使える描画メソッドで効く。
- 2 つ以上の `scaling` が同時に動くと、倍率を掛け合わせる。
- 震えている間も、クリックの当たり判定は見えている絵と合う。

## Approach

提案（未決）:

- `--alpha` は、読み手が `Pattern` へ運び、合成の計画がコマの `opacity` に渡す。描く所は element定義と同じ道を使う。値の読み方も `element_options.rs` のものを使い、2 つ目を作らない。
- `scaling` は、キャラクターの描画の木の根に行列を掛けて見せる。コマごとに絵を焼き直さず、倍率ごとの絵も作り置かない。
- 今の倍率の掛け合わせは純粋な関数にし、偽の時刻でテストする。

採らなかった案: `scaling` のコマごとに、利用者の倍率（設定の拡大率）の道を通す。その道は `OnShellScaling` を送り、窓の寸も決め直すので、短いときは 20 ミリ秒ごとに変わる震えには重い。

## Scope

- **In**: コマの `--alpha`・描画メソッド `scaling`（小数・複数の掛け合わせ・コマの終わりとサーフェスの切り替えでの片付け）・当たり判定との一致・描けない描画メソッドの警告から `scaling` を外すこと・網羅台帳の行・決定論のテスト・「梵鐘2.0」のシェルでの実機の確かめ。
- **Out**: 台本の `\![set,scaling]`・element定義のオプションの変更・キーフレームの文法・`--source`。

## Boundary Candidates

- シェルの読み手（コマのオプションと小数の倍率）。
- 合成の計画（コマの不透明度）。
- 窓の倍率を掛ける所と、当たり判定。

## Out of Boundary

- 利用者の倍率と `OnShellScaling`・`OnBalloonScaling` を送る決まりは変えない。

## Upstream / Downstream

- **Upstream**: なし。台本の `\i[200]` から震えを起こすには `seriko-script-triggers` が要る。それまでは、自動で動くアニメーションに書き換えた自作のシェルで確かめる。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**:
  - `element-keyframe-motion`: 絵・アニメーションのまとまり・サーフェス全体を行列で動かす。`scaling` の行列を掛ける所が重なるので、同 spec の着地の後に取り、その口を使う。
  - `anim-script-control`・`seriko-script-triggers`: 同じアニメーションの再生を触る。同じウェーブに置かない。
  - シェルの element の列の読み手（`shell/{model,decode}.rs`）を触る spec とは、順に着地させる。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない。
- 規模の見立て: M（12〜18 タスク）。要件定義は Opus。
- 今の行数: `decode.rs` 961・`model.rs` 877・`plan.rs` 720。`decode.rs` は 1,000 行の上限に近いので、オプションの読み取りは別のファイルに置く。
- 描画は GPU（D2D・Windows.UI.Composition）で行い、CPU で絵を作らない。

## 要件の段で決めること（議題の候補）

1. `scaling` の中心。窓の左上か、足元の中央か。SSP で測って決める。
2. 100% を超えて窓からはみ出す分を見せるか。推奨は、完了 `surface-overflow-draw` の余白の中で見せる。
3. 震えている間、バルーンの位置と `currentghost.scope(ID).rect` の答えを動かすか。推奨は動かさない。SSP で測って確かめる（「梵鐘2.0」は撞くたびにこの矩形を読み、撞木の置き場を決める）。
4. 最後に 100% へ戻さないアニメーションの扱い。推奨は、正典の注意書きのとおり、そのままの倍率を残す。
5. 読めない `--alpha` の値と、知らないオプションの記録。推奨は、element定義と同じ扱いにする。
