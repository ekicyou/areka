# Brief: install-complete-notice

> 2027-01-01 起票。出どころは完了 `install-package-type` の完了時の棚卸。起票した理由は、2 件とも直し方が複数あり、開発者の決めが要るため。

## Problem

- **ゴーストの作者**: `OnInstallCompleteAll` で「全部入ったよ」と話す辞書を書いても、areka では書庫が 1 本だけだと届かない。SSP では届く。
- **利用者**: 先に入れたシェルが、同じ依頼で後から入ったゴーストに消されても、areka は両方を「入った物」として知らせる。パッケージでは入る順がフォルダの名前で決まるので、利用者は順を選べない。

## Current State

- **件 1**: `crates/areka/src/install/procedure.rs` の `run_order` は、書庫が 2 本以上で、全部の書庫の全部の中身が入ったときだけ `OnInstallCompleteAll` を送る。単体の書庫もパッケージも同じ決まりである。
  - SSP 2.9.53 は、書庫 1 本でも送り、パッケージの一部だけが入ったときも送る。測った場面は `single-ghost`・`order`・`refused-head`（`completed/install-package-type/verification/ssp-measure.md`）。
  - ukadoc は「複数のnarをD&Dした時などに、インストールがすべて正常終了した際に」「最後に発生」と書く。書庫 1 本のときと、一部だけ入ったときは書いていない。
- **件 2**: `install.txt` に `refresh,1` があるゴーストは、宛先のフォルダを空にしてから入る。先に入れたシェルや追加のファイルがその中にあると、`refreshundeletemask` で残さない限り消える。完了のイベントと警告の画面は、入れた時の結果を並べるだけで、後から消えたことを見ない。単体の書庫を同じ順に入れても同じである。

## Desired Outcome

- 件 1 と件 2 のそれぞれで、単体の書庫とパッケージが同じ決まりに従う。
- 決めた動きが `doc/compat-architecture.md` に書いてある。

## Approach

要件の段で開発者が選ぶ。下はどれも提案である。

- **件 1**: ⑴ SSP に合わせ、1 つでも入れば書庫 1 本でも送る（推奨は、全部入ったときだけ 1 本でも送る形。「すべて正常終了した際に」という ukadoc の文に合う） ⑵ 今のまま。
- **件 2**: ⑴ 消えた物を、警告の画面と記録で知らせる ⑵ 入れる順を変えて、ゴーストを先に入れる ⑶ 今のまま。SSP がどう扱うかは測っていない。

## Scope

- **In**: 上の 2 件・単体の書庫とパッケージの両方・対応表と網羅台帳の行。
- **Out**: `refresh` の働きそのもの・使用中のフォルダへの上書き（`install-live-target-hazards`）。

## Boundary Candidates

- イベントを送る条件（件 1）。
- 入れた後に消えた物を見つけて知らせる所（件 2）。

## Out of Boundary

- `OnInstallCompleteEx`・`OnInstallComplete` の並びと Reference。

## Upstream / Downstream

- **Upstream**: 完了 `install-package-type`・`ghost-install`。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: 完了 `install-package-type` の要件 4.7〜4.9。
- **Adjacent**: `install-live-target-hazards`・`double-boot-guard`（同じ `crates/areka/src/install/` を触るので、同じウェーブに置かない）。

## Constraints

- 件 1 で送る回数が増えると、`OnInstallCompleteEx` と `OnInstallCompleteAll` の両方で話す辞書は、書庫 1 本でも 2 回話す。同梱のゴーストの辞書で確かめる。
- **優先度の区分**: C。**版**: 版に縛らない。**規模**: S。
