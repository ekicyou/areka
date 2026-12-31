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

## 申し送り（crate-tangle-interface より）

- 状態と知らせの型は、新しいクレート `areka-interface` に在る（席の状態・切り替えと読み直しの印・起動の材料・`LayerNotice`・`SeatGhost`）。`SessionHooks`・`BodySystems`・`InputHooks`・`TooltipPort` は無い。下の層から上の層へは `LayerNotice` の知らせで伝える。
- 移す木の大きさ（着地の時点）: 本体の `runtime_tests/` 79 ファイル・23,079 行、`session_tests/` 33・9,224 行、`placement_tests/` 6・1,501 行、runtime の `placement_tests/` 20・10,884 行。
- `test-support` の連鎖に `areka-interface/test-support` が加わった。`areka-session` の `test-support` には `areka-seriko`、`areka-runtime` には `areka-user-data` の任意の依存が増えた。
- 移すときに見直しが要る点: `LayerNotice` を送るテストの World には、取り出しの段（`LayerNoticeDrain`）が要る。無いと取り出しが panic する。受け手が本体に在る知らせのテストは、下のクレートへ移すと受け手が居ない。
- `Input` の系の順は名前で決めてある。順を確かめるテストは、本体の系と `areka-session` の系の両方を名指す。
- 参照先: `.kiro/specs/completed/crate-tangle-interface/` の `design.md` と `research.md` 16 章。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: `crate-tangle-interface` が着地したので、要件・設計・移すテストの一覧を続けて書ける。木の大きさは下の数のまま（本体の `runtime_tests/` 79 ファイル・`session_tests/` 33・`placement_tests/` 6、runtime の `placement_tests/` 20）。
- 本体に残る見込み: 本体の部品（`install`・`mcp`・`menu`・`update`・`seat_cues` など）を名指すテスト。`session_tests/` は半分ほどがこれに当たり、`runtime_tests/` は少ない。
- 見つけた穴: `session_tests/mod.rs` の支え（`events_named`・`write_descript`・`warn_or_worse` など）は、本体の `install/`・`mcp/`・`menu/`・`update/` のテストの多くが `crate::session_tests::…` で使う。木を空にするときの置き場を決める。`runtime_tests/spine.rs` の足場も、`session_tests/` が使う。
- 合わせて直す所: `crates/log-capture-kit/tests/` の 3 つの見張り（`file_length_guard_test.rs`・`with_default_guard_test.rs`・`workspace_scan_test.rs`）がファイルの道を名指す。テストがソースを読む道（`include_str!`）の一覧は `crate-tangle-src-folders` の `research.md` 4 章。`crates/crate-survey/limits.toml` の数も締める。
- `tools/test-all.ps1` の `$allocTalk` は、確保を数える 3 つのテストの組（`alloc_talk_tests` ほか）を本体の実行ファイルの名前で回す。組を本体の外へ移すなら、この道具も直す。
- 触るファイル: 4 つの木、`areka-runtime`・`areka-session`・`areka-placement`・`areka-input` の `src/` と `Cargo.toml`、`Cargo.lock`、`structure.md`。横に並ぶ `element-keyframe-motion` は 4 つの木に触らないが、`areka-runtime` の `lib.rs` と `frame.rs` にテストの宣言を足す。後に着地する側が合わせる。
- 規模: 14〜20 タスク。優先度の区分: A。要件定義のモデル: Opus。
