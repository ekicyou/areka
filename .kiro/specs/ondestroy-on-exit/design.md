# 設計: ondestroy-on-exit

## Overview

**目的**: 終了・ゴーストの切り替え・ゴーストの読み直しで SHIORI を降ろす直前に、`OnDestroy`（NOTIFY・Reference なし）を 1 回送る。ゴーストの作者は、覚えたことを SHIORI が降りる前に書き出せる。

**利用者**: `OnDestroy` で記憶を書き出すゴーストの作者と、そのゴーストを areka で使う利用者。

**変わること**: kanade（運行表のクレート `areka-kanade`）が SHIORI を降ろす指示を作る 8 か所を、1 つの関数に集める。その関数が、降ろす原因を見て `OnDestroy` を先に並べるかを決める。`OnDestroy` の失敗は記録に残すが、降ろす手順と終わり方は変えない。

この文書は文書だけのウェーブで書いた。コードは変えておらず、Windows と SSP での測りもしていない。測る項目と仮の答えは「最初に測ること」に書いた。

パスの省略: `kanade/`＝`crates/areka-kanade/src/`、`session/`＝`crates/areka-session/src/`。行番号は `0f1b43b` のもの。

### Goals

- 要件の「SHIORI を降ろす経路」の 1〜7 と 9 で、終了の `OnDestroy` を unload の直前に 1 回送る。8 と 10 では送らない。
- `OnDestroy` へのエラー応答・往復の失敗・3 秒の打ち切りのどれでも、降ろす手順を最後まで進め、記録を残す。
- 送る・送らないの判断を 1 か所に置き、降ろす原因が増えたらコンパイルで気づけるようにする。
- 網羅台帳と `doc/compat-architecture.md` §8 を、実際の動きに合わせる。

### Non-Goals

- 読み直しの `OnDestroy`（Reference0＝`reload`）の中身と送る時点の変更。
- `OnDestroy` だけの短い期限、OS のシャットダウンの 3 秒の上限の変更。
- `OnDestroy` 以外の NOTIFY の返事の状態を新しく読むこと、途中の往復の失敗を全部記録すること。
- `OnClose`・`OnCloseAll`・`OnGhostChanging`・`OnOtherGhostClosed` のやり取りの変更。

## Boundary Commitments

### This Spec Owns

- 降ろす相（`Phase::Unloading`）への入口 `unloading::enter` と、終了の `OnDestroy` を送るかの判断。
- 終了の `OnDestroy` の組み立て `events::on_destroy`。
- `ChangeRequest` に足す欄 `on_destroy`（読み直しの `OnDestroy` を送ってあるか）と、その値を渡す `accept_switch` の引数。
- 終了の `OnDestroy` の失敗の記録 `on_destroy_failed` と、3 秒の打ち切りの段の語 `on_destroy_notify`。
- `OnDestroy` の返事の状態を読むこと（`\![reload,shiori]` の `OnDestroy` を含む）。
- 網羅台帳の `OnDestroy`・`OnClose`・`OnCloseAll` の行、それに合わせる報告と概況の数、§8 の該当の行。

### Out of Boundary

- 台詞の切れ目の口（`kanade/schedule/talk_gap.rs`）と、`session/reload.rs` の `start_shiori` が送る `OnDestroy(reload)`。
- 故障の判定（`kanade/schedule/helper_exit.rs`）と、席の側の写し直し（`session/seat_closing_helper_exit.rs`）。
- 3 秒の予算の計算（`session/session_end.rs`）と、見張りの発火の仕組み（`ShioriProbe::arm`・`try_fire` の取り合い）。足すのは段の語だけにする。
- 席を降ろす順と `OnOtherGhostClosed` を送る時点（`session/seat_closing.rs`）。

### Allowed Dependencies

- `kanade/schedule/unloading.rs` は、同じ `schedule` の型（`State`・`TermCause`・`Action`・`Phase`）、`events_destroy`、`crate::change::DestroyNotice` だけを使う。殻（`actor*.rs`）と `areka-shiori-client` は使わない。
- `areka-session` は `areka_kanade` が公開する `DestroyNotice` を使う。逆向きの依存は足さない。
- 状態を読む NOTIFY は、既にある `notify_reading_status_with_headers` を使う。新しい口は作らない。
- 外の依存（クレート）は足さない。

### Revalidation Triggers

- `TermCause` に値が増える、または `Action::ShioriUnload` を `unloading::enter` の外で作る変更。
- `ChangeRequest` の欄の変更、`accept_switch` の引数の変更。
- 一括の「先頭から全部実行し、最後の往復の返事だけを入れ直す」決まり（`kanade/actor.rs` の `execute_batch`）の変更。
- `ShioriCut::stage` の語の変更（`session/ghost_seats_shutdown.rs` の `seat_shiori_cut` がそのまま記録する）。
- 読み直しの `OnDestroy(reload)` を送る時点の変更。

## Architecture

### Existing Architecture Analysis

- 運行の判断は純粋関数 `step`（`kanade/schedule/`）が持ち、殻（`kanade/actor.rs`）は返された行動の列を実行するだけである。この分け方を保つ。
- `Unloading` の間に届いた SHIORI の返事は、中身を見ずに「降ろし終えた」と扱われる。そのため `OnDestroy` と unload は同じ一括に入れる。強制の終了が `OnClose` の NOTIFY で今そうしている。
- 降ろす指示を作る所は `close.rs` 2・`change.rs` 3・`mod.rs` 3 の計 8 か所にある。
- `kanade/schedule/events.rs` は 1,000 行ちょうどで、行を足せない。`kanade/actor.rs` は 988 行である。

### Architecture Pattern & Boundary Map

8 か所が同じ関数を呼び、その関数が原因・切り替えの要求・手伝い（32bit の補助プロセス）の生死の 3 つで送るかを決める。

