# Design Document: impl-watch-stop-timing

## Overview

**Purpose**: 負荷テストの申し込み（ひとり占めを含む申し込み）に停止要請を出す時機を、「申し込んだとき」から「ひとり占めをすぐ渡せる見込みが立ったとき」へ移す。止まった参加者が、前の持ち主の走行やマージの終わりまで何もできずに待つことをなくす。

**Users**: 同じマシンで実装の Claude セッションを並べて走らせる開発者と、そのセッション（`kiro-impl`・`kiro-complete`・`release` と pasta のマージの手順）が使う。呼び方と出力の綴りは変えないので、スキルの流れは変わらない。

**Impact**: 変わるのは `crates/areka-impl-watch` の番の決め直し（`plan_turns.rs` の `replan`・`grantable`・`ask_to_stop`）、停止要請の取り消し（`plan.rs` の `Unstop`）、表示（`status.rs`）、手引き `doc/impl-watch.md` と常時テストである。状態ファイルの形（版 2）は変えない。段（予約の段・停止の段）は状態に書かず、呼ぶたびに今の状態から求める。

### Goals

- 候補の申し込みは、進める条件（マージの机の持ち主が居ない・`test,sole` なら排他テストの机も空き）が満ちるまで誰も止めない。
- 進める条件が満ちた呼び出しの中で停止要請を出し、全員が止まったら、ほかの番に追い越されずにひとり占めを渡す。
- 候補より先に排他テストの机を受ける者を、早く並んだ申し込み・マージの机の持ち主・停止の段の停止要請中の者に限る。
- 版 2 の状態ファイルを、古い実行ファイルと読み書きし合っても壊さない。

### Non-Goals

- 机の種類を増やすこと、マージの机の持ち時間に上限を付けること。
- `loadrunning` の条件を変えること（今のまま。候補より先に机を受けうる例外として扱う）。
- 落ちたセッションの扱い（`leave`・`clear`・回収の条件）。
- 入れ替えの間に古い実行ファイルの見張りを止めること（手引きに書くだけ）。

## Boundary Commitments

### This Spec Owns

- 候補の段（予約の段・停止の段）の求め方と、段ごとの番の決め方（停止要請・理由の付け替え・再開・排他テストの机とひとり占めの渡し方）。
- 停止の段で `unstop` が呼ばれたときの出し直し。
- 段の表示: `status` の `impl:` の行の末尾の項目と、`status.md` の「Desk requests」の節の段と待つ相手。
- 停止の段へ進んだことをログへ残す出来事 1 つ（`Event::StopPhaseStarted`）。
- 手引き `doc/impl-watch.md` の該当の節と、`kiro-watch-clear/SKILL.md` の要約の書き写し 1 行。
- 上のすべての決定論の常時テストと、全探索のテストの鍵と不変の検査の直し。

### Out of Boundary

- 状態ファイルの型と版（`state.rs`・`store.rs`）。項目も列挙の値も足さない。
- コマンド・引数・終了コード・待ちの終わりの行（`cli.rs`・`cli_args.rs`・`wait.rs`）。
- マージの番の順（`grant_merges`・`merge_order`）と、候補が居る間はマージの番を出さない決まり。
- `loadrunning` の受け付けの条件、回収・`leave`・`clear` の条件。
- `tools/impl-watch-install.ps1`（版を上げないので変わらない）。
- pasta のスキル（綴りを変えないので知らせることも無い）。

### Allowed Dependencies

- `plan_turns.rs` は今どおり親の `plan.rs` の `Event`・`Verdict`・`join`・`resume`・`drop_where` と `state.rs` の型だけに頼る。ファイル・時計・プロセス・`tracing` に触らない（`main_layering_tests.rs` が見張る）。
- `status.rs` は `crate::plan` が公開する読むだけの関数（今の `merge_order`・`request_order` に、この spec で `load_phase`・`blockers` を足す）に頼る。
- 外部のクレートは足さない（`Cargo.toml` を触らない）。

### Revalidation Triggers

- `impl:` の行の綴り（`phase=` の項目）を変えたとき: `kiro-watch-clear/SKILL.md` と手引き 6 節の書き写し、`status_tests.rs`・`cli_commands_tests.rs` を直す。
- 状態ファイルの列挙に値を足したくなったとき: 版 2 の古い実行ファイルが状態を退避して全部を消すので、この設計の前提が崩れる。
- 待ちの終わりの行や `not applied: …` の文を変えたとき: areka と pasta のスキルを同じコミットで直し、pasta へ知らせる。

## Architecture

### Existing Architecture Analysis

- 判断は `plan::apply` 1 つに集まり、毎回「回収 → コマンドの処理 → `replan`」の順に走る（`tick` を含む）。`replan` を変えれば、Requirement 2.1 が挙げる呼び出しの全部へ同時に効く。
- 今の `replan` は候補が在れば無条件に `ask_to_stop` を呼ぶ。`grantable` の排他テストの机の但し書きは「ひとり占めを含む申し込みが待たれているか」だけを見て、申し込みの時刻を見ない。
- 「何度呼んでも同じ結果」（固定点）は、`plan_liveness_tests.rs` の全探索が到達した全部の状態で確かめている。この性質を新しい段でも保つことが、設計の第一の制約である。
- 状態ファイルの列挙には `#[serde(other)]` が無く、古い実行ファイルは知らない値を形の誤りと見て状態を退避する。

### Architecture Pattern & Boundary Map

判断の核と薄い口の形をそのまま使う。段は状態に持たず、核の中で今の状態から求める（ギャップ分析の案 A）。

```mermaid
graph TB
    subgraph Core[plan 判断の核 ファイルと時計に触らない]
        Apply[apply 回収 コマンド replan]
        Unstop[Unstop の枝 停止の段なら出し直す]
        Replan[replan 段ごとの番の決め直し]
        Phase[load_phase と blockers 段と待つ相手を求める]
        Grant[grant_one と grantable 場面ごとの渡し方]
    end
    subgraph Ports[口 変えない]
        Cli[cli と wait]
        Store[store 版2の読み書き]
    end
    Status[status 要約と status.md]
    Apply --> Unstop
    Apply --> Replan
    Replan --> Phase
    Replan --> Grant
    Unstop --> Phase
    Status --> Phase
    Cli --> Apply
    Cli --> Store
    Cli --> Status
```

