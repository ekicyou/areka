# Design Document: msix-notification-listener

## Overview

**Purpose**: ほかのアプリが出した Windows の通知を areka が拾い、SHIORI イベント `OnOSNotification` で起きているゴーストの全員へ渡す。利用者が右クリックメニューで「通知を受け取る」を選ぶまで、通知は 1 件も読まない。

**Users**: ゴーストの作者は、送り元・題・本文を使って台詞を書く。利用者は、受け取るかをメニューで決め、いつでもやめられる。

**Impact**: 実行体 `areka` に、通知を拾う裏のスレッドを 1 本足す。kanade は、送ってよいイベントの名前が 1 つ増え、このイベントに関わる記録と、台本を送り直す 4 つのイベントの記録で中身を省く。台詞の受け口（6 つのクレート）は、担当外の合図の種類だけを記録に書く。areka-sakura は、知らないタグを `[` までで切って記録に書く（`\![` だけは命令の名前まで残す）。この 2 つは台詞の出どころによらない。ほかのイベントの動きは変えない。

### Goals

- MSIX 版は知らせの受け取り、zip 版は 5 秒ごとの読み取りで、同じイベントを送る。
- 1 つの通知につき、各ゴーストへ 1 回だけ送る。
- 通知の中身を、保存・送信・記録・panic の知らせのどこにも出さない。
- 判断の部分を、Windows の通知を使わずにテストできる形にする。

### Non-Goals

- 通知を消す・既読にする・areka から通知を出す・areka が動いていない間に通知を拾うこと。
- 設定画面の項目・送り元のアプリごとの絞り込み。
- zip 版で areka 自身の通知を除くこと（`tasktray-balloon` へ渡す）。

## Boundary Commitments

### This Spec Owns

- 許可の確かめ・同意の求め・拾い方の選択と切り替え・新しい通知の見分け（`crates/areka/src/os_notification/`）。
- `OnOSNotification` の名前・Reference の並び・打ち消しの決まり。
- 「受け取るか」の値（`PersistKey::OsNotification`）と、右クリックメニューの項目「通知を受け取る」。
- `OnOSNotification` とその返事、台本を送り直す 4 つのイベントについて、kanade の記録で中身を省く決まり（`crates/areka-kanade/src/private_event.rs`）。
- 合図の種類の名前を返す口（`dola` の `CueCommand::kind()`）と、担当外の合図の記録にそれを書く決まり。知らないタグの記録を切る決まり（`crates/areka-sakura/src/compile.rs`）。ワークスペースの全部の受け口の見張り（`crates/log-capture-kit/tests/cue_command_log_guard_test.rs`）。
- 作者と利用者向けの説明、`doc/settings-map.md` の P31 の行。

### Out of Boundary

- MSIX 版かどうかの判定（`msix-app-identity`）と、マニフェストの能力の宣言（`msix-package-build`）。使うだけで、`dist/msix/` は変えない。
- 申請の文・プライバシーポリシー・`dist/README.txt`・`book/src/install.md`（`msix-store-release`）。
- 台本から通知を出す働きと、zip 版での自分の通知の見分け（`tasktray-balloon`）。
- 選択肢の文字・別のイベントの台詞・ほかのゴーストへ回る台本・SHIORI が自分で書く記録に中身が出ること（要件 6.8 の説明で知らせる）。

### Allowed Dependencies

- `areka` は `areka-session`・`areka-kanade`・`areka-sylphya`・`wintf` の公開の口を使う。逆向きの依存は作らない。
- `areka-session` は `areka-kanade` のイベントの口を使う。通知のことは知らない。
- 外のクレートは `windows-future`・`windows-collections`・`windows-time`（どれも 0.101）を `areka` の直の依存に足す。3 つとも `Cargo.lock` に在る版で、新しく取り寄せる物は無い。
- `os_notification` の中の依存は `event` ← `watcher` ← `windows_port` ← `mod` の向きだけとする。`event` と `watcher` は Windows の束縛と World を使わない。

### Revalidation Triggers

- `OnOSNotification` の Reference の並びか打ち消しの決まりを変えるとき: 作者向けの説明・`msix-store-release` の申請の文・`private_event.rs`。
- `OnTranslate` の Reference の並び（特に Reference2 の元のイベントの名前）を変えるとき: `private_event.rs` の判定。
- `CueCommand::kind()` の返す物を変えるとき、合図を丸ごと書く受け口を足すか変えるとき: 要件 6.5 と、`cue_command_log_guard_test.rs` の許可表 `OWN_ADDRESS`。
- `tasktray-balloon` が通知の出し方を決めたとき: 自分の通知を除く決まり。
- 設定画面に「受け取るか」の項目を足すとき: `PersistKey::OsNotification` の書き手と、メニューの印の読み方。

## Architecture

### Existing Architecture Analysis

行番号はこの設計を書いた時点の物。

| 使う物 | 場所 | 使い方 |
| --- | --- | --- |
| World の据え付け | `crates/areka/src/main.rs:250` の `settings::load_at_boot` | 直後に `os_notification::install` を 1 行足す。ゴーストを出さない起動（MCP の中継・`--help`・`--offline-dump`）は 129〜149 行で戻るので、ここには来ない |
| 起動前の記憶の読み | `areka_session::boot_resolve::read_app_values` | 選択を 1 回読む |
| 記憶の書き | `areka_sylphya::save_scope`（手本は `seat_roster.rs:340-370`） | 選択を書く。`--option readonly` では、この関数が書かずに `Withheld` を返す |
| UI スレッドを起こす通り道 | `wintf` の `waking_channel`（`tick_waker.rs:91`） | 裏のスレッドから UI へ渡す |
| 終了の片付け | `areka_session::exit_wait::register_gate` | 終了が始まったときに UI スレッドで呼ばれる `on_close` だけを使う。門は「書き込み中」にしないので、終了は待たない |
| 席への送り | `areka-session` の `other_ghost_notice.rs` の `recipients`（15-32）・`send_get`（77-117） | そのまま使い、全員へ送る公開の関数を 1 つ足す |
| Windows の設定を開く形 | `crates/areka/src/menu/runtime_guide.rs:76-102` | 専用のスレッド・`init_com_for_shell`・`WindowsShell` を同じ形で使う |
| WinRT のイベントの登録 | `crates/wintf/src/com/display_info.rs:80-90` | 登録の印を持ち、外すときに使う |
| MSIX 版の判定と名前 | `areka_session::package::run()` の `identity()`（`family_name`） | 拾い方の選択と、自分の通知の見分け |

