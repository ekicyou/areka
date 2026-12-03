# Brief: element-clipping-option

> 2026-10-05 起票（`/kiro-discovery`）。出どころは spec `areka-P0-animated-image-decode` のタスク 6.3（要件 9.3）。2026-10-04 のギャップ分析で、正典 C2「`--clipping` を使うと動く絵としての読み込みが無効になる」を引き受ける spec が実在しないことを確かめた（`animated-image-decode` の `research.md` 5 節の要件 9 の行）。**段は優先（動く画像・シェルの element の列で `animated-image-playback` の後）**。

## Problem

- **ゴースト作者**: element定義の末尾にオプション `--clipping,左,上,右,下` を書いても、areka は無視して画像の全体を描く。正典（https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html の element定義の項）は次のとおり定める。
  - 「[SSP 2.8.15～]左、上、右、下で指定された矩形部分のみを描画する。これを使用するとアニメーション読み込みは無効となる。」
  - 例: `element0,overlay,face.png,0,0,--clipping,10,10,50,50`
- 1 枚の大きな画像から部品を切り抜いて並べるシェルは、切り抜かれずに全体が重なって出る。
- `animated-image-decode` で APNG・動く WebP の全コマを読むようになった。`--clipping` 付きの element定義が動く絵を指すと、正典では動かない（1 枚目だけ）のに、areka では再生の側（`animated-image-playback`）が着地すると動いてしまう。

## Current State

- `crates/areka-parsers/src/shell/decode.rs` の `decode_elements` は `elementN,overlay,PATH,X,Y` の 5 つの欄だけを読み、6 番目以降（オプション）は黙って捨てる。型 `Element`（`crates/areka-parsers/src/shell/model.rs`）にオプションの欄は無い。
- アトラスの鍵 `AtlasKey`（`crates/areka-emo-atlas/src/table.rs`）は（組の番号, 相対パス）で、同じ画像を切り抜き違いで使い分ける区別を持たない。`manifest.rs` は相対パスで重複を除く。
- 動く絵は、`animated-image-decode` が鍵ごとに見出しを聞いて全コマを読み、`AtlasTable::animation(親)` で引ける。鍵が element定義のオプションを知らないので、`--clipping` 付きでも動く絵として読まれる。
- 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `element*` の項は「縮退」（担当 `areka-P0-shell-parse`）。注記は `overlay` 以外の行を読み飛ばすことだけを書いていて、オプション（`--clipping` ほか）を捨てていることは、台帳にも `doc/COMPAT_ARCHITECTURE.md` の沈黙ルール対応表にも書かれていない（記録なし）。Scope の「網羅台帳と対応表の更新」はこの空白を埋める。

## Desired Outcome

- `--clipping,左,上,右,下` を付けた element定義は、画像のその矩形だけを、element定義の X・Y の位置に描く。
- `--clipping` を付けた element定義が動く絵を指すときは、動く絵として読まず、1 枚目（`animated-image-decode` の縮めた 1 枚と同じ絵）を切り抜いて描く。
- 同じ画像を、切り抜き無し・切り抜き違いの複数の element定義で使っても、それぞれが正しく出る。
- 読めない値（欄の不足・数でない・左 ≥ 右など）の扱いを決め、黙って捨てずに記録する。

## Approach

- 読み手（`areka-parsers`）は element定義のオプションを**転記だけ**する（解釈は下流＝「parser は転記層」の決まり）。`--clipping` 以外のオプションも、名前と値の並びとして型に残す。
- アトラスの側で、切り抜きを鍵に含める（または切り抜きを描く側で行う）かを設計の段で決める。動く絵を読まない判定は、鍵を作る段（`manifest.rs`）か読み込みの段取り（`animated.rs` の `load`）に置く。
- 当たり判定・ビューボックスの広がりは、切り抜いた後の大きさで決まるかを要件の段で ukadoc から確かめる。

## Scope

- **In**: element定義の `--clipping,左,上,右,下` を読んで描くこと。`--clipping` 付きの element定義では動く絵として読まないこと（正典 C2）。オプションの並びを読み手で転記すること（`--clipping` 以外は値として残すだけ）。網羅台帳と対応表の更新。
- **Out**: `--alpha`・`--source`・`--scaling` の解釈（読み手が転記するところまで。描画への反映は別に起票する）。さくらスクリプト `\_b[...]` の `--clipping`（バルーンの画像の貼り付け＝別の入口）。`overlay` 以外の描画メソッド。動く絵の再生そのもの（`animated-image-playback`）。

