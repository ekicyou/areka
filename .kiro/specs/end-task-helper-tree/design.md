# 設計書: end-task-helper-tree

## Overview

**Purpose**: タスクマネージャーの「タスクの終了」で areka を閉じたとき、閉じる途中に SHIORI の手伝いのプロセスが先に終わっても、SHIORI の故障として扱わずに無言の閉鎖として終える。終了コードは 0 になり、起動中の印は消え、SHIORI の故障の告知も出ない。

**Users**: areka の利用者は、普段どおりの閉じ方で次の起動を前回のゴーストのまま迎えられる。areka の開発者は、記録からどの終わり方になったかを見分けられる。

**Impact**: 終わり方の決め（kanade の運行表の `to_unloading_fault`）に「閉じる途中か」と「手伝いのプロセスが終わったと観測済みか」の 2 つの条件を足す。手伝いの死の観測は、shiori のアクターが書き、kanade の殻が読む共有の置き場（`ShioriProbe`）に載せる。UI が閉鎖を受け付けてから kanade が終了の要求を読むまでの間に起きた死は、areka-session の席の止まりの入口で拾い直す。閉じる道そのものと、公開の止まり方の種類（`KanadeStopCause` の 5 値）と、SHIORI の失敗の種類（`ShioriFailure`）は変えない。

### Goals
- 閉じる途中の手伝いの死を、公開の止まり方 `CloseSilent` で止める（1.1〜1.8）。
- 終わり方が決まった後に届いた手伝いの死の知らせで、決まった終わり方を書き換えない（2.1〜2.3）。
- 閉じる途中でないときの手伝いの死と、手伝いが生きたままの失敗は、今までどおり故障として扱う（3.1〜3.5）。
- どの終わり方になったかを 1 件の記録で残す（4.1〜4.5）。
- 決定論テストと実機の「タスクの終了」で確かめる（5.1〜5.6）。

### Non-Goals
- `/F` を付けない `taskkill`（`reactor-popup-menu` の受け持ち）と、`taskkill /F` などの強制終了。
- 手伝いのプロセスをタスクマネージャーが終わらせる木から外すこと（brief の案 2）。
- 閉じる途中の手伝いの死の後に別れの台詞を出すこと。
- 交代モードの「すべて終了」で隠れている席を別れの台詞なしに降ろす今の動き（`close_hidden`）。

## Boundary Commitments

### This Spec Owns
- kanade の運行表の「故障へ進む決め」（`to_unloading_fault` の 1 か所）で、閉じる途中の手伝いの死を内部の止まり方 `TermCause::HelperExitedWhileClosing` に分ける判定と、その記録。
- 終わり方が決まった後（`Unloading{..}`・`Stopped`）に届いた故障の知らせで、決まった終わり方を保つ判定と、その記録。
- 内部の止まり方 `HelperExitedWhileClosing` を公開の `KanadeStopCause::CloseSilent` へ写すこと、この止まり方で SHIORI へ完了の知らせ（`OnHostComplete`）を送らないこと、停止の知らせに閉じるきっかけの台本を載せないこと。
- 手伝いの死の観測を共有の置き場（`ShioriProbe`）に書くこと（shiori のアクター）と、それを運行状態 `State::helper_gone` へ写すこと（kanade の殻）。
- 呼び出しが失敗した直後に、手伝いのプロセスの終わりを短い上限まで待って確かめること。
- UI が閉鎖を受け付けた時点で手伝いの死が観測済みだったかを控え、kanade が故障で止めた席を、受け付けの後に死が観測された場合だけ無言の閉鎖へ写し直すこと（areka-session）。

### Out of Boundary
- 閉じる道（タスクバー用の窓の閉鎖要求の受け口、「すべて終了」の判定、`OnClose`／`OnCloseAll` の握手）。
- 公開の語彙（`crates/areka-kanade/src/msg.rs` の `KanadeStopCause`・`ShioriFailure`・`ShioriFaultKind`・`KanadeMsg`・`ShioriMsg`・`KanadeConfig`）。このファイルは触らない（同じウェーブの `mouse-hover-event` が触る）。
- 終了コード・起動中の印・告知の判定（`app_exit::fault_of`・`session_mark::session_mark_verdict`）。今の `CloseSilent` の扱いをそのまま使う。
- 手伝いのプロセスの起こし方（Job Object・プロセスの木）。
- SHIORI のエラー応答を「返事なし」へ写す今の扱い（`round_trip_folding`）。

### Allowed Dependencies
- areka-kanade の内部（`schedule/`・`actor.rs`・`actor_stop.rs`・`shiori/`）は、今の依存の向き（殻 → 運行表、shiori のアクター → `ShioriProbe`）のまま使う。運行表（`schedule/`）は I/O を持たない純粋関数のまま保つ。殻だけが `ShioriProbe` を読む。
- areka-kanade の shiori のアクター（`shiori/real.rs`）は、今までどおり areka-shiori-client の `HelperLifecycle` を使う。
- areka-ghost の `GhostRuntime` は、今までどおり `ShioriProbe` を持ち、kanade の起動へ複製を渡す。
- areka-session は、今ある `GhostRuntime::shiori_probe()` を読むだけにする。areka-session から kanade へ新しい知らせは送らない。
- 依存のクレートは足さない。

### Revalidation Triggers
- `KanadeStopCause` の値が増える・減る、または `CloseSilent` の扱い（終了コード・印・告知・名簿）が変わる。
- shiori のアクターの死活確認の時点（受信のたび・手空き 500 ms・失敗の直後）が変わる。
- kanade の殻が 1 つのメッセージの中で `Unloading` を次のメッセージまで残すように変わる（要件 2 の判定が本番の道で効き始める）。
- `SeatClosing` の止まりかけの数え方（`accept`・`release`）が変わる。
- `spawn_kanade_translating` の引数が変わる（areka-ghost の結線を合わせる）。