守る約束:

- `crates/areka-kanade/src/actor.rs` は 730 行の 1 行の置き換えだけにし、行数を増やさない。同じウェーブの `shell-tooltip` が 154 行付近に 4 行を足す。
- 送ってよいイベントの名前は `events_allowed.rs` の表の末尾に足す。
- 新しいソースのファイルは 1,000 行を超えない。

### Architecture Pattern & Boundary Map

判断（`Watcher`）を、Windows の口（`Port`）と UI の側から分ける。`Watcher` は渡された命令と経過だけで動くので、テストは偽の `Port` を渡して関数を直に呼ぶ。

```mermaid
graph TB
    Menu[通知を受け取る メニューの項目]
    Main[main]
    subgraph Areka[areka os_notification]
        Desk[窓口 UI スレッド]
        Watcher[Watcher 裏のスレッド]
        Port[WindowsPort]
        Event[event Reference の組み立て]
    end
    Store[areka-sylphya 記憶]
    Session[areka-session 全員への送り]
    Kanade[areka-kanade]
    Windows[Windows の通知]
    Main --> Desk
    Menu --> Desk
    Desk --> Store
    Desk --> Watcher
    Watcher --> Port
    Watcher --> Event
    Port --> Windows
    Watcher --> Desk
    Desk --> Session
    Session --> Kanade
```

**スレッドの分担**

| スレッド | すること |
| --- | --- |
| UI スレッド | 選択の表示と保存・裏のスレッドへの命令・同意の求め・ゴーストへの送り・終了の片付け |
| `os-notification`（areka につき 1 本・MTA） | 許可の確かめ・知らせの受け取りの登録と取り外し・一覧と中身の読み取り・新しい通知の見分け・Reference の組み立て |
| Windows が呼ぶスレッド | 知らせの受け取りの処理と同意の答え。命令を 1 つ積むだけで、中身も種類も見ない |
| 設定を開くスレッド（開くときだけ） | `ms-settings:privacy-notifications` を開く |

同意の求めを UI スレッドで呼ぶのは、Microsoft Learn が UI スレッドからの呼び出しを求めているためである。答えは `when` で受け、UI スレッドは待たない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
| --- | --- | --- | --- |
| Windows の口 | `Windows.UI.Notifications.Management.UserNotificationListener` | 許可・一覧・知らせ | 束縛は `crates/tool-bindings/src/areka.txt` に足して作り直す |
| 非同期の待ち | `windows-future` 0.101 | 裏のスレッドで `join`、同意の答えで `when` | `Cargo.lock` に在る |
| 一覧・時刻の型 | `windows-collections`・`windows-time` 0.101 | 生成した束縛が使う | 同上 |
| 記憶 | `areka-sylphya` の App の範囲 | 選択の保存 | 鍵を 1 つ足す |
| スレッドの間 | `std::sync::mpsc`・`waking_channel` | 命令と届け物 | tokio は使わない |

## File Structure Plan

### Directory Structure

```
crates/areka/src/os_notification/
├── mod.rs                  # 窓口（UI スレッド）: 据え付け・選択の読み書き・切り替え・届け物の処理・片付け
├── mod_tests.rs
├── watcher.rs              # 裏のスレッドの判断と待ちの繰り返し・Port の約束・命令と届け物の型
├── watcher_tests.rs        # 偽の Port で判断を直に呼ぶ
├── windows_port.rs         # Port の本物・同意の求め・Windows の設定を開く
├── windows_port_tests.rs
├── event.rs                # 通知の中身の型（Content）・Reference の組み立てと打ち消し
└── event_tests.rs
crates/areka/src/menu/
├── os_notification_frame.rs        # 「通知を受け取る」の項目
└── os_notification_frame_tests.rs
crates/areka/menu-icons/
└── bell.svg                # 手で描いたベルの原本
crates/areka-kanade/src/
├── private_event.rs        # 中身を記録に出さないイベントの判定
└── private_event_tests.rs
crates/log-capture-kit/tests/
└── cue_command_log_guard_test.rs   # 合図を丸ごと書く記録の見張り
```

### Modified Files

**areka**

- `crates/areka/src/main.rs` — `mod os_notification`、据え付けの 1 行、`wire_body_after_runtime` でのメニューの登記の 1 行。
- `crates/areka/src/menu/mod.rs` — `Frame::OsNotification` と `Frame::ALL`（16 → 17）。ファイルの頭の説明と `.kiro/steering/structure.md` の「枠 16 種」も 17 に直す。
- `crates/areka/src/menu/captions.rs`・`layout.rs`・`icons.rs`・`crates/areka/menu-icons/README.md` — 既定の名前・位置・絵。
- `crates/areka/src/menu/{layout,captions,icons,mod_registry,plan}_tests.rs`・`crates/areka/src/session_tests/ghost_session_{restart,switch}_tests.rs`・`crates/areka/tests/reactor_real_run/menu_look.rs` — 項目が 1 つ増えた分。
- `crates/areka/src/main_package_order_tests.rs` — ゴーストを出さない起動が、据え付けより前に終わること。
- `crates/areka/src/tick_gate_config_producers_tests.rs` — `os_notification/mod.rs` の行を足す。`shell-tooltip` も 1 行足すので、後に着地する方が数を合わせる。
- `crates/tool-bindings/src/areka.txt`・`crates/areka/src/bindings.rs`（生成）。
- `Cargo.toml`・`crates/areka/Cargo.toml`・`Cargo.lock` — 上の 3 クレート。

**areka-session**

