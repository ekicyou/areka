# Design Document: impl-watch-desk-before-stop

## Overview

**Purpose**: 負荷テストの申込者が排他テストの机を取り、その後で停止要請を出し、全員が止まったところで始める順に変える。排他テストの机を待っている参加者は、報告が無くても止まっていると数える。

**Users**: 同じマシンで実装の Claude セッションを並べて走らせる開発者と、そのセッションが使う。

**Impact**: `crates/areka-impl-watch` の番の決め直し（`plan_turns.rs`）が変わる。コマンド・引数・終了コード・状態ファイルの形（版 2）は変えない。手引きと 3 つのスキルの文を新しい順に合わせ、マージの直後に置き場所の実行ファイルを差し替える。

この文書では、L を先頭の負荷テストの申込者、L2 を 2 つ目の負荷テストの申込者、P を全体テストの申込者、M をマージの机の持ち主、S をひとり占めだけの申込者とする。「停止待ち」「予約の段」などの言葉は requirements.md の定義に従う。

### Goals

- 停止要請が出ている間は、必ず L が排他テストの机を持っている（古い実行ファイルが残した状態を除く）。
- 「止まっているか」を 1 つの関数で決め、停止要請・ひとり占めの渡し・`status`・`status.md` の全部がそれを使う。
- 申込者どうしが互いに待ち合って進まなくなる状態が無いことを、全部の状態をたどる常時テストで確かめる。
- 実行ファイルを差し替えても、走っているセッションの机・申し込み・待ちが残る。

### Non-Goals

- 机の種類、停止待ちとマージの机の持ち時間の上限、マシンをまたいだ貸し出し。
- 停止要請を受けた後、待ちのコマンドを走らせないまま落ちた参加者の自動の回収と、`clear` の動き。
- 参加していないプロセスの検出と停止。
- 新しいコマンド・引数・出来事・状態の項目。

## Boundary Commitments

### This Spec Owns

- 停止待ちの見分け方、「止まっている」の数え方、机を取る・停止要請を出す・ひとり占めを渡す順。
- 停止待ちの間の `return`・`stopped`・`unstop` の結果。
- 「停止要請中」「止まった」の参加者と、再開してから見張りを立て直すまでの「作業中」の参加者を、待ちのプロセスの有無で回収する条件。
- `status` の `impl:` の行の `waiting-for=` と、`status.md` の停止の段の「待っている相手」。
- `--help` の `request` と `stopped` の注記。
- `doc/impl-watch.md` と、`kiro-impl`・`kiro-complete`・`release` の、机を待つ間と止まっている間の文。
- この spec の PR をマージした直後の、実行ファイルの差し替え 1 回。

### Out of Boundary

- 状態ファイルの型・版・読み書き（`state.rs` は不変の決まりを書いた説明の 1 行だけを直す。`store.rs` は触らない）。
- 待ちの終わり方（`wait.rs`）とコマンドの入口（`cli.rs`）。今のコードのままで要件を満たす。
- マージの番の順、`loadrunning` の受け付けの条件、「作業中」の参加者を見張りの有無で回収する条件。
- `tools/impl-watch-install.ps1`。変えずに使う。
- `kiro-complete` の、差し替えと `merged` の決まりの文。この spec だけの例外として扱い、文は変えない。
- pasta のスキル。そろえる文を用意し、pasta のリポジトリの別の PR に渡す。

### Allowed Dependencies

- `plan_turns.rs` は `plan.rs` の `Event`・`Verdict`・補助の関数と、`state.rs` の型だけを使う。ファイル・時計・プロセス・`tracing` を使わない（`main_layering_tests.rs` が見張る）。
- `status.rs` は `plan.rs` が公開する読むだけの関数を使う。
- 本番のファイルの文字列リテラルは ASCII だけにする。
- クレートの依存は足さない。`Cargo.toml` と `Cargo.lock` は変わらない。

### Revalidation Triggers

- `counts_as_stopped` の条件を変えたとき: `kiro-impl`・`release`・手引きの「机を待つ間はビルドもテストもしない」の文を見直す。数え方は、この約束を前提にしている。
- `impl:` の行の項目を変えたとき: 手引き 6 節と `status_tests.rs`・`cli_commands_tests.rs` を直す。参加者も申し込みも無いときの行を変えるなら、`kiro-watch-clear/SKILL.md` の書き写しも直す。
- 待ちの終わりの行や `not applied: …` の文を変えたとき: areka と pasta のスキルを同時に直す。
- 状態ファイルに項目や値を足すとき: 古い実行ファイルが落とすか、壊れたファイルと見るので、混在の設計をやり直す。

## Architecture

### Existing Architecture Analysis

`plan::apply` が「回収 → コマンド → 番の決め直し」を 1 回の呼び出しで行う。番の決め直し（`replan`）は、同じ状態に何度呼んでも 1 回目と同じ結果になる。段は状態に書かず、`load_phase` が毎回求める。この作りをそのまま使う。

今のコードは、「止まっているか」を `grantable` と `ask_to_stop` が別々に決めている。`blockers` は停止の段へ進む前の相手だけを返し、停止の段で誰を待っているかを答える関数は無い。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Commands[plan.rs apply] --> Replan[plan_turns.rs replan]
    Commands --> GiveBack[plan_turns.rs give_back]
    Replan --> LoadPhase[load_phase]
    Replan --> AskToStop[ask_to_stop]
    Replan --> Grantable[grantable]
    LoadPhase --> StopWaiting[stop_waiting]
    GiveBack --> StopWaiting
    Commands --> StopWaiting
    Grantable --> Blockers[blockers]
    Replan --> Blockers
    Status[status.rs] --> Blockers
    Status --> LoadPhase
    Blockers --> Counts[counts_as_stopped]
    AskToStop --> Counts
