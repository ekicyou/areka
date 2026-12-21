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

- `install.txt` でフリーシェルと名乗る書庫をそのまま投げ込むと、最上位の `shell/<名>/` に入る。`install.txt` の無いシェルのデータは、編集して使う素材と見なし、今のまま入れない。
- `accept` のある `type,shell` は、今と同じに、指名されたゴーストに入る。
- ゴーストから、最上位の `shell/` のシェルを名前で使える。探す順は「ゴーストの中の `shell/` → 最上位の `shell/`」。
- `homeurl` を持つフリーシェルは、最上位の `shell/` に在ってもネットワーク更新できる。
- フリーシェルのフォルダには、ゴーストの記憶を書かない。

## Approach

フリーシェルは areka が定める仕様で、ukadoc にも SSP にも同じ仕組みは無い。書式の基準は `doc/freeshell.md` に置く。

**フリーシェルとみなす書庫**は、`install.txt` でそう名乗る次の 2 つ。

1. `type,freeshell`（areka が足す種別）。入れ先は `shell/<directory>/`。
2. `accept` の無い `type,shell`。入れ先は `shell/<directory>/`。

**更新**は今の更新の手順をそのまま使い、対象の探し先に最上位の `shell/` を足す。更新の順とイベントの決まりは変えない。

**記憶**は、最上位のシェルを使うゴーストの側（`<master>/profile/areka/`）に、シェルの識別子を鍵にしてしまう。

採らなかった案: `type,freeshell` だけを受ける。配布中の書庫は `type,freeshell` と名乗らないので、作者が直すまで 1 つも入らない。

## Scope

- **In**: 根の最上位の `shell/`（目録・書ける根・根の並び）・上の 2 つの書庫の受け入れ・ゴーストの中 → 最上位の順に探すこと・最上位のシェルへの切り替えと記憶・最上位のシェルのネットワーク更新・記録・作者向けの文書（フリーシェルの書式の基準）・網羅台帳の行・決定論のテスト・実機の確かめ。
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
- 配布中のフリーシェルは使わず、自作の書庫で確かめる。

## 要件の段で決めること

決めた答えは `requirements.md` の「決めたこと」にある。1 と 2 は要らない。areka が定める仕様なので、配布中の書庫や SSP の挙動を根拠にしない。

1. 最初に、実物のフリーシェルの書庫を数本見て、`install.txt` の有無・`type`・`accept`・フォルダの形を表にする。SSP が `accept` の無い `type,shell` をどこに入れるかも測る。
2. `install.txt` の無い書庫を、何を見てシェルと決めるか。入れ先の名前を何から取るか。
3. 最上位のシェルを、ゴーストの右クリックの「シェル」の一覧に並べるか。
4. ゴーストに同梱されたシェルが自分の `homeurl` を持つとき、ゴーストの更新とシェルの更新のどちらが書くか。
5. 最上位のシェルを更新したとき、それを使っているほかのゴーストを読み直すか、次の起動に任せるか。
6. シェルの識別子（`descript.txt` の `id` → `install.txt` の `directory` → フォルダ名）を引く関数は、この spec がシェルの分だけ作り、`ghost-material-metadata` がほかの種別へ広げる、でよいか。

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）

- 前提の変化（初めての測り直し）: 受ける種別・`accept` の判定・最上位の `shell/` が無いことは、起票のまま。ゴーストのフォルダの外のシェルを使う道は、開発用のエイリアス（`areka.alias.shell`）がもう通している＝一覧は `crates/areka-ghost/src/catalog_roots.rs` の `shells_for`、起動と切り替えは `shell_alias_dir`。最上位の `shell/` はこの 2 つの後ろに足すのが素直。
- 触るファイル: Constraints の一覧（`catalog.rs` は 620 行・ほかは同じ）に加えて、起動のシェルの決め方＝`crates/areka-session/src/boot_resolve.rs`（715・`decide_boot_shell` と 454 行目の `descript.txt` の道）・切り替え＝`crates/areka-session/src/shell_balloon_switch.rs`（338 行目）・記憶の根＝`crates/areka-ghost/src/runtime.rs`（654 行目）。記憶に新しい鍵を足すなら `crates/areka-sylphya/src/{keytable.rs, persist/mod.rs}` と `crates/areka-session/src/alert.rs`。依存の足し外しは無い。
- 規模: 12〜18 タスク（変わらず）。分割の案: なし。
- 先に要るもの: 無し。v0.4.0 の残り 4 本とは重なり 0。
- 同じウェーブに置かない相手: `master-folder-resolve`（`catalog.rs`・`boot_resolve.rs`・`update/desk.rs`）・`install-package-type`・`network-update-canon-order`・`update-check-options`・`ghost-material-metadata`。`log-file-retention` とは、どちらも記憶の鍵を足すなら `keytable.rs`・`persist/mod.rs`・`alert.rs` で重なる。
- 優先度の区分: A（開発者が起票を頼んだ）。要件定義のモデル: Opus（エイリアスと、バルーンの「ゴーストの中 → 根」の順が先例）。
- 見つけた穴: 今はシェルの記憶の根がシェルのフォルダの中（`<シェル>/profile/areka/`）に決まっている（`runtime.rs:654`）。最上位のシェルのときだけゴーストの側へ移すので、この 1 か所を必ず分ける。エイリアスのシェルを今のままにするかも要件で決める。