## Architecture

### Existing Architecture Analysis
- 故障へ進む入口は 4 つで、どれも `schedule/mod.rs` の `to_unloading_fault` を通る。死活報告の腕（`Input::ShioriDown`）・`on_shiori_reply` の失敗の腕・`host_complete::on_complete_reply` の失敗・`translate::on_done` の失敗。
- 運行表は今の相を見ずに `Unloading{Fault}` へ進む。閉じる途中は `State::pending_close`（話・起動・切り替えの合流の途中で控えた終了）と `Phase::ClosePending`／`Phase::CloseTalkWait` で表される。
- 手伝いの死を見つけるのは shiori のアクターの `report_exit_once` で、メッセージを受けるたびと手空き 500 ms ごとに `backend.status()` を見て、`helper_exited` を記録して `ShioriDown` を kanade の受信箱へ送る（down-relay 経由）。kanade の殻は SHIORI の往復を同期で行い、失敗の返事を同じ処理の中で運行表へ入れ直す。受信箱の `ShioriDown` はその後で読まれる。run7 では、OnSecondChange の NOTIFY の失敗（`Failed(Ipc)`）が先に運行表へ入った。
- `KanadeStopCause::CloseSilent` は areka-session の 4 か所（告知と終了コード・印・席の止まり・切り替え）で「終了コード 0・告知なし・印を消す」と扱われる。kanade が `CloseSilent` を返せば areka-session の判定は触らずに揃う。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph ShioriActorThread
        ShioriLoop[shiori loop]
        Lifecycle[HelperLifecycle]
    end
    Probe[ShioriProbe helper exited flag]
    subgraph KanadeThread
        Shell[kanade shell drive]
        Schedule[schedule step]
        Verdict[helper exit verdict]
        StopMap[actor stop map]
    end
    subgraph UiThread
        SeatClosing[seat closing]
        Reclassify[seat closing helper exit]
        AppExit[app exit and session mark]
    end
    ShioriLoop --> Lifecycle
    ShioriLoop --> Probe
    ShioriLoop --> Shell
    Probe --> Shell
    Shell --> Schedule
    Schedule --> Verdict
    Shell --> StopMap
    StopMap --> SeatClosing
    Probe --> Reclassify
    SeatClosing --> Reclassify
    Reclassify --> AppExit
```

**Architecture Integration**:
- 採る形: brief の案 1 を、kanade での分け（主）と areka-session での拾い直し（受信箱の順の揺れだけ）の 2 段で実装する（ギャップ分析の案 C）。kanade は閉じる途中のどの段かを知っていて、run7 を含む大半をここで決めて 1 件の記録に残す。areka-session は「UI は受け付けたが kanade はまだ終了の要求を読んでいない」間の死だけを拾う。
- 依存の向き: `msg.rs`（公開の語彙）← `schedule/`（純粋な運行表）← `actor.rs`・`actor_stop.rs`（殻）← areka-ghost（結線）← areka-session（UI の判定）。`shiori/probe.rs` は shiori のアクターと殻の両方から使われる共有の置き場で、運行表からは使わない。
- 守る今の形: 運行表は純粋関数のまま（外の状態は殻が `State` へ写す。`sync_online` と同じ作法）。公開の止まり方は 5 値のまま（内部の `TermCause` だけ 1 値増える）。網羅の `match` に wildcard を置かない。
- steering との整合: ログ無しの失敗の道を作らない（`logging.md`）。テストは兄弟ファイル（`structure.md`）。1 ファイル 1,000 行を超えない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 運行表 | areka-kanade `schedule/`（Rust 2024） | 閉じる途中の判定と終わり方の決め | 純粋関数・決定論テスト |
| 殻・shiori のアクター | areka-kanade `actor.rs`・`shiori/` | 死活の観測の受け渡し | 新しいスレッドは作らない |
| 手伝いのプロセス | areka-shiori-client `HelperLifecycle` | 上限つきの終わりの確かめ | 今ある `WaitForSingleObject` の待ちを使う |
| UI の判定 | areka-session `seat_closing` | 受信箱の順の揺れの拾い直し | bevy_ecs の `World` の上 |

依存のクレートの足し外しは無い。

## File Structure Plan

### New Files
```
crates/areka-kanade/src/schedule/
├── helper_exit.rs                 # 閉じる途中の判定・決まった後の保持・2 つの記録（純粋関数）
└── helper_exit_tests.rs           # 上の決定論テスト（段ごとの止まり方・決まった後の保持）
crates/areka-kanade/src/shiori/
└── real_liveness_tests.rs         # 失敗の直後の確かめと、返事より先に置き場と ShioriDown が書かれること
crates/areka-kanade/src/
└── actor_liveness_tests.rs        # 殻が失敗の返事を入れ直す前に置き場を State へ写すこと
crates/areka-session/src/
├── seat_closing_helper_exit.rs    # 受け付けの後の死の拾い直し（判定は純粋関数・配線は薄く）
└── seat_closing_helper_exit_tests.rs  # 判定の分岐と、複数の席の「すべて終了」の終わり
```
- `seat_closing_helper_exit.rs` は `seat_closing.rs` の中から `#[path]` で宣言し、`reclassify` は `ghost_quit.rs` から呼ぶ（areka-session の `lib.rs` を触らない＝同じウェーブの他の spec と `lib.rs` の行を取り合わない）。
- `helper_exit.rs` は `schedule/mod.rs` で宣言する。