```

- **停止待ちの表し方**: L の申し込みを待ち行列に残したまま、L を排他テストの机の持ち主にする。状態に印を足さない。古い実行ファイルがこの形を壊さないことは、置いてある実行ファイルで確かめてある（research.md 3 節）。
- **停止待ちの見分け**: `stop_waiting` だけが行う。`load_phase`・`give_back`・`Stopped`・テストがこれを使う。
- **止まっているかの決まり**: `counts_as_stopped` だけが持つ。停止要請を出す相手と、待っている相手（`blockers`）の両方がこれを使う。渡しの条件・`status`・`status.md` は `blockers` を読む。
- **増やすもの**: 判断の部分の関数 2 つと、`Blockers` の項目 1 つ。新しい型とファイルは、テストのファイル 1 つだけとする。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| CLI | Rust（edition 2024）・`areka-impl-watch` | 判断と表示の変更 | 依存を足さない（要件 10.4） |
| Data / Storage | `state.json` 版 2 | 変更なし | `clear` は要らない（要件 7.1） |
| Infrastructure | PowerShell 7・`tools/impl-watch-install.ps1` | 差し替え | 変更なし |

## File Structure Plan

### 新しいファイル

- `crates/areka-impl-watch/src/plan_take_tests.rs`: 机を取る順・止まっている数え方・停止待ちの間の出来事・2026-12-22 の順のテスト。`plan_turns.rs` から、兄弟のテストと同じ `#[path]` の形で読む。既存の `plan_phase_tests.rs`（790 行）と `plan_desk_tests.rs`（771 行）は 1,000 行の上限に近いので、足さない。

### Modified Files

判断と表示:

- `crates/areka-impl-watch/src/plan_turns.rs`: 下の「番の決め直し」の全部。
- `crates/areka-impl-watch/src/plan.rs`: `Stopped` と `Unstop` の枝。`reclaim` の条件。先頭の説明の決まり。
- `crates/areka-impl-watch/src/status.rs`: `waiting-for=` と、停止の段の「待っている相手」。
- `crates/areka-impl-watch/src/state.rs`: 不変の決まりの説明 1 行（待ち行列に居る識別は机を持たない。停止待ちの申込者だけは排他テストの机を持つ）。
- `crates/areka-impl-watch/src/cli_args.rs`: `--help` の注記 2 つ。

テスト:

- `plan_liveness_tests.rs`・`plan_phase_tests.rs`・`plan_stop_tests.rs`・`plan_turns_tests.rs`・`plan_desk_tests.rs`・`plan_reclaim_tests.rs`・`status_tests.rs`・`cli_commands_tests.rs`・`cli_args_tests.rs`（どれも `crates/areka-impl-watch/src/`）: 新しい順に合わせて期待を直す。
- `crates/areka-impl-watch/src/wait_tests.rs`: 停止待ちの間は待ちが終わらないことを足す。
- `crates/areka-impl-watch/tests/real.rs`: `a_sole_request_stops_the_others_and_return_resumes_them` に、机を取った記録の確かめを足す。

手引きとスキル:

- `doc/impl-watch.md`
- `.claude/skills/kiro-impl/SKILL.md`
- `.claude/skills/kiro-complete/SKILL.md`
- `.claude/skills/release/procedure.md`

`update` スキルは停止要請と負荷テストの文を持たないので変えない。

steering:

- `.kiro/steering/structure.md` の Impl Watch Crate の節: 「並べた机は全部そろったときに一度に渡る」を、負荷テストは排他テストの机を先に取る形に直す。

## System Flows

### 負荷テストの申し込みから終わりまで

```mermaid
stateDiagram-v2
    [*] --> Queued: request test,sole
    Queued --> Reserved: 先頭になった
    Reserved --> Stopping: 机が空き 先に通す申し込みが無い
    Stopping --> Running: 待っている相手が居なくなった
    Running --> [*]: return
    Stopping --> [*]: return cancel leave 回収
```

- `Reserved` の間は誰も止めない。`Stopping` へ進む呼び出しの中で、L が机を取り、続けて停止要請が出る。
- 机を取った時点で待つ相手が居なければ、同じ呼び出しで `Running` まで進む。
- ひとり占めだけの申し込み（S）は机を取らない。`Reserved` から `Stopping` へ進む条件も、停止の段で停止要請中の参加者へ排他テストの机を渡すことも今のままである。

### 1 回の番の決め直しの順

```mermaid
flowchart TB
    Start[replan] --> Sole{ひとり占めの持ち主が居る}
    Sole -->|はい| AskHeld[停止要請] --> GrantHeld[残りの申し込みを見る] --> End[終わり]
    Sole -->|いいえ| Head{先頭の申し込みが在る}
    Head -->|いいえ| Resume[全員を再開し 机とマージの番を渡す] --> End
    Head -->|はい| Phase{段}
    Phase -->|予約の段| Early[先に通す申し込みへ渡す] --> Clear{進める}
    Clear -->|いいえ| Back[先頭のほかを再開し もう一度渡す] --> End
    Clear -->|はい| Started[StopPhaseStarted] --> Take
    Phase -->|停止の段| Take{L が机を要り 机が空いている}
    Take -->|はい| Took[L を机の持ち主にする] --> Ask
    Take -->|いいえ| Ask[停止要請] --> GrantStop[渡せるならひとり占めを渡す] --> End
```

出来事の並びは `StopPhaseStarted` → `DeskGranted`（`desks: Test`）→ `StopRequested`（相手ごと）→ `DeskGranted`（`desks: TestSole`）になる。

## Requirements Traceability