- `crates/areka-session/src/other_ghost_notice.rs` — `pub fn send_get_to_all`。
- `crates/areka-session/src/lib.rs` — `other_ghost_notice` を `pub mod` にする。中のほかの関数は `pub(crate)` のまま。
- `crates/areka-session/src/alert.rs` — 新しい鍵の呼び名「通知を受け取るか」（`match` が全部の鍵を挙げるため）。
- `crates/areka-session/src/other_ghost_notice_tests.rs`・`alert_memory_write_tests.rs`。

**areka-sylphya**

- `crates/areka-sylphya/src/persist/mod.rs`・`crates/areka-sylphya/src/keytable.rs` — 鍵を 1 つ足す。
- `crates/areka-sylphya/src/persist/persist_tests.rs`・`keytable_tests.rs`・`store/table_rows_tests.rs`。

**areka-kanade**

- `crates/areka-kanade/src/actor.rs` — 730 行の 1 行だけ。
- `crates/areka-kanade/src/lib.rs` — `private_event` の宣言。
- `crates/areka-kanade/src/schedule/script_log.rs`・`script_log_tests.rs` — 台本の全文を省く。
- `crates/areka-kanade/src/schedule/events_allowed.rs`・`events_tests.rs` — 名前を末尾に足し、「載る ID はすべて正典」という説明を「`OnOSNotification` だけは areka 独自」と直す。

**合図と知らないタグの記録（6.5）**

- `crates/dola/src/cue/command.rs`・`command_tests.rs` — `CueCommand::kind()`。
- 担当外の合図の記録を `kind()` に替える受け口:
  - `crates/areka-ghost/src/` の `prop_get_sink.rs`・`prop_set_script_sink.rs`・`prop_sink.rs`・`script_raise_sink.rs`・`sink.rs`（同じ働きの `command_kind` を消す）
  - `crates/areka-runtime/src/` の `call_cue.rs`・`change_cue.rs`・`move_cue.rs`・`reload_cue.rs`・`scope_cue.rs`・`switch_cue.rs`・`user_break_cue.rs`・`window_state_cue.rs`・`zorder_cue.rs`
  - `crates/areka-seriko/src/actor.rs`・`actor_sink.rs`
  - `crates/areka-emo-text/src/sink.rs`・`state.rs`
  - `crates/areka-session/src/readme/readme_cue.rs`
  - `crates/areka/src/install/install_cue.rs`・`crates/areka/src/update/update_cue.rs`
- `crates/areka-sakura/src/compile.rs` — 知らないタグの記録を切る。
- テスト: `areka-ghost` の `prop_get_sink_tests.rs`、`areka-runtime` の `scope_cue_tests.rs`、`areka-seriko` の `actor_dispatch_tests.rs`・`actor_parallel_tests.rs`、`areka-sakura` の `compile_arm_tests.rs`・`compile_parallel_tests.rs`、`areka` の `runtime_tests/consumer_ledger_agreement_tests.rs`・`runtime_tests/script_impact_tests.rs`。

**文書**

- `doc/compat-architecture.md`・`doc/settings-map.md`・`book/src/authors.md`・`book/src/usage-menu.md`・`book/src/trouble.md`・`.kiro/steering/tech.md`（足したクレートの用途）・`.kiro/steering/structure.md`（枠の数）・`THIRD-PARTY-NOTICES.md`（作り直して差が出たときだけ）。

## System Flows

### 「受け取る」を選んだとき

```mermaid
sequenceDiagram
    participant U as 利用者
    participant D as 窓口 UI スレッド
    participant W as Watcher
    participant O as Windows
    U->>D: 通知を受け取る を選ぶ
    D->>D: 選択を替えて保存する
    D->>W: Choose true
    W->>O: 許可を確かめる
    alt 許した
        W->>O: 知らせの受け取りを登録 または 読み取りを始める
        W->>O: 一覧を読み 今ある番号を覚える
    else まだ答えていない
        W->>D: AskConsent
        D->>O: 同意を求める 待たない
        O->>W: Consent
    else 拒んだ
        W->>D: OpenSettings
    end
```

- 起動のときに覚えていた選択が「受け取る」なら、同じ確かめをする。ただし、許可が「許した」でなければ何も出さず、記録だけを残す（1.9）。
- `Consent` が「許した」なら拾い始める。拒んだときと閉じたときは記録するだけで、設定の画面も開かない。求め自体が失敗したときは、警告を記録して `OpenSettings` を送る。
- 答えを待つ間は `consent_pending` を立て、もう一度選ばれても 2 つ目を求めない。待つ間に「受け取らない」へ戻していれば、「許した」が来ても拾い始めない。

### 1 回の拾い（どちらの拾い方も同じ）

```mermaid
flowchart TB
    Start[きっかけ 知らせか 待ちの時間の経過] --> Check{許可は許したか}
    Check -->|いいえ| Stop[登録を外し 番号を捨てて 記録する]
    Check -->|はい| List[一覧を読む 番号だけ]
    List -->|失敗| Fail[同じ理由の 1 回目だけ警告 5 秒後に読み直す]
    List -->|成功| Again{許可はまだ許したか}
    Again -->|いいえ| Stop
    Again -->|はい| First{覚えた番号が在るか}
    First -->|無い| Base[今の番号を覚えて終わる]
    First -->|在る| New[覚えていない番号を 届いた時刻の順に並べる]
    New --> Read[1 件ずつ 中身を読んで UI へ渡す]
    Read --> Keep[覚える番号を 今の一覧に置き換える]
```

- 一覧の後でもう一度許可を確かめる。許可を取り消すと一覧はエラーでなく空になるため、確かめないと、空の一覧を「全部消えた」と読み、許可が戻ったときに古い通知を新しい物として送ってしまう。
- 知らせは「一覧を読み直すきっかけ」としてだけ使う。積まれた複数の知らせは 1 回にまとめる。読んでいる間に来た知らせは次の 1 回になるので、取りこぼさない。

### 終わるとき

1. `begin_close` が UI スレッドで `on_close` を呼ぶ。
2. `on_close` は `Quit` を送り、窓口を World から外す。以後に届いた物は受け手が無く、イベントにならない。
3. areka は裏のスレッドを待たずに終わる。一覧の読み取りや同意の答えの途中でも、プロセスの終了で一緒に終わる。

