# Brief: surface-redefinition-ssp-gap

> 2027-01-01 起票。出どころは完了 `shell-surfaces-split-files` の完了時の棚卸。起票した理由は、2 件とも今の動きが開発者の決めか前の測りの読みに基づき、変えるには開発者の決めが要るため。

## Problem

- **シェルの作者**: 同じ面の定義を 2 度書いたシェルや、element を番号の順に書かなかったシェルで、areka と SSP の絵が違う。どちらも 1 つの `surfaces.txt` の中で起きる。分けたファイル（`surfaces2.txt` など）では、後のファイルが足す定義で起きやすい。

## Current State

どちらも SSP 2.9.53.3000 の測りで見つけた（`completed/shell-surfaces-split-files/research.md` 15.4 節）。

- **件 1（アニメーションの書き直し）**: 後の `surface`ブレスが、すでに在る animation番号に `interval` の行から書き直すと、SSP は後の定義に丸ごと置き換える。areka は先の定義を使い、後の行を捨てる（`crates/areka-emo-compose/src/fold.rs` の `add_lines`）。
  - 後が `surface.append`ブレスのとき、または後のブレスに `interval` の行が無いときは、SSP も先の定義のままで、areka と同じ。
  - 今の決めは `audit-emo-compose` の設計の議題 7 案 A（2026-11-06・SSP 2.9.29 の測り）である。その測りは、`interval` の書き直しを追記でしか試していない。測った値どうしは食い違わない。
- **件 2（element の重なりの順）**: SSP は element を書いた順（読んだ順）に重ねる。areka は番号の昇順に並べ替える（`fold.rs` と `base_image.rs` の `sort_by_key(|e| e.layer)`）。
  - 例: 1 つのブレスに `element1`・`element3`・`element0` の順で書くと、SSP では `element0` が一番上に出る。
  - ukadoc の「element*」は「element1以降は、その上に順次合成されていく」「0から始まる通し番号」と書き、番号の順に書かなかったときには触れない。

## Desired Outcome

- 件 1 と件 2 のそれぞれで、SSP に合わせるか今のままにするかを決め、決めた動きをテストで固定する。
- `doc/compat-architecture.md` の、同じ面の番号が 2 つ以上のブレスに出たときの行が、決めた動きと合う。

## Approach（提案・未決）

- **件 1**: ⑴ SSP に合わせる（推奨） ⑵ 今のまま。⑴ では、後のブレスが `interval` の行を書いたかを畳み込みまで運ぶ欄が要る。
- **件 2**: ⑴ SSP に合わせて書いた順に重ねる（推奨） ⑵ 今のまま。⑴ では、番号の昇順を前提にする所を洗い出す。画像だけの面の土台（`base_image.rs`）、シェル内バルーンの置き場所（`boxes.rs`）、element を番号で指す台本とキーフレームを見る。

## Scope

- **In**: 上の 2 件・1 つのファイルの中と分けたファイルの両方・対応表の行・決定論のテスト。
- **Out**: 読む順（`shell-surfaces-split-files` で決めた）・当たり判定の重なり（`collisionex-regions` で SSP に揃えた）・バルーンの element の順（`balloon-element-order`）。

## Boundary Candidates

- アニメーションの足し方（件 1・`fold.rs` と転記層の `shell::Animation`）。
- element の並べ方（件 2・`fold.rs`・`base_image.rs`・`boxes.rs`）。

## Out of Boundary

- 二重定義の記録の文面と水準。動きが変わって合わなくなる文だけは直す。

## Upstream / Downstream

- **Upstream**: 完了 `shell-surfaces-split-files`・`audit-emo-compose`。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: 完了 `audit-emo-compose` の議題 7 案 A（件 1 で ⑴ を選ぶと上書きする）。
- **Adjacent**: `element-keyframe-motion`・`keyframe-script-control`・`shell-multi-compose`・`surfaces-basepos`（同じ `fold.rs` を触るので、同じウェーブに置かない）。

## Constraints

- 同梱のゴースト 2 体と検体のシェルの絵が変わらないことを、画素で確かめる。
- **優先度の区分**: C。**版**: 版に縛らない。**規模**: S。