| Requirement | Summary | Components | 確かめるテスト |
|-------------|---------|------------|--------|
| 1.1 | 机に持ち主が居る間は並ぶだけ | `replan` の予約の段・`blockers` | take・phase |
| 1.2 | 机を取ってから停止要請 | `replan` の机を取る段 | take・liveness |
| 1.3 | 机を取る前に停止要請を出さない | `ask_to_stop` の `ready` | liveness の出来事の検査 |
| 1.4 | 早い全体テストを先に通す | `grantable`（今のまま） | phase |
| 1.5 | M の全体テストを先に通す | `grantable`（今のまま） | phase |
| 1.6 | 停止待ちの間は机を貸さない | L が持ち主であること・`grantable` | take・liveness |
| 1.7 | 全員が止まった呼び出しで始める | `grantable`・`blockers` | take・liveness |
| 1.8 | L の状態は始まるときに戻す | `replan`・`grant_one` | take |
| 1.9 | ひとり占めだけの申し込みは今のまま | `load_phase`・`blockers`・`grantable` | phase・liveness |
| 2.1 | テスト要求をしている者を止まっていると数える | `counts_as_stopped` | take・liveness |
| 2.2 | その者に停止要請を出さない | `ask_to_stop` | take・liveness の出来事の検査 |
| 2.3 | 停止要請中の者の全体テストの申し込み | `request`（今のまま）・`counts_as_stopped` | take |
| 2.4 | 済んだ後に机が渡り作業中へ戻る | `replan`・`judge`（今のまま） | take・wait |
| 2.5 | 取り下げれば止まっていないものに戻る | `ask_to_stop`・`counts_as_stopped` | take |
| 2.6 | L2 の報告を待たない | `counts_as_stopped` | take・liveness |
| 2.7 | 後ろの S の報告を待たない | `counts_as_stopped` | take・liveness |
| 2.8 | 止まった者の全体テストは再開まで待つ | `grantable`（今のまま） | turns |
| 2.9 | S が先頭のときの数え方 | `counts_as_stopped` の `head` | take・liveness |
| 3.1 | M の終わりを待たずに机を取る | `blockers` の予約の段 | take・phase |
| 3.2 | M とマージ待ちに停止要請を出さない | `need_stop`（今の範囲のまま） | stop |
| 3.3 | テスト要求をしていない M が居れば始めない | `blockers` の停止の段 | take・liveness |
| 3.4 | 最後の M が済むか申し込んだ呼び出しで始める | `grantable`・`blockers` | take |
| 3.5 | 新しいマージの持ち主を作らない | `replan`（今のまま） | stop・phase |
| 4.1 | 取り下げ・離脱・回収 | `remove_from`（今のまま）・`replan` | take・reclaim |
| 4.2 | 停止待ちの `return` | `give_back` | take・wait |
| 4.3 | 次が無ければ全員を再開 | `replan`（候補なしの枝） | take |
| 4.4 | 次の負荷テストへ引き継ぐ | `replan`・`ask_to_stop` の付け替え | take・stop |
| 4.5 | 先に通す申し込みが在れば予約の段 | `replan` の予約の段 | phase |
| 4.6 | `unstop` の出し直し | `plan.rs` の `Unstop`・`ask_to_stop` | phase・stop |
| 4.7 | `loadrunning` を断る | `load_running`（今のまま） | take |
| 4.8 | 後から加わった者 | `replan`・`ask_to_stop` | stop・take |
| 4.9 | 2 つ目の負荷テストで L が替わらない | `load_phase` | take・liveness |
| 4.10 | L の「止まった」で机を失わない | `plan.rs` の `Stopped` | take |
| 4.11 | 始まった後の `return --desk test` を断る | `give_back` | turns |
| 4.12 | 待ちのプロセスが居ない者を外す | `reclaim` | reclaim・liveness |
| 4.13 | 待ちの記録が無い者は外さない | `reclaim` | reclaim |
| 5.1 | 呼び方と綴りを変えない | 全体・`cli_args.rs` | cli |
| 5.2 | 停止待ちの間は待ちが終わらない | `judge`（今のまま） | wait |
| 5.3 | `stopped:` の一覧 | `grant_one`・`need_stop` | take・wait |
| 5.4 | `--wait` なしの再申し込みは `queued` | `request`・`result_line`（今のまま） | cli |
| 5.5 | 端末の文は ASCII | `status.rs`・`cli_args.rs` | `main_layering_tests.rs` |
| 6.1 | 停止待ちの `status` | `status.rs` | status・cli |
| 6.2 | 始まった後の `status` | `status.rs`（今のまま） | status |
| 6.3 | 今の行を変えない | `status.rs` | status・cli |
| 6.4 | `status.md` の停止の段の相手 | `status.rs`・`blockers` | status |
| 6.5 | `status.md` の予約の段の相手 | `status.rs`・`blockers` | status |
| 6.6 | ログの 3 つの記録 | `Event::DeskGranted`・`Event::StopRequested` | take・real |
| 6.7 | `waiting-for=` | `status.rs`・`blockers` | status |
| 7.1 | 前の状態ファイルをそのまま使う | 型を変えない | store（今のまま） |
| 7.2 | 古い待ちが早く終わらない | 申し込みを残す表し方 | wait・research.md 3 節 |
| 7.3 | 持ち主の居ない停止の段を引き継ぐ | `load_phase`・`replan` の机を取る段 | 古い形のテスト |
| 7.4 | 机が貸されたままの停止の段を引き継ぐ | `load_phase`・`ask_to_stop` の `ready` | 古い形のテスト |
| 7.5 | 古い見回りが止めた P | `counts_as_stopped` | 古い形のテスト |
| 8.1 | 机を待つ間の動き | `kiro-impl` | 文の読み合わせ |
| 8.2 | 申し込みの前にビルドを終える | `kiro-impl` | 同上 |
| 8.3 | `kiro-complete` の番待ち | `kiro-complete` | 同上 |
| 8.4 | 待つ間の停止要請を報告しない | `kiro-impl`・`release` | 同上 |
| 8.5 | 負荷テストの前に `stopped` を呼ばない | `kiro-impl` | 同上 |
| 8.6 | 走行の前に見張りを立て直す | `kiro-impl`・`release` | 同上 |
| 8.7 | 止まっている間の動き | `kiro-impl` | 同上 |
| 8.8 | 準備の後に負荷テストを申し込む | `kiro-impl` | 同上 |
| 8.9 | pasta へ写せる文 | `kiro-impl` | 同上 |
| 9.1 | 手引きの全体 | `doc/impl-watch.md` | 同上 |
| 9.2 | 数え方と待つ間の約束 | `doc/impl-watch.md` 1 節・4 節 | 同上 |
| 9.3 | 更新のときの注意 | `doc/impl-watch.md` 3 節 | 同上 |
| 9.4 | 参加していないビルド | `doc/impl-watch.md` 1 節 | 同上 |
| 9.5 | `--help` の注記 | `cli_args.rs` | `cli_args_tests.rs` |
| 9.6 | 落ちた申込者の外し方 | `doc/impl-watch.md` 6 節 | 文の読み合わせ |
| 10.1 | 決定論のテスト | 「Testing Strategy」 | 全部の常時テスト |
| 10.2 | 2026-12-22 の順 | `plan_take_tests.rs` | take |
| 10.3 | 行き詰まりが無い | `plan_liveness_tests.rs` | liveness |
| 10.4 | 依存を足さない | `Cargo.toml` を触らない | `git diff` |
| 10.5 | どの順でも終わる・落ちた者が居ても終わる | `plan_liveness_tests.rs` | liveness |
| 11.1 | メインの作業コピーから差し替える | 「差し替え」の手順 2・3 | 手順の結果 |
| 11.2 | `status` を確かめる | 「差し替え」の手順 4 | 手順の結果 |
| 11.3 | `merged` の前に行う | 「差し替え」の順と例外 | 手順の結果 |
| 11.4 | `clear` を呼ばない | 「差し替え」の決まり | 手順の結果 |
| 11.5 | 失敗したとき | 「差し替え」の失敗の扱い | 手順の結果 |