## Boundary Candidates

- 読み手: element定義のオプションの転記（`areka-parsers` の shell の model と decode）。
- アトラス: 切り抜きの扱いと、動く絵として読まない判定（`areka-emo-atlas` の manifest・鍵・`animated.rs`）。
- 合成: 切り抜いた絵を X・Y に置く（`areka-emo-compose`）。

## Out of Boundary

- `--alpha`・`--source`・`--scaling` の描画。
- `\_b[...]` のオプション。
- 動く絵の再生・`import`・interval `always`。

## Upstream / Downstream

- **Upstream**: `animated-image-decode`（動く絵の読み込み・縮めた 1 枚）。`surface-element-nesting`（element定義でサーフェスを置く＝同じ `decode_elements` と `Element` を触る）。
- **Downstream**: `animated-image-playback`（`--clipping` 付きでは動かさない前提で再生を組める）。`--alpha`・`--scaling` を引き受ける将来の spec。

## Existing Spec Touchpoints

- **Extends**: なし（新しい境界）。
- **Adjacent**: `surface-element-nesting`（element定義のファイル名の欄に数字だけ＝サーフェスの番号。オプションと同じ行を読む）。`animated-image-playback`（再生の側の判定と重ならないように、動く絵として読まない判定はこちらで持つ）。`self-alpha-declaration`（`normalize.rs` を触る）。

## Constraints

- 直列の列「シェルの element」（`crates/areka-parsers/src/shell/{model,decode}.rs`・`crates/areka-emo-compose/`・`crates/areka-emo-atlas/src/manifest.rs`）に入る。読み手（`decode_elements`・`Element`）と `manifest.rs` は `surface-element-nesting` と、合成（`areka-emo-compose` の置き方）は `animated-image-playback` と触るファイルが重なるので、両方の着地の後に着手する。
- 正典の意味は ukadoc から輸入する（SSP の実測はしない）。
- 鍵の形を変えると `emo2` の照合（`emo2_golden`）が動く。オプションの無いシェルでは表が変わらないことを守る。

## 要件の段で決める議題

1. 切り抜きの矩形が画像の外にはみ出す・左 ≥ 右・欄が 4 つに足りないときの扱い（正典は書いていない）。
2. 同じ画像を切り抜き違いで使うときのアトラスの持ち方（鍵に矩形を足すか、1 枚を載せて描く側で切るか）。
3. 当たり判定（collision）とビューボックスの広がりは、切り抜き後の大きさで決まるか。

## 申し送り（wintf-visual-damage-redraw より・2026-11-14）

- **層の命令に欄が増えた**（`crates/wintf/src/ecs/graphics/visual/draw/command.rs`）: `ClipRect`・`ClipGeometry`・`OpacityLayer` が `entity`（層を積んだ節）と `version`（その節の `VisualVersion`・無ければ 0）を持つ。差分の描き直しの比べの同一性の鍵は、親の層の鎖を含む。`--clipping` を節の切り抜きで描くとき、描く列を自分で組むならこの欄を埋める。欄の変更は `.kiro/specs/completed/wintf-visual-damage-redraw/design.md` の Revalidation Triggers に載る。
- **切り抜きの変化は差分の描き直しが扱う**: 矩形と図形の切り抜きを足す・形を変える・外す回は、範囲だけの描き直しでも毎回全部描いた答えとバイトで一致することを WARP のテストで固めてある（`crates/wintf/src/ecs/graphics/composite_damage_tests.rs` の `rect_clip_added_reshaped_removed_matches_full_bytes`・`geometry_clip_added_reshaped_removed_matches_full_bytes`）。この spec の側で描き直しの範囲を手当てする必要は無い見込み。ただし範囲だけの描き直しは交わる件を丸ごと描く（同 design の Risks の R1）ので、大きな 1 枚の絵から切り抜く部品が多いシェルでは、絵の件の範囲（切り抜きの前か後か）しだいで描き直しの量が変わる。どちらの範囲になるかは確かめていない。

## 申し送り（draw-methods-canon より）