### Modified Files
- `crates/areka-kanade/src/schedule/mod.rs` — `to_unloading_fault` に `config` を足し、`helper_exit` の判定を通す。`Input::ShioriDown` の腕で、種類が `HelperExited` なら `State::helper_gone` を立てる。`translate::on_done` へ `config` を渡す。`unloading_reply` の `unload_failed` の記録に保った止まり方の語を足す。
- `crates/areka-kanade/src/schedule/types.rs` — `TermCause::HelperExitedWhileClosing` と、記録用の `TermCause::label`。`State::helper_gone: bool`（`initial` は `false`）。
- `crates/areka-kanade/src/schedule/translate.rs` — `on_done` に `config: &KanadeConfig` を足し、`to_unloading_fault` へ渡す（判定は変えない）。
- `crates/areka-kanade/src/schedule/host_complete.rs` — `to_unloading_fault` へ `config` を渡す（1 行）。
- `crates/areka-kanade/src/schedule/post_settle.rs` — `never_sends` に `HelperExitedWhileClosing` を足す（死んだ手伝いへ `OnHostComplete` を送らない）。
- `crates/areka-kanade/src/actor_stop.rs` — `stop_cause_of` で `HelperExitedWhileClosing` → `KanadeStopCause::CloseSilent`。`stop_term` で閉じるきっかけの台本を載せない側に置く。
- `crates/areka-kanade/src/actor.rs` — `spawn_kanade_translating` に `liveness: ShioriProbe` を足す（`spawn_kanade`・`spawn_kanade_with_stop_sink` は `ShioriProbe::default()` を渡す）。`drive_translating` で、失敗の返事（`ShioriReply{Failed}`・`TranslateDone(Err)`）を入れ直す直前に置き場を `State::helper_gone` へ写す。
- `crates/areka-kanade/src/shiori/probe.rs` — 手伝いの死の観測の旗（sticky）と、読む口・書く口。
- `crates/areka-kanade/src/shiori/real.rs` — `report_exit_once` が旗を立ててから `ShioriDown` を送る。往復が輸送の失敗（`Ipc`・`Timeout`・`Handshake`）で終わったら、返事を送る前に `status_within(HELPER_EXIT_GRACE)` で終わりを確かめ、`report_exit_once` を呼ぶ。SHIORI のエラー応答（`Shiori`・`Status`）は手伝いが返事をした証なので待たない。`ShioriBackend::status_within` の既定（`status()` を呼ぶ）と `ShioriConnection` の実装。
- `crates/areka-shiori-client/src/lifecycle.rs` — `HelperLifecycle::status_within(timeout)`（上限まで終わりを待ち、sticky の結果を返す）と、その試験。
- `crates/areka-ghost/src/runtime.rs` — `spawn_kanade_translating` へ `shiori_probe.clone()` を渡す（1 か所）。
- `crates/areka-kanade/tests/kanade/translate_test.rs` — `spawn_kanade_translating` へ `ShioriProbe::default()` を渡す（1 か所）。
- `crates/areka-session/src/seat_closing.rs` — `SeatClosing::closing` の各項に「受け付けた時点で手伝いの死が観測済みだったか」を添える。`accept` でその値を控える。
- `crates/areka-session/src/ghost_quit.rs` — `run_ghost_quit_phase` で停止の知らせ（`KanadeNotice::Stopped`）を取り出した直後、`switch_in_flight` で分かれる前に `seat_closing_helper_exit::reclassify` を通す（切り替えの止まり `ghost_switch::on_ghost_stopped` へ進む席も同じ 1 か所で覆う）。C44 のウェーブ表でこのファイルを挙げる spec は他に無い。
- 今の期待が変わる既存の試験: `crates/areka-kanade/src/schedule/talk_record_tests.rs` の `shiori_down_after_the_farewell_stops_without_the_script`（`CloseTalkWait`＋`ShioriDown` → 公開の止まり方が `CloseSilent` になる。台本を載せないことは保つ）。ほかに `ShioriDown`／`Failed` を閉じる途中の相で打つ試験があれば、同じ形で期待を直す。

## System Flows

### run7（kanade が終了の要求を読んだ後の死）

```mermaid
sequenceDiagram
    participant TM as TaskManager
    participant UI as UiThread
    participant K as KanadeShell
    participant S as ShioriActor
    TM->>UI: WM_CLOSE
    UI->>UI: close request accepted
    UI->>K: CloseRequest
    K->>K: steady close pending
    TM->>S: terminate helper
    K->>S: OnSecondChange notify
    S->>S: status exited then flag and ShioriDown
    S-->>K: Failed
    K->>K: copy flag to helper gone
    K->>K: closing and gone so HelperExitedWhileClosing
    K->>S: unload
    K-->>UI: Stopped CloseSilent
    UI->>UI: exit code 0 and clear mark
```

- 呼び出しの途中で手伝いが終わったときは、shiori のアクターが失敗の直後に `status_within` で終わりを待ってから旗を立てる。返事より先に旗が立つので、殻は入れ直しの時点で死を知っている。
- 別れの台詞の再生中（`CloseTalkWait`）は SHIORI を呼ばない。死は手空きの確かめ（500 ms）で `ShioriDown` として届き、運行表の `ShioriDown` の腕が `helper_gone` を立てて同じ判定を通る。台詞の終わりは待たない（1.4）。

### 受信箱の順の揺れ（UI は受け付けたが kanade は未読）

```mermaid
sequenceDiagram
    participant UI as UiThread
    participant K as KanadeShell
    participant S as ShioriActor
    K->>S: some request in flight
    UI->>UI: accept and note gone at accept false
    UI->>K: CloseRequest queued
    S->>S: helper killed then flag set
    S-->>K: Failed
    K->>K: not closing so Fault
    K-->>UI: Stopped Fault
    UI->>UI: closing and not gone at accept and flag set
    UI->>UI: reclassify to CloseSilent
```

- 受け付けた時点で旗が立っていた席（受け付けより先に死が観測された席）は写し直さない（3.1）。

### 終わり方の決め（運行表）

