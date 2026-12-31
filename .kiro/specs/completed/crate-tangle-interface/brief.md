# Brief: crate-tangle-interface

## Problem

- **areka の開発者**: 背骨の 4 クレート（areka → areka-session → areka-input → areka-runtime）は、Cargo の上では下向きの一本道なのに、呼び出しでは下の層が関数ポインタの束で上の層を呼び返す。1 つの流れを追うと 4 つのクレートを上下に行き来する。
- つなぎ忘れはコンパイルで捕まらない。本番で束が据わっていないと、走らせて `session_hooks_missing` の記録が出て初めて分かる。
- 本体（areka）が 21 クレートを直接名指し、うち 16 本は session を通しても届く。本体が seriko や emo-text のような下の段を直接触っている。

## Current State

main `1c55c5bf` で確かめた。構成の調べの全体は構成図（https://claude.ai/artifact/UaKSHW5nKHPfJJszKkDMvZ ）にある。

- **上向きの口の束**（合わせて 27 口）:
  - `SessionHooks`（12 口・`crates/areka-runtime/src/session_hooks.rs`・据えるのは `crates/areka-session/src/hooks.rs`）: runtime が session の持つ状態を読み書きする。どの口も `&World` か `&mut World` と `GhostSeatId` を受ける関数。例: `kanade`（席のゴーストの kanade への送り手を借りる）・`ghost_switch_in_flight`（席に切替の予約〔`SwitchInFlight`〕があるか）・`ghost_folder`（席の `GhostSeatCurrent` のフォルダ名）・`set_shell_dir`・`events_withheld`。
  - `BodySystems`（14 口・`crates/areka-session/src/body_systems.rs`・据えるのは `crates/areka/src/main.rs` の `BODY_SYSTEMS`）: session が本体の振る舞いを呼ぶ。例: `menu_poll`・`after_input`・`bind_seat`・`on_switch_end`・`update_busy`・`install_busy`・`cue_sinks`・`stop_reactor`。
  - `InputHooks`（1 口・`crates/areka-input/src/hooks.rs`）: `escape`＝強制退避で session の終了を呼ぶ（`crates/areka-session/src/app_exit.rs:152`）。
- **口がある理由**: 状態の型（`GhostSeatCurrent`・`SwitchInFlight`・`GhostSession` など）を session が持っているので、下の runtime からは名指せない。`SessionHooks::of` は束が無いと `error!(session_hooks_missing)` を出し、「本体の状態が無い」ものとして続ける。
- **重複した依存**: ワークスペースの内部依存 122 本のうち 72 本は、別の依存を通しても届く。session は 14 本中 12 本、runtime は 16 本中 12 本が重複。
- **由来**: 4 クレートは 2026-11 に本体から切り出した（`placement-crate-split` から始まる本体のクレート分けの 6 本）。

## Desired Outcome

- 背骨のクレート同士のやり取りの語彙（コンポーネント・リソース・メッセージの型）を、新しいインターフェースのクレートに置く。各層は World からその型を直接読み書きする。
- `SessionHooks`・`BodySystems`・`InputHooks` の関数ポインタの束が、なくなるか、どうしても残る口だけになる。残す口は、つなぎ忘れがコンパイルで捕まる形にする。
- 振る舞いは今のクレートに残る。下へ降ろすのはやり取りの語彙だけ。
- 本体と session と runtime の `Cargo.toml` から、要らなくなった直接の依存が消える。本体が下の段を直接触る所は、インターフェースのクレートの型を通す形にする。
- 振る舞いは何も変わらない。既存のテストは全部そのまま緑。

## Approach

- 新しいクレート（名前は要件の段で決める）を背骨の下に置き、状態の型とメッセージの型を集める。依存は bevy_ecs と、型が名指す下の段のクレートだけにする。
- 27 口を 1 つずつ仕分ける。
  - 状態を読み書きするだけの口: 状態の型をインターフェースのクレートへ降ろし、口を消して World を直接読み書きする。
  - 上の層の振る舞いを呼ぶ口: メッセージ（`bevy_ecs` の `Message`／イベント）に置き換えるか、残す。残す場合は、据え忘れがコンパイルで捕まる形にする。
- 採らなかった案:
  - session・input・runtime を 1 つのクレートに戻す: 輪は消えるが、クレートが大きくなり、分けたことで得たビルドの速さを失う。
  - 状態を runtime に持たせる: 状態の持ち主が実行系の背骨になり、session の仕事（起動・切替・終了）の状態が二か所に分かれる。

## Scope

- **In**: インターフェースのクレートの新設・27 口の仕分けと置き換え・状態の型とメッセージの型の引っ越し・呼び出し元の全部（本番とテスト）・要らなくなった直接の依存の削除・本体が下の段を直接触る所の付け替え・`structure.md` の背骨の節。
- **Out**: 本体の中のテストの引っ越し（`crate-tangle-tests-home`）・ファイルのフォルダ分け（`crate-tangle-src-folders`）・型の入口の整理（`crate-tangle-owners`）・振る舞いの変更。

