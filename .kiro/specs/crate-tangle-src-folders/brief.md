# Brief: crate-tangle-src-folders

## Problem

- **areka の開発者**: 大きいクレートの `src/` の直下に、ファイルが 170〜200 本ほど平らに並んでいる。一覧から目当てのファイルを探しにくい。
- テストを兄弟のファイルに分ける決まりのおかげで本番の 1 ファイルは短いが、その分ファイルの数が増えている。`actor_*`・`balloon_visibility_*` のような接頭辞が、実質フォルダの役をしている。

## Current State

main `1c55c5bf` で確かめた。構成の調べの全体は構成図（https://claude.ai/artifact/UaKSHW5nKHPfJJszKkDMvZ ）にある。

- **src の直下のファイルの数**: areka-emo-text 200・areka-runtime 205・areka-placement 177・areka-session 168。
- **テストの置き方の決まり**: `.kiro/steering/structure.md` の Unit Tests の節。テストは `<stem>_<テーマ>_tests.rs` の兄弟のファイルに置く。
- ワークスペース全体では、テストの行が本番の約 2 倍ある。

## Desired Outcome

- 大きいクレートの `src/` の直下のファイルが、接頭辞ごとのフォルダ（`balloon_visibility/` の中に本番とテストを置く形など）に分かれる。
- 今のテストの命名の決まり（`<stem>_<テーマ>_tests.rs`）はフォルダの中でもそのまま使える。
- 公開の道（`pub use` と外から見えるモジュールの名前）は変わらない。振る舞いもテストの数も変わらない。

## Approach

- 接頭辞でファイルの集まりを数え、フォルダに分ける候補の表を作る。
- `git mv` でファイルを動かし、`mod` の宣言と内側の `use` の道を直す。外から見える道は、フォルダのモジュールの再公開で今のまま保つ。
- フォルダを切る基準（何本以上の集まりで切るか）を決め、`structure.md` に書く。

## Scope

- **In**: areka-emo-text・areka-runtime・areka-placement・areka-session（ほかに基準を超えるクレートがあればそれも）の `src/` のフォルダ分け・`mod` と `use` の直し・`structure.md` の決まりの追記。
- **Out**: ファイルの中身の変更・モジュールの公開の形の変更・テストの追加と削除・クレートをまたぐ引っ越し（`crate-tangle-tests-home`）。

## Boundary Candidates

- クレートごとのフォルダ分け（4 クレート）。
- フォルダを切る基準と `structure.md` の決まり。

## Out of Boundary

- クレートの分け方そのもの（`crate-tangle-interface`）。

## Upstream / Downstream

- **Upstream**: `crate-tangle-tests-home`（テストが持ち主に揃ってから分ける。先に分けると、テストの引っ越しの先が二度変わる）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: 4 クレートを触る spec の全部・`doc-compat-architecture-rename`（クレートのコメントを名指す・同じウェーブに置かない）。

## Constraints

- 着地の前後で `crate-tangle-survey` の数を比べて報告し、ほどいた所の門の表を締める。
- 区分 A・版に縛らない列。規模の見立て M（8〜14 タスク）。Opus。
- 時期: `crate-tangle-tests-home` の着地の後、この spec だけのウェーブで走らせる。ファイルの移動は、同じクレートを触るほかの spec のすべてとぶつかる。
- 1 ファイル 1,000 行の上限の決まりはそのまま。

## 要件の段で決めること

1. フォルダを切る基準（同じ接頭辞のファイルが何本以上で切るか）。
2. 外から見える道を保つ方法（フォルダのモジュールで `pub use` するか、`#[path]` を使うか）。`#[path]` は道が読みにくくなるので、使うなら理由を書く。
3. 4 クレートを 1 つのウェーブでまとめて分けるか、クレートごとに分けるか。