```mermaid
stateDiagram-v2
    [*] --> Check
    Check --> Keep: already Unloading or Stopped
    Check --> CloseByHelperExit: closing and helper gone
    Check --> Fault: otherwise
    Keep --> [*]
    CloseByHelperExit --> [*]
    Fault --> [*]
```

- 「閉じる途中」＝`pending_close` が在る、または相が `ClosePending`／`CloseTalkWait`。切り替えの相（`ChangePending`・`ChangeTalkWait`・`ChangeClosePending`・`ChangeCloseTalkWait`）は、終了の要求で切り替えを取りやめた後（`yield_to_close` が `pending_close` を立てるか、`ClosePending`／`CloseTalkWait` へ移す）だけ閉じる途中に入る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 閉じる途中の死を無言の閉鎖で止める | HelperExitVerdict・StopCauseMap・SeatCloseReclassify | `helper_exit::decide`・`stop_cause_of`・`reclassify` | run7・順の揺れ |
| 1.2 | 待ち時間の満了を待たない | HelperExitVerdict | `to_unloading_fault` が即 `Unloading`＋`ShioriUnload` | 終わり方の決め |
| 1.3 | 終了の知らせを送らない・台詞を頼まない | HelperExitVerdict・PostSettle | 即 `Unloading`・`never_sends` | 終わり方の決め |
| 1.4 | 再生中の台詞を待たない | HelperExitVerdict | `ShioriDown` の腕 → `decide` | run7 の注記 |
| 1.5 | 終了コード 0・告知なし・印を消す | StopCauseMap（session の今の判定） | `KanadeStopCause::CloseSilent` | run7 |
| 1.6 | 次の起動を通常で | StopCauseMap（印の今の判定） | `session_mark_verdict` | ― |
| 1.7 | 終了コードと失敗の種類に関わらずプロセスの終わりで決める | HelperLivenessProbe・ShellLivenessSync | `ShioriProbe::helper_exited`・`status_within` | run7 |
| 1.8 | 「すべて終了」の各席 | HelperExitVerdict（席ごとの kanade）・SeatCloseReclassify | 席ごとの `ShioriProbe` | ― |
| 2.1 | 決まった後の死の知らせで変えない | HelperExitVerdict | `helper_exit::decide` の保持の腕 | 終わり方の決め |
| 2.2 | 後始末の失敗で変えない・告知なし | 今の `unloading_reply` | `unloading_reply`（記録に止まり方を足す） | ― |
| 2.3 | 故障に決まった後も最初の決めを保つ | HelperExitVerdict | 保持の腕 | 終わり方の決め |
| 3.1 | 受け付けの時点で観測済みの死は故障 | HelperExitVerdict・SeatCloseReclassify | 閉じる途中でなければ `Fault`・受け付け時の控え | 順の揺れ |
| 3.2 | 切り替えの相（閉鎖を受け付けていない）は今まで | HelperExitVerdict | `is_closing` が切り替えの相を含まない | 終わり方の決め |
| 3.3 | 手伝いが生きたままのエラー応答は今まで | （変更なし） | `round_trip_folding` | ― |
| 3.4 | 手伝いが生きたままの時間切れは故障 | HelperLivenessProbe・HelperExitVerdict | 旗が立っていなければ `Fault` | 終わり方の決め |
| 3.5 | 死の起きない終わり方は今まで | （変更なし・既存の試験） | ― | ― |
| 4.1 | 1 件の記録（ゴースト名・段・失敗の種類・閉鎖扱い） | HelperExitVerdict・SeatCloseReclassify | `close_helper_exited` | run7・順の揺れ |
| 4.2 | 保った終わり方と届いた知らせを記録 | HelperExitVerdict・今の `unloading_reply` | `fault_after_decided`・`unload_failed` | ― |
| 4.3 | `helper_exited` を今までどおり | HelperLivenessProbe | `report_exit_once` | ― |
| 4.4 | 記録の無い決め方を作らない | 全部 | 各腕の記録 | ― |
| 4.5 | アプリ全体の終わりを `CloseSilent` の語で | StopCauseMap | `app_exit origin=KanadeStopped(CloseSilent)` | ― |
| 5.1 | 段ごとの決定論テスト | 試験 | `helper_exit_tests.rs` ほか | ― |
| 5.2 | 複数の席の決定論テスト | 試験 | `seat_closing_helper_exit_tests.rs` | ― |
| 5.3 | 実機の「タスクの終了」 | 確かめの手順 | ― | run7 |
| 5.4 | 次の起動が `halt` でない | 確かめの手順 | ― | ― |
| 5.5 | 排他テストの机を取る | 確かめの手順 | ― | ― |
| 5.6 | 閉じてから終わるまでの時間を報告 | 確かめの手順 | ― | ― |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| HelperExitVerdict | kanade 運行表 | 故障へ進む前に、保つ・閉鎖・故障を決めて記録する | 1.1〜1.4, 1.8, 2.1, 2.3, 3.1, 3.2, 3.4, 4.1, 4.2, 4.4 | State（P0）・KanadeConfig（P1） | Service, State |
| StopCauseMap | kanade 殻 | 内部の止まり方を公開の `CloseSilent` へ写し、完了の知らせと台本を載せない | 1.3, 1.5, 1.6, 4.5 | `KanadeStopCause`（P0） | Service |
| ShellLivenessSync | kanade 殻 | 失敗の返事を入れ直す前に死の観測を `State` へ写す | 1.7, 3.4 | ShioriProbe（P0） | State |
| HelperLivenessProbe | kanade shiori のアクター・areka-shiori-client | 手伝いの死を観測し、返事より先に旗と `ShioriDown` を出す | 1.7, 3.4, 4.3 | HelperLifecycle（P0） | Service, State |
| RuntimeWiring | areka-ghost | kanade の起動へ `ShioriProbe` の複製を渡す | 1.7 | spawn_kanade_translating（P0） | ― |
| SeatCloseReclassify | areka-session | 受け付けの後・kanade の未読の間の死を `CloseSilent` へ写し直す | 1.1, 1.5, 1.8, 3.1, 3.4, 4.1, 4.4, 5.2 | SeatClosing（P0）・GhostRuntime（P1） | Service, State |