`Quit` を明示して送るのは、知らせの受け取りの処理も命令の送り口を持っていて、窓口を外すだけでは通り道が閉じないためである。`FirstExit` が据わってから `on_close` までの間に届いた物は、届け物の処理が捨てる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
| --- | --- | --- | --- |
| 1.1 | 選択と許可がそろうまで読まない | Watcher | `Watcher::ready`・1 回の拾い |
| 1.2 | メニューの切り替えの項目 | メニューの項目 | `os_notification::is_on`・`toggle` |
| 1.3 | 選択の保存と既定 | 窓口・`PersistKey::OsNotification` | `read_choice`・`save_choice` |
| 1.4 | 保存の失敗 | 窓口 | `save_choice` の `Degraded` の枝 |
| 1.5, 1.10 | 再起動なしで拾い始める | Watcher | `Choose`・`Consent` |
| 1.6, 1.9, 1.11, 1.14 | 同意の求め | Watcher・窓口・WindowsPort | 「受け取る」を選んだとき |
| 1.7, 1.12, 1.13 | Windows の設定を開く | Watcher・WindowsPort | `OpenSettings`・`open_settings` |
| 1.8 | すぐやめる | Watcher・窓口 | `Choose` |
| 2.1 | 一覧の前に許可を確かめる | Watcher | 1 回の拾い |
| 2.2, 2.3 | 60 秒以内に気付く | Watcher | `Watcher::wait` の 30 秒 |
| 2.4, 2.5 | 許可の記録 | Watcher | `Watcher::refresh_access` |
| 3.1, 3.2 | 版ごとの拾い方 | Watcher・WindowsPort | `Watcher::start` |
| 3.3, 3.4 | 登録の失敗と拾い方の記録 | Watcher | `Watcher::start` |
| 3.5 | 5 秒の間隔 | Watcher | `Watcher::wait` |
| 3.6 | 拾い方で中身を変えない | Watcher・event | 1 回の拾い |
| 3.7, 3.8 | 一覧の失敗と回復 | Watcher | `Watcher::pick` |
| 3.9 | 中身を読めない 1 件 | Watcher | `Watcher::pick` |
| 3.10 | 待機の CPU 時間の増加が、コア 1 つの 1 % 以下 | Watcher | 実機の確かめ |
| 3.11 | UI を止めない | スレッドの分担 | 裏のスレッド |
| 4.1, 4.2, 4.3, 4.5 | 新しい通知だけ | Watcher | `seen` |
| 4.4 | 切り替えで重ねない | Watcher | 拾っている途中で拾い方が替わる道が無い |
| 4.6 | 届いた順 | Watcher | 時刻の順 |
| 4.7 | areka 自身の通知 | Watcher・WindowsPort | `own_family` |
| 4.8 | 拾えない場合の説明 | 文書 | `authors.md`・`usage-menu.md` |
| 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.10 | 名前と Reference | event | `references` |
| 5.7, 5.8, 5.9 | 全員へ GET | 全員への送り | `send_get_to_all` |
| 6.1, 6.2 | 保存も送信もしない | os_notification 全体 | Security Considerations |
| 6.3, 6.6, 6.7 | 記録・panic・持つ物 | Watcher・event・窓口 | Security Considerations |
| 6.4 | `trace` の Reference | private_event | `loggable` |
| 6.5 | 台詞の全文 | private_event・`script_log.rs`・合図の記録 | `is_private`・合図の種類だけの記録 |
| 6.8 | 防げない物の説明 | 文書 | `authors.md`・`trouble.md` |
| 7.1 | ゴーストを出さない起動 | `main.rs` | 据え付けの位置 |
| 7.2 | readonly | 窓口 | `save_choice` の `Withheld` の枝 |
| 7.3, 7.4 | 終了 | 窓口 | 終わるとき |
| 7.5 | 始められない | 窓口・Watcher | `install` の失敗の枝 |
| 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7 | 説明 | 文書 | 「文書の変更」 |
| 9.1, 9.2 | 申し送り | 申し送り | 「申し送り」 |
| 10.1 | 決定論のテスト | テスト | Testing Strategy |
| 10.2, 10.3, 10.4 | 設計の前の試し | `research.md` 12 章 | 済み。拾い方はそのまま採る |
| 10.5, 10.6, 10.7 | 実機の確かめ | 実機の確かめ | Testing Strategy |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
| --- | --- | --- | --- | --- | --- |
| 窓口（`mod.rs`） | areka・UI | 選択・命令・届け物・片付け | 1.2-1.4, 1.8, 7.2-7.5 | Watcher（P0）・`save_scope`（P0）・`send_get_to_all`（P0） | Service, State |
| Watcher（`watcher.rs`） | areka・裏 | 許可と新しい通知の判断 | 1.1, 1.5-1.14, 2, 3, 4 | Port（P0）・event（P0） | Service, State |
| WindowsPort（`windows_port.rs`） | areka・Windows | WinRT の呼び出し | 1.6, 1.7, 3.1, 3.2 | 束縛（P0） | Service |
| event（`event.rs`） | areka・純粋な関数 | Reference の組み立て | 5.1-5.6, 5.10 | なし | Service |
| メニューの項目 | areka・画面 | 切り替えと印 | 1.2 | 窓口（P0） | — |
| 全員への送り | areka-session | 起きている全員へ GET | 5.7-5.9 | `recipients`・`send_get`（P0） | Event |
| private_event | areka-kanade | 記録で中身を省く | 6.4, 6.5 | なし | Service |
| 文書 | — | 作者と利用者向けの説明 | 4.8, 6.8, 8 | — | — |
| 申し送り | — | ほかの spec へ渡す | 9 | — | — |

### Watcher

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Access { Unspecified, Allowed, Denied, Unknown(i32) }

/// 裏のスレッドへの命令。
pub(super) enum Command {
    Choose(bool),
    Changed,
    Consent(Result<Access, i32>),
    Quit,
}

/// UI スレッドへの届け物。中身を持つので Debug を付けない。
pub(super) enum Delivery {
    Notice(Vec<String>),
    AskConsent,
    OpenSettings,
}

