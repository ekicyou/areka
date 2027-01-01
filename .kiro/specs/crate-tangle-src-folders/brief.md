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

## 2026-12-25 棚卸62の再測定（main 126e0f177）

- 前提の変化: 要件・設計・タスク（21）が `main` に在る。直下の `.rs` は emo-text 213・runtime 223・placement 210・session 191・seriko 170・emo-present 125・emo-compose 125。100 本以上のクレートは設計の 7 つと同じ。対象の表は、着手のときに 1.2 で作り直す。
- 触るファイル: 7 つのクレートの `src/`、それを名指す `crates/areka`・`log-capture-kit` の見張り、`doc/`・`tools/` の古い道、`structure.md`、`crate-survey` の `limits.toml`。`Cargo.lock` には触らない。
- 規模: 21 タスク。先に要るもの: `crate-tangle-survey`・`crate-tangle-interface`・`crate-tangle-tests-home`（1.1 が 3 本の着地を確かめて止まる）。
- 列を縮める案は推さない: emo-present・seriko・emo-compose は背骨の整理を待つ理由が薄いが、決め 6（全部を 1 つの PR）と 1.1 に反し、見張りの直しと前後の記録を 2 回作ることになる。
- 並べられない相手: 7 つのクレートを触る spec の全部と `doc-compat-architecture-rename`。
- 優先度の区分: A。`/kiro-validate-design` から始める。

## 申し送り（crate-tangle-tests-home より・2027-01-01）

- テストの引っ越しが終わった。areka-session に `spine_tests/`・`seated_frame_tests/`、areka-runtime に `transition_judge_tests/`（前の `placement_tests/`）、本体に `body_switch_tests/`・`body_rule_tests/`・`talk_alloc_tests/` が在る。前の場所から後の場所を引く対応表は `.kiro/specs/completed/crate-tangle-tests-home/research.md` の 14。
- 複数のクレートにまたがるテストの置き場の決まりは、`structure.md` に書いた。フォルダを切る基準と合うかを見る。
- `crates/crate-survey/limits.toml` に、テストの木の行数と、背骨の下の層から上の層への依存の上限（どれも 0）を足した。
- `areka-runtime/src/frame/switch.rs` は 996 行、`transition_judge_tests.rs` は 999 行で、1,000 行の見張りに近い。