### kanade 運行表

#### HelperExitVerdict

| Field | Detail |
|-------|--------|
| Intent | 故障へ進む 4 つの入口の共通の終端で、決まった終わり方を保つか・閉鎖として止めるか・故障として止めるかを決め、記録する |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.8, 2.1, 2.3, 3.1, 3.2, 3.4, 4.1, 4.2, 4.4 |

**Responsibilities & Constraints**
- 判定は `to_unloading_fault` の中の 1 か所だけで行う（入口の 4 つは触らない。`translate::on_done` と `host_complete::on_complete_reply` は `config` を渡すだけ）。
- 純粋関数のまま。外の状態は `State::helper_gone` だけを読む。
- 決まった後（`Unloading{..}`・`Stopped`）は状態を変えず、行動を返さない（`ShioriUnload` を 2 度出さない）。

**Dependencies**
- Inbound: `route`（`ShioriDown` の腕）・`on_shiori_reply`・`host_complete::on_complete_reply`・`translate::on_done` — 故障の知らせ（P0）
- Outbound: `clear_choice_ledger` — 閉じる系の掃除点（P1）
- External: なし

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
// schedule/mod.rs
fn to_unloading_fault(state: State, fault: ShioriFault, config: &KanadeConfig) -> (State, Vec<Action>);

// schedule/helper_exit.rs
pub(super) fn is_closing(state: &State) -> bool;

pub(super) enum Verdict {
    Keep,
    CloseByHelperExit,
    Fault,
}

pub(super) fn verdict(state: &State) -> Verdict;

pub(super) fn record(state: &State, verdict: &Verdict, fault: &ShioriFault, config: &KanadeConfig);
```
- `is_closing`: `state.pending_close.is_some()`、または相が `ClosePending{..}`／`CloseTalkWait{..}`。
- `verdict`: 相が `Unloading{..}`／`Stopped` なら `Keep`。そうでなく `is_closing(state) && state.helper_gone` なら `CloseByHelperExit`。それ以外は `Fault`。
- Postconditions:
  - `Keep` → 状態は変えない。行動は空。
  - `CloseByHelperExit` → `Phase::Unloading{cause: TermCause::HelperExitedWhileClosing}`・選択の帳簿を消す・行動は `[ShioriUnload]`。
  - `Fault` → 今と同じ `Unloading{Fault(fault)}`＋`[ShioriUnload]`。
- `record` は判定の前の状態で書く（段は判定の前の相）。

##### State Management
- `State::helper_gone: bool` — 手伝いのプロセスが終わったと観測済みか。sticky（一度 `true` になったら戻さない）。書くのは 2 か所: 運行表の `ShioriDown{kind: HelperExited}` の腕と、殻の写し（ShellLivenessSync）。`ShioriDown{kind: ConnectFailed}` では立てない（起動の途中の接続の失敗は閉じる途中に当たらず、立てても判定は変わらないが、意味を混ぜない）。
- `TermCause::HelperExitedWhileClosing` — 運ぶ値は無い（失敗の種類と理由は記録にだけ残す）。
- `TermCause::label(&self) -> &'static str` — 記録用の語（`"quit"`・`"forced"`・`"close_silent"`・`"deadline_exceeded"`・`"fault"`・`"helper_exited_while_closing"`）。wildcard なし。

##### 記録（4.1・4.2・4.4）
| event | level | target | 書く所 | fields |
|-------|-------|--------|--------|--------|
| `close_helper_exited` | info | `kanade` | `CloseByHelperExit` | `ghost`（`config.ghost_name`）・`phase`（`phase_label`）・`pending_close`（bool）・`kind`（`ShioriFaultKind`）・`reason`・`treated_as_close = true` |
| `fault_after_decided` | info | `kanade` | `Keep` | `kept`（`TermCause::label`、`Stopped` なら `"stopped"`）・`kind`・`reason` |
| `unload_failed`（今ある） | error | `kanade` | `unloading_reply` | 今の `error` に `cause`（`TermCause::label`）を足す |

- 入口の今の記録（`shiori_down`・`shiori_failed`・`translate_failed`・`host_complete_failed`）は、event 名とレベルを変えずに残す。届いた事実の記録で、上の表の記録が決めた終わり方を表す。
- 席は areka-session の `ghost_quit`、手伝いの終了コードは shiori のアクターの `helper_exited` で引く（4.1）。

**Implementation Notes**
- Integration: `schedule/mod.rs` は 779 行から 30 行ほど増える。判定と記録は `helper_exit.rs` に置き、`mod.rs` は呼ぶだけにする。
- Validation: `helper_exit_tests.rs` で段ごとに固定する（Testing Strategy）。
- Risks: 殻は `Unloading` へ入った一括の中で降ろしまで進めるので、`Keep` の腕は本番の道では今のところ通らない。運行表の不変条件として固定する。

#### StopCauseMap（`actor_stop.rs`・`post_settle.rs`）

| Field | Detail |
|-------|--------|
| Intent | 内部の止まり方 `HelperExitedWhileClosing` を公開の語彙へ写し、もう送れない相として扱う |
| Requirements | 1.3, 1.5, 1.6, 4.5 |