/// Windows の通知の口（本物は WindowsPort、テストは偽物）。エラーは HRESULT の数だけを返す。
pub(super) trait Port {
    type Item;
    fn access(&self) -> Result<Access, i32>;
    fn list(&self) -> Result<Vec<(u32, Self::Item)>, i32>;
    fn created(&self, item: &Self::Item) -> i64;
    fn read(&self, item: &Self::Item) -> Result<Content, i32>;
    fn subscribe(&mut self) -> Result<(), i32>;
    fn unsubscribe(&mut self);
}

impl<P: Port> Watcher<P> {
    pub fn handle(&mut self, command: Command); // Quit は繰り返しの側が見る
    pub fn tick(&mut self);                     // 待ちの時間が過ぎた
    pub fn wait(&self) -> Option<Duration>;     // None は命令が来るまで眠る
}
```

`Watcher` が持つ物:

| 名前 | 意味 |
| --- | --- |
| `choice: bool` | 選択。起動のときの値は作るときに渡す |
| `access: Option<Access>` | 最後に確かめた許可。変わったときだけ記録する |
| `method: Option<Method>` | 今の拾い方（`Subscribe`・`Poll`）。拾っていなければ `None` |
| `poll_only: bool` | zip 版か、登録に失敗した後。その起動の間は戻さない |
| `seen: Option<HashSet<u32>>` | 覚えた番号。`None` は「次の一覧を、残っていた物として覚えるだけ」 |
| `list_error: Option<i32>` | 続いている一覧の失敗の番号 |
| `consent_pending: bool` | 同意の答えを待っている |
| `own_family: Option<String>` | MSIX 版の自分のパッケージの家族名。zip 版は `None` |

**決まり**

- `wait` は次のとおり返す。

| 状態 | 待ち |
| --- | --- |
| 選択が「受け取らない」 | `None`（時計を持たず、許可も見ない） |
| 許可が「許した」で、読み取りで拾っているか、直前の一覧が失敗している | 5 秒 |
| 許可が「許した」で、知らせの受け取りで拾っている | 30 秒（1 回の拾いを通す） |
| 許可が「許した」でない | 30 秒（許可だけを確かめる） |

- `tick` は、拾っている間は拾い方によらず「1 回の拾い」を通し、拾っていない間は許可だけを確かめる。知らせの受け取りが途中で止まっても、取りこぼしは最長で約 30 秒の遅れになる。同じ番号は `seen` が除くので、重ねて送らない。
- 許可の確かめを 30 秒ごとにするのは、直前の読み取りが長引いても 60 秒を超えないようにするためである。
- 起動のときは、選択によらず許可を 1 回だけ確かめて記録する。許可の状態を見るだけで、通知は読まない。
- 許可を確かめられないときは `Access::Unknown(番号)` として扱い、警告を 1 回記録する。`Choose(true)` のときも同じで、問い合わせも設定の画面も出さず、30 秒後に見直す。
- 拾い始めるのは `method` が `None` のときだけとする。同意の答えを待つ間に定期の確かめが「許した」を見つけて拾い始め、その後に `Consent` の「許した」が届いても、2 度目は始めない。
- 拾い始めは「登録 → 一覧を読んで番号を覚える」の順とする。逆にすると、その間に届いた通知を失う。
- 選択をやめたときと許可を失ったときは、登録を外し、`seen` と `method` を `None` に戻す。登録の失敗は拾い始めにしか起きず、そのとき `seen` は `None` なので、拾っている途中で拾い方が替わる道は無い（4.4）。
- `seen` は毎回、今の一覧に置き換える。Windows が欠けのある一覧を成功として返すと、次に戻った通知をもう一度送る。許可の取り消しで空になる場合だけは、一覧の後の確かめで防ぐ。それ以外の欠けは見たことが無いので、受け入れる。
- 並べ替えは `created` の昇順、同じ時刻は番号の昇順とする。中身を読むのは新しい物だけである。
- `family` が `own_family` と同じ通知は送らず、番号だけを記録する。`own_family` が `None` なら比べない。
- 中身を読めなかった通知は、番号とエラーの番号を記録して飛ばし、次の回にも読み直さない。
- 繰り返しは、届いている命令をまとめて取り出し、`Changed` を 1 つにまとめて最後に処理する。ほかの命令は届いた順に処理する。

### WindowsPort

- 裏のスレッドの始めに `CoInitializeEx(COINIT_MULTITHREADED)` を呼び、`UserNotificationListener::Current()` を 1 つ持つ。どちらかに失敗したら `os_notification_start_failed` を警告に残し、スレッドを終える（7.5）。
- `list` は `GetNotificationsAsync(Toast)` を `join` で待ち、番号と `UserNotification` を返す。番号の取れない要素は飛ばし、エラーの番号が変わるまで 1 回だけ警告を残す。
- `read` は、`AppInfo` から表示名と家族名、`Visual` の `GetBinding("ToastGeneric")` から文の要素を取る。表示名と家族名は取れなければ `None` とし、取れなかった値の名前とエラーの番号を `debug` で残す。パッケージの無いアプリで取れないのが普通かどうかは公式の文書に無いので、警告にはしない。`ToastGeneric` の組が無いときは、文の要素を空にする。文の要素を読む途中のエラーは `Err` とする。
- `NotificationChanged` の処理は `Command::Changed` を送るだけで、引数を読まない。
- エラーは `HRESULT` の数だけを上へ渡す。Windows のエラーの文は渡さない。
- 同じファイルに、UI スレッドが呼ぶ 2 つの関数を置く。

```rust
/// 同意を求める。答えは待たず、後で Command::Consent として送る。
/// 答えの受け口を登録できなかったとき（`when` の `Err`）も、失敗の `Consent` を送る。
pub(super) fn ask_consent(tx: Sender<Command>, waiting: Arc<AtomicBool>);
/// 専用のスレッドで Windows の設定の通知の頁を開く。失敗は警告に残す。
pub(super) fn open_settings();
```

### 窓口（`mod.rs`）

```rust
pub(crate) fn install(world: &mut World);
pub(crate) fn is_on(world: &World) -> bool;
pub(crate) fn toggle(world: &mut World);
```

- `install` は、覚えていた選択を読み、窓口を据え、裏のスレッドを起こし、届け物の処理を `Input` の段に足し、`exit_wait` に片付けを登記する。スレッドを起こせなければ警告を記録し、残りの起動を続ける。
- 窓口は `NonSend` で、選択・命令の送り口・届け物の受け口・2 つの関数（`ask_consent`・`open_settings`）を持つ。関数を欄に置くのは、テストで Windows を呼ばないためである。
- `toggle` は、選択を替え、保存し、`Choose` を送る。送れない（スレッドが居ない）ときは警告を記録する。
- 届け物の処理は、`Notice` を `send_get_to_all` へ渡し、`AskConsent` で同意を求め、`OpenSettings` で設定を開く。選択が「受け取らない」か `FirstExit` が在れば、3 つとも捨てる。
- `Choose(false)` は `consent_pending` も下ろす。捨てた `AskConsent` には答えが来ないためである。窓が出たまま選び直されたときに 2 つ目を出さないよう、窓口も答えを待っているかを 1 つ持ち、待つ間の `AskConsent` は捨てる。答えは窓口を通らずに `Consent` として届くので、窓口の印は答えの処理が下ろす。
- `waking_channel` を使うのはこのファイルだけにする。届け物が無い間、UI スレッドは起きない。

**選択の保存**

- 鍵は `PersistKey::OsNotification`、正式な名前は `areka.osnotification.receive`、値は `true`・`false`、無いときは `false` とする。知らない値は警告を記録して `false` とみなす。
- `keytable.rs` では、名前からの書き込みを断る行（`ByName::Refused(FixedWriterOnly)`）にする。MCP とゴーストの台本は、利用者の代わりに受け取りを始められない。
- 書きは `save_scope` を UI スレッドから直に呼ぶ。`Kvs` の書き方は、失敗すると `write_failure::fatal` で areka を終わらせるので、1.4 と合わない。`Degraded` は警告だけ、`Withheld`（readonly）は記録だけにする。
- `save_scope` は、ほかの areka が書いている間、最大 1 秒待つ。席の並びの記憶（`seat_roster.rs`）と同じ性質で、利用者がメニューを選んだときにだけ起きる。

### event

```rust
pub(super) const EVENT_ID: &str = "OnOSNotification";
/// 通知の中身。中身を持つので Debug を付けない。
pub(super) struct Content {
    pub family: Option<String>,
    pub app: Option<String>,
    pub texts: Vec<String>,
}