- 読み手の `Element.options` は、座標の後ろの欄を `,` でつないだ原文の文字列を持つ（`crates/areka-parsers/src/shell/decode.rs` の `decode_elements`）。オプションの意味はまだ読んでいない。
- 計画には矩形の範囲の口が在る。`PlanItem::Image.range`（`replace` の置き換える範囲）と `PlanItem::GroupBegin.range`（`replace` で入れ子にした面の外形）で、areka-emo-present の `draw_nodes.rs` が範囲を持つ項を矩形の切り抜きの節の中に置く。切り抜きのオプションはこの口に乗せられる。
- wintf の節で同じ節に積む順は「不透明度 → まとめ（`VisualGroup`）→ 切り抜き」。
- 未決: 切り抜きを計画の項の範囲で表すか、別の項にするかは、この spec の要件と設計で決める。
- 参照: `.kiro/specs/completed/draw-methods-canon/design.md` の「DrawPlan」「DrawNodes」「VisualGroup（まとめの節）」、`.kiro/specs/completed/draw-methods-canon/research.md` §15.2。

## 2026-12-03 棚卸㊼の再測定（main `75c968c7`）

- 前提の変化: `animated-image-import` と `compose-f16-precision` が着地し、ファイルの順の待ちは解けた。`animated-image-import` は `manifest.rs` に pattern定義の `import` の先の絵を鍵として足し、`AtlasTable`（`crates/areka-emo-atlas/src/table.rs`）に「コマが 2 枚以上の GIF を 1 枚目だけで焼いた絵」の印（`with_animated_gifs`・`is_animated_gif`）を足した＝「動く絵を 1 枚目だけで描く」の前例で、正典 C2 の判定の置き場の候補になる。`compose-f16-precision` は `gpu_atlas.rs` に合成の色空間の分を足した。読み手の `Element.options`（座標の後ろの欄の原文）・計画の `PlanItem::Image.range`・表示の `draw_nodes.rs` の切り抜きの節は今も在り、`clipping` の意味はまだどこも読んでいない。アトラスの鍵は（組, 相対パス, `PictureKind`〔`Normal`・`Asis`〕）のまま。
- 触るファイル: 焼く側 `crates/areka-emo-atlas/src/{manifest.rs 490, lib.rs 381, table.rs 412, emo2_golden.rs 133}`・合成 `crates/areka-emo-compose/src/{film.rs 178, plan.rs 883, plan_extent.rs 268, draw_plan.rs 208, atlas_bind.rs 234}`（`fold.rs` 602・`normalized.rs` 125 は形しだい）・表示 `crates/areka-emo-present/src/{draw_nodes.rs 414, gpu_atlas.rs 459}`・オプションを読む所（読み手に足すなら `crates/areka-parsers/src/shell/` の新しいファイル）・台帳 `assets.toml` の行・`doc/COMPAT_ARCHITECTURE.md` §8。`plan.rs` は 883 行で上限に近い＝足すものは兄弟のファイルへ。
- 規模: 9〜13 タスク（変わらず）。
- 先に要るもの: 無し（働きの上でもファイルの上でも待ちは解けた）。v0.2.0 の未完了とのファイルの重なりは `windows-rs-migration`（全部のクレートを入れ替える＝どの spec とも並べない）だけ。`seriko-trigger-lottery-gaps` の件 6 は emo-compose の `nesting.rs`・`plan_issues.rs` を触る＝こちらの形が `nesting.rs` に及ぶときだけ直列。依存の席と emo-text の席は使わない。
- 優先度の区分: C（正典の拾い残し・`animated-image-decode` のタスク 6.3 から）。
- 要件定義のモデル: Opus（鍵の作り分け〔`PictureKind`〕・1 枚目だけで焼く印・切り抜きの節に前例が在る）。
- 分割の案: 無し。
- 見つけた穴・古くなった記述: 同じ画像を「切り抜きあり」と「なし」で使うと片方は動き片方は止まる＝鍵を分ける形が要る（議題 2）。`import` の先の絵も同じ鍵に入るので、`--clipping` 付きの element定義と同じ画像を `import` が指すときの扱いも議題 2 で決める。Current State の「`AtlasKey` は（組の番号, 相対パス）」と Constraints の「読み手と `manifest.rs` は `surface-element-nesting` と共有」は古い。外形の計算は `plan.rs` でなく `plan_extent.rs`。