- **選んだ形**: 段を求める関数を 1 つ（`load_phase`）と、進める条件と待つ相手を 1 つの関数（`blockers`）に置き、`replan` と表示の両方がそれを読む。判断のよりどころが 1 つで、古い実行ファイルが書き直しても段は同じ式で決まる（Requirement 8.2〜8.4）。
- **保つ形**: `apply` の順、`replan` の固定点、出来事を 1 変化 1 件で返すこと、端末の文は ASCII だけ。
- **新しい部品**: 公開の `LoadPhase`・`load_phase`・`Blockers`・`blockers`、内側の `Turn`、出来事 `StopPhaseStarted`。どれも状態ファイルへ書かない。
- **steering との整合**: 1 クレートの中だけ・依存を足さない・テストは兄弟のファイル・1 ファイル 1,000 行以下。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| CLI | `areka-impl-watch`（Rust・今のまま） | 番の決め直しと表示 | 依存を足さない |
| Data / Storage | `state.json` 版 2（`serde`・今のまま） | 段の根拠（`stop_reason.by`） | 型・版とも変えない |
| Logging | `impl-watch.log`（今の `[store] state changed` の行） | 停止の段へ進んだ記録 | 出来事の `Debug` の綴りが載る |

## File Structure Plan

### Directory Structure

```
crates/areka-impl-watch/src/
├── plan_turns.rs          # 段の求め方・進める条件・段ごとの番の決め直し（変更）
├── plan_phase_tests.rs    # 新規: 予約の段・停止の段・困りごとの順の常時テスト（plan_turns.rs の子）
├── plan.rs                # Event に StopPhaseStarted・Unstop の出し直し・公開の再輸出（変更）
├── status.rs              # impl: の行の phase= と Desk requests の段・待つ相手（変更）
├── plan_liveness_tests.rs # 全探索の bare・鍵・不変の検査と名前のある場面の直し（変更）
├── plan_stop_tests.rs     # 新しい順で期待が変わるテストの直し（変更）
├── plan_turns_tests.rs    # 決まり 3・6 の言い換えに合わせた直し（変更）
├── status_tests.rs        # 要約と読み物の期待の直しと段の表示のテスト（変更）
└── cli_commands_tests.rs  # status の出力の期待の直し（変更）
```

### Modified Files

- `crates/areka-impl-watch/src/plan_turns.rs` — `//!` の番の決まりを新しい順へ書き直す。`LoadPhase`・`load_phase`・`Blockers`・`blockers`・`Turn` を足し、`replan`・`ask_to_stop`（理由の付け替えを含める・`pub(super)` にする）・`grant_one`・`grantable` を場面ごとに分ける。末尾に `#[path = "plan_phase_tests.rs"] mod phase_tests;` を足す。見込み 394 行 → 480 行前後。
- `crates/areka-impl-watch/src/plan_phase_tests.rs` — 新規。この spec の振る舞いのテストの大半を置く（「Testing Strategy」）。見込み 450〜600 行。
- `crates/areka-impl-watch/src/plan.rs` — `Event::StopPhaseStarted { id }` を足す。`Command::Unstop` の枝で、取り消す前に停止の段の候補を求め、取り消した後に `turns::ask_to_stop` を呼ぶ。`pub use turns::{…}` に `blockers`・`load_phase`・`Blockers`・`LoadPhase` を足す。見込み 653 行 → 675 行前後。
- `crates/areka-impl-watch/src/status.rs` — `render_terminal` の `impl:` の行の末尾に ` phase=<none|reserved|stopping>` を足す。`render_markdown` の「Desk requests」の、ひとり占めを含む申し込みの行に段と待つ相手を足す。見込み 362 行 → 400 行前後。
- `crates/areka-impl-watch/src/plan_liveness_tests.rs` — `bare` で `stop_reason.by` を残し、`key_as` に参加者ごとの `by` の符号を足す。`check_invariants` に段の不変を足す。`overlapping_scene` の前提と渡る順を新しい順へ直す。
- `crates/areka-impl-watch/src/plan_stop_tests.rs`・`plan_turns_tests.rs`・`status_tests.rs`・`cli_commands_tests.rs` — 期待が変わるテストの直し（「Testing Strategy」の表）。
- `doc/impl-watch.md` — Requirement 10.1・10.2 の節の書き直し（「手引きの直し」）。
- `.claude/skills/kiro-watch-clear/SKILL.md` — 38 行目の `impl:` の行の書き写しへ ` phase=none` を足す。
- `crates/areka-impl-watch/tests/real.rs` — 流れ ⑤（`clear_ends_every_running_wait_and_watch_with_3`）を新しい順へ書き直す（「実機テスト」）。

状態ファイルの型（`state.rs`）、読み書き（`store.rs`）、待ち（`wait.rs`）、口（`cli.rs`・`cli_args.rs`）は変えない。

## System Flows

### 番の決め直し（`replan`）

```mermaid
flowchart TD
    Start[replan] --> Which{load_phase}
    Which -->|持ち主が居るか申し込みが無い| Old[今どおり 候補が持ち主なら停止要請 無ければ全員を再開 渡す マージの番]
    Which -->|停止の段| S1[ask_to_stop 作業中へ停止要請 ほかは理由を付け替え]
    S1 --> S2[渡す 場面は停止の段]
    Which -->|予約の段| R1[渡す 場面は予約の段]
    R1 --> R2{blockers が空}
    R2 -->|空| R3[出来事 StopPhaseStarted]
    R3 --> S1
    R2 -->|空でない| R4[候補のほかの作業中でない者を再開]
    R4 --> R5[渡す 場面は予約の段]
```