pub(super) fn references(content: &Content) -> Vec<String>; // いつも 3 つ
```

1 つの値ごとに次の順で直す。

1. CRLF・CR・LF・タブ・バイト値 1 を、それぞれ半角空白 1 つに置き換える。
2. `\` を `\\` に、`%` を `\%` に置き換える。`\` を先に行う。
3. 本文は、要素ごとに 1 と 2 を済ませてからバイト値 1 でつなぐ。

この後に `actor.rs:824-850` の掃除（CR・LF・NUL を取り除く）を通る。CR と LF は残っていないので、語がつながって読めなくなることは無い。NUL だけが掃除で消え、そのときの記録はイベントの名前と Reference の番号だけである。

### メニューの項目

- 名前は「通知を受け取る」。選択が「受け取る」のとき印（✓）を付ける。Windows の許可が無くても、印は選択を表す。
- 位置は「設定…」の上（同じまとまりの先頭）とする。SHIORI から名前を聞くリソースは無い。
- 絵は `bell.svg` を手で描く。`check.svg` に手描きの前例があり、生成の費用と利用条件の確かめが要らない。画風は `menu-icons/README.md` の決まり（16×16・線の太さ 0.9〜1.2）に合わせる。

### 全員への送り（areka-session）

```rust
/// 起きているゴーストの全員へ同じイベントを GET で送る。Reference は記録しない。
pub fn send_get_to_all(world: &World, id: &'static str, refs: &[String]);
```

- `GhostSeatIndex` の全部の席を起きた順に見て、`recipients(world, &[])` に在る席へ `send_get` を呼ぶ。
- 無い席は、`event_skipped_seat`（席・ゴーストの名前・イベントの名前）を `info` で記録する。
- 交代モードで順番待ちの席は、`send_get` の中の `withhold_event` が記録する。起動や切り替えの途中で kanade が断った分は、kanade の今の警告（名前と理由だけ）が残る。

### private_event（areka-kanade）

```rust
pub(crate) fn is_private(id: &str) -> bool; // id == "OnOSNotification"
pub(crate) fn loggable<'a>(id: &str, references: &'a Vec<String>) -> &'a dyn Debug;
```

- `loggable` は、`id` が `OnOSNotification` のとき、または `id` が `OnTranslate` で Reference2（元のイベントの名前）が `OnOSNotification` のとき、値の代わりに決まった文「（省略）」を返す。
- 再生した台本を areka が Reference に載せて送り直す 4 つのイベント（`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak`・`OnChoiceTimeout`）と、Reference2 がその 4 つのどれかである `OnTranslate` も、台本の出どころによらず省く。通知への返事でない台本は `script_log.rs` が `info` で書くので、調べ物の手掛かりは残る。
- 上のほかは元の列をそのまま返すので、今の記録の形は変わらない。名前の表は、`is_private` の 1 つと、送り直しの 4 つに分けて持つ。
- `actor.rs:730` は次の 1 行になる。

```rust
        references = ?crate::private_event::loggable(id, references),