表の「take」「phase」などは `plan_take_tests.rs`・`plan_phase_tests.rs` のように、`plan_` と `_tests.rs` を省いた名前である。「status」「cli」「wait」は `status_tests.rs`・`cli_commands_tests.rs`・`wait_tests.rs`、「real」は `tests/real.rs`、「古い形のテスト」は `plan_liveness_tests.rs` に足す 2 つ目の探索を指す。

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies |
|-----------|-------|--------|--------------|------------------|
| 番の決め直し（`plan_turns.rs`） | 判断 | 段・数え方・渡す順 | 1.1〜1.9, 2.1〜2.9, 3.1〜3.5, 4.1〜4.11, 5.3, 7.3〜7.5 | `state.rs`（P0） |
| コマンドの枝（`plan.rs`） | 判断 | `Stopped`・`Unstop` | 4.6, 4.10 | 番の決め直し（P0） |
| 表示（`status.rs`） | 表示 | 停止の段の相手 | 6.1〜6.5, 6.7 | `blockers`・`load_phase`（P0） |
| 注記（`cli_args.rs`） | 口 | `--help` | 9.5 | なし |
| スキルと手引き | 文書 | 待つ側の約束 | 8.1〜8.9, 9.1〜9.4, 9.6 | 道具の振る舞い（P0） |
| 差し替え | 運用 | 置き場所の exe | 11.1〜11.5 | `tools/impl-watch-install.ps1`（P0） |

### 判断

#### 番の決め直し（`plan_turns.rs`）

**Contracts**: Service [x] / API [ ] / Event [x] / Batch [ ] / State [x]

##### Service Interface

```rust
/// 停止待ちの申し込み（ひとり占めを含む申し込みのうち、申込者が排他テストの机を持つもの）。
pub(super) fn stop_waiting(state: &State) -> Option<&DeskRequest>;

/// 先頭の申し込みが `head` の机を求めている（持っている）とき、`id` を止まっていると数えるか。
fn counts_as_stopped(state: &State, id: &str, head: DeskSet) -> bool;

pub struct Blockers<'a> {
    pub test: Option<&'a str>,
    pub participants: Vec<&'a str>, // 足す項目
    pub merges: Vec<(&'a str, &'a str)>,
}
pub fn blockers<'a>(state: &'a State, request: &DeskRequest, phase: LoadPhase) -> Blockers<'a>;

pub(super) fn ask_to_stop(
    state: &mut State, candidate: &str, head: DeskSet,
    purpose: &str, now: u64, events: &mut Vec<Event>,
);

impl LoadPhase {
    pub const fn as_str(self) -> &'static str; // "reserved" / "stopping"
}
```

**`counts_as_stopped`**: 次のどちらかなら真とする。

1. 参加者の状態が「止まった」である。
2. その参加者の申し込みが待ち行列に在り、`head` が排他テストの机を含むか、その申し込みがひとり占めを含む。

`head` は、停止の段では先頭の申し込みの机、ひとり占めの持ち主が居る間は持ち主が持つ机とする。これで、負荷テストが先頭なら P・L2・S の全員が、S が先頭なら L と後ろの S だけが当てはまる（要件 2.1・2.6・2.7・2.9）。先頭が始まるまで机が渡らない申し込みを出した者、という要件の定義と同じである。

マージの机の持ち主にも同じ関数を使う。持ち主は常に「作業中」なので、当てはまるのは 2 だけである。この前提は、全探索の不変の検査で確かめる。

**`load_phase`**: ひとり占めの持ち主が居れば `None`。次に `stop_waiting` が在れば、その申し込みと停止の段を返す。どちらも無ければ今の決め方を使う。今の決め方（作業中でなく、停止要請の理由の主が先頭の申込者である参加者が居れば停止の段）は、古い実行ファイルが残した状態（要件 7.3・7.4）と、机を取らない S のために残す。`stop_waiting` を先に見るので、2 つ目の負荷テストの時刻が時計の戻りで早くなっても、L は替わらない（要件 4.9）。

**`blockers`**: 段ごとに、先へ進めない相手を返す。

| 段 | `test` | `participants` | `merges` |
|---|---|---|---|
| 予約の段・`test` を含む | 机の持ち主 | 空 | 空 |
| 予約の段・`sole` だけ | 空 | 空 | マージの机の持ち主（今のまま） |
| 停止の段 | 空 | 止まる必要があり、`counts_as_stopped` でない参加者 | `counts_as_stopped` でないマージの机の持ち主 |

`is_clear` は 3 つとも空のとき真とする。

**`replan`**: 「1 回の番の決め直しの順」の図のとおりとする。机を取る所の条件は「先頭の申し込みが排他テストの机を含み、机の持ち主が居ない」だけで、予約の段から進んだときも、古い実行ファイルが残した停止の段でも同じ文を通る。先頭が決まったら、先頭の申込者が「作業中」でないとき、その理由も先頭自身へ付け替える。前の候補の理由が残ると、先頭が取り下げた後に前の候補が申し込み直したとき、`load_phase` が停止の段と取り違え、早い全体テストの申し込みを追い越す（要件 1.4・1.5・4.5）。取るときは `TestHolder { granted: now }` を置き、申し込みは待ち行列に残し、`DeskGranted { desks: Test, stopped: [] }` を出す。

**`ask_to_stop`**: 新しい停止要請は、止まる必要があり `counts_as_stopped` でない「作業中」の者へ出す。`head` が排他テストの机を含むのに、先頭の申込者がまだ机を持っていなければ、新しい停止要請を出さない（要件 1.3）。この場合に当たるのは、古い実行ファイルが机を貸したまま残した停止の段だけである。すでに出ている停止要請の理由を先頭の申込者へ付け替えることは、机の有無によらず続ける。

**`grantable`**: ひとり占めを含む申し込みは、停止の段の先頭で、排他テストの机を含むなら自分が持ち主で、`blockers` が空のときに渡せる。排他テストの机だけの申し込みは、机が空いていることを確かめた後、今の条件で決める。