- 予約の段では、先に早く並んだ排他テストの机の申し込みへ渡してから進める条件を見る（Requirement 4.1）。だから排他テストの机が空いた呼び出しでも、早い申し込みが机を取れば候補は予約の段に残る。
- 再開の後にもう一度渡すのは、再開した者の早い申し込みがその呼び出しの中で渡るようにするためである。これを省くと 2 度目の `replan` が机を渡し、固定点の検査が赤になる。
- 予約の段から進んだ後の渡しは停止の段の場面で行う。止める相手が 0 人か全員がすでに止まっていれば、同じ呼び出しでひとり占めが渡る（Requirement 2.2・3.1）。
- 進む条件の判定は渡すことでは満ちる方へ変わらない（渡すと机が埋まるだけ）。だから予約の段の 2 度目の渡しの後に段が変わることはない。

### 段の移り

```mermaid
stateDiagram-v2
    [*] --> Reserved: 申し込み
    Reserved --> Stopping: blockers が空になった呼び出し
    Reserved --> [*]: 取り下げ 離脱 回収
    Stopping --> Held: 全員が止まり排他テストの机も空き ひとり占めを渡す
    Stopping --> [*]: 取り下げ 離脱 回収
    Held --> [*]: 返す
```

- 段は状態に書かない。`load_phase` が「候補のほかに、作業中でなく、停止要請の理由の `by` が候補の参加者が居る」なら停止の段、居なければ予約の段と答える。
- 停止の段の間、新しいマージは始まらないので、マージの机の持ち主は現れない。排他テストの机を持てるのは停止要請中の者だけで、その者が居る限り停止の段の根拠が残る。だから停止の段は、ひとり占めが渡るか申し込みが消えるまで続く（Requirement 2.4）。根拠が全員 `leave` で消えた場合も、そのとき排他テストの机は空いているので、同じ呼び出しで停止の段へ戻る。
- `unstop` は根拠の `stop_reason` を消す。ここだけは `Unstop` の枝が、取り消す前に段を求めて覚え、取り消した後に出し直す（Requirement 6.4）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 満ちていなければ誰も止めない | Replan | `load_phase`・`blockers` | 番の決め直し（予約の段） |
| 1.2 | 予約の段の新しい参加者も止めない | Replan | `replan` | 同上 |
| 1.3 | 待たれている間は新しいマージを始めない | Replan | `grant_merges` を呼ぶ条件（今のまま） | 同上 |
| 1.4 | 申し込んだ本人の状態を変えない | Replan・request | 再開から候補を除く | 同上 |
| 1.5 | 候補の 1 つだけが進む | Phase | `load_phase`（最も早い 1 つ） | 段の移り |
| 2.1 | 満ちた呼び出しの中で停止の段へ | Replan | `replan` は全コマンドの後に走る | 番の決め直し |
| 2.2 | 申し込みの時点で満ちていれば直ちに | Replan | 同上 | 同上 |
| 2.3 | 停止の段の新しい参加者には出す | Replan | `ask_to_stop` | 同上 |
| 2.4 | 停止の段から予約の段へ戻さない | Phase・Unstop | `load_phase` の式・`Unstop` の出し直し | 段の移り |
| 2.5 | 停止要請を受ける相手は今と同じ | Replan | `need_stop`（今のまま） | — |
| 3.1 | 全員が止まったら一度に渡す | Grant | `grantable`（場面 `Stopping`） | 番の決め直し |
| 3.2 | 停止の段の排他テストの机は停止要請中の者へ | Grant | `grantable`（場面 `Stopping`） | 同上 |
| 3.3 | 止まった者の、ひとり占めを含まない申し込みに渡さない | Grant | `grantable`（今のまま） | — |
| 4.1 | 早く並んだ申し込みには早い順に渡す | Grant・Replan | `grantable`（場面 `Reserved`）・予約の段の 1 度目の渡し | 番の決め直し |
| 4.2 | 後に並んだ申し込みには渡さない | Grant | `grantable`（場面 `Reserved`） | 同上 |
| 4.3 | マージの机の持ち主の借り直し | Grant | `holds_merge` の例外（今のまま） | 同上 |
| 4.4 | 排他テストの机で停止要請を出さない | Grant | `grant_one` は停止要請に触らない | — |
| 5.1 | 先に机を受ける者は 3 つに限る | Grant | 場面ごとの但し書きの表 | 同上 |
| 5.2 | `merged` の呼び出しで停止の段へ・マージの番は出さない | Replan | `replan` | 同上 |
| 5.3 | 困りごとの順を写した常時テスト | Tests | `plan_phase_tests.rs` | — |
| 6.1 | 予約の段の候補が消えた | Replan | 次の候補を同じ式で扱う | 段の移り |
| 6.2 | 停止の段の候補が消え、次が無い | Replan | 候補なしの枝（今のまま） | 同上 |
| 6.3 | 停止の段の候補が消え、次が在る | Replan・ask_to_stop | 付け替え・再開 | 番の決め直し |
| 6.4 | 停止の段の `unstop` は出し直す | Unstop | `Unstop` の枝 | 段の移り |
| 6.5 | 予約の段の `unstop` は出し直さない | Unstop | 同上 | 同上 |
| 6.6 | 頼まれていない「止まった」 | — | `Stopped` の枝（今のまま） | — |
| 7.1 | コマンド・引数・終了コードを変えない | — | `cli_args.rs`（変えない） | — |
| 7.2 | スキルが読む出力の綴りを変えない | — | `cli.rs`・`wait.rs`（変えない） | — |
| 7.3 | `queued test,sole pos=<n>` | — | `cli.rs` の `result_line`（変えない） | — |
| 7.4 | 段の移りを申し込んだ本人へ出さない | — | `wait::judge`（変えない） | — |
| 7.5 | 端末の文は ASCII だけ | Status | `render_terminal`（`escape_path` を通す） | — |
| 8.1 | 版 2 をそのまま読み書き | Phase | 状態の型を変えない | — |
| 8.2 | 停止要請が出ていれば停止の段 | Phase | `load_phase` の式 | 段の移り |
| 8.3 | 出ていなければ予約の段・満ちれば進む | Phase・Replan | 同上 | 同上 |
| 8.4 | 古い実行ファイルの書き直しの後も同じ決まり | Phase | 同上 | 同上 |
| 8.5 | 列挙に値を足さない | — | `state.rs` を変えない・`StopPhaseStarted` はログだけ | — |
| 8.6 | 入れ替えの間の古い決まり・手引き 3 節 | Phase・Doc | `load_phase` の式・手引き | — |
| 9.1 | `status` に段を示す | Status | `impl:` の行の `phase=` | — |
| 9.2 | `status.md` に段と待つ相手 | Status | `blockers` | — |
| 9.3 | 停止の段へ進んだことをログへ | Replan | `Event::StopPhaseStarted` | 番の決め直し |
| 10.1 | 手引きの書き直し | Doc | `doc/impl-watch.md` | — |
| 10.2 | 手引き 6 節の表示の説明 | Doc | 同上 | — |
| 10.3 | 決定論の常時テスト | Tests | 兄弟のテストファイル | — |
| 10.4 | 依存を足さず 1 クレートで | — | `Cargo.toml` を触らない | — |