## Boundary Candidates

- インターフェースのクレートの型の集合（何を降ろすか）。
- 口ごとの置き換え（`SessionHooks`・`BodySystems`・`InputHooks`）。
- 本体と各層の `Cargo.toml` の依存の整理。

## Out of Boundary

- 背骨の外のクレート（描画の emo の 4 段・wintf・kanade・sakura）の中の構成。

## Upstream / Downstream

- **Upstream**: `crate-tangle-owners`（型の入口が持ち主に揃っていること）・`crate-tangle-survey`。
- **Downstream**: `crate-tangle-tests-home`（輪がほどけると、本体の中のテストを持ち主のクレートへ戻せる）・`crate-tangle-src-folders`。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: 背骨 4 クレートを触る spec の全部・`doc-compat-architecture-rename`（クレートのコメントを名指す・同じウェーブに置かない）。

## Constraints

- 着地の前後で `crate-tangle-survey` の数を比べて報告し、ほどいた所の門の表を締める。
- 区分 A・版に縛らない列。規模の見立て L（20〜28 タスク）。Opus。
- 時期: `/release 0.4.0` の直後、この spec だけのウェーブで走らせる。背骨は v0.4.0 の spec のほぼ全部が触る場所なので、ほかの spec と並べない。
- 外部クレートはそのまま使う（フォークも `[patch]` もしない）。bevy_ecs の公開の型で組む。
- 1 フレーム遅らせる解は取らない。口を消してメッセージにするとき、今と同じフレームで届く形にする。
- 1 spec 30 タスクの上限を超えると分かったら、口の束ごとに段を切る（要件の段で決める）。

## 要件の段で決めること

1. インターフェースのクレートの名前（1 語の検索で背骨の一揃いを引ける形）。
2. areka-talk をインターフェースのクレートへ取り込むか（名前を変えて育てるか）、別のまま置くか。取り込むなら `crate-tangle-owners` で揃えた `use` の道を機械的に書き直す。
3. 27 口の仕分けの表: 口ごとに「状態の型を降ろす」「メッセージに置き換える」「残す」のどれにするか。
4. 残す口の形: 据え忘れがコンパイルで捕まる形（据えないと組めない構造体を起動の引数にする、など）をどれにするか。
5. `session_hooks_missing` の記録と `NO_BODY` の扱い: 口が消えたら記録ごと消すか。

## 2026-12-29 棚卸68の再測定（main 56ceff094）

- 前提の変化: 先に要るものは全部そろった（`crate-tangle-owners`・`crate-tangle-survey` は着地済み）。v0.4.2 と v0.4.3 も公開済み。
- 上向きの口は **35** に増えた: `BodySystems` 16・`SessionHooks` 14（`seat_leaving`・`menu_open` が加わった）・`InputHooks` 1・`TooltipPort` 4（`crates/areka-input/src/tooltip_port.rs`・`shell-tooltip` が足した。本体が据えて areka-input が呼ぶ 4 つ目の束）。
- 要件には口の数を書かず、「着手の時に在る口の全部」と書く。Current State の「27 口」と、要件の段で決めることの 3 の「27 口の仕分け」は、この読み方に直す。
- 触るファイル: `crates/areka-runtime/src/session_hooks.rs`・`crates/areka-session/src/{hooks,body_systems}.rs`・`crates/areka-input/src/{hooks,tooltip_port}.rs`・`crates/areka/src/main.rs` と呼び出し元の全部（名指すファイルは `SessionHooks` 40・`BodySystems` 28・`InputHooks` 4）・新しいクレート・`Cargo.lock`・`THIRD-PARTY-NOTICES.md`・背骨の 4 本の `Cargo.toml`・`crates/crate-survey/limits.toml`・steering。
- 今の直接の内部依存: areka 23・areka-session 16・areka-runtime 17・areka-input 12。
- 未完了の spec の文書も直す: 束の名前を設計で名指し、実装を待つ spec が 10 本ある（`balloon-delete`・`double-boot-guard`・`dressup-state-save`・`network-update-canon-order`・`overlap-offscreen-events`・`shell-companion-balloon`・`surface-restore-event`・`tasktray-balloon`・`tasktray-ghost-icon`・`timer-raise-directives`）。`crate-tangle-owners` と同じに、着手の時に一覧を作り直し、口が消えた分の設計とタスクを直す。
- 規模: 22〜30 タスク。30 を超えるなら口の束ごとに切る（要件の段で決める）。
- 優先度の区分: A。要件定義のモデル: Opus（語彙だけのクレートは `areka-talk` の前例がある）。クラウド: 不可（口の一覧が古くなるので、実装の直前に書く）。
- 時期: この spec だけのウェーブで走らせる。文書だけのウェーブ（仕様2）とは並べてよい。