**`grant_one`**: 排他テストの机をすでに持っていれば、持ち主の記録を書き直さない。机の番の時刻は取った時刻のまま、ひとり占めの番の時刻は始まった時刻になる。`stopped` の一覧は今の `need_stop` のままとする。

**`give_back`**: 次の 2 つを変える。

- 呼んだ者が停止待ちなら、`--desk` の形によらず申し込みを消し、机を空け、`DeskReturned { desks: Test }` を出して `returned test` で終える。
- 2 つの机を持つ者が `--desk test` だけを返す呼び出しは、`loadrunning` の記録でなくても `a running load test returns test and sole together` で断る。

**Preconditions**: `state` は `apply` が渡す状態で、回収とコマンドの処理が済んでいる。

**Postconditions**: もう一度 `replan` を呼んでも状態も出来事も変わらない。

**Invariants**（全探索のテストが、到達した全部の状態で見る）:

- 待ち行列に居て机を持つのは、停止待ちの申込者だけである。
- 停止待ちの申込者とひとり占めの持ち主は、同時に居ない。
- 停止の段なら `blockers` は空でない。先頭が排他テストの机を含むなら、机に持ち主が居る。
- 予約の段なら `blockers` は空でなく、先頭のほかは全員「作業中」である。
- マージの机の持ち主は「作業中」である。

##### Event Contract

新しい出来事は足さない。`store.rs` が出来事を 1 件ずつ時刻つきで `impl-watch.log` へ書くので、要件 6.6 の 3 つは次の行で見分けられる。

| 起きたこと | 出来事 |
|---|---|
| L が机を取った | `DeskGranted { id: L, desks: Test, stopped: [] }` |
| 停止要請が出た | `StopRequested { id: 相手, by: L }` |
| L が始められるようになった | `DeskGranted { id: L, desks: TestSole, stopped: [...] }` |

#### コマンドの枝（`plan.rs`）

- `Stopped`: 呼んだ者が停止待ちなら、排他テストの机を空けない。
- `Unstop`: 停止の段の先頭の申し込みを丸ごと覚え、`ask_to_stop` へその机を渡す。予約の段で出し直さないことは今のまま。
- `Cancel`・`Leave`・回収は、申し込みと机の両方を外す今の処理（`erase`）で要件を満たす。
- `reclaim`: 「作業中」でない参加者について、今の状態に当てはまる待ちの記録（「止まった」なら `Resume`、机の申し込みが並んでいれば `Request`、マージの申し込みが並んでいれば `Merge`）だけを見る。1 件以上在り、どのプロセスも居らず、呼んだ本人でもなければ外す。ほかの種類の記録は見ない。終わった待ちが記録を消し損ねても、当てはまらないので、生きた参加者を外さない。
  - 殺された待ちの記録を消す今の処理は、同じ呼び出しでこの判定の後に行う。先に消すと見分けられなくなる。
  - 出来事と最近の出来事の訳は `wait absent` とし、見張りの `watch absent` と分ける。

### 表示（`status.rs`）

- 端末: 停止の段のときだけ、`impl:` の行の末尾に ` waiting-for=<識別>,<識別>…` を足す。`blockers` の参加者とマージの机の持ち主を合わせ、識別の昇順に並べ、重なりを除く。居なければ `none` とする。S が先頭の停止の段でも出す。
- `status.md`: 予約の段と停止の段の行を同じ形にする。

```text
impl: riding=2 sole=none queue=L phase=stopping waiting-for=a,m
test: holder=L queue=L

1. L test,sole (requested …; phase: stopping; waiting for: a, merge areka m): …
1. L test,sole (requested …; phase: reserved; waiting for: test v): …
```

- `test:` の行の `queue=` には、停止待ちの L も載せる。申し込みは実際に待ち行列に在り、`requests=` の数・`impl:` の `queue=`・`queued test,sole pos=1` と食い違わない。`holder` と `queue` の先頭が同じなら停止待ちであることを手引きに書く。
- `status.md` の排他テストの机の番の時刻は、机を取った時刻を示す。

### 注記（`cli_args.rs`）

終了コードの説明は今のままとし、前半だけを替える。

| コマンド | 新しい前半 |
|---|---|
| `request` | `queue one request for the listed desks; test,sole takes the test desk first, asks the others to stop, and is granted when all have stopped.` |
| `stopped` | `report stopped; the test desk held is freed, unless your own test,sole request is waiting.` |

### スキルと手引き

#### `kiro-impl`

机の節の決まりを次のように変える。文は英語で書き、pasta へそのまま写せるように areka だけの語を足す文に入れない（要件 8.9）。

| 場所 | 変え方 |
|---|---|
| Autonomous Mode の **Desk** の段落 | timing 2 の要約から「待つ間に机の要らないタスクを進める」を消す |
| Manual Mode の段落 | 負荷テストを含むタスクも机を申し込まずに始め、準備が終わってから申し込む |
| timing 2 の負荷テストの項 | 「先に申し込み、番が来るまで渡さない」を消す。申し込まずに渡し、実装係が準備を終えて `MISSING: load-test desks` で戻る形にそろえる |
| timing 2 の番待ちの項 | 「机の要らないタスクを続ける」を消す。まず 1 行伝える。読むこと・文書を書くこと・次のタスクの下調べに、することが在れば行い、無ければターンを終える。ビルド・テスト・次のタスクの実装はしない |
| timing 3 の先頭 | 申し込む前に、ビルドかテストをしているサブエージェントの終わりを待つ |
| timing 3 の番が来たとき | timing 2 で申し込んだ番の項を消す。`granted test` でも `granted test,sole` でも、見張りが終わっていれば立て直してから走行を始める |
| timing 3 の Manual mode の項 | 負荷テストの机も、準備の後、計測に入る前に申し込む |
| timing 4 | 排他テストの机を含む申し込みを待っている間の停止要請では `stopped` を呼ばず、そのまま番を待つ。今のタスクが計測の手前まで来ている（実装係が `MISSING: load-test desks` を返した。Manual mode では準備が終わった）ときだけ、`stopped --wait` を呼ばずに負荷テストを申し込む。まだ始めていないタスクが負荷テストを含むだけなら、コミットの切れ目で `stopped --wait` を呼び、再開してから始める。仕事が何も無く机も待っていないときだけ、直ちに `stopped --wait` を呼ぶ |
| timing 4・5 | 「止まった」の間は番待ちと同じ決まりに従い、実装係のサブエージェントを動かさない |
| 終わり方の表の `a different desk request is already waiting` の行 | 「`return` は申し込みを外さない」を、停止待ちの間の `return` は申し込みごと取り下げる、と直す。例の「timing 2 の負荷テストの申し込み」を timing 3 の申し込みに替える |
| 終わり方の表の `gone: request gone` の行 | 「自分で `cancel` した後なら何もしない」に、停止待ちの間に自分で `return` した後を足す |
| 実装係へ足す 2 文目 | 負荷テストの前に計測に使うもののビルドを全部済ませ、番が来たら計測だけを行う |