## Components and Interfaces

| Component | 置き場所 | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|----------|--------|--------------|------------------|-----------|
| Phase | `plan_turns.rs` | 候補の段と待つ相手を求める | 1.1, 1.5, 2.4, 8.1〜8.4, 8.6, 9.2 | `state.rs`（P0） | Service |
| Replan | `plan_turns.rs` | 段ごとに停止要請・付け替え・再開・渡しを決める | 1.1〜1.4, 2.1〜2.3, 2.5, 5.2, 6.1〜6.3, 9.3 | Phase（P0）・Grant（P0） | Service・State |
| Grant | `plan_turns.rs` | 場面ごとに排他テストの机とひとり占めを渡す | 3.1〜3.3, 4.1〜4.4, 5.1 | Phase（P0） | Service |
| Unstop | `plan.rs` | 停止の段の取り消しの後に出し直す | 2.4, 6.4, 6.5 | Phase（P0）・`ask_to_stop`（P0） | Service |
| StopPhaseStarted | `plan.rs` | 停止の段へ進んだことをログへ | 9.3 | `store.rs` の `write_line`（P1・変えない） | Event |
| Status | `status.rs` | 要約と読み物に段と待つ相手を出す | 7.5, 9.1, 9.2 | Phase（P0） | Service |
| Doc | `doc/impl-watch.md`・`kiro-watch-clear/SKILL.md` | 手引きと書き写しを新しい順へ | 8.6, 10.1, 10.2 | — | — |
| Tests | `plan_phase_tests.rs` ほか | 決定論の常時テスト | 5.3, 10.3 | `plan_test_support.rs`（P0） | — |

### 判断の核（`plan_turns.rs`）

#### Phase（段と待つ相手）

| Field | Detail |
|-------|--------|
| Intent | 待たれている候補の申し込みの段と、予約の段の候補を待たせている相手を、状態を読むだけで求める |
| Requirements | 1.1, 1.5, 2.4, 8.1, 8.2, 8.3, 8.4, 8.6, 9.2 |

**Responsibilities & Constraints**
- 段を状態に書かない。同じ状態なら、新旧どちらの実行ファイルが書いたものでも同じ段を返す。
- 候補は今の `candidate` と同じ（ひとり占めの持ち主、居なければ `request_order` で最も早いひとり占めを含む申し込み）。持ち主が居るときと、ひとり占めを含む申し込みが無いときは段を持たない（`None`）。
- 進める条件（「blockers が空」）はここにだけ書き、`replan` と表示の両方が読む。

**Contracts**: Service [x]

##### Service Interface

```rust
/// ひとり占めを含む申し込みの段（状態には書かず、呼ぶたびに求める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadPhase {
    Reserved,
    Stopping,
}

/// 待たれている候補の申し込みと段。ひとり占めの持ち主が居るか、ひとり占めを含む申し込みが
/// 無ければ `None`。
pub fn load_phase(state: &State) -> Option<(&DeskRequest, LoadPhase)>;

/// 候補を停止の段へ進ませない相手。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blockers<'a> {
    /// 排他テストの机の持ち主（候補が排他テストの机を含むときだけ）。
    pub test: Option<&'a str>,
    /// 持ち主の居るマージの机（リポジトリ, 持ち主）。リポジトリの昇順。
    pub merges: Vec<(&'a str, &'a str)>,
}

impl Blockers<'_> {
    /// 進める条件が満ちている。
    pub fn is_clear(&self) -> bool;
}

pub fn blockers<'a>(state: &'a State, request: &DeskRequest) -> Blockers<'a>;
```

- `load_phase` の式: 候補を `c` として、`c` のほかの参加者のうち、状態が「作業中」でなく、`stop_reason.by == c` の者が 1 人でも居れば `Stopping`、居なければ `Reserved`。`c` 自身の状態と理由は見ない（`c` は前の負荷テストのために止まっていることがある）。
- `blockers` の `test` は `request.desks.has_test()` のときだけ `state.test` の持ち主を入れる。`--desk sole` の候補は排他テストの机を待たない（持ち主には停止要請が届き、止まれば机が空く）。
- Invariants: `replan` の後の状態で `load_phase` が `Reserved` を返すなら、`blockers(…).is_clear()` は偽で、候補のほかに作業中でない参加者は居ない。`Stopping` を返すなら、候補のほかの作業中でない参加者の `by` は全員 `c` である。全探索の不変の検査がこれを見る。

#### Replan（番の決め直し）

| Field | Detail |
|-------|--------|
| Intent | 段ごとに、停止要請・理由の付け替え・再開・渡しを決める。何度呼んでも同じ結果になる |
| Requirements | 1.1, 1.2, 1.3, 1.4, 2.1, 2.2, 2.3, 2.5, 5.2, 6.1, 6.2, 6.3, 9.3 |

**Responsibilities & Constraints**
- 入口は今の `replan(state, now, events)` のまま（呼び手とテストの支えを変えない）。
- 手順（「System Flows」の図）:
  1. `load_phase` が `None`: 今どおり。持ち主が居れば、走っている印が無いときだけ `ask_to_stop` を呼び、場面 `Held` で渡す。持ち主も申し込みも無ければ全員を再開（`no-sole`）し、場面 `Free` で渡してからマージの番を出す。
  2. `Stopping`: `ask_to_stop` を呼び、場面 `Stopping(c)` で渡す。
  3. `Reserved`: 場面 `Reserved(c)` で渡す。続けて `blockers` が空なら `Event::StopPhaseStarted { id: c }` を出し、`ask_to_stop` を呼び、場面 `Stopping(c)` で渡す。空でなければ、`c` のほかの「作業中」でない参加者を全員再開（訳 `load-reserved`）し、場面 `Reserved(c)` でもう一度渡す。