```

- `script_log.rs` の `record` は、出どころのイベントが `is_private` なら、表示の語はそのまま（`Ghost:OnOSNotification`）、台本の代わりに「（通知への返事のため、台詞を省きました）」を `emit` へ渡す。翻訳を通った台本も、出どころは元のイベントのままなので同じ枝に入る。

### 合図の記録（dola と、台詞の受け口を持つクレート）

- 再生は、台詞を合図（`CueCommand`）に分けて全部の受け口へ配る。担当外の合図を `debug` で丸ごと書く受け口が在り、`RUST_LOG` で `debug` より細かい段を出すと、台詞の文字がログのファイルに残る（6.5）。
- `CueCommand` に、種類の名前だけを返す口を 1 つ置き、担当外の記録はそれを書く。台詞の出どころによらず省く。受け口は出どころを知らないためである。
- 自分宛の命令の書き方の誤りを知らせる警告は、今のまま値を書く。タグの引数に入れた中身は、要件 6.8 の「防げない物」に当たる。
- 知らないタグの記録（`raw_ignored`）は、綴りを `[` までで切る。`\![` だけは命令の名前まで残す。長くても 64 字にする。`[` や `"` が閉じていないと、残りの台本が全部 1 つのタグとして読まれるためである。
- `cue_command_log_guard_test.rs` が、合図を丸ごと書く行をワークスペース全体で探し、自分宛の誤りを知らせる行の許可表 `OWN_ADDRESS` と比べる。探すのは決まった 4 つの綴り（`TOKENS`）だけなので、別の名前の変数で書いた行は見つからない。

### 文書の変更

| 文書 | 足す中身 | 要件 |
| --- | --- | --- |
| `doc/compat-architecture.md` 8 章 | `OnOSNotification` の節（areka 独自・Reference・送る相手・送らない場合・打ち消しの決まり） | 8.1 |
| `book/src/authors.md` | 同じ中身、台詞の例、打ち消しの戻し方、タグの引数に入れるときの `]`・`,`・`"`、拾えない場合、SHIORI が自分で保存・送信できること | 8.2, 4.8, 6.8 |
| `book/src/usage-menu.md` | メニューの表の 1 行と「通知を受け取る」の節（始め方・やめ方・Windows の許可・拾わない場合・保存も送信もしないこと） | 8.3, 4.8 |
| `book/src/trouble.md`「人に渡す前に」 | areka が省く物と、省けない物（選択肢の文字・別のイベントの台詞・ほかのゴーストへ回る台詞・SHIORI が書く記録） | 8.4, 6.8 |
| `doc/settings-map.md` | P31「通知を受け取る」。4 節・5 節・7.2 節に加え、この文書の決まりに従って 2 節・3 節・5.6 節・7.4 節・7.6 節の数を合わせる | 8.7 |

マニュアルの新しい説明には、`book/AUTHORING.md` 7 章のとおり **【0.4.2 から】** を付ける（8.5）。`dist/README.txt`・`book/src/install.md`・`dist/msix/` は変えない（8.6）。

### 申し送り

| 相手 | 渡す物 | 時期 |
| --- | --- | --- |
| `msix-store-release` | 同意の求め方・イベントと Reference・中身の扱い | 設計の承認の後（9.1） |
| `msix-store-release` | 審査の人が試せる手順（入れる → メニューで選ぶ → 別のアプリの通知を出す → 台詞が出る） | 実機の確かめの後（9.2） |
| `shell-tooltip` | `actor.rs` の 1 行の置き換えと、`AREKA_PRODUCERS` の行の追加 | 実装を始めるとき |
| `tasktray-balloon` | zip 版で自分の通知を見分ける決まりを、通知の出し方と一緒に決めること | 設計の承認の後 |

## Data Models

新しく保存する値は 1 つだけである。

| 名前 | 範囲 | 値 | 無いとき | 書き手 |
| --- | --- | --- | --- | --- |
| `areka.osnotification.receive` | App | `true`・`false` | `false` | メニューの項目 |

`OnOSNotification` の Reference:

| Reference | 中身 | 無いとき |
| --- | --- | --- |
| 0 | 送り元のアプリの表示名 | 空文字 |
| 1 | 題（文の最初の要素） | 空文字 |
| 2 | 本文（残りの要素。バイト値 1 で区切る） | 空文字 |

## Error Handling

どの失敗も areka を止めない。記録に書くのは、通知の番号・件数・拾い方・許可の状態・読めなかった値の種類・エラーの番号だけである。

| 起きたこと | 動き | 記録 |
| --- | --- | --- |
| スレッドか `Current()` の失敗 | この起動では拾わない | `os_notification_start_failed`（warn） |
| 許可を確かめられない | 「許した」でない物として扱い、30 秒後にまた見る | `os_notification_access`（warn・変わったときだけ） |
| 登録の失敗 | その起動の間は読み取り | `os_notification_subscribe_failed`（warn）と、拾い方の `os_notification_started`（info） |
| 一覧の失敗 | 5 秒後に読み直す | `os_notification_list_failed`（warn・番号が変わるまで 1 回）、戻ったら `os_notification_list_recovered`（info） |
| 1 件の中身の失敗 | その 1 件を飛ばす | `os_notification_read_failed`（warn） |
| 番号の取れない要素 | その要素を飛ばす | `os_notification_id_failed`（warn・番号が変わるまで 1 回） |
| 届いた時刻が取れない | いちばん古い物として並べる | `os_notification_time_failed`（warn） |
| 送り元の表示名か家族名が取れない | 無いものとして送る | `os_notification_value_missing`（debug） |
| 同意を求められない | 設定の画面を開く | `os_notification_consent_failed`（warn） |
| 設定の画面を開けない | 何もしない | `os_notification_settings_failed`（warn） |
| 選択を保存できない | その起動の間は選択のとおり | `os_notification_choice_unsaved`（warn） |

## Testing Strategy

### 決定論のテスト（10.1）

偽の `Port` は、許可・一覧・中身・登録の結果を欄に持ち、呼ばれた回数を数える。スレッドも本物の時計も使わず、`handle`・`tick`・`wait` を直に呼ぶ。

- **`watcher_tests.rs`**
  - 選択が「受け取らない」の間、許可が「許した」でも `list` と `read` が 0 回。選択をやめた後に遅れて届いた `Changed` でも 0 回（1.1）。
  - 許可の 3 つの状態ごとの `Choose(true)` の動き、同意の答え 4 通り（許した・拒んだ・閉じた・失敗）、2 つ目の求めが出ないこと、起動だけでは求めないこと（1.5〜1.12, 1.14）。
  - 許可の変化の記録が 1 回ずつで、`wait` が決まりの表のとおりであること（2.2〜2.5, 3.5）。
  - 知らせが 1 度も来なくても、`tick` だけで新しい通知が 1 回だけ届くこと（3.1, 4.1）。
  - 登録の成功・失敗と、失敗の後は読み取りで続き、登録をやり直さないこと（3.1〜3.4, 4.4）。
  - 同意の答えを待つ間に定期の確かめで拾い始めた後、`Consent` の「許した」が届いても、登録が 1 回で、覚えた番号が残ること。
  - 残っていた通知を送らないこと。新しい 2 件を時刻の順に送ること。消えた通知で送らないこと。選び直しと許し直しの間の通知を送らないこと（4.1〜4.6）。
  - 許可の取り消しで一覧が空になっても、許し直した後に古い通知を送らないこと（4.3）。
  - 一覧の失敗の記録が 1 回で、回復を記録すること。1 件の失敗で残りを送ること（3.7〜3.9）。
  - `own_family` が同じ通知を送らず、`None` のときは比べないこと（4.7）。
- **`event_tests.rs`**: 打ち消し・置き換え・区切り・空の値（5.2〜5.6, 5.10）。
- **`mod_tests.rs`**: 選択の読み書き（保存先は一時フォルダ）、書けないときに選択が残り終了の指示が出ないこと、readonly で書かないこと、選択をやめた後と `FirstExit` の後の届け物を捨てること、片付けの後に `Quit` が届くこと（1.3, 1.4, 7.2〜7.4）。
- **`other_ghost_notice_tests.rs`**: 全員に 1 回ずつ届くこと、とばした席の記録（5.8, 5.9）。
- **`private_event_tests.rs`・`script_log_tests.rs`**: `actor.rs` の `round_trip_raw` を通して（`loggable` だけを呼ぶと、記録の行を元に戻しても緑のままになる）、`trace` まで記録を集め、目印の文字列を入れた `OnOSNotification` とその `OnTranslate`、台本を送り直す 4 つのイベントとその `OnTranslate` を通しても、目印が 1 度も出ないこと。ほかのイベントの記録が変わらないこと（6.4, 6.5）。
- **記録に中身が無いこと（6.3）**: `watcher_tests.rs` と `mod_tests.rs` の全部の失敗の枝でも、同じ目印で確かめる。
- **メニュー**: 印が選択と一致すること、選ぶと切り替わること、並びと絵の表（1.2）。

### 実機でしか確かめられないこと

使う通知は、試しに作った文だけにする（10.6）。

- 両方の版: 「受け取る」を選ぶ前に読まないこと、受け取る・受け取らない・許可の取り消し・許し直し、ほかのアプリの通知が 1 回だけ届くこと、選択が次の起動に残ること（10.5, 10.7）。
- 知らせの受け取りの間に許可を切ったときの動き。
- zip 版で、Windows 全体の許可を切ったときの `GetAccessStatus` の値。
- 5 秒ごとの読み取りで増える、待機の CPU 時間。areka のプロセスで、コア 1 つの 1 %（1 秒あたり 10 ミリ秒）以下であること（3.10）。
- 同意の問い合わせの窓が出る PC での見え方と、閉じたときの答え。手元の PC では窓が出なかったので、再現できなければ「確かめていない」と記録する。
- MSIX 版の areka 自身の通知で、家族名が一致すること。areka は通知をまだ出さないので、試しの包みから出した通知で見る。
- 文の要素が `ToastGeneric` に無い古い形の通知の動き。
- ストアから入れた物での動き（`msix-store-release` が公開した後）。

## Security Considerations

通知の中身は私信を含む。次の形で外へ出ないようにする。

- 中身を持つ型（`Content`・`Delivery`）に `Debug` を付けない。書き間違えて記録へ渡すと、コンパイルで止まる。
- `os_notification` の中では、中身を `format!`・`panic!`・`expect` の文に入れない。Windows のエラーは番号だけを持ち回る。
- 中身は、読んだ 1 件を Reference に組み立てて UI スレッドへ渡し、席へ送ったところで手放す。残すのは番号だけである（6.7）。
- 保存する値は選択だけで、通信の口は使わない（6.1, 6.2）。
- `OnOSNotification` の返事の台本が別のイベントへ回る道（`research.md` 2.2 の P5〜P8）は防がず、作者と利用者向けの説明で知らせる（6.8）。areka 自身が台本を送り直す P4 は `loggable` が省く。
- 受け取りを始められるのは利用者のメニューの操作だけで、MCP と台本からは変えられない。

## 設計の討議で決めたこと

| 議題 | 決定 | 理由 |
| --- | --- | --- |
| areka が台本を送り直すイベント | 4 つのイベントの Reference を、いつも記録しない | 漏らすのは areka 自身で、名前の表だけで防げる |
| 知らせが途絶えたときの備え | 30 秒ごとの確かめで一覧も読む | 途絶えても気付かずに失い続けない |
| 同意を拒んだか閉じた後の印 | 選択は「受け取る」のまま、印も残す。もう一度求めるには、一度外してから選び直す | Windows の設定で許せば、選び直さずに拾い始める |
| メニューの名前・位置・絵 | 「通知を受け取る」・「設定…」の上・手で描いたベル | 何が起きるかが名前で分かる |
| 同じ番号のまま中身が差し替わった通知 | 送らない | 更新のたびに話さない。1 つの通知に 1 回の決まりとも合う |
| 許可の確かめの間隔 | 30 秒 | 読み取りが長引いても 60 秒以内を守る |
| 「受け取らない」の間の許可の確かめ | 起動のときに 1 回だけ | 使わない人の負荷を増やさない |
| 文の要素が無い通知 | 題と本文を空にして送る | 送り元だけでも反応できる |
| 通知の文の中のバイト値 1 | 半角空白に置き換える | 本文の区切りと紛れない |
| 省いた台詞の記録の文 | 「（通知への返事のため、台詞を省きました）」 | — |
| MCP と台本から選択を変えること | 許さない | 受け取りを始められるのは利用者だけにする |