pasta は排他テストの机を取る場面が違う（`cargo test --all` では取らない）ので、その文は pasta の今の文を残す。

#### `kiro-complete` と `release`

- `kiro-complete` の 5-2 の「申し込む」: 番を待つ間、並行レーンの文書の作業は続けてよく、ビルドとテストはしない、と書く。
- `release/procedure.md` の「停止要請」: 番待ちの間に受けたら `stopped` を報告せずに待つ。番が来たら、走行の前に `watch` を立て直す。

#### 手引き `doc/impl-watch.md`

| 節 | 変え方 |
|---|---|
| 1 | 「ひとり占め」「停止要請」の説明。決まり 3・4・6・7・8・9 と、続く 2 つの段落。テスト要求をしている参加者の数え方と、待つ間の約束。参加していないビルドは止められないこと |
| 3 | 古いスキルの文のセッションが居る間は計測にビルドが重なりうること。負荷テストは、セッションが新しいスキルに入れ替わってから行うこと。最後の 1 人が古い見回りに回収されたときは、新しい実行ファイルの次の呼び出しで始まること。前の更新（予約の段と停止の段）を説明する今の段落は、この説明と 1 つにまとめる |
| 4 | 負荷テストの流れ、停止要請を受けたときの流れ（負荷テストを報告なしで申し込むのは、今のタスクが計測の手前まで来ているときだけ）、スキルからの呼び方の表 |
| 5 | `request`・`stopped`・`return`・`unstop` の行と、終了コードごとの表の関係する行（`gone: request gone` の行には、停止待ちの間に自分で `return` した後を足す） |
| 6 | `waiting-for=` と停止の段の `status.md` の読み方。排他テストの机の番が来ないときの見分け方。「停止要請中」「止まった」の参加者が自動で外れる条件と外れない条件、`leave --id <識別>` で外す手順。`gone: …` で終わったときの説明に、`wait absent` と、待ちのコマンドだけが止められた場合を足す |

### 差し替え

`tasks.md` に「マージの直後の差し替え」の項を置き、下の手順を写す。忘れないように、`tasks.md` の `## Implementation Notes` と、`kiro-complete` のステップ 6-4 で書く PR の下書きに「squash マージの後、`merged` の前に、差し替えの節を行う」の 1 行を置く。この作業は PR のマージの後に行うので、PR の中のチェック欄では済ませられない。項はチェック欄の無い節として書き、結果は完了の最後の報告に載せる。`kiro-complete` を行うセッションが、ステップ 8 の squash マージの成功から `merged` を呼ぶまでの間に行う。

1. squash マージの成功を確かめる。マージの机は持ったままにする。
2. メインの作業コピーが `main` に居て、追跡しているファイルに変更が無いことを `git -C` で確かめ、`git -C <メインの作業コピー> pull --ff-only` で最新にする。
3. `pwsh -NoProfile -File <メインの作業コピー>\tools\impl-watch-install.ps1` を前景で走らせ、終了コード 0 を確かめる。
4. 置き場所の実行ファイルの `status` を呼び、終了コード 0 を確かめる。
5. `merged` を呼ぶ。最後の報告に、手順 3 と 4 の結果を載せる。

**失敗の扱い**: 手順 2〜4 のどれかが失敗したら、出た行をそのまま報告に写す。作業コピーの切り替え・変更の破棄・`clear` はしない。`merged` を呼んで机を空け、この spec を完了と報告しない。原因が除けたら、同じセッションが、`status` の `sole=none` を確かめてから手順 2 以降をやり直し、手順 4 が通ったところで完了と報告する。やり直しでは `merged` を呼ばない。

**この spec だけの例外**: `kiro-complete` は、差し替えのコマンドを案内するだけで走らせず、マージが成功したら `merged` を呼ぶと決めている。この spec では、差し替えを自分で走らせ、その後に `merged` を呼ぶ。共通のスキルの文は変えない。

## Data Models

状態ファイルの型と版は変えない。変わるのは、1 つの組み合わせの意味だけである。

| `requests` に L の `test,sole` | `test` の持ち主 | `sole` の持ち主 | 意味 |
|---|---|---|---|
| 在る | L でない | 居ない | L は予約の段か、後ろに並んでいる |
| 在る | L | 居ない | 停止待ち（今は現れない組み合わせ） |
| 無い | L | L | 負荷テストが始まっている |

## Error Handling

- 断りは今どおり状態を変えず、`not applied: …`（終了コード 3）で返す。新しい文は足さない。
- 停止待ちの L が `merge` を呼ぶと、今ある `return the test and sole desks before merge` で断られる。
- 停止待ちの L か、L が待っている相手が落ちたときは、待ちのコマンドを走らせていた者なら自動で外れる。走らせていなかった者は外れないので、`waiting-for=` で相手を見て、手引きの `leave --id` で外す。
- 監視は今の `impl-watch.log` で足りる。

## Testing Strategy

### 判断のテスト（`plan_take_tests.rs`）