- 候補が在る間はマージの番を出さない（1.3・5.2）。今の `if candidate.is_none()` のまま。
- `c` 自身は再開しない（1.4。`c` は番が来たときに今どおり `sole-granted` で戻る）。

##### `ask_to_stop` の変更（付け替えを含める）

```rust
/// 候補のための停止要請: 止まる必要のある参加者のうち「作業中」の者に停止要請を出し、
/// 候補のほかの「作業中」でない参加者の理由を候補へ付け替える。
pub(super) fn ask_to_stop(state: &mut State, candidate: &str, purpose: &str, now: u64, events: &mut Vec<Event>);
```

- 停止要請の出し方は今と同じ（相手は `need_stop`・2.5）。
- 付け替え: 候補のほかの「作業中」でない参加者で、`stop_reason` が無いか `by != candidate` の者の `stop_reason` を `{ by: candidate, purpose }` に置き換える。状態（停止要請中・止まった）と `since` は変えないので、走っている待ち（`stopped --wait`・見張り）は終わらない。出来事は出さない（変化はログの `StopPhaseStarted` と `status.md` の stop reason の欄で読める）。
- 付け替えは、止まる必要の無い参加者（マージの机を持つ・待つ者）にも掛ける。掛けないと、前の候補の印の残る者が、後で別の候補が選ばれたときに誤って停止の段の根拠になる。
- 手で直した状態ファイルの、理由の無い停止要請も同じ扱いになる（停止の段では付け替えられ、予約の段では再開される）。`wait.rs` の `?` の表示は今のまま残る。
- `Held` の場面でも同じ関数を使う。新しい実行ファイルだけが書いた状態では、持ち主のための停止要請は全員 `by` が持ち主なので、付け替えは起きない。古い実行ファイルが書いた状態（止まった者の `by` が前の候補のまま）では、1 度だけ付け替わる。害は無い。

**Contracts**: Service [x] / State [x]

##### State Management
- 状態の型は変えない。段の根拠は `Participant::status` と `Participant::stop_reason.by` だけ。
- 固定点: 予約の段で `blockers` が空なら同じ呼び出しで停止の段へ進むので、`replan` の後に「予約の段で条件が満ちている」状態は残らない。停止の段の 2 度目の `ask_to_stop` は、付け替える相手も停止要請を出す相手も居ないので何も変えない。

#### Grant（場面ごとの渡し方）

| Field | Detail |
|-------|--------|
| Intent | 場面ごとに、排他テストの机だけの申し込みとひとり占めを含む申し込みへ渡せるかを決める |
| Requirements | 3.1, 3.2, 3.3, 4.1, 4.2, 4.3, 4.4, 5.1 |

```rust
/// 番の決め直しの中の場面（状態には書かない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turn<'a> {
    /// 候補が無い。
    Free,
    /// ひとり占めの持ち主が居る。
    Held,
    /// 候補の申し込みが予約の段。
    Reserved(&'a str),
    /// 候補の申し込みが停止の段。
    Stopping(&'a str),
}

fn grant_one(state: &mut State, turn: Turn<'_>, now: u64, events: &mut Vec<Event>) -> bool;
fn grantable(state: &State, request: &DeskRequest, turn: Turn<'_>) -> bool;
```

渡せる条件（どの場面でも、`test` を含む申し込みは排他テストの机が空いていることが前提）:

| 場面 | 排他テストの机だけの申し込み | ひとり占めを含む申し込み |
|------|------------------------------|--------------------------|
| `Free` | 申し込んだ者が「止まった」でない（今のまま） | — （申し込みが無い） |
| `Held` | 今のまま（止まったでなく、かつ、ひとり占めを含む申し込みが無いか、停止要請中か、マージの机の持ち主） | 渡さない（持ち主が居る） |
| `Reserved(c)` | 止まったでなく、かつ（`request_order` で `c` より前に並ぶ、またはマージの机の持ち主） | 渡さない（停止の段を経てから渡す） |
| `Stopping(c)` | 止まったでなく、かつ（停止要請中、またはマージの机の持ち主） | `c` だけ。マージの机に持ち主が居なく、`need_stop` の全員が「止まった」 |

- 「`c` より前」は秒でなく `request_order` の中の位置で比べる（同じ秒は行列の前が先・`pos=` と同じ順）。
- `Stopping` の但し書きの「マージの机の持ち主」は、新しい実行ファイルだけが書いた状態では起きない（停止の段へ進むのはマージの机が空いたときだけで、その後マージは始まらない）。古い実行ファイルは、マージの机の持ち主が居ても直ちに停止要請を出す。その状態を停止の段として読む（8.2）ときに、マージの机の持ち主が全体テストを回せないと `merged` が呼べず、ひとり占めが永く渡らない。だから今の但し書きのまま残す（5.1 の (b) に当たる）。
- `grant_one` は停止要請に触らない（4.4）。止まった一覧は今どおり `need_stop`（3.1）。

**Implementation Notes**
- `Held` と `Stopping` の排他テストの机の条件は、今の `grantable` の式と同じになる。新しく書くのは `Reserved` の行と、ひとり占めを `Stopping(c)` に限る条件だけである。
- 予約の段でひとり占めを渡さないので、ひとり占めは必ず `StopPhaseStarted` の後に渡る（止める相手が 0 人でも、同じ呼び出しの中で段を通ってから渡る）。

### 停止要請の取り消し（`plan.rs` の `Command::Unstop`）

| Field | Detail |
|-------|--------|
| Intent | 停止の段で `unstop` が呼ばれたら、取り消してから同じ呼び出しで出し直す |
| Requirements | 2.4, 6.4, 6.5 |

