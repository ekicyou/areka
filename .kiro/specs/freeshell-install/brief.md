# Brief: freeshell-install

## Problem

- **利用者**: 配布されているフリーシェル（特定のゴーストに属さないシェル）を areka に投げ込んでも入らない。手でゴーストの `shell/` に置くしかない。
- **ゴーストの作者**: フリーシェルを使うには、自分のゴーストの中に写しを持つしかない。元のシェルが更新されても、自分で差し替えるまで古いまま。
- **シェルの作者**: シェルだけを公開しても、areka の利用者がそのまま入れて、更新も受け取れる置き場が無い。

## Current State

main `dac22596d` でコードと ukadoc を読んで確かめた。実物のフリーシェルの書庫は見ていない。

- **インストール**: 受ける種別は `ghost`・`shell`・`supplement`・`balloon` の 4 つ（`crates/areka-nar/src/manifest.rs` の `parse_kind`）。`type,shell` は `accept` が今のゴーストの名前に合うときだけ、そのゴーストの `shell/<directory>/` に入る。`accept` が無ければ断る（`crates/areka/src/install/judge.rs` の `judge_accept`）。`install.txt` が無い書庫も断る。
- **正典**: `accept` は「追加シェルや追加ファイルなど、特定ゴーストに渡す内容では必ず用いる」。`accept` の無い `type,shell` は、渡す相手の無いシェルで、正典に行き先が書かれていない。
- **更新**: シェルの `descript.txt` の `homeurl` は正典のキー（対応 SSP）で、areka も読む。今のシェルは `\![update,shell]`、名前の指定は `\![updateother,--shell=名]` で更新できる。更新のエンジン `crates/areka-update` は、書き込み先のフォルダを受け取るだけなので、置き場が変わっても変えなくてよい。
- **置き場**: ベースウェアの根にあるのは `ghost/` と `balloon/` だけ。最上位の `shell/` は無い。バルーンには「ゴーストの中 → 根」の順に探す前例がある（`crates/areka-ghost/src/catalog_roots.rs` の `balloons_for`）。
- **フォルダ階層の決まり**: `doc/ideas/play-layer-folders-2026-11-28.md`。最上位の `shell/`・種別 `type,freeshell`・探す順・識別子・記憶の置き場を決めてある。

## Desired Outcome

- 配布中のフリーシェルの書庫を、作り直さずにそのまま投げ込むと、最上位の `shell/<名>/` に入る。
- `accept` のある `type,shell` は、今と同じに、指名されたゴーストに入る。
- ゴーストから、最上位の `shell/` のシェルを名前で使える。探す順は「ゴーストの中の `shell/` → 最上位の `shell/`」。
- `homeurl` を持つフリーシェルは、最上位の `shell/` に在ってもネットワーク更新できる。
- フリーシェルのフォルダには、ゴーストの記憶を書かない。

## Approach

**フリーシェルとみなす書庫**は次の 3 つ。

1. `type,freeshell`（areka が足す種別）。入れ先は `shell/<directory>/`。
2. `accept` の無い `type,shell`。入れ先は `shell/<directory>/`。
3. `install.txt` は無いが、中身からシェルと分かる書庫。入れ先の名前は要件の段で決める（候補は書庫の中の包みのフォルダの名前、無ければ書庫のファイル名）。

**更新**は今の更新の手順をそのまま使い、対象の探し先に最上位の `shell/` を足す。更新の順とイベントの決まりは変えない。

**記憶**は、最上位のシェルを使うゴーストの側（`<master>/profile/areka/`）に、シェルの識別子を鍵にしてしまう。

採らなかった案: `type,freeshell` だけを受ける。配布中の書庫は `type,freeshell` と名乗らないので、作者が直すまで 1 つも入らない。

## Scope