```mermaid
flowchart TD
    Close[close の 204 と上限超過] --> Enter[unloading enter]
    Change[change の 204 と上限超過と黙った切り替え] --> Enter
    Quit[to_unloading_quit] --> Enter
    Force[force_quit] --> Enter
    Fault[to_unloading_fault] --> Enter
    Enter --> Cause{原因}
    Cause -->|故障 または 閉じる途中の手伝いの死| Plain[unload だけ]
    Cause -->|そのほかの 4 つ| Sent{読み直しの OnDestroy を送ってあるか}
    Sent -->|送ってある| Plain
    Sent -->|送っていない| Gone{手伝いの死を観測済みか}
    Gone -->|観測済み| Plain
    Gone -->|まだ| Both[OnDestroy の NOTIFY と unload]
```

依存の向きは今のまま、`areka-shiori-client` → `areka-kanade` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka` とする（右が左を使う）。

**決めたこと**

- 入口を 1 つにする（調査の案 A2）。原因は `match` で全部の値を書き、`_` を置かない。値が増えたら、送るかを決めるまでコンパイルが通らない。
- 「送ってある」は `State::change` の要求から読む。`State::change` は受理した切り替えだけを持ち、中止・取りやめで消える。このため要件 4.3・4.4 の「読み直しが成立しなかった」場合に、消し忘れが起きない。
- 手伝いの死の旗 `State::helper_gone` も見る。選択肢のイベントが手伝いの死で失敗したときは会話が続くので、死の知らせ（`ShioriDown`）を読む前に終了へ進みうる。旗を見ないと、areka が気づいた後にも送り、要件 6.5 に反する。ここで「気づいた」とは、kanade が旗を立てたか死の知らせを読んだことを指す。知らせがまだ kanade の受信箱に在る間に終了へ進んだときは `OnDestroy` を送り、すぐ失敗して `on_destroy_failed` を 1 件残す。続きの動きは変わらない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| Runtime | Rust 2024（ワークスペースの版 0.3.0） | 全部の変更 | 新しい依存は無い |
| Messaging | `areka-shiori-client`（ワークスペース内） | 状態を読む NOTIFY | 口は既存。警告の名前だけを変える |
| Observability | `tracing` 0.1 | `on_destroy_failed`・`shiori_wait_cut` | steering `logging.md` に従う |

## File Structure Plan

行数は「今 → 見込み」。どれも 1,000 行以下に収める。

### 新しいファイル

| ファイル | 持つもの | 見込み |
|---|---|---|
| `kanade/schedule/unloading.rs` | 降ろす相への入口 `enter` と、送るかの判断 | 55 |
| `kanade/schedule/unload_paths_tests.rs` | 降ろす道の全部で、送る・送らない・回数・順を確かめる単体テスト | 330 |
| `kanade/schedule/events_destroy.rs` | `on_destroy` の組み立て（形のテストを中に置く） | 45 |
| `kanade/actor_on_destroy.rs` | 終了の `OnDestroy` の往復の失敗を記録する `note_failure` | 35 |
| `kanade/actor_on_destroy_tests.rs` | 失敗しても unload へ進むこと・記録の件数のテスト | 190 |

### 直すファイル（本番）

| ファイル | 直すこと | 行数 |
|---|---|---|
| `kanade/schedule/mod.rs` | `unloading`・`events_destroy` の宣言。`force_quit`・`to_unloading_quit`・`to_unloading_fault` が `enter` を呼ぶ。3 つの説明に `OnDestroy` を足す | 823 → 830 |
| `kanade/schedule/close.rs` | 204 と上限超過の 2 か所が `enter` を呼ぶ。中のテスト 5 本の期待値 | 577 → 585 |
| `kanade/schedule/change.rs` | 3 か所が `enter` を呼ぶ | 452 → 448 |
| `kanade/schedule/events.rs` | 冒頭の表の `OnDestroy` の行と、許可の表のコメントを、行数を増やさずに直す | 1000 → 1000 |
| `kanade/change.rs` | `DestroyNotice` と `ChangeRequest::on_destroy` | 198 → 213 |
| `kanade/lib.rs` | `DestroyNotice`・`events::on_destroy` の公開、`actor_on_destroy` の宣言 | 127 → 130 |
| `kanade/actor.rs` | `execute_batch` の `ShioriRequest` の腕に、`note_failure` の呼び出しを 1 行足す | 988 → 990 |
| `kanade/shiori/real.rs` | 状態を読む NOTIFY の対象に `OnDestroy` を足す | 670 → 672 |
| `kanade/shiori/probe.rs` | 段の語 `on_destroy_notify` | 311 → 316 |
| `crates/areka-shiori-client/src/client.rs` | 読めない返事の警告の名前と文、状態を読む口の説明を、他のゴースト専用でない形に直す | 491 → 491 |
| `session/ghost_switch_entry.rs` | `accept_switch` の引数 `on_destroy` を `ChangeRequest` へ写す | 367 → 370 |
| `session/reload.rs` | `start_switch` が対象から値を決めて渡す | 847 → 853 |
| `session/session_end.rs`・`session/ghost_seats_shutdown.rs` | 送る並びの説明に `OnDestroy` を足す（働きは変えない） | 202・163（変わらない） |

### 直すファイル（テストと足場）

- 足場: `crates/areka-runtime/src/spine.rs`（362 → 364）、`crates/areka-ghost/tests/ghost/spine_e2e_test.rs`（555 → 557）。
- 期待値・型の欄・足すテスト: 「Testing Strategy」の表に書いたファイル。大きいものは `session/ghost_switch_tests.rs`（928 → 940）、`kanade/actor_tests.rs`（876 → 878）、`crates/areka/src/runtime_tests/spine_conformance_script.rs`（879 → 885）。

### 直すファイル（文書）

- `doc/ukadoc-coverage/ledger/shiori.toml`（`OnDestroy`・`OnClose`・`OnCloseAll` の行）
- `doc/ukadoc-coverage/report/shiori.md`・`doc/ukadoc-coverage/report/summary.md`（道具で作り直す）
- `doc/ukadoc-coverage/briefing.md`（`[[barrier]]` の数）
- `doc/compat-architecture.md` §8

## System Flows

### 送る並び

`[ ]` は 1 つの一括で、間にほかのイベントは入らない。

| 場面 | 一括 | 原因 |
|---|---|---|
| 台詞の終わり・`\-`・`\-` を予約した台本の中断 | `[OnDestroy, unload]` | `Quit` |
| 終了・切り替えの `OnClose` が 204 | `[OnDestroy, unload]` | `CloseSilent` |
| 別れの台詞・送り出しの台詞の上限超過 | `[OnDestroy, unload]` | `DeadlineExceeded` |
| 切り替えのイベントを送らない切り替え・`\![reload,ghost]`・更新・上書きインストール | `[OnDestroy, unload]` | `CloseSilent` |
| `\![reload,shiori]` | `[unload]` | `CloseSilent` |
| 強制の終了（1 体の値） | `[OnClose, OnDestroy, unload]` | `Forced` |
| 強制の終了（「すべて」の値。OS のシャットダウンと隠れた席） | `[OnCloseAll, OnClose, OnDestroy, unload]` | `Forced` |
| 終了の握手に入った後の強制の終了 | `[OnClose, OnDestroy, unload]` | `Forced` |
| 故障 | `[unload]` | `Fault` |
| 閉じる途中の手伝いの死 | `[unload]` | `HelperExitedWhileClosing` |

- **`post_settle` との並び**: 終了・切り替えの始まりで `Tag` つきの post の完了が残っていれば、`settle_shutdown` が一括の最初の往復の前へ `OnHostComplete` を並べる。`OnDestroy` を往復として先に置くので、並びは `[OnHostComplete…, (OnCloseAll, OnClose,) OnDestroy, unload]` になる。`OnDestroy` と unload の間には入らない。`post_settle.rs` は変えない。
- **起動の前と途中の強制の終了**: `force_quit` は相を見ずに `enter` を呼ぶ。`OnInitialize` を送ったかによらず、`OnClose` の後に `OnDestroy` を送る。SHIORI の読み込みの失敗を kanade が読む前に強制の終了が届いた場合だけは、今の `OnClose` と同じく往復がすぐ失敗し、`on_destroy_failed` を 1 件残して止まる。
- **切り替えの取りやめ**: 保留の切り替えは `quit_dropping_pending` が捨てる。取りやめた切り替えは `yield_to_close` が `State::change` から取り出す。どちらも後の終了の `enter` が 1 回だけ送る。
- **受理していない読み直し**: `OnDestroy(reload)` を送った後に切り替えの要求が届かない・断られる・保留のまま終了に負けると、`State::change` は空のままである。後の終了で終了の `OnDestroy` が送られる。

### OS のシャットダウンで `OnDestroy` の返事を待つ間に 3 秒に達したとき

```mermaid
sequenceDiagram
    participant UI as 窓の手続き
    participant K as kanade
    participant S as shiori アクター
    participant W as 見張り
    participant H as 補助プロセス
    UI->>W: 見張りを張る
    UI->>K: ForceQuit
    K->>S: OnCloseAll と OnClose
    S-->>K: Notified
    K->>S: OnDestroy
    S->>H: 送って返事を待つ
    W->>H: 3 秒で終わらせる
    W->>W: shiori_wait_cut stage on_destroy_notify
    S-->>K: Failed
    K->>K: on_destroy_failed を記録
    K->>S: unload
    S-->>K: 既に終わっている
    K-->>UI: 停止
    UI->>UI: 残りの席と後始末を続ける