- 取り消す前に `load_phase(state)` を求め、`Stopping` なら候補の識別と内容を覚える。今どおり全員（または名指しの 1 人）を `back_to_work` で戻し、覚えていれば `turns::ask_to_stop` を呼ぶ。覚えた値は状態に残さない。
- これで、排他テストの机が停止要請中の者へ貸し出されている間（`blockers` が空でない間）の `unstop` でも、停止の段が崩れない。出来事は今と同じく `Unstopped` の後に `StopRequested` が並ぶ。
- 予約の段では候補のための停止要請が無いので、出し直さない（6.5）。持ち主のための停止要請（`Held`）の出し直しは、今どおり続く `replan` が行う。
- 結果の行 `unstopped n=<数>` は今のまま（`Unstopped` の数）。

### 出来事（`plan.rs` の `Event`）

```rust
/// 候補の申し込みが停止の段へ進んだ。`id` は候補（申し込んだ者）。
StopPhaseStarted { id: String },
```

- `Event` は状態ファイルへ書かない。`store.rs` の `write_line` が `[store] state changed` の行に `Debug` の綴りで載せるので、ログの時刻とともに残る（9.3）。`Recent` と `RecentKind` には足さない（8.5）。
- 予約の段の再開は、今ある `Event::Resumed` を訳 `load-reserved` で使う。

### 表示（`status.rs`）

| Field | Detail |
|-------|--------|
| Intent | 要約と読み物に、候補の段と予約の段の待つ相手を出す |
| Requirements | 7.5, 9.1, 9.2 |

- 端末の要約: `impl:` の行の末尾に ` phase=<段>` を足す。段は `load_phase` が `None` なら `none`、`Reserved` なら `reserved`、`Stopping` なら `stopping`。ほかの行・項目・並びは変えない。空の状態の行は `impl: riding=0 sole=none queue=none phase=none` になる。
- 読み物の「Desk requests」: ひとり占めを含む申し込みの行の括弧の中に、段と待つ相手を足す。排他テストの机だけの申し込みの行は変えない。

| 申し込み | 行の形 |
|----------|--------|
| 候補・予約の段 | `L test,sole (requested <UTC>; phase: reserved; waiting for: test V, merge r1 M): <内容>` |
| 候補・予約の段・待つ相手なし | `…; phase: reserved; waiting for: none): …`（`replan` の後には残らないが、表示は決めておく） |
| 候補・停止の段 | `L test,sole (requested <UTC>; phase: stopping): <内容>` |
| 候補でない（後ろに並ぶ） | `K sole (requested <UTC>; phase: reserved; waiting for: turn of L): <内容>`（`L` は候補か、ひとり占めの持ち主） |

- 待つ相手の並びは、排他テストの机の持ち主（`test <識別>`）、続けてマージの机（`merge <リポジトリ> <識別>`・リポジトリの昇順）。どれも `blockers` から作る。
- 停止の段へ進んだ時刻は状態に持たないので、読み物には出さない。時刻はログの `StopPhaseStarted` の行で読む。

### 手引きの直し（`doc/impl-watch.md`）

| 箇所 | 直す中身 |
|------|----------|
| 1 節の用語（ひとり占め） | 予約の段と停止の段を足す |
| 決まり 3・6・8・9 | 停止要請は進める条件が満ちてから出る・予約の段の排他テストの机は早く並んだ申し込みとマージの机の持ち主へ・停止の段は停止要請中の者へ |
| 57 行目の段落 | 待ち合う輪が生まれないことに加え、負荷テストより先に排他テストの机を受ける者が 3 つ（早く並んだ申し込み・マージの机の持ち主・停止の段の停止要請中の者）と `loadrunning` に限られること |
| 59 行目の段落 | 停止要請が出ない相手に「予約の段の間は誰にも出ない」を足す |
| 3 節（更新） | 入れ替えの後も、古い実行ファイルの待ち・見張りが残る間は、古い決まりで直ちに停止要請が出ること。状態は壊れず、新しい順は古い待ち・見張りが全部終わってから効くこと |
| 4 節の流れ 4・6 | 申し込みは予約の段で並び、停止要請は条件が満ちてから届くこと |
| スキルからの呼び方の表 | 負荷テストの行の説明を予約の段・停止の段に合わせる（呼び方は変えない） |
| `unstop` の説明 | 停止の段なら同じ呼び出しで出し直す・予約の段なら出し直さない |
| 6 節「状態を見る」 | `phase=` の項目と `status.md` の段・待つ相手の読み方。要約の例を直す |
| 6 節「排他テストの机の番が来ない」 | 予約の段で後ろに並んだ申し込みは、ひとり占めの番が済むまで待つこと |
| 6 節「止まっている間に停止要請が出し直された」・`cancel` の注意 | 停止の段の候補が消えて次の候補が在るとき、条件が満ちていれば止まったまま理由が付け替わり、満ちていなければ再開すること |

`.claude/skills/kiro-watch-clear/SKILL.md` の 38 行目の書き写しは `impl: riding=0 sole=none queue=none phase=none` に直す。

## Data Models

### Domain Model

- 状態ファイルの型・項目・列挙・版（2）は変えない（8.1・8.5）。
- 段は `State` から求める値で、次の 3 つだけを読む: `sole`（持ち主の有無）、`requests` の並び（候補）、参加者の `status` と `stop_reason.by`（根拠）。
- 進める条件は `merge` の各机の `holder` と `test` の持ち主（候補が `test` を含むときだけ）を読む。

### 新旧の実行ファイルの読み書き

| 書いた実行ファイル | 状態 | 新しい実行ファイルの読み方 |
|--------------------|------|----------------------------|
| 古い | 候補のための停止要請中・止まったの者が居る | 停止の段（8.2）。マージの机の持ち主が居ても止まった者はそのまま。持ち主は排他テストの机を借りられ、`merged` の後に渡る |
| 古い | 停止要請が無い | 予約の段。条件が満ちていれば同じ呼び出しで停止の段へ（8.3） |
| 新しい | どちらでも | 古い実行ファイルは段を知らないので、次の一回りで直ちに停止要請を出しうる（8.6）。項目も値も増えていないので、退避は起きない |

## Error Handling

- 新しい失敗の道は無い。`Verdict::NotApplied` の文も今のまま（6.6 の `not asked to stop` を含む）。
- 状態ファイルの形の誤りの扱い（退避・`VersionMismatch`）は変えない。この spec は列挙に値を足さないので、古い実行ファイルが新しい状態を形の誤りと見ることは無い。