**Contracts**: Service [x]
- `stop_cause_of`: `TermCause::HelperExitedWhileClosing` → `KanadeStopCause::CloseSilent`（wildcard なしの表に 1 行足す）。
- `stop_term`: `Forced | Fault(_) | HelperExitedWhileClosing` のとき閉じるきっかけの台本を `None` にする（死んだ手伝いの別れの台詞は再生し終えていないので載せない）。
- `post_settle::never_sends`: `Unloading{Fault(_) | HelperExitedWhileClosing}` と `Stopped` を「もう送れない相」とする。死んだ手伝いへ控えの `OnHostComplete` を送らず、`host_complete_undelivered` の `warn` で件数を残す（今の `Fault` と同じ）。
- areka-session の判定（`fault_of`・`session_mark_verdict`・`on_seat_stopped`・切り替えの止まり）は、公開の `CloseSilent` をそのまま今の扱い（終了コード 0・告知なし・印を消す・名簿を落とさない）で読む。

### kanade 殻と shiori のアクター

#### HelperLivenessProbe（`shiori/probe.rs`・`shiori/real.rs`・`lifecycle.rs`）

| Field | Detail |
|-------|--------|
| Intent | 手伝いの死を、プロセスが終わったかどうかで観測し、失敗の返事より先に共有の置き場へ書く |
| Requirements | 1.7, 3.4, 4.3 |

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
// shiori/probe.rs
impl ShioriProbe {
    /// 手伝いのプロセスが終わったと shiori のアクターが観測したか（一度立ったら戻らない）。
    pub fn helper_exited(&self) -> bool;
    pub(crate) fn note_helper_exited(&self);
}

// shiori/real.rs
pub const HELPER_EXIT_GRACE: Duration = Duration::from_millis(100);

pub trait ShioriBackend {
    // 既存のメソッドは変えない
    fn status_within(&mut self, grace: Duration) -> HelperStatus {
        let _ = grace;
        self.status()
    }
}

// areka-shiori-client lifecycle.rs
impl HelperLifecycle {
    /// 終わっていなければ `timeout` まで終わりを待ってから、sticky の死活を返す。
    pub fn status_within(&mut self, timeout: Duration) -> HelperStatus;
}
```
- `report_exit_once` は、`Exited` を初めて見たときに `probe.note_helper_exited()` を呼んでから `helper_exited` を記録し、`ShioriDown` を送る。正規の降ろしの後（`unloaded`）は今までどおり何もしない。
- `run_shiori_loop` の `Request` の腕: `handle_call` の結果が輸送の失敗（`Failed(Ipc | Timeout | Handshake)`）なら、`reply.send` の前に `backend.status_within(HELPER_EXIT_GRACE)` を呼び、続けて `report_exit_once` を呼ぶ。成功の往復と SHIORI のエラー応答（`Failed(Shiori | Status)`）では何もしない（待ちを足さない・旗も立てない）。待ちは `probe.set_busy(Idle)` の後に置き、上限の見張りが待ちを往復の続きと数えないようにする。
- `ShioriConnection::status_within` は `self.helper.status_within(grace)` を呼ぶ。偽物の backend は既定（`status()`）のまま。
- Preconditions: 往復（`get`／`notify`）の内側からは呼ばない（今の `status` と同じ契約）。
- Postconditions: 失敗の返事を kanade が受け取った時点で、手伝いが `grace` 以内に終わっていれば旗は立っている。
- Invariants: 旗は `false → true` の一方向。

**Implementation Notes**
- Integration: 輸送の失敗で終わった往復にだけ最大 `HELPER_EXIT_GRACE` の待ちが足される。生きている手伝いが返す SHIORI のエラー応答（知らないイベントへの 400 など）は遅らせない。手伝いが生きたままの時間切れ（数十秒の上限）に比べて小さい。
- Validation: `real_liveness_tests.rs`（偽物の backend で `Failed` と `Exited` を返し、返事を受け取った直後に旗が立ち、`ShioriDown` が届いていること。`Running` なら旗も `ShioriDown` も無いこと）。`lifecycle.rs` の試験（終わる代役で `Exited`、終わらない代役で上限の後に `Running`）。
- Risks: 呼び出しの失敗とプロセスの終わりの観測の間が `HELPER_EXIT_GRACE` を超えると、閉じる途中でも故障になる（実機の確かめで記録の順を見る）。

#### ShellLivenessSync（`actor.rs`）

| Field | Detail |
|-------|--------|
| Intent | 失敗の返事を運行表へ入れ直す直前に、置き場の旗を `State::helper_gone` へ写す |
| Requirements | 1.7, 3.4 |

**Contracts**: State [x]
```rust
pub fn spawn_kanade_translating(
    config: KanadeConfig,
    shiori: Sender<ShioriMsg>,
    sakura: Sender<TalkCommand>,
    resource_sink: ResourceSink,
    stop_sink: Option<Sender<KanadeNotice>>,
    seams: TranslateSeams,
    liveness: ShioriProbe,
) -> (Sender<KanadeMsg>, ActorHandle);
```
- 写すのは、入れ直す入力が `Input::ShioriReply{outcome: Failed(_), ..}` か `Input::TranslateDone(Err(_))` のときだけ（`state.helper_gone |= liveness.helper_exited()`）。
- 受信箱から読んだメッセージの処理の初めには写さない。受け付けより先に観測された死は、`ShioriDown` が受信箱で終了の要求より先に読まれて故障になる（3.1）。初めに写すと、受信箱でまだ読まれていない `ShioriDown` より先に死を知り、後から読んだ終了の要求の後で閉鎖に数えてしまう。
- `spawn_kanade`・`spawn_kanade_with_stop_sink` は `ShioriProbe::default()`（旗は立たない）を渡す。この 2 つの起こし方では、死は `ShioriDown` の腕だけで知る。

#### RuntimeWiring（`areka-ghost/src/runtime.rs`）
- `spawn_shiori_actor` が返した `shiori_probe` の複製を `spawn_kanade_translating` の `liveness` へ渡す。`GhostRuntime` が持つ `shiori_probe` は今までどおり（`shutdown_within` の見張りと areka-session の読みが使う）。

### areka-session

#### SeatCloseReclassify（`seat_closing_helper_exit.rs`・`seat_closing.rs`）

| Field | Detail |
|-------|--------|
| Intent | UI が閉鎖を受け付けた後で、kanade が終了の要求を読む前に起きた手伝いの死で、kanade が故障で止めた席を無言の閉鎖へ写し直す |
| Requirements | 1.1, 1.5, 1.8, 3.1, 3.4, 4.1, 4.4, 5.2 |

**Responsibilities & Constraints**
- 写し直すのは公開の `Fault` だけ。kanade がすでに `CloseSilent` を返した席には触らない（二重に決めない）。
- 判定は純粋関数に分け、配線（`World` から席の止まりかけと置き場を引く）は薄くする。

**Dependencies**
- Inbound: `ghost_quit::run_ghost_quit_phase` の、停止の知らせを取り出した直後で `switch_in_flight` の分かれ目より前（P0）。`on_seat_stopped` の先頭に置くと、切り替えの止まり（`ghost_switch::on_ghost_stopped` が `Fault` を先に `error!` で記録し、`on_seat_lost` へ進む道）を取りこぼすので、ここに置く。
- Outbound: `GhostSeats` → `GhostSession::runtime()` → `GhostRuntime::shiori_probe()`（P1）
- External: なし

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
// seat_closing_helper_exit.rs
pub(crate) fn treats_as_close(
    cause: &KanadeStopCause,
    closing: bool,
    gone_at_accept: bool,
    exited_now: bool,
) -> bool;

pub(crate) fn reclassify(world: &World, seat: GhostSeatId, stopped: KanadeStopped) -> KanadeStopped;

pub(crate) fn helper_exited(world: &World, seat: GhostSeatId) -> bool;
```
- `treats_as_close` は `matches!(cause, KanadeStopCause::Fault(_)) && closing && !gone_at_accept && exited_now` のときだけ真。
- `reclassify` は真なら `KanadeStopped{cause: CloseSilent, handoff: stopped.handoff, closing_script: None}` を返し、`close_helper_exited` を記録する。偽なら `stopped` をそのまま返す（記録しない。故障の記録は kanade と今の `ghost_quit` が書く）。
- `helper_exited` は席の実行系が無ければ `false`。