- 空いた机へ L が申し込むと、1 回の呼び出しで `StopPhaseStarted` → `DeskGranted Test` → `StopRequested` の順に出て、申し込みが残る（1.2・6.6）。ほかに誰も居なければ、同じ呼び出しで `DeskGranted TestSole` まで出る（1.7）。
- 停止待ちの間に、停止要請中の P と M が全体テストを申し込んでも机は渡らず、2 人とも止まっていると数えられる（1.6・2.3・3.4）。
- 「作業中」のまま待つ P・L2・S に停止要請が出ず、L が始まる（2.1・2.2・2.6・2.7）。P が取り下げると、その呼び出しで停止要請が出る（2.5）。
- S が先頭なら、L は止まっていると数え、P は数えない（2.9）。
- M が居ても L が机を取り、M が `merged` を呼ぶか全体テストを申し込むまで始まらない（3.1・3.3・3.4）。
- 停止待ちの L の `return`（名指しなしと 3 つの形）・`cancel`・`leave`・`stopped`・`loadrunning` の結果（4.1・4.2・4.7・4.10）。次が無いとき・L2 が居るとき・先に通す P が居るときの引き継ぎ（4.3・4.4・4.5）。
- 「止まった」の参加者が申し込んだ負荷テストは、机を取っても「止まった」のままで、始まるときに「作業中」へ戻る（1.8）。
- 2026-12-22 の順: 4 つの確かめを 1 つのテストで順に行う（10.2）。

### 行き詰まりのテスト（`plan_liveness_tests.rs`）

今の全探索のままでは、行き詰まりを見つけられない。参加者を進める役が、机の持ち主なら誰でも返し、停止要請中なら誰でも「止まった」と報告するので、L が諦めて返せば先へ進んでしまうからである。試作で「待っている者を止まっていると数えない」誤りを入れたところ、今の進め方のままのテストは緑のままだった。次の 4 つを変える。

1. **進める役**: 停止待ちの L は机を返さない。申し込みかマージの番を待っている者は「止まった」を報告しない。どちらも新しいスキルの動きと同じである。
2. **状態の検査**: 上の不変の決まりを足す。
3. **出来事の検査**: 状態の変わり目ごとに見る。負荷テストのための停止要請は、申込者が机を持っているときだけ出る（1.3）。待っている者へは出ない（2.2）。ひとり占めが渡るとき、ほかの全員が止まっているか、待っているか、マージを待っている（1.7・3.3）。
4. **2 つ目の探索**: 古い実行ファイルが残しうる状態を組み合わせで作り、`Tick` を 1 回呼んで、すでに停止の段なら誰も再開しないこと（7.3・7.4）を確かめてから、同じ探索を続ける。

5. **進む順の全部**: 今の進める役は決まった 1 通りの順しか試さない。新しい申し込みを止め、残りの手（返す・マージを終える・止まったと報告する）をどの順で行っても、同じ状態に戻らず、待っている者が残ったまま手が尽きないことを確かめる。「待ちの網羅の確かめ」の 1 をそのまま常時テストにしたものである。

6. **落ちた参加者**: 届く状態の全部で、待ちのプロセスを走らせている 1 人を落とす。残りの者が動き、`Tick` も回る中で、残りの者の待ちが終わることを確かめる（4.12）。待ちのプロセスを走らせていない「停止要請中」の者を落とす場面は除く（4.13）。`--desk sole` を使う組み合わせで机を持ったまま落ちた「停止要請中」の者も、同じ訳で除く。

試作で測った値（debug・開発のマシン。5 と 6 は含まない）:

| 探索 | 深さ | 状態の数 | 時間 |
|---|---|---|---|
| 始まりから | 6 | 1,736 | 0.7〜1.3 秒 |
| 始まりから | 14 | 3,261 | 2.8 秒 |
| 古い形の 3,000 通りから | 2 | 1,874 | 1.6 秒 |
| 古い形の 3,000 通りから | 14 | 4,124 | 4.5 秒 |

常時テストの深さは、始まりからを今と同じ 6、古い形からを 2 とする。どの深さでも行き詰まりは無かった。直した進め方は、上の誤りと「S が先頭のときに L を数えない」誤りの両方を赤にした。

名前のある場面のテスト `merge_holder_test_load_wait_and_stop_requested_ui_test_all_drain` は、机の渡る順の期待を新しい順に書き直す。

### 回収のテスト（`plan_reclaim_tests.rs`）

- 「止まった」で `Resume` の記録だけが残る者、「停止要請中」で `Request` か `Merge` の記録だけが残る者が、別の者の呼び出しで外れ、机と申し込みも外れる。停止待ちの L なら、次の番が同じ呼び出しで決まる（4.12）。
- 記録が無い者、当てはまる待ちのどれかが生きている者、当てはまらない種類の古い記録だけが残る者、呼んだ本人は外れない（4.13）。

### 表示・待ち・口のテスト

- `status_tests.rs`: 停止の段の `waiting-for=`（参加者とマージの持ち主・昇順・重なり・`none`）と `status.md` の行。予約の段と、空の状態の出力が今と同じこと（6.1〜6.5・6.7）。
- `wait_tests.rs`: 停止待ちの間は `request --wait` が終わらない。取り下げと `return` では `gone: request gone`、始まれば `granted test,sole; stopped: …` で終わる（4.2・5.2・5.3）。
- `cli_commands_tests.rs`: 停止待ちの再申し込みの `queued test,sole pos=1`、`return` の `returned test`、停止待ちの `status` の全文（5.4・6.1）。
- `cli_args_tests.rs`: 注記の 2 行（9.5）。

### 既存のテストの直し

試作では、今ある常時テスト 338 件のうち 299 件が通り（全探索の 1 件は上の直しを入れて通した）、39 件が落ちた。落ちた所の食い違いを見ると、どれも要件で変えると決めた所（机を取った出来事が 1 件増える・M が居ても進む・待っている者に停止要請を出さない・停止要請中の者へ机を渡さない・`return --desk test` を断る・表示）に当たる。期待を直すときは、確かめていた決まりを新しい順で確かめ直す形にし、消さない。予約の段で誰も止めないことを M で作っていたテストは、排他テストの机の持ち主で作り直す。

### 実機のテスト

`tests/real.rs` を `--ignored` で 1 回回す。判定の基準のとおり排他テストの机を取って行う。

## Migration Strategy

- 差し替えの前後で状態ファイルを書き換える作業は無い。
- 古い待ち・見張りは、机の持ち主を変えず、L を早く始めさせない。混在の間だけ起きることは 3 つある。古い見回りが P に停止要請を出すこと（P は止まっていると数えられるので進む）と、最後の 1 人を古い見回りが回収したときに、L が新しい実行ファイルの次の呼び出しまで待つこと、古い見回りが L を回収し L2 が待っていると、机の持ち主が居ないまま停止要請が出ること（新しい実行ファイルの次の呼び出しで L2 が机を取る）である。
- 差し替えた後に古い版へ戻しても、状態ファイルは読める。停止待ちの L は、古い版だけになると始まらないので、`cancel` して申し込み直す。