## Migration Strategy

- 入れ替えは今どおり `tools/impl-watch-install.ps1` で行う。版を上げないので、置いた後の `status` は `state file version mismatch` を出さず、`clear` は走らない。
- 入れ替えの間は、古い実行ファイルの待ち・見張りの一回り（約 30 秒ごとの `tick`）が古い決まりで停止要請を出しうる。新しい実行ファイルはそれを停止の段として読み、状態を壊さない。新しい順が効くのは古い待ち・見張りが全部終わってからで、これを手引き 3 節に書く。
- 戻すときは古い実行ファイルを置き直すだけでよい（状態の形が同じなので、そのまま読める）。

## Testing Strategy

テストはどれもファイル・時計・プロセスに触らない決定論の常時テストで、`plan_test_support.rs` の支え（`run`・`state_with`・`queue_load`・`hold_test`・`hold_merge`・`stop_for` など）で状態を組む。テストの名前とコメントに spec の名前・要件の番号・タスクの番号を書かない（CLAUDE.md の「Comments」）。

### 新しいテスト（`plan_phase_tests.rs`）

| テスト（名前は案） | 確かめること | 要件 |
|--------------------|--------------|------|
| `a_load_request_behind_a_busy_test_desk_asks_nobody_to_stop` | 排他テストの机の持ち主が居る間の `test,sole` は `queued`・停止要請の出来事なし・申し込んだ本人の状態も変わらない | 1.1, 1.4 |
| `a_load_request_behind_a_merge_holder_asks_nobody_to_stop` | マージの机の持ち主とマージ待ちが居る間も同じ。新しいマージの番も出ない | 1.1, 1.3 |
| `a_participant_who_joins_during_the_reserved_phase_is_not_asked_to_stop` | 予約の段の `watch` での参加は停止要請を受けない。停止の段なら受ける | 1.2, 2.3 |
| `only_the_earliest_load_request_moves_on` | 2 つ目の負荷テストの申し込みは予約の段のまま | 1.5 |
| `the_stop_requests_go_out_in_the_call_that_clears_the_last_blocker` | 返す・`merged`・止まった・取り下げ・離脱・回収（`tick`）・`clear --repo`・申し込みの各呼び出しで、`StopPhaseStarted` と停止要請が同じ呼び出しに出る（表で回す）。「止まった」の場合だけは、新しい実行ファイルの予約の段に停止要請中の者が居ないので、古い決まりで書かれた状態（ひとり占めの持ち主のための停止要請が残る形など）を手で組む | 2.1, 2.2, 9.3 |
| `a_sole_only_load_request_does_not_wait_for_the_test_desk` | `--desk sole` は排他テストの机の持ち主が居ても進み、その持ち主に停止要請が届き、止まれば渡る | 2.1, 3.1 |
| `the_stop_phase_survives_a_stop_requested_participant_borrowing_the_test_desk` | 停止要請中の者が排他テストの机を借りても段は崩れず、返して止まったら渡る | 2.4, 3.1, 3.2 |
| `earlier_test_requests_take_the_freed_test_desk_before_the_load_request_moves_on` | 早く並んだ排他テストの机の申し込みが先に受け、候補は予約の段に残る。同じ秒は行列の前が先 | 4.1, 5.1 |
| `later_test_requests_wait_until_the_load_turn_is_over` | 後に並んだ申し込みは、ひとり占めが返るか候補が消えるまで受けない | 4.2 |
| `a_merge_holder_borrows_the_test_desk_again_and_again_during_the_reserved_phase` | マージの机の持ち主は何度借り直しても受け、停止要請は出ない | 4.3, 4.4 |
| `the_incident_order_grants_the_load_test_right_after_merged` | 困りごとの順（排他テストの机の持ち主の走行中の申し込み → マージの机の持ち主とマージ待ちの間の申し込み → 持ち主の借り直し 5 回 → `merged`）を写し、`merged` の呼び出しで停止の段へ進み、マージ待ちには番が出ず、全員が止まったら渡る | 5.1, 5.2, 5.3 |
| `a_reserved_load_request_that_goes_away_changes_nobody` | 予約の段の候補の取り下げ・離脱・回収で、ほかの参加者の状態が変わらず、次の候補が同じ決まりで扱われる | 6.1 |
| `the_next_load_request_keeps_the_stopped_when_it_can_move_on` | 停止の段の候補が消え、次の候補の条件が満ちていれば、止まった者は止まったまま理由が次の候補へ付け替わる | 6.3 |
| `the_next_load_request_resumes_the_stopped_when_it_cannot_move_on` | 満ちていなければ、候補のほかの作業中でない者が `load-reserved` で再開する。候補自身は止まったまま | 6.3, 1.4 |
| `unstop_during_the_stop_phase_asks_again_even_while_the_test_desk_is_lent` | 排他テストの机が停止要請中の者に貸されている間の `unstop` でも、同じ呼び出しで出し直す | 6.4 |
| `unstop_during_the_reserved_phase_asks_nobody` | 予約の段の `unstop` は出し直さない | 6.5 |
| `a_state_with_stop_requests_from_the_old_rules_is_the_stop_phase` | 古い決まりで書かれた状態（候補のための停止要請中・止まった・マージの机の持ち主あり）を停止の段として扱い、停止要請を取り消さない。持ち主は排他テストの机を借りられる | 8.2, 8.4, 8.6 |
| `a_state_without_stop_requests_is_the_reserved_phase_and_moves_on_when_clear` | 停止要請の無い状態は予約の段。条件が満ちていれば次の呼び出し（`tick`）で停止の段へ進む | 8.3, 8.4 |

### 直す既存のテスト

