# Brief: crate-tangle-tests-home

## Problem

- **areka の開発者**: 背骨のクレートのテストの一部が本体（areka）の中にある。テストを読むとき、持ち主のクレートと本体の 2 か所を見ないといけない。
- テストの支えを開く `test-support` の feature が session → runtime → placement・dola と連鎖し、テストのときだけ付く依存もある。どのテストが何に頼っているかが読めない。

## Current State

main `1c55c5bf` で確かめた。構成の調べの全体は構成図（https://claude.ai/artifact/UaKSHW5nKHPfJJszKkDMvZ ）にある。

- **本体の中のテストの木**: 背骨の切り出しのときに本体へ残った。
  - `crates/areka/src/runtime_tests/`（約 19,300 行）
  - `crates/areka/src/session_tests/`（約 8,200 行）
  - `crates/areka/src/placement_tests/`（約 1,500 行）
  - runtime の中にも `crates/areka-runtime/src/placement_tests/` がある。
- **test-support の連鎖**:
  - `crates/areka-session/Cargo.toml`: `test-support = ["dep:areka-shiori-client", "dep:areka-emo-present", "areka-runtime/test-support"]`
  - `crates/areka-runtime/Cargo.toml`: `test-support = ["dep:areka-shiori-client", "dep:crash-report-kit", "areka-placement/test-support", "dola/test-support"]`
- **残った理由**: テストが上の層の状態（session の型）と下の層の振る舞いを両方名指すので、下のクレートへ置けなかった。`crate-tangle-interface` で状態の型が下へ降りれば、置けるようになる。

## Desired Outcome

- 本体の `runtime_tests/`・`session_tests/`・`placement_tests/` の各テストが、試す物の持ち主のクレートにある。本体に残るのは、本体の振る舞いを試すテストだけ。
- runtime の中の `placement_tests/` も、持ち主（placement）へ移るか、runtime の振る舞いを試すものとして名前を改める。
- `test-support` の feature の連鎖が短くなり、テストのときだけ付く依存が要るものだけになる。
- テストの数は減らない。移した後も全部緑。

## Approach

- テストのファイルを 1 本ずつ、試す物の持ち主へ移す。移す先の決まりは、テストが名指す本番の関数・型の持ち主。
- 複数のクレートにまたがる結合のテストは、まとめる最も上のクレートに置く（本体に残ることもある）。
- テストの中身は変えない。`use` の道と支えの関数の置き場所だけを変える。
- テストを兄弟のファイルに置く決まり（`<stem>_<テーマ>_tests.rs`）に合わせる。

## Scope

- **In**: 本体と runtime の中のテストの木の引っ越し・テストの支えの関数の引っ越し・`test-support` の feature と dev-dependencies の整理・`structure.md` のテストの置き場の節。
- **Out**: テストの中身の変更・テストの追加と削除・本番のコードの変更（`crate-tangle-interface` が持つ）・ファイルのフォルダ分け（`crate-tangle-src-folders`）。

## Boundary Candidates

- テストの木ごとの引っ越し（runtime・session・placement）。
- `test-support` の feature の整理。

## Out of Boundary

- 背骨の外のクレートのテストの置き場。

## Upstream / Downstream

- **Upstream**: `crate-tangle-interface`（状態の型が下へ降りていないと、テストを下へ移せない）。
- **Downstream**: `crate-tangle-src-folders`（テストが持ち主に揃ってから、ファイルをフォルダに分ける）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: 背骨 4 クレートを触る spec の全部。

## Constraints

- 着地の前後で `crate-tangle-survey` の数を比べて報告し、ほどいた所の門の表を締める。
- 区分 A・版に縛らない列。規模の見立て M〜L（12〜20 タスク）。Opus。
- 時期: `crate-tangle-interface` の着地の後、ほかの spec が背骨を触らないウェーブで走らせる。テストのファイルを大量に動かすので、背骨のテストを触る spec と並べない。
- テストの数を数えて、移す前と後で同じであることを確かめる。

## 要件の段で決めること

1. 複数のクレートにまたがる結合のテストの置き場の決まり（まとめる最も上のクレートか、`tests/` の結合テストか）。
2. runtime の中の `placement_tests/` を placement へ移すか、runtime のテストとして名前を改めるか。
3. テストの数を移す前と後で突き合わせる方法（`cargo test -- --list` の数え直しなど）。

## 2026-12-25 棚卸62の再測定（main 126e0f177）

- 前提の変化: 移す木は起票のときより大きい。本体の `runtime_tests/` 77 ファイル・22,050 行、`session_tests/` 31・8,686 行、`placement_tests/` 6・1,491 行、runtime の `placement_tests/` 20・10,814 行。
- 触るファイル: 上の 4 つの木と、移す先の `areka-runtime`・`areka-session`・`areka-placement`（`areka-input` もありうる）の `src/`・`mod` の宣言・テストの支え・`test-support` を持つ `Cargo.toml`・`Cargo.lock`（テストの依存が変わる分）・`crate-survey` の `limits.toml`・`structure.md`。
- 合わせて直す所: `crates/log-capture-kit/tests/` の例外表と、本体のテストがソースを読む道（`include_str!`）が、移すファイルを名指す。`crate-tangle-src-folders` の `research.md` の 4 章に一覧がある。
- 規模: 12〜20 タスクのまま（行は増えたが、木の数は同じ）。30 を超えそうなら要件の段で諮る。
- 先に要るもの: `crate-tangle-interface` の着地（状態の型が下へ降りないと、テストを下へ移せない）。要件は先に書けるが、移すテストの一覧と設計は着地の後に書く。
- 優先度の区分: A。要件定義のモデル: Opus。

## 申し送り（crate-tangle-interface より）

- 状態と知らせの型は、新しいクレート `areka-interface` に在る（席の状態・切り替えと読み直しの印・起動の材料・`LayerNotice`・`SeatGhost`）。`SessionHooks`・`BodySystems`・`InputHooks`・`TooltipPort` は無い。下の層から上の層へは `LayerNotice` の知らせで伝える。
- 移す木の大きさ（着地の時点）: 本体の `runtime_tests/` 79 ファイル・23,079 行、`session_tests/` 33・9,224 行、`placement_tests/` 6・1,501 行、runtime の `placement_tests/` 20・10,884 行。
- `test-support` の連鎖に `areka-interface/test-support` が加わった。`areka-session` の `test-support` には `areka-seriko`、`areka-runtime` には `areka-user-data` の任意の依存が増えた。
- 移すときに見直しが要る点: `LayerNotice` を送るテストの World には、取り出しの段（`LayerNoticeDrain`）が要る。無いと取り出しが panic する。受け手が本体に在る知らせのテストは、下のクレートへ移すと受け手が居ない。
- `Input` の系の順は名前で決めてある。順を確かめるテストは、本体の系と `areka-session` の系の両方を名指す。
- 参照先: `.kiro/specs/completed/crate-tangle-interface/` の `design.md` と `research.md` 16 章。