##### State Management
- `SeatClosing::closing` の各項を `(GhostSeatId, CloseScope)` から、席・閉じ方・`helper_gone_at_accept: bool` を持つ内部の構造体へ替える。`accept` で `helper_exited(world, seat)` を控える。`contains`・`release`・`forget_closing_seat` は席で引くまま。
- `run_ghost_quit_phase` で `reclassify` を呼ぶのは、`on_seat_stopped` の `release` より前（項を消す前に控えを読む）。

##### 記録
| event | level | fields |
|-------|-------|--------|
| `close_helper_exited` | info | `seat`・`ghost`（`seat_ghost_name`）・`phase = "close_request_unread"`・`kind`（`ShioriFaultKind`）・`reason`・`treated_as_close = true` |

- kanade の記録と同じ event 名にして、1 語の検索で両方を引けるようにする。`phase` の値で、kanade が終了の要求を読む前の死だったと分かる。

**Implementation Notes**
- Integration: `seat_closing.rs` は 612 行から 15 行ほど、`ghost_quit.rs` は 141 行から数行増える。`lib.rs` は触らない（`#[path]` で宣言）。
- Validation: `treats_as_close` の分岐を表で固定し、「すべて終了」で 2 席が止まる道を 1 本通す（Testing Strategy）。
- Risks: 受け付けの前に死が観測されていても、それが down-relay を経て kanade の受信箱で終了の要求より後に届くと、kanade が閉鎖に数える（間はスレッドの切り替え 1 回分）。areka-session の側も `CloseSilent` を受け取るので直さない。

## Error Handling

### Error Strategy
- 新しい失敗の道は作らない。判定の 3 つの腕（保つ・閉鎖・故障）は、どれも記録を 1 件残す（4.4）。故障の腕の記録は今ある入口の `error` が受け持つ。
- 降ろしの往復（`ShioriUnload`）は、閉鎖の腕でも今の故障と同じく行う。手伝いが死んでいれば shiori のアクターは `unload_non_clean`（warn）か `unload_failed`（error）を記録し、kanade は `Stopped` へ進む。止まり方は変えない（2.2）。
- panic は足さない。

### Monitoring
- 実機の記録で引く語: `close_request_accepted`（UI の受け付け）→ `helper_exited`（shiori-actor）→ `close_helper_exited`（kanade か session）→ `ghost_quit cause=CloseSilent` → `app_exit origin=KanadeStopped(CloseSilent)`。

## Testing Strategy

### 決定論テスト（kanade 運行表・`schedule/helper_exit_tests.rs`）
1. 閉じる途中の各段で `ShioriDown{HelperExited}` を入れると `Unloading{HelperExitedWhileClosing}`＋`[ShioriUnload]` になり、`close_helper_exited` が `info` で 1 件出る: `Steady{Some}`＋`pending_close`（話の途中）・`BootMain`＋`pending_close`（起動の途中）・`ChangePending`＋`pending_close`（取りやめ済みの合流）・`ChangeTalkWait` から `yield_to_close` で `Steady{Some}`＋`pending_close` へ移った後・`ClosePending{None}`・`ClosePending{Some}`・`CloseTalkWait`（5.1・1.1・1.4・1.8）。
2. 閉じる途中の相で `helper_gone = true` のまま `Failed(Ipc)` と `Failed(Timeout)` を入れると、どちらも同じ止まり方になる（1.7）。`helper_gone = false` で `Failed(Timeout)` なら `Fault`（3.4）。
3. `Steady{None}`（定常）・`BootInit`（起動の途中・控えなし）・`ChangePending`／`ChangeClosePending`／`ChangeCloseTalkWait`（控えなし）で死を入れると `Fault`（3.1・3.2）。
4. `Unloading{Quit|CloseSilent|DeadlineExceeded|Forced|Fault|HelperExitedWhileClosing}` と `Stopped` に `ShioriDown` を入れると、相も止まり方も変わらず行動は空で、`fault_after_decided` が出る（2.1・2.3・4.2）。
5. `HelperExitedWhileClosing` の後の出口の規則: 控えの `OnHostComplete` を送らない（`post_settle`）・`stop_cause_of` が `CloseSilent`・`stop_term` の台本が `None`（1.3・1.5）。既存の `shiori_down_after_the_farewell_stops_without_the_script` の期待をこの形へ直す。