## 設計の議論で決めたこと（2026-12-22）

1. 停止要請の後に、報告なしで負荷テストを申し込むのは、今のタスクが計測の手前まで来ているときだけとする。
2. 差し替えの手順は `tasks.md` の節に置き、`## Implementation Notes` と PR の下書きの 1 行で思い出させる。失敗したら、原因を除いてから同じセッションがやり直す。
3. `test:` の行の `queue=` に、停止待ちの L も載せる。
4. 机を取った記録は `DeskGranted { desks: Test }` を使い、`status.md` の机の時刻は取った時刻のままにする。古い形から引き継いだときは `StopPhaseStarted` が出ない。
5. `--desk sole` だけの申し込みと `loadrunning` が重なると、前の停止要請の理由が残り、負荷テストの申込者が早い全体テストを追い越すことがある（要件 1.4・1.5 の例外）。例: A が `--desk sole` を申し込む → B が `loadrunning` → A が取り下げる → C が全体テストを申し込む → A が負荷テストを申し込む → B が返す。C は後で机を受けるので、直さない。`--desk sole` だけの申し込みを使わない組み合わせでは起きない。
6. S が先頭のときも、その後ろで待つ L と S には停止要請を出さない。
7. 停止要請を受けた後にマージの番を待つ間に落ちた参加者も、`merge --wait` の記録で見分けて自動で外す（実装中に開発者が決めた）。外さないと、負荷テストの後に落ちた者へマージの机が渡り、次の者の番が来ない（要件 10.5）。例: A が負荷テストを申し込む → B と C が順に `merge --wait` → B が落ちる → A が返す。
8. 番を待ったまま再開し、見張りを立て直す前に落ちた参加者も、番の待ちの記録で見分けて自動で外す（検証の後に開発者が決めた）。新しい手順では番が来るまで見張りを立て直さないので、この間が長くなる。外さないと、落ちた者へ机が渡ったまま返らず、後ろの全員が待つ（要件 10.5）。例: B が全体テストの番を待つ → A の負荷テストが済み、B が再開する → B が落ちる → 机が B へ渡る。

## 待ちの網羅の確かめ（2026-12-22）

設計どおりの試作で、参加者 3〜4 人・リポジトリ 2 つから届く状態を全部たどり、行き詰まりと長い待ちを洗い出した。数字は `research.md` の 12 節に在る。

### 全員が動いているとき

1. **行き詰まりは無い。** 新しい申し込みが無ければ、どの順で進めても全員の待ちが終わる。取り下げ・離脱・`unstop`・`loadrunning`・`--desk sole` を混ぜた 12,626 状態と、4 人の 67,464 状態で 0 件だった。
2. **待ちが延び続けるのは、次の 2 つが続く間だけである。** 2 つを除くと、延び続ける順は 0 件になる。

| 延びる待ち | 延ばすもの | 終わる訳 |
|---|---|---|
| 「止まった」の参加者の再開 | 負荷テストが途切れずに並ぶこと | 停止要請の後は次のタスクを始めない。続けて並ぶのは、計測の手前まで来ている今のタスクの分だけである（「設計の議論で決めたこと」の 1） |
| マージの番 | 前の持ち主が、赤を直して全体テストをやり直し続けること | 直し終えれば進む。今と同じ |

後から並んだ全体テストが負荷テストを追い越し続ける順（12-22 に起きたこと）は、今の道具には在り、この設計では無い。

### 誰が何を待つか

| 待つ者 | 待つ相手 | 終わる時 |
|---|---|---|
| 予約の段の L | 走っている全体テスト、先に並んだ全体テスト、M の全体テスト | それぞれが返したとき |
| 停止待ちの L | 机を待っていない参加者 | 今のタスクのコミットの切れ目。途中で全体テストが要れば、申し込んだとき |
| 停止待ちの L | M | マージを終えたか、全体テストを申し込んだとき |
| P・L2・M の全体テスト | L | 負荷テストが済んだとき。L が待つ相手が長引けば、その分も待つ |
| 「止まった」の参加者 | L と、続けて並ぶ負荷テスト | 最後の負荷テストが済んだとき |

いちばん長くなるのは、M が赤を直している間に L が机を取ったときである。止まった者は、直しが済むまで待つ。「M が済むまで停止要請を遅らせる」形と比べると、止まった者の待ちはほとんど変わらず、L の待ちだけが延びたので、決めたとおり直ちに止める形を保つ。

### 参加者が落ちたとき

今の道具では、「停止要請中」と「止まった」の参加者は落ちても外れない。L が落ちれば机が埋まったままになり、待つ相手が落ちれば L がいつまでも始まらない。

| 落ちた者 | 見分け | 扱い |
|---|---|---|
| 待ちのコマンド（`stopped --wait`・`request --wait`・`merge --wait`）を走らせていた者 | 待ちの記録が在るのに、そのプロセスが居ない | 自動で外す（要件 4.12） |
| 停止要請を受けて、まだ今のタスクを進めている者 | 走っているプロセスが無く、生きている者と見分けが付かない | 自動では外さない。`waiting-for=` の相手と `status.md` の `since` を見て、`leave --id` で外す |

### 待ちのプロセスが居ない参加者を外す

`reclaim` に条件を足す（開発者の決め）。作りは「コマンドの枝」に書いた。

- 状態の項目は増えない。条件は、「作業中」の参加者を見張りの有無で外す今の決まりと同じ考え方である。
- **効き目**: 4 人の探索で、1 人が落ちて残りが進めなくなる場面が 24,567 から 4,845 に減った。残りは全部、上の表の 2 行目である。
- **代償**: 生きているセッションの待ちのコマンドだけが殺されると、その参加者も外れ、申し込みの順を失う。「作業中」の見張りが殺されたときの今の動きと同じで、`watch` を立てて申し込み直す。
- **混在の間**: 古い実行ファイルの見回りは、参加者を外さずに殺された待ちの記録だけを消す。その後に落ちた者は 4.13 に当たり、自動では外れない。

退けた案は、2 時間のような時間で外すこと。残りの場面も 0 にできるが、長いタスクを進めている生きた参加者を外してしまう。

## Supporting References

- `research.md`: 古い実行ファイルでの確かめ（3 節）、試作の結果と退けた案（11 節）。