```

打ち切りの後の unload は、手伝いが既に終わっていれば待たずに戻る（`crates/areka-shiori-client/src/lifecycle.rs` の `request_clean_shutdown_within` の手順 1）。席の印の判定は `ShioriCut` の有無だけを見るので、今の規則のまま動く。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 台詞の終わりで送る | 降ろす入口 | `unloading::enter`（`Quit`） | 送る並び |
| 1.2 | 204 で送る | 降ろす入口 | `enter`（`CloseSilent`） | 送る並び |
| 1.3 | 上限超過で送る | 降ろす入口 | `enter`（`DeadlineExceeded`） | 送る並び |
| 1.4 | `\-` で送り `OnClose` を足さない | 降ろす入口 | `to_unloading_quit` | 送る並び |
| 1.5 | NOTIFY・Reference なし | `OnDestroy` の組み立て | `events::on_destroy` | — |
| 1.6 | 1 回だけ | 降ろす入口 | `enter`（`Unloading` への入口は 1 つ） | 送る並び |
| 1.7 | unload との間に送らない | 降ろす入口 | 同じ一括・`post_settle` との並び | 送る並び |
| 1.8 | 返事の台本を再生しない | 既存の `handle_call`・`execute_batch` | NOTIFY の返事は `Notified`・最後の返事だけを入れ直す | — |
| 1.9 | 2.x の形で送る | 既存の `encode_for`、状態を読む NOTIFY | `notify_reading_status_with_headers` | — |
| 2.1 | 終わるゴーストだけ | 降ろす入口（kanade はゴーストごとに別） | — | — |
| 2.2 | 1 体ごとに直前で送る | 降ろす入口 | `enter`・`force_quit` | 送る並び |
| 2.3 | 隠れたゴーストへ | 降ろす入口 | `force_quit`（`UserAll`） | 送る並び |
| 2.4 | 強制の終了で送る | 降ろす入口 | `force_quit` | 送る並び |
| 2.5 | 降りた後は送らない | 既存の `GhostRuntime::shutdown` | kanade が止まっていれば `ForceQuit` が届かない | — |
| 2.6 | 起動の前でも送る | 降ろす入口 | `force_quit` は相を見ない | 送る並び |
| 2.7 | `OnOtherGhostClosed` を保つ | 変えない（`session/seat_closing.rs`） | — | — |
| 3.1 | 送り出しの後に送る | 降ろす入口 | `to_unloading_quit`・`enter` | 送る並び |
| 3.2 | 送り出しの上限超過 | 降ろす入口 | `enter`（`DeadlineExceeded`） | 送る並び |
| 3.3 | イベントを送らない切り替え | 降ろす入口・切り替えの要求 | `begin_change`・`DestroyNotice::Send` | 送る並び |
| 3.4 | 読み直し・更新・上書き | 切り替えの要求 | `accept_switch(.., DestroyNotice::Send)` | 送る並び |
| 3.5 | 降ろし終えてから次へ | 変えない（停止の通知の後に起こす） | — | — |
| 3.6 | 取りやめたら送らない | 降ろす入口 | 中止は `Steady` へ戻り `enter` を呼ばない | 送る並び |
| 3.7 | 途中の終了で 1 回 | 降ろす入口 | `quit_dropping_pending`・`yield_to_close` | 送る並び |
| 4.1 | `\![reload,shiori]` に足さない | 切り替えの要求 | `DestroyNotice::AlreadySent` | 送る並び |
| 4.2 | 読み直しの形と時点を保つ | 変えない（`start_shiori`・`talk_gap`） | — | — |
| 4.3 | 成立しなかった後は送る | 切り替えの要求 | `State::change` は受理した要求だけ | 送る並び |
| 4.4 | 終了が割り込んだら送る | 切り替えの要求 | 同上 | 送る並び |
| 5.1 | シャットダウンで送る | 降ろす入口 | `force_quit`（`SystemAll`） | シャットダウン |
| 5.2 | 3 秒に含める | 変えない（`ShioriProbe` は往復を問わず数える） | `WaitBudget` | シャットダウン |
| 5.3 | 達したら続ける | 打ち切りの段・失敗の記録 | `execute_batch` | シャットダウン |
| 5.4 | 印の規則を保つ | 変えない（`SeatsDown::unclean`） | — | シャットダウン |
| 5.5 | 打ち切りの記録 | 打ち切りの段 | `ShioriCut::stage` | シャットダウン |
| 6.1 | エラー応答の警告 | 状態を読む NOTIFY | `shiori_error_response` | — |
| 6.2 | 往復の失敗の記録 | 失敗の記録 | `note_failure`・`on_destroy_failed` | シャットダウン |
| 6.3 | 終わり方を変えない | 降ろす入口・失敗の記録 | `TermCause` は往復の前に決まる | — |
| 6.4 | 故障で送らない | 降ろす入口 | `sends_on_destroy`（`Fault`） | 送る並び |
| 6.5 | 気づいた後は送らない | 降ろす入口 | `HelperExitedWhileClosing`・`State::helper_gone` | 送る並び |
| 6.6 | 送出の記録 | 既存の `round_trip_raw` | `shiori_request` | — |
| 7.1 | 台帳 | 文書の直し | — | — |
| 7.2 | §8 の行と `OnClose` の行 | 文書の直し | — | — |
| 7.3 | 沈黙と SSP の記録を分ける | 文書の直し | — | — |
| 7.4 | ソースの説明 | 文書の直し | — | — |
| 8.1 | 経路 1〜10 のテスト | テスト | `unload_paths_tests.rs` ほか | — |
| 8.2 | 失敗でも進むテスト | テスト | `actor_on_destroy_tests.rs` ほか | — |
| 8.3 | 既存のテストを残す | テスト | — | — |
| 8.4 | 画面の更新を待たない | 降ろす入口 | 同じ一括で実行する | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| 降ろす入口 | kanade の運行表 | 降ろす相へ移り、送るかを決める | 1.1–1.4, 1.6, 1.7, 2.1–2.4, 2.6, 3.1–3.3, 3.6, 3.7, 5.1, 6.3–6.5, 8.4 | `State`（P0） | Service, State |
| `OnDestroy` の組み立て | kanade の運行表 | NOTIFY を 1 本組む | 1.5 | `events::raise`（P0） | Event |
| 切り替えの要求 | kanade の公開の型と session | 読み直しの `OnDestroy` を送ってあるかを運ぶ | 3.3, 3.4, 4.1, 4.3, 4.4 | `accept_switch`（P0） | State |
| 状態を読む NOTIFY | kanade の SHIORI の境界 | エラー応答を拾う | 1.9, 6.1 | `areka-shiori-client`（P0） | Service |
| 失敗の記録 | kanade の殻 | 途中の往復の失敗を記録する | 5.3, 6.2, 6.3 | `execute_batch`（P0） | Event |
| 打ち切りの段 | kanade の SHIORI の境界 | 3 秒の打ち切りの段の語 | 5.3, 5.5 | `ShioriBusy`（P0） | Event |
| 文書の直し | doc | 台帳と §8 | 7.1–7.4 | `ukadoc-survey`（P1） | — |

### kanade の運行表

#### 降ろす入口 `kanade/schedule/unloading.rs`

```rust
/// 降ろす相へ移り、送る場面なら終了の `OnDestroy` を unload の直前に並べる。
pub(super) fn enter(state: State, cause: TermCause) -> (State, Vec<Action>);