- **In**: 根の最上位の `shell/`（目録・書ける根・根の並び）・上の 3 つの書庫の受け入れ・ゴーストの中 → 最上位の順に探すこと・最上位のシェルへの切り替えと記憶・最上位のシェルのネットワーク更新・記録・作者向けの文書（`homeurl` の書き方と、SSP での扱いの違い）・網羅台帳の行・決定論のテスト・実機の確かめ。
- **Out**: 2 つのシェルを組み合わせること（`composite-shell`）・素材の識別子をゴースト・バルーン・劇まで広げること、ライセンスや「借りないで」の印（`ghost-material-metadata`）・`type,package`（`install-package-type`）・更新のイベントの順（`network-update-canon-order`）・`other_homeurl_override`・`homeurl` を持たないシェルの更新。

## Boundary Candidates

- 書庫の見分けと置き先の計画（`areka-nar`）。
- 置き場と探す順（`areka-ghost` の目録・`areka-session` の根）。
- 更新の対象を探す所（`crates/areka/src/update/desk.rs`）。

## Out of Boundary

- `accept` のあるシェルとサプリメントの入れ方。今のまま。
- 更新のエンジン（`crates/areka-update`）。

## Upstream / Downstream

- **Upstream**: 働きの上の前提は無い。
- **Downstream**: `ghost-material-metadata`（最上位の `shell/` と、シェルの識別子の引き方を使う）・`play-package`（劇から最上位のシェルを借りる）・`composite-shell`（最上位の `shell/` から借りる分は、後に着地する方が受け持つ）。

## Existing Spec Touchpoints

- **Extends**: 完了 `areka-P0-nar-install`（種別と、`accept` の無いシェルの扱い）・完了 `areka-P0-network-update`（更新の対象）。
- **Adjacent**: `install-package-type`（`manifest.rs`・`plan.rs`・`install/` を分け合う）・`network-update-canon-order` と `update-check-options`（`update/desk.rs` を分け合う）・`master-folder-resolve`（`catalog.rs` を分け合う）。

## Constraints

- 区分 A・v0.5.0 の先頭の側（席が空けば前倒ししてよい）。規模の見立て M（12〜18 タスク）。Opus。
- 触る見込みのファイル: `crates/areka-nar/src/{manifest 528, plan 416, install 766}.rs`・`crates/areka/src/install/{judge 283, procedure 570, destination 221, desk 790}.rs`・`crates/areka-ghost/src/{catalog 569, catalog_roots 624}.rs`・`crates/areka-session/src/roots/user_root.rs`（207）・`crates/areka/src/update/{desk 831, worker 318}.rs`・シェルの切り替えと起動のシェルの決め方。
- 利用者のデータを守る: 最上位のシェルは複数のゴーストが使う。更新・上書き・`refresh,1` の消し直しは、それを使う全部のゴーストの見た目を変える。ゴーストの記憶をシェルのフォルダに置くと消えるので、置かない。
- 書庫を見分けられないときは、今までどおり断る。当て推量でゴーストやバルーンの書庫をシェルとして入れない。
- 実物のフリーシェルは、決定論のテストにもリポジトリにも入れない（配布条件が作者ごとに違う）。

## 要件の段で決めること

1. 最初に、実物のフリーシェルの書庫を数本見て、`install.txt` の有無・`type`・`accept`・フォルダの形を表にする。SSP が `accept` の無い `type,shell` をどこに入れるかも測る。
2. `install.txt` の無い書庫を、何を見てシェルと決めるか。入れ先の名前を何から取るか。
3. 最上位のシェルを、ゴーストの右クリックの「シェル」の一覧に並べるか。
4. ゴーストに同梱されたシェルが自分の `homeurl` を持つとき、ゴーストの更新とシェルの更新のどちらが書くか。
5. 最上位のシェルを更新したとき、それを使っているほかのゴーストを読み直すか、次の起動に任せるか。
6. シェルの識別子（`descript.txt` の `id` → `install.txt` の `directory` → フォルダ名）を引く関数は、この spec がシェルの分だけ作り、`ghost-material-metadata` がほかの種別へ広げる、でよいか。