| ファイル | テスト | 直し |
|----------|--------|------|
| `plan_stop_tests.rs` | `merge_holders_and_merge_waiters_are_not_asked_to_stop_and_the_grant_waits_for_merged` | マージの机の持ち主が居る間は停止要請が出ず、`merged` の呼び出しで出る筋へ |
| 同 | `a_queued_load_test_keeps_everyone_stopped_and_takes_the_desk_next`・`a_load_request_from_a_stopped_participant_does_not_hold_back_the_candidate` | 次の候補へ移る呼び出しに `StopPhaseStarted` が並び、止まった者の理由が次の候補へ付け替わる |
| 同 | `unstop_is_followed_by_new_stop_requests_while_a_load_test_without_the_mark_is_wanted` | 停止の段の出し直しを `Unstop` の枝が行う形に合わせて期待を確かめる |
| 同 | 申し込みで直ちに停止要請が出ることを確かめるテスト全部 | 条件が満ちている場合は `StopPhaseStarted` を期待に足す |
| `plan_turns_tests.rs` | `while_a_load_test_waits_the_test_desk_goes_only_to_the_asked_and_merge_holders`・`a_later_test_request_of_a_merge_holder_overtakes_a_waiting_load_test`・`test_and_sole_get_nothing_while_the_sole_desk_cannot_be_granted` | 予約の段と停止の段で場合を分ける |
| `plan_liveness_tests.rs` | `overlapping_scene` と `merge_holder_test_load_wait_and_stop_requested_ui_test_all_drain` | U は予約の段では作業中のまま。L・U・M のどの順でも渡る順は M → U → L（M の借り直し → `merged` で停止の段 → U は停止要請中で受ける → L） |
| 同 | 全探索の字母 | `Command::Unstop { id: None }` と参加者ごとの `leave` を足す（36 → 40 手）。新しい `Unstop` の枝・根拠の参加者の離脱で停止の段が崩れる道・各段での参加後の振る舞いを、固定点・段の不変・協力的に空になることの検査に通す |
| 同 | `bare`・`key_as`・`check_invariants` | `bare` は `stop_reason.purpose` だけ空にして `by` を残す。`key_as` に参加者ごとの `by` の符号（入れ替えに従う・無ければ `-`）を足す。`check_invariants` に Phase の不変（予約の段なら進める条件が満ちていない・候補のほかに作業中でない者が居ない／停止の段なら候補のほかの作業中でない者の `by` が全員候補）を足す |
| `status_tests.rs`・`cli_commands_tests.rs` | `impl:` の行と Desk requests の期待 | ` phase=…` と段・待つ相手を足す。新しく、予約の段（待つ相手あり）・停止の段・候補でない申し込みの 3 つの表示を確かめる |

### 全探索の所要時間

- 鍵に `by` を足し、字母を 40 手へ増やすと到達する状態が増える（字母だけで深さ 6 で約 1.9 倍）。debug の `cargo test -p areka-impl-watch` で深さ 6 の所要時間を測り、`DEPTH` のコメントの数を測った値に直す。`by` を「候補か否か」の 1 ビットへ縮める形は採らない。走っている印つきの持ち主が居る間は、前の候補の印が残り、後でその識別が候補に戻ったときに段が変わるので、識別そのものが判断に効く。

### 実機テスト

- `tests/real.rs` の流れ ③（机もマージも空いた状態の `test,sole`）は条件が満ちているので、今の照合のまま通る見込み。
- 流れ ⑤（`clear_ends_every_running_wait_and_watch_with_3`）は、a がマージの机を持つ間に l が `test,sole` を申し込み、c の見張りが `stop requested by l` で終わることを確かめている。新しい順ではこれは予約の段で、c に停止要請は出ず、`watch_c.end()` は終わらない。予約の段で c が見張りのまま走っていることを確かめる形へ書き直す（`clear` が全部の待ちと見張りを 3 で終わらせる、という本題は変えない）。このテストは `#[ignore]` なので、ふだんの `cargo test` では赤にならない。実装では `--ignored` で回して確かめる。
- ほかに申し込みと同時の停止要請を前提にするテストが無いかは、実装の最初に `stop requested by`・`StopRequested`・`queue_load` を grep して洗い直す。
- 1 時間級の走りは使わない。

## 設計の討議で決めたこと

どれも状態の形と呼び方は変えない。

1. **`phase=` を常に出す**: `impl:` の行の末尾に、候補が無いときも `phase=none` を出す（`sole=none` と同じ書き方）。行の形が状態によって変わらない。`kiro-watch-clear/SKILL.md` の書き写しを同じコミットで直す。
2. **予約の段の再開から候補自身を除く**: Requirement 6.3 は候補のほかの参加者だけを再開させる（Requirement 1.4 に合わせる）。候補は番が来たときに今どおり `sole-granted` で戻る。
3. **停止の段でもマージの机の持ち主へ排他テストの机を渡す**: Requirement 3.2 の但し書きのとおり。古い実行ファイルが書いた状態（8.2）ではマージの机の持ち主が居る停止の段が起き、持ち主が全体テストを回せないと `merged` が呼べず、ひとり占めが永く渡らないからである。新しい実行ファイルだけが書いた状態では差は出ない。
4. **理由の付け替えは `by` と `purpose` を両方書き換え、参加者ごとの出来事は出さない**: 変化は `StopPhaseStarted` のログと `status.md` の stop reason の欄で読む。止まる必要の無い参加者（マージの机を持つ・待つ者）にも掛ける。前の候補の印が残ると、後で別の候補が選ばれたときに誤って停止の段の根拠になるからである。
5. **段は状態に持たない（ギャップ分析の案 A）**: 停止の段へ進んだ時刻は `status.md` に出さず、ログの `StopPhaseStarted` の行で読む。時刻を表示用の項目として足す案 C は、古い実行ファイルの書き直しで消えるので採らない。
6. **名前**: 出来事は `StopPhaseStarted`、予約の段の再開の訳は `load-reserved`、`status.md` の綴りは `phase: reserved|stopping` と `waiting for: test <識別>, merge <リポジトリ> <識別>`、候補でない申し込みは `waiting for: turn of <識別>`。
7. **前の候補が消えた直後の小さな入れ替え**: 予約の段の 1 度目の渡しは「止まった」の者を飛ばすので、前の候補が消えた直後の 1 回だけ、候補より早く並んだ申し込みどうしの机の順が入れ替わることがある（飛ばされた者は同じ呼び出しで再開し、2 度目の渡しで受ける）。負荷テストを追い越すことは無く、固定点を保つ形を優先して受け入れる。