fn sends_on_destroy(state: &State, cause: &TermCause) -> bool;
```

- **事前条件**: 相はまだ `Unloading` でも `Stopped` でもない。`begin_change` は `State::change` を置いてから呼ぶ。
- **事後条件**: `state.phase` は `Unloading { cause }`。行動の列は `[ShioriRequest(on_destroy), ShioriUnload]` か `[ShioriUnload]`。
- **不変条件**: `areka-kanade` の本番のコードで `Action::ShioriUnload` を作るのはこの関数だけにする。
- `enter` は選択肢の帳簿と `Notice` には触らない。`clear_choice_ledger` と通知の差し込みは、今の呼び手に残す。

`sends_on_destroy` は、次の 3 つが全部成り立つとき真を返す。

1. 原因が `Quit`・`Forced`・`CloseSilent`・`DeadlineExceeded` のどれか。`Fault(_)`・`HelperExitedWhileClosing` は偽。6 つの値を全部書き、`_` を使わない。
2. `State::change` の要求の `on_destroy` が `AlreadySent` でない（`State::change` が空なら成り立つ）。
3. `State::helper_gone` が偽。

呼び手 8 か所の置き換え:

| 呼び手 | 原因 | 残す処理 |
|---|---|---|
| `close.rs` `on_close_pending`（204） | `CloseSilent` | 記録 |
| `close.rs` `on_close_talk_wait`（上限超過） | `DeadlineExceeded` | 時刻の更新と記録 |
| `change.rs` `begin_change`（イベントなし） | `CloseSilent` | `State::change` を先に置く |
| `change.rs` `on_reply_wait`（`OnClose` が 204） | `CloseSilent` | 記録 |
| `change.rs` `on_talk_wait`（上限超過） | `DeadlineExceeded` | 時刻の更新と記録 |
| `mod.rs` `force_quit` | `Forced` | `force_quit_calls` を相を変える前に求め、返った列の先頭へ差し込む |
| `mod.rs` `to_unloading_quit` | `Quit` | `clear_choice_ledger` |
| `mod.rs` `to_unloading_fault` | `Fault`・`HelperExitedWhileClosing` | `helper_exit::verdict`・`record`、`Keep` の早い戻り、`clear_choice_ledger` |

- **Risks**: `Action::ShioriUnload` を直に書く道は型では防げない。行動の型に印を足す形は、既存のテストの照合を多く書き換えるので採らない。`unload_paths_tests.rs` が今の道を全部確かめ、増えた道はレビューで見る。

#### `OnDestroy` の組み立て `kanade/schedule/events_destroy.rs`

```rust
/// 終了の `OnDestroy`（NOTIFY・Reference なし）。
/// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnDestroy:1
pub fn on_destroy(snapshot: &ExecutionSnapshot) -> ShioriCall;
```

- 中身は `events::raise("OnDestroy", Vec::new(), ShioriMethod::Notify, snapshot)`。`EventId::Static` なので、今の許可の表と要求の出どころの規則をそのまま通る。
- `Status` ヘッダは `State::snapshot_without_talk()` から作る。会話・選択・`nouserbreak` は載らず、通信中と見えているバルーンだけが写しから載る。終了の手順の `OnClose` と同じである。
- `areka_kanade::events` から公開し、`tests/` と他のクレートのテストが期待値を作るのに使う。

### 切り替えの要求 `kanade/change.rs` と `areka-session`

```rust
/// 切り替えで降ろすときの `OnDestroy` を、これから送るか、送ってあるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestroyNotice {
    /// 降ろす直前に、終了の `OnDestroy` を送る。
    Send,
    /// SHIORI だけの読み直しの `OnDestroy`（Reference0＝`reload`）を送ってある。
    AlreadySent,
}