### 殻と shiori のアクター
1. `real_liveness_tests.rs`: 偽物の backend が `Err(Ipc)` か `Err(Timeout)` を返し `status_within` が `Exited` を返すとき、返事を受け取った直後に `probe.helper_exited()` が真で、`ShioriDown` が `on_down` に届いている。`Running` のときは偽で、`ShioriDown` は無い。`Err(Shiori)`・`Err(Status)` では `status_within` を呼ばず、待ちも旗も無い（1.7・3.3・3.4・4.3）。
2. `actor_liveness_tests.rs`: 閉じる途中の運行状態から殻を 1 メッセージ駆動し、偽物の shiori が `Failed(Timeout)` を返す。旗が立っていれば停止の知らせは `CloseSilent`、立っていなければ `Fault`（1.7）。
3. `lifecycle.rs` の試験: `status_within` が、終わる代役で `Exited`、終わらない代役で上限の後に `Running` を返す。

### areka-session（`seat_closing_helper_exit_tests.rs`）
1. `treats_as_close` の表: `Fault` かつ閉じる途中かつ受け付けの時点で未観測かつ今は観測済み → 真。どれか 1 つが外れれば偽。`CloseSilent`・`Quit`・`Forced` は常に偽（3.1・3.4）。
2. 「すべて終了」で受け付けた 2 席が、1 席は kanade の決めた `CloseSilent`、もう 1 席は写し直した `Fault` で止まる。アプリの終わりの出所が `KanadeStopped(CloseSilent)` になり、`fault_of` が `None`（告知なし・終了コード 0）、`session_mark_verdict` が印を消す側、名簿を落とさない（5.2・1.5・1.8）。

### 今の檻（変えずに緑を保つ）
- `crates/areka-ghost/tests/ghost/spine_e2e_test_s3_helper_liveness_detected.rs`（定常で手伝いが死ぬ → `Fault`・3.1）。
- `schedule_tests.rs` の `shiori_down_goes_to_unloading_fault`（`Steady{Some}`・控えなし → `Fault`）と、`schedule_log_firing_tests.rs` の `error_shiori_down_logs`。
- 閉じる道の既存の試験（`seat_closing_*_tests.rs`・`close_*_tests.rs`）。手伝いが生きている終わり方は変えない（3.5）。

### 実機の確かめ（5.3〜5.6）
1. 排他テストの机を取る（`doc/impl-watch.md`）。
2. 既定のゴースト（emo2）1 体で areka を起こし、定常に入ってからタスクマネージャーの「タスクの終了」を押す。
3. 記録で次を確かめる: `close_helper_exited`（kanade か session）が 1 件・`ghost_quit cause=CloseSilent`・`app_exit origin=KanadeStopped(CloseSilent)`・終了コード 0・`alert ShioriFault` が無い・起動中の印が消えている。`helper_exited` が `close_helper_exited` より前に出ていること（失敗の直後の確かめが効いたこと）も見る。
4. もう一度起動し、`OnBoot` の Reference6 が `halt` でないことを確かめる。
5. `close_request_accepted` から areka の終わりの記録までの時間を読み、タスクマネージャーが本体を終わらせるまでの余裕の手がかりとして報告に残す。

## 決めたこと（設計の議論・2026-12-19）
- 失敗の直後に終わりを待つ上限 `HELPER_EXIT_GRACE` は 100 ms。待つのは輸送の失敗（`Ipc`・`Timeout`・`Handshake`）だけ。実機の確かめで、記録の順（`helper_exited` → `close_helper_exited`）と、閉じる途中で故障に倒れた回が無いかを見る。
- 「受け付けより先に消えた」は、shiori のアクターが死を観測した時点（メッセージを受けるたび・手空き 500 ms ごと・失敗の直後）で判断する。受け付けより前に死んでいても、観測が受け付けの後なら閉鎖に数える（要件 3.1 をこの形に直した）。
- 受信箱の順の揺れで拾い直した席の記録は areka-session が書く（`close_helper_exited`・`phase="close_request_unread"`）。kanade 側に 1 件の記録という形の例外として認める。kanade に書かせるには `msg.rs` に新しい知らせが要るため。
- 入口の今の記録（`shiori_down`・`shiori_failed`・`translate_failed`・`host_complete_failed`）は event 名・error のレベル・文言を変えずに残す。死んだ手伝いへの降ろし（`ShioriUnload`）も今の故障と同じく行い、`unload_non_clean`（warn）か `unload_failed`（error）が出るのを受け入れる。実際の終わり方は直後の `close_helper_exited` が表す。
- 端の 2 つは閉鎖に数え、直さない: ① 受け付けの前に観測された死の `ShioriDown` が、kanade の受信箱で終了の要求より後に届く場合（スレッドの切り替え 1 回分の隙間）。② areka 自身が後始末の上限の見張り（`shutdown_within`）で、閉じる途中に手伝いを終わらせた場合。