pub struct ChangeRequest {
    pub target: ChangeTarget,
    pub origin: ChangeOrigin,
    pub raise_event: bool,
    pub on_destroy: DestroyNotice,
}

pub(crate) fn accept_switch(
    world: &mut World,
    seat: GhostSeatId,
    target: SwitchTarget,
    req: SwitchRequest,
    on_destroy: DestroyNotice,
) -> SwitchVerdict;
```

- 本番の呼び手は 2 つ。`session/ghost_switch_entry.rs` の切り替えの入口は `Send` を渡す。`session/reload.rs` の `start_switch` は、対象が `ReloadTarget::Shiori` なら `AlreadySent`、ほかは `Send` を渡す。
- `start_switch` が `ReloadTarget::Shiori` で呼ばれるのは、`poll_destroy` が `TalkGap::Reached` を受けた後だけである。`OnDestroy(reload)` を送らなかったとき（`NotSent`）と往復が失敗したときは、ここへ来ない。
- ネットワーク更新と上書きインストールの読み直しは、この 2 つの入口のどちらかを通るので、`Send` になる。
- `SwitchRequest` には欄を足さない。直に組む所が約 30 か所あり、差分が広がるためである。

### kanade の SHIORI の境界

#### 状態を読む NOTIFY `kanade/shiori/real.rs`・`areka-shiori-client`

- `handle_call` の NOTIFY の腕で、`EventId::OtherGhost(_)` に加えて `EventId::Static("OnDestroy")` のとき `notify_reading_status_with_headers` を呼ぶ。台本が書いた `\![notify,OnDestroy]` は `EventId::ScriptRaise` なので、今のまま状態を読まない。
- 400・500 番台と `ErrorLevel` つきの返事は、今の `round_trip_folding` が `shiori_error_response`（`warn!`）を 1 件残して `Notified` に写す。降ろす一括の中でも、読み直しの切れ目の待ちでも、続く動きは変わらない。
- **読み直しの `OnDestroy(reload)`**: 同じ腕を通るので、エラー応答のときに `shiori_error_response`、読めない返事のときに `notify_reply_unreadable` が 1 件増える。Reference0 と送る時点、`Notified` を受けた後の進み方は変わらない（要件 4.2）。名前で Reference を見分ける分かれ目は足さない。
- **読めない返事**: 成功として扱い、警告を 1 件残す。今の名前 `other_ghost_notify_unreadable` は他のゴーストへの NOTIFY だけを指すので、`notify_reply_unreadable` に変え、文も「NOTIFY の応答が読めない」にする。どのイベントかは `id` の欄で分かる。この名前を読むのは `client_tests.rs` と `client_shiori2_tests.rs` の 2 か所だけである。
- 返事の `Charset` は、今の状態を読む口と同じく採らない。2.x の相手にも同じ口が `GET Sentence` の形で送る。

#### 打ち切りの段 `kanade/shiori/probe.rs`

`try_fire` の `match` に、`ShioriBusy::Request { id, notify: true }` で `id` が `OnDestroy` の腕を足し、段の語を `"on_destroy_notify"` にする。`ShioriCut` の説明にも語を足す。

- `shiori_wait_cut` と席の記録 `seat_shiori_cut` は段の語をそのまま書くので、要件 5.5 を両方の記録で満たす。
- 置き場は Reference を持たない。シャットダウンの瞬間に `OnDestroy(reload)` を待っていた場合も同じ語になる。どちらも `OnDestroy` の通知の途中なので、語は事実と合う。

### kanade の殻

#### 失敗の記録 `kanade/actor_on_destroy.rs`

```rust
/// 降ろす一括の途中の `OnDestroy` が失敗したら、警告を 1 件残す（続きの動きは変えない）。
pub(crate) fn note_failure(state: &State, origin: &str, outcome: &ShioriOutcome);
```

`execute_batch` の `Action::ShioriRequest` の腕が、`round_trip_folding` の直後、`last_reply` へ入れる前に呼ぶ。`execute_batch` が受け取る `state` は `step` を終えた後の状態なので、降ろす一括なら相は `Unloading { cause }` である。

- 記録する条件: 相が `Unloading`、`origin` が `"OnDestroy"`、`outcome` が `Failed(_)`。
- 記録: `warn!(target: "kanade", event = "on_destroy_failed", cause = 原因の語, error = 失敗)`。
- 戻り値を持たず、`last_reply` に触らない。最後の往復は後ろの unload なので、`OnDestroy` の失敗は `step` へ入らない。終わり方は unload の結果だけで進み、原因は変わらない（要件 6.3）。
- 読み直しの `OnDestroy(reload)` は相が `Steady` なので、この記録は出ない。その失敗は今と同じく最後の返事として `step` へ入り、`shiori_failed` が残る。

## Error Handling

`OnDestroy` の失敗は、どれも降ろす手順を止めない。同じ名前の記録が 1 回の失敗で 2 件出る場面は無い。

| 起きたこと | 残る記録（各 1 件） | 続き |
|---|---|---|
| エラー応答（400・500・`ErrorLevel`） | `shiori_error_response`（`warn!`） | unload へ |
| SHIORI/4 の負の状態 | `shiori_error_response`（`warn!`） | unload へ |
| 読めない返事 | `notify_reply_unreadable`（`warn!`） | 成功として unload へ |
| 期限切れ・送れない | `on_destroy_failed`（`warn!`） | unload へ |
| 往復の途中で手伝いが終わった | `helper_exited`（`error!`・手伝いの側）、`on_destroy_failed`（`warn!`・運行の側） | unload は待たずに戻る（今と同じ `unload_non_clean` が残る） |
| 3 秒の打ち切り | `shiori_wait_cut`（段は `on_destroy_notify`）、`helper_exited`、`on_destroy_failed`、席の `seat_shiori_cut` | 同上。席は印に残る |
| `OnClose`・`OnCloseAll` の返事を待つ間に 3 秒の打ち切り（`OnDestroy` はその後） | `shiori_wait_cut`（段は `on_close_notify`）、`helper_exited`、席の `seat_shiori_cut`、続く `OnDestroy` がすぐ失敗して `on_destroy_failed` | 同上 |
| shiori のアクターとの線が切れた | `shiori_send_failed` か `shiori_reply_dropped`、`on_destroy_failed` | unload も失敗し `unload_failed`。今と同じに止まる |

- エラー応答は `round_trip_folding` が `Notified` に写した後で `note_failure` に渡るので、`shiori_error_response` と `on_destroy_failed` は同時に出ない。
- `helper_exited` は一度だけ出る（報告済みの旗がある）。原因の記録（手伝いの側）と、どのイベントが失敗したかの記録（運行の側）は役割が違うので、両方を残す。
- 手伝いの死の知らせ `ShioriDown` は kanade の受信箱に残り、kanade は読まずに止まる。席の側の写し直しは停止の原因が `Fault` のときだけ働くので、`Quit` などで止まった席には影響しない。

## 最初に測ること

要件の「実装の最初に確かめること」の 1〜4 は SSP だけで測れるので、最初のタスクにする。5・6 は areka が `OnDestroy` を送れないと測れない。送る処理と失敗の記録が入った直後に測り、session・areka の経路のテストと文書へ広げる前に結果を出す。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | メニューの「終了」と「全て終了」で SSP が `OnDestroy` を送るか・位置・Reference0 | `OnClose` → 別れの台詞 → `OnDestroy`（Reference0 は空か無し）→ unload | 送らない: 設計は変えず、§8 の新しい行に差を書く。位置が違う: **実装を止めて開発者に報告する**（要件 1.1・1.7）。Reference0 の形が違う: `events_destroy.rs` の `on_destroy` と要件 1.5 |
| 2 | メニューからの切り替えの順 | `OnGhostChanging` → 送り出しの台詞（204 なら `OnClose`）→ `OnDestroy` → unload | unload の直前でない: **止めて報告する**（要件 3.1） |
| 3 | 1 体だけの終了で `OnOtherGhostClosed` と `OnDestroy` の順 | `OnOtherGhostClosed` が先（台本の `\-` の記録と同じ） | §8 の `OnOtherGhostClosed` の行の文だけ。areka の順は変えない |
| 4 | OS のシャットダウンで SSP が送るか | 送る。測れなければ「測れなかった」と書く | §8 の新しい行の SSP の欄だけ |
| 5 | emo2・里々・YAYA・華和梨の検体が `OnDestroy` の後に unload できるか | できる。`unload_clean` が出て終了コードは 0 | できない検体があれば、名前と `unload_failed` の理由を添えて報告する。直すとすれば `unloading.rs` の `sends_on_destroy` だが、検体ごとの分かれ目は作らない |
| 6 | 2 体で 3 秒に収まるか・unload の書き出しが切れないか | 収まる。`os_session_end_done` の `ms` が 3,000 未満、`shiori_cut=false`、書き出したファイルの中身が揃う | 収まらなければ、各段の所要を添えて報告する。直す所は `sends_on_destroy` か要件 5 で、どちらも開発者が決める |

- 1〜4 は SSP 自身の `shiori.log` で見る。ぱすたさんのログは使わない。結果は `research.md` に、版と手順を添えて書く。
- 6 は `RUST_LOG` で `areka_kanade` を `trace` にし、`shiori_request` の時刻から各段の所要を出す。

## Testing Strategy

テストは決定論で書き、時刻は注入した値か、固まる台本（`HoldAt`）で作る。

### 経路とテストの対応（8.1）

kanade の `unload_paths_tests.rs` は `step` を直に呼び、返った行動の列を丸ごと比べる。`OnDestroy` の有無・回数・unload との順・Reference なしを 1 つの表明で見る。

| 経路 | kanade のテスト | session・areka のテスト（Windows でだけ走る） |
|---|---|---|
| 1 | 台詞の終わり・204・上限超過の 3 つ | `areka-ghost` の `spine_e2e_test_s4_close_handshake.rs`・`_s5_close_deadline.rs` の列 |
| 2 | `\-` の到達、`\-` を予約した中断 | `session/seat_closing_stop_tests.rs` の `a_script_end_takes_down_only_that_seat` に、終わる側 1 回・残る側 0 回を足す |
| 3 | （ゴーストごとの kanade なので 1 と同じ） | `session/seat_closing_stop_tests.rs`（620 → 640 行）の `a_handshake_takes_down_only_that_seat_and_the_app_keeps_running` に、終わる側 1 回・残る側 0 回を足す。`OnOtherGhostClosed` の時点・回数・Reference は `session/seat_closing_notice_tests.rs` を変えずに通して確かめる（2.7） |
| 4 | 強制の終了（`UserAll`・握手の前と後） | `session/ghost_swap/close_all_tests.rs`: 隠れた席に `OnCloseAll` → `OnClose` → `OnDestroy` → unload |
| 5 | 強制の終了（`User`）を、起動の前を含む、降ろす前の全部の相から | `session/seat_closing_whole_end_tests.rs`: 2 体に 1 回ずつ。先に降りた席は増えない |
| 6 | 送り出しの終わり・切り替えの `OnClose` の 204・上限超過・イベントなし | `crates/areka/src/session_tests/ghost_session_switch_tests.rs` と `session/ghost_call_flow_tests.rs` の列 |
| 7 | イベントなしの切り替え（`Send`） | `session/ghost_switch_reload_tests.rs`（`\![reload,ghost]` で 1 回・Reference なし）、`crates/areka/src/update/worker_path_tests.rs`（更新の後）、`session/ghost_switch_tests.rs`（切り替えの入口が `Send` を渡す＝上書きインストールの道） |
| 8 | イベントなしの切り替え（`AlreadySent`）は `[unload]` だけ | `session/ghost_switch_reload_tests.rs`: `OnDestroy` は `reload` つきの 1 回だけ |
| 9 | 強制の終了（`SystemAll`） | `session/session_end_deadline_tests.rs`: 固まらない終わりと、`OnDestroy` で固まる終わり |
| 10 | 呼び出しの失敗・`ShioriDown`・閉じる途中の手伝いの死・`helper_gone` の後の終了 | 既存の故障のテスト（列は変わらない） |

`unload_paths_tests.rs` には、次の 4 つも置く。

- `\![reload,shiori]` の要求が保留のまま終了に負けたとき、断られた後に終了したとき、どちらも終了の `OnDestroy` を 1 回送る（4.3・4.4）。
- 切り替えの 4 つの相への終了の指示が、合わせて 1 回だけ送る（3.7）。利用者の中断での取りやめは 0 回（3.6）。
- `Tag` つきの post の完了が残っていても、`OnDestroy` は unload の直前に在る（1.7）。
- `TermCause` の 6 つの値の表で、送る・送らないを固定する（6.3・6.4）。

### 失敗しても進むテスト（8.2）

- `kanade/actor_on_destroy_tests.rs`: 降ろす一括の `OnDestroy` に、期限切れ・線の切断・エラー応答・成功を返す偽の shiori で走らせる。どれも unload が届き、停止の原因が変わらない。`on_destroy_failed` と `shiori_error_response` は、「Error Handling」の表の件数になる。対照として、`Steady` での `OnDestroy(reload)` の失敗では `on_destroy_failed` が 0 件である。
- `kanade/shiori/real_headers_tests.rs`（399 → 440 行）: `OnDestroy` の NOTIFY が状態を読む口を通り、`OnInitialize` と台本の `\![notify,OnDestroy]` は通らない。
- `kanade/shiori/probe_tests.rs`: 段の語の表に `OnDestroy` を 1 行足す。
- `session/session_end_deadline_tests.rs`（361 → 372 行）: `HoldAt::Notify("OnDestroy")` で、段が `on_destroy_notify`、印が残り、後始末が最後まで進む。
- `kanade/shiori/real_shutdown_bound_tests.rs`: 打ち切りの後の列に `OnDestroy` を足し、止まるまで進むことを見る。

### 既存のテストの直し（8.3）

1 本も削らない。変えるのは次の 3 種類だけにする。

1. **期待値に `OnDestroy` を 1 つ足す**。areka-kanade の 47 本（`research.md` 6.1 の表）と、並びを丸ごと比べる他のクレートのテスト（同 6.2）。後者は読んで見つけた一覧なので、Windows で 1 回走らせて確定する。
2. **足場の既定の答え**。`areka-runtime` の `ScriptedShioriBackend::notify` と、`areka-ghost` のテストの同名の偽物は、台本に無い `OnDestroy` を記録してから `Ok(())` を返す。`OnTranslate` の既定と同じ書き方にする。2 回送る誤りは足場では止まらないので、回数は上の表のテストが見る。`areka-ghost` のテストの `Recorder`・`BoxedBackend` は状態を読む口を中継しないので、`OnDestroy` のエラー応答はそこでは見えない。エラー応答は `actor_on_destroy_tests.rs` で確かめる。
3. **型と名前の変更に伴う直し**。`ChangeRequest` を直に組む 12 か所に `on_destroy: DestroyNotice::Send` を足す。`accept_switch` を呼ぶテスト 2 か所に引数を足す。`other_ghost_notify_unreadable` を読むテスト 2 か所の名前を変える。`append_choice_tests.rs` は NOTIFY が来たら panic する補助を、名前を列へ入れる形に変え、期待の列に `OnDestroy` を足す。

### 走らせ方

- `areka-kanade`・`areka-shiori-client`・`areka-ghost`・`areka-runtime`・`areka-session`・`areka`・`log-capture-kit`（1,000 行の番人）を、Windows で走らせる。この文書を書いた環境では走らせていない。
- `ukadoc-survey` は台帳の直しの後に走らせる。

## 文書の直し

### ソースの説明（7.4）

- `kanade/schedule/events.rs` の冒頭の表の行を、「NOTIFY・終了と切り替えとゴーストの読み直しでは References なし（`events_destroy.rs`）、SHIORI だけの読み直しでは Ref0＝`reload`（台詞の切れ目の口の印）」に直す。許可の表のコメントも同じ 2 つの場面に直す。どちらも 1 行のまま置き換える。
- `force_quit`・`to_unloading_quit`・`ShioriCut`・`session_end.rs`・`ghost_seats_shutdown.rs` の説明で、降ろす前に送るものに `OnDestroy` を足す。
- `close.rs` の説明と 204 の記録の文にある「追加イベントなし」と、降ろす並びを `ShioriUnload` だけと書いた説明を、`OnDestroy` を送ってから降ろす形に直す。`crates/areka-kanade/tests/kanade/close_test.rs` の冒頭の説明も同じに直す。

### 網羅台帳（7.1・7.2）

`implemented` にするには、ソースに ukadoc の URL が 1 件以上要る。`events.rs` の許可の表に今ある URL を残し、`on_destroy` の説明にも同じ URL を書く。

- `OnDestroy` の行: `status = "implemented"`。`note` は次の中身にする。「組み立てる場所が無い」という今の文は消す。
  - 送る場面: 終了・ゴーストの切り替え・ゴーストの読み直し・更新の後の読み直し・起動中のゴーストへの上書きインストール・強制の終了・OS のシャットダウンでは、unload の直前に Reference なしで 1 回。SHIORI だけの読み直しでは、台詞の切れ目の前に Reference0＝`reload` で 1 回。
  - 送らない場面: SHIORI の呼び出しの失敗・補助プロセスの異常終了・読み込みの失敗。
  - ログ: 送出は `shiori_request`、エラー応答は `shiori_error_response`、往復の失敗は `on_destroy_failed`、3 秒の打ち切りは `shiori_wait_cut`（段は `on_destroy_notify`）。
  - 根拠の場所: `unloading.rs`・`events_destroy.rs`・`session/reload.rs`。決めた点は §8 の新しい行。
- `OnClose` と `OnCloseAll` の行: OS のセッションの終了の文を「`OnClose`（`OnCloseAll` の行では `OnCloseAll` と `OnClose`）を送り、続けて `OnDestroy` を送ってから SHIORI を降ろす」に直す。
- 状態を変えると、`report/shiori.md`・`report/summary.md` と、`briefing.md` の `[[barrier]]`（`list_shiori_event` の `implemented` を 1 増やし `absent` を 1 減らす。今の値なら 76 と 210）も直さないと `ukadoc-survey` のテストが落ちる。`briefing.md` の経緯の並びにも 1 行足す。写しの上で状態と数を変え、報告を `cargo run -p ukadoc-survey -- report` と `-- report-summary` で作り直して、整合のテスト 105 本が通ることを確かめた。
- 台帳の `owner` の登記は、実装を始めるときに行う。この文書のウェーブではしない。

### 互換の対応表 §8（7.2・7.3）

新しい行を 1 つ足す。

- **項目**: SHIORI を降ろす前の `OnDestroy`。ukadoc は「終了が指示された際に発生」とだけ書き、送る順、強制の終了と OS のシャットダウンで送るか、故障で送るか、Reference0 を付けないときの形のどちらを使うかを書いていない。
- **areka の動き**: unload の直前に NOTIFY で 1 回送る。切り替え・ゴーストの読み直し・強制の終了・OS のシャットダウンでも送る。SHIORI の故障では送らない。Reference は付けない。エラー応答と往復の失敗は警告に残して降ろし続ける。SHIORI だけの読み直しは `reload` つきの 1 回だけで、重ねない。定義点は `unloading.rs` の `enter`。
- **根拠**: 次の 2 つを分けて書く。
  - SSP の記録がある点: 台本の `\-` と `\![change,ghost,…]` で unload の直前（2.9.42・2.9.23）。`\![reload,ghost]` で空の Reference0（2.9.18。areka は付けない。`OnInitialize` の送り方と揃える）。「最初に測ること」の 1〜4 の結果。
  - 記録が無く areka が決めた点: 強制の終了、故障で送らないこと、更新の後の読み直しと上書きインストール、エラー応答の扱い。

直す行（行番号は今のもの）:

| 行 | 直すこと |
|---|---|
| 342 OS のシャットダウンの手順 | `OnCloseAll`→`OnClose` の後に `OnDestroy` を足す。3 秒に数えるものに `OnDestroy` の通知を足す。上限に達した段の語に `on_destroy_notify` を足す |
| 345 N 体の止める順と上限 | 席ごとの並びを `OnCloseAll`→`OnClose`→`OnDestroy` にする |
| 551 `OnOtherGhostClosed` を送る時点 | 「areka は閉じるときに `OnDestroy` を送らない」を 2 か所とも消す。SSP は `OnOtherGhostClosed` → `OnDestroy` → unload、areka は `OnDestroy` → unload → `OnOtherGhostClosed` と書く。理由は、kanade が止まった知らせを受けてから周りへ送る作りで、今の時点・回数・Reference を保つため。kanade の通知と結線していない席だけは、席を降ろす手順の中で周りへ先に知らせるので、SSP と同じ並びになる |
| 569 交代モード中の全員の終了 | 隠れたゴーストと OS のセッションの終了で送る NOTIFY に `OnDestroy` を足す |
| 330・355・368 知らせなしの切り替え・上書き・更新の後の読み直し | 「`OnGhostChanging` も `OnClose` も送らない」の後に、`OnDestroy` は送ることを足す |

## Performance & Scalability

- ふつうの終了と切り替えに、NOTIFY の往復が 1 回増える。画面の更新を待つ段は足さない（8.4）。
- `OnDestroy` に答えない SHIORI では、終了が要求の期限（既定 60 秒）だけ延びうる。その後の unload の 30 秒は今と同じである。`AREKA_SHIORI_REQUEST_TIMEOUT_MS=0`（無期限）では、終了が終わらない。0 は開発者がデバッグのために選ぶ値なので、特別扱いしない。
- OS のシャットダウンでは、`OnDestroy` が 3 秒を先に使い、unload の書き出しや後の席が間に合わなくなりうる。開発者が受け入れた決めで、測ることの 6 で確かめる。

## Migration Strategy

利用者のデータの形は変わらない。実装は次の順に進める。

1. SSP で 1〜4 を測る。並びが違えば止めて報告する。
2. kanade の核（`DestroyNotice`・`on_destroy`・`enter`・8 か所の置き換え）と、`accept_switch` の引数を入れる。`ChangeRequest` の欄が増えるので、kanade・session・areka の組み立てる所は同じ変更で直す。足場の既定の答えと、`OnDestroy` が 1 回増えることで変わる既存のテストの期待値も、同じ変更で直す。ここで既存のテストを全部通してから先へ進む。
3. 状態を読む NOTIFY、失敗の記録、打ち切りの段を足す。3 つは別のファイルなので並べて進められる。
4. 5・6 を測る。
5. session と areka の経路のテストを足す（kanade の経路のテストは 2 と 3 で一緒に足す）。
6. 文書を直す。
