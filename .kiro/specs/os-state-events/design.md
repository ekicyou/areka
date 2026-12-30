# Design Document: os-state-events

> 実物の確認は **2026-12-23・本ブランチ**（`d7c0dcf`）。コードは定義の名前とファイルで指す。
> この環境は Linux で、Windows の組み立て・テスト・実測はしていない。確かめていない事には **未確認** と書き、「Windows で測ること」に仮の答えと外れたら直す所を置く。測ることを最初のタスクにする。
> 調べた経過と比べた案は `research.md`（12 節が設計の段の追記）。結論は本書だけで読める。

## Overview

**Purpose**: PC のスリープ・電池・スクリーンセーバー・モニターの電源・ロック・利用者の切り替えを、正典の 14 のイベントとして、起きているゴースト全部の SHIORI へ送る。

**Users**: これらの台詞を書くゴーストの作者と、そのゴーストの利用者。

**Impact**: `system-property-values`（以下「向こう」）が作る知らせの窓に登録を 4 つ足し、窓の知らせを UI スレッドへ渡す出口を 1 つ付ける。UI スレッドの新しい区画 `os_events` が変化を判定し、席への配りの口 `seat_broadcast` が kanade へ送る。返った台本の再生は、今の `RaiseEvent` の道をそのまま使う。

### Goals

- 14 のイベントを、起きた変化につき 1 回、正典の Reference と順で送る。
- 変化の判定を、OS・時計・World に触らない関数で決め、偽の値だけで全部の場面を試せる。
- スリープと復帰の部分を、残りを変えずに後から足せる 1 か所に分ける（M5〜M7 の結果で止まりうるため）。
- `desktop-change-events` と `now-playing-events` が配りの口を使える。

### Non-Goals

- `system.*` の値を読む所・知らせの窓・5 秒の刻みを作ること（向こうが作る）。
- 後の 2 本のための知らせの種類・判定・設定を先に足すこと。
- ロックや消灯の間に再生を止めること、台詞の重なりを新しい決まりで解くこと。

## Boundary Commitments

### This Spec Owns

- 14 のイベントの送る場面・順・Reference と、起動の `OnBatteryNotify`。
- 変化の判定の状態（`OsTracker`）。`system.*` の値の状態とは別に持つ。
- 起きているゴースト全部へ 1 つの変化を配る口 `seat_broadcast::broadcast`。
- スリープの直前の待ち（合わせて 1 秒）と、`normal`／`auto` を見分ける 2 秒。
- kanade の起動の相 `BootBattery` と、電池の Reference を返す関数の口。
- 向こうの部品へ足す行（「向こうの設計に足すこと」）の中身。

### Out of Boundary

- 知らせの窓・スレッド・`InstantPort`・`NoticeDesk` の状態・立て直しの仕組み。
- 許す名前の表の置き場の決め（`key-press-event`）と、起動の `capability`（`shiori-capability-notify`）。
- kanade の受け付けの決まり（`drop_reason`）・返事の再生・交代モードの待ち行列。どれも変えない。
- `WM_ENDSESSION` の後始末・通知領域のアイコン・強制の最小化。

### Allowed Dependencies

- `os_events` → `seat_broadcast`・`system_env`（`OsNotice`・`Registration`・`NoticeOutlet`・`InstantPort`・`value/power.rs`）・`TalkClock`・`wintf` の `waking_channel`／`TickWaker`。
- `tasktray-minimize` が先に着地していれば、`os_events` → `iconify`（`on_session_connection` だけ）。
- `seat_broadcast` → `seat_closing`・`ghost_switch`・`seat_arrival`（受け手の絞り）・`ghost_swap`・`areka-kanade`・`areka-actor`。
- `other_ghost_notice` → `seat_broadcast`（送らない理由。逆向きには引かない）。
- `system_env` は `os_events` を引かない。`NoticeOutlet` の実体だけを受け取る。
- `areka-kanade` と `areka-ghost` は OS・電池・`areka-session` を知らないままにする。受け取るのは Reference の 4 つの文字列を返す関数だけ。
- **外部のクレートもワークスペースの依存の辺も足さない**。`Cargo.lock` は変えない。

### Revalidation Triggers

- 向こうの `NoticeDesk`・`OsNotice`・`Registration`・刻み・`BootHooks` の形が変わる。
- `RaiseEvent` の返信端を返す時点、または NOTIFY の返事を再生しない決まりが変わる。
- 起動の相の並び（`BootInit` から `BootPrefetch` まで）が変わる。
- UI スレッドか kanade が、知らせの窓へ同期に送るコードを足す。
- `broadcast` の引数か、受け手の絞りの条件が変わる（後の 2 本が確かめ直す）。

## Architecture

### Existing Architecture Analysis

- **送る道**: `KanadeMsg::RaiseEvent` は GET も NOTIFY も送り、処理が済むと返信端へ `RaiseOutcome` を 1 回返す。断った依頼も `NotSteady` をすぐ返す。受け手が先に消えていても `debug!` 1 行で続ける（`actor.rs` の `send_raise_reply`）。だから、待つのをやめた後の遅い返事は害にならない。
- **受け手**: `other_ghost_notice::recipients` は止まりかけ・切り替え中・呼び出しの起動の途中を黙って除く。ふつうの起動の途中は除かない。
- **席は UI スレッドの `World` にだけ在る**。知らせのスレッドは席へ直に送れない。
- **窓の手続きの再入**: `wintf-winmsg-executor` の窓は、手続きの最中に入れ子で届いた知らせを既定の処理へ回す（`Window::new_checked_ex`）。`recv_timeout` は知らせを配らないので、待つ間に入れ子は起きず、ほかの知らせは列に残って後で届く。
- **時計**: `dola::now()` は眠りの間は進まない。
- **隣の spec**（2026-12-30 の `main` で見直した）: `key-press-event` は着地済みで、許す名前の表 `schedule/events_allowed.rs`・`ghost_swap::is_booting`・`mark_booting_for_test` はもう在る。`system-property-values`・`shiori-capability-notify`・`property-catalog-lists`・`minute-hour-events`・`desktop-change-events`・`now-playing-events`・`tasktray-minimize` はタスク分解まで済み、未実装。`desktop-change-events` は本書の列・判定・配りの口を使う設計で、`now-playing-events` と `tasktray-minimize` とのつなぎは「相手が先に着地しているとき」に書く。

### Architecture Pattern & Boundary Map

**選んだ形**: OS の知らせを 1 本の列にして UI スレッドへ渡し、純粋な判定 → 配りの順に流す。知らせの窓は値に直して渡すだけ、判定は送り先を知らず、配りはイベントの意味を知らない。

```mermaid
graph TB
    Window[notify window thread] --> Desk[NoticeDesk]
    Sampler[sampler tick] --> Desk
    Desk --> Outlet[OsEventOutlet]
    Outlet --> Driver[os_events driver on UI thread]
    Driver --> Tracker[OsTracker]
    Tracker --> Gate[SleepGate]
    Tracker --> Watches[battery and watches]
    Driver --> Broadcast[seat_broadcast]
    Broadcast --> Kanade[kanade per seat]
    Kanade --> Shiori[SHIORI per seat]
    Kanade -. receipts .-> Window
    BootHooks[BootHooks] --> Boot[kanade BootBattery phase]
    Reader[BatteryReader] --> BootHooks
    Reader --> Driver
```

**Key Decisions**（`research.md` 7 節の議題 1〜9 の答えと、設計で足した決め）

| # | 決め | 理由と、採らなかった案 |
|---|---|---|
| 1 | スリープの直前は、知らせのスレッドの窓の手続きで待つ（W1）。`NoticeDesk::on_notice` は待たないままにし、待つ口 `NoticeOutlet::suspending` を別に作る | OS が `PBT_APMSUSPEND` の処理に約 2 秒を与えると文書に書いてある。呼び戻しで受ける案（W2）は、OS が終わりを待つと書いた文書が見つからない。UI スレッドで待つ案は描画と入力が止まる |
| 2 | `RegisterSuspendResumeNotification` を必ず登録する | モダンスタンバイの PC では、登録したプロセスにだけスリープの知らせが届くと文書に書いてある |
| 3 | 起動の `OnBatteryNotify` は、`KanadeConfig` に渡した関数を送る直前に呼ぶ。相 `BootBattery` を `username` の問い合わせの前に置く | 読み直しも同じ 1 か所で済み、今の起動のテストは関数が無いので変わらない。値を渡す案は、SHIORI の読み込みの間に古くなる |
| 4 | 配りの口は 1 つ。1 つの変化のイベントの列を受け、GET・NOTIFY と返信端の有無を選べる | 順番待ちを変化ごとに 1 回だけ見る決まり（1.5）は、列を受ける形でしか守れない |
| 5 | 充電の印は、電源の種類が変わった知らせの 1 秒後と 3 秒後に読み直す。印が変わったらやめる | 要件 8.4 が許す範囲。5 秒の刻みで読む案は同じ要件に反する。秒数は仮（M1 と一緒に測る） |
| 6 | 1 つの変化の GET は、返事を待たずに続けて送る | kanade は 1 通ずつ順に処理するので順は保たれる。返事を待つと UI スレッドに状態が増え、ほかの席の順ともずれる。後の台本が前の台本を置き換えるのは、マウスのイベントと同じ決まり（1.2） |
| 7 | 復帰の直後に台詞が重なっても、特別な扱いをしない。最後に台本を返したものが残る | 正典にも要件にも、選ぶ決まりが無い |
| 8 | スリープと復帰は `sleep.rs`・待つ口・登録 1 つにまとめ、ほかを作り終えた後に足す | M5〜M7 が外れたら、作る前に開発者へ報告する（9.5） |
| 9 | 向こうの実装を待つ。窓の部分を先に切り出さない | 切り出すと、口・束縛・刻みの骨組みを 2 回作る。先に実装したいときの順は「先に着地するとき」に書く |
| 10 | 電池の値は、知らせのスレッドで運ばず、UI スレッドが判定するときに `InstantPort::power` を読む | 読む所が 1 つになり、復帰の後に「今の値を 1 回だけ」（3.9）が場合分けなしで決まる。UI スレッドが塞がった間に戻った変化（抜いてすぐ差した）は届かない。これは許す |

### 依存の向き

`system_env/notice.rs`（知らせの型と出口の口）→ `os_events/{battery,watches,sleep}.rs`（純粋）→ `os_events/tracker.rs`（純粋）→ `os_events/outlet.rs`・`os_events.rs`（列・World）。`seat_broadcast.rs` は `os_events` を引かない。純粋な 4 つは `World`・`Sender`・`dola::now()` に触らない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 実行系 | Rust 2024・`std::sync::mpsc`・`areka_actor::reply_channel`・`wintf` の `waking_channel` | 列・返事・tick を起こす | 新しい同期の部品は作らない |
| Windows の束縛 | `windows-bindgen` 0.103.1・向こうの指示書 `areka-session.system_env.txt` | 登録と知らせの定数を足す | 使う名前がメタデータに在ることは `research.md` 4.5 で確かめた |
| 新しい依存 | 無し | — | — |

## File Structure Plan

### Directory Structure

```
crates/areka-session/src/
├── seat_broadcast.rs              # 1 つの変化を、起きているゴースト全部へ配る口
├── seat_broadcast_tests.rs
├── os_events.rs                   # 据え付けと、列を汲む UI スレッドの系
├── os_events_tests.rs             # 列から kanade の受信箱までの通しと、2 席の支え
├── os_events_seat_tests.rs        # 席の場面の通し
├── os_events_exit_tests.rs        # 終了と起動の場面の通し
└── os_events/
    ├── outlet.rs                  # NoticeOutlet の実体・時刻つきの列・スリープの待ち
    ├── outlet_tests.rs
    ├── tracker.rs                 # OsTracker（知らせ → 変化の並び）
    ├── tracker_tests.rs
    ├── battery.rs                 # 電池の値・Reference・変化の判定・BatteryReader
    ├── battery_tests.rs
    ├── watches.rs                 # モニター・セッション・スクリーンセーバーの判定
    ├── watches_tests.rs
    ├── sleep.rs                   # SleepGate（復帰の見分けと、待つ間の列）
    └── sleep_tests.rs
crates/areka-kanade/src/schedule/boot_battery_tests.rs   # BootBattery の相
crates/pilot/examples/pilot-os-events-probe/             # M1〜M10 と追加の測りの先進坑
```

どのファイルも 400 行より短い見込み。

### Modified Files

| ファイル（今の行数） | 変えること |
|---|---|
| `crates/areka-session/src/lib.rs`（181） | モジュールの宣言 2 つ |
| `crates/areka-session/src/ghost_session.rs`（763） | `register_systems` で `os_events::install`。簡易の起動（`boot_ghost` の倒れ先）に電池の関数を渡す |
| `crates/areka-session/src/runtime_boot.rs` | `boot_runtime` が電池の関数を渡す |
| `crates/areka-session/src/other_ghost_notice.rs`（142） | 受け手から除く条件を `seat_broadcast` の `unreceptive_reason` へ移し、`recipients` もそれを使う。答えは変えない。`now-playing-events` が先に着地していれば、`send_get_to_all` の中身を `broadcast` に寄せる |
| `crates/areka-session/src/seat_closing.rs`（637） | `app_ending` を crate の中へ公開する |
| `crates/areka-session/src/system_env/` の `notice.rs`・`port.rs`・`os/notify.rs`・`os/machine.rs`・`sampler.rs`・`value/power.rs`・`fake_test_support.rs`・`../system_env.rs` | 「向こうの設計に足すこと」のとおり |
| `crates/tool-bindings/src/areka-session.system_env.txt` と生成物 | 登録の関数・GUID・`PBT_*`・`SPI_GETSCREENSAVETIMEOUT`・レジストリの読み |
| `crates/areka-kanade/src/schedule/events_allowed.rs` | 末尾に 14 行 |
| `crates/areka-kanade/src/schedule/events_tests.rs`（762） | 許す名前の写しに 14 語 |
| `crates/areka-kanade/src/msg.rs`（740）・`src/lib.rs` | `KanadeConfig` の欄 1 つと型の公開 |
| `crates/areka-kanade/src/schedule/types.rs`・`mod.rs`（823）・`boot.rs`（364） | 相 `BootBattery`。`phase_label`・`is_live_phase`・`dispatch_phase`・**`awaits_reply`** にも足す |
| `crates/areka-kanade/src/actor_resources_tests.rs`・`schedule/` の `close_all_tests.rs`・`helper_exit_tests.rs`・`host_complete_reply_tests.rs`・`external_state_tests.rs`・`boot_sequence_tests.rs`・`translate_test_support.rs` | 相を並べる所に `BootBattery` を足す |
| `crates/areka-kanade/tests/kanade/failure_test.rs` | `BootBattery` の期限切れと通信の断 |
| `crates/areka-ghost/src/runtime_gate.rs`・`runtime.rs`（891） | `BootHooks` に欄 1 つ・`KanadeConfig` へ移す 1 行 |
| `crates/pilot/Cargo.toml`・`crates/tool-bindings/src/pilot.dev.txt` と生成物 | 先進坑の宣言と名前 |
| `doc/ukadoc-coverage/`・`doc/compat-architecture.md` §8 | 実装の始めと終わり（「文書」の節） |

`events.rs`・`actor.rs`・`steady.rs`・`change.rs` は変えない。

## System Flows

### 1 つの知らせが届くまで

```mermaid
sequenceDiagram
    participant OS as Windows
    participant N as notify thread
    participant U as UI thread driver
    participant K as kanade of each seat
    participant S as SHIORI
    OS->>N: window message
    N->>N: NoticeDesk updates state and unlocks
    N->>U: stamped notice and wake tick
    U->>U: OsTracker returns changes
    loop each change
        U->>U: pick recipients once per seat
        U->>K: RaiseEvent for every event of the change
    end
    K->>S: round trips in order
```

- 向こうの状態を書き換えてから渡すので、イベントを受けたゴーストが読む `system.*` は変化より前の値にならない（1.9）。電池とスクリーンセーバーの値は、読んだ時に OS へ聞く。
- 列は 1 本なので、OS が知らせた順がそのまま送る順になる。1 つの変化は「席を起きた順に、席ごとに全部のイベント」の順で送り、次の変化へ進む。
- UI スレッドが塞がっている間、知らせは列に残り、失われない。判定は届いた時刻で行うので、汲むのが遅れても `normal`／`auto` の答えは変わらない。

### スリープの直前

```mermaid
sequenceDiagram
    participant OS as Windows
    participant N as notify thread
    participant U as UI thread driver
    participant K as kanade of each seat
    OS->>N: PBT_APMSUSPEND
    N->>N: deadline is now plus 1 second
    N->>U: suspending with ticket
    U->>K: OnSysSuspend NOTIFY with reply end
    U-->>N: receipts of all seats
    loop each receipt until deadline
        K-->>N: outcome
    end
    N-->>OS: return from window procedure
```

**予算**: 窓の手続きに入った時刻から 1 秒を、次の全部で分け合う。足し算にしない。

| 使う所 | 見込み | 使い切ったとき |
|---|---|---|
| UI スレッドの次の tick を待つ | 約 16 ミリ秒 | 受け取りが来ないまま期限が切れる。券は列に残り、UI スレッドが空いた時に `OnSysSuspend` を送る |
| `normal`／`auto` を待っていた分を先に送る（2.11） | 往復 1〜数回 | 同じ期限で切れる |
| kanade が前の往復を終える・NOTIFY の往復 | 数ミリ秒〜（未確認・M6） | その席だけ待つのをやめ、`warn!` に残す |

- 期限は席ごとに置き直さない。受け取りを順に、残り時間で待つ。先の席で使い切れば、残りの席は待たずに答えの有無だけを見る。
- **止まり合い**: 知らせのスレッドが待つ相手は、UI スレッド → kanade → SHIORI のスレッドの順である。待つ間は `NoticeDesk` の錠も `World` も持たないので、`system.*` を読む SHIORI は止まらない。この 3 つが知らせの窓を待つ形は 2 つ考えられる。⑴ UI スレッドか SHIORI が、全部の窓へ同期に送る OS の関数を呼ぶ（DDE を使う `ShellExecute` など・未確認）。⑵ 補助プロセスの SHIORI が areka の窓へ同期に送る。どちらも 1 秒の期限で切れる。
- 待つ間、`WM_ENDSESSION` やほかのアプリの一斉の知らせも、知らせの窓では最大 1 秒遅れる。ゴーストの窓は UI スレッドなので遅れない。
- **1 回の眠りで待つのは 1 回だけ**。知らせのスレッドは、最後に待ち始めた時刻を持つ。そこから 2 秒以内に届いた 2 通目は二重の知らせとみなし、券を付けずに渡してすぐ戻る。二重に届いても合計は 1 秒を超えない。2 秒を過ぎた知らせは、復帰の知らせを受け損ねた後の新しい眠りとみなして、もう一度待つ。`dola::now()` は眠りの間は進まないので、起きていた時間だけで比べることになる。復帰の知らせと `Registered(SuspendResume)` でも時刻を消す。
- 列の受け手が居ない（終わりの途中）・受け手の席が 0 のときは、すぐ戻る。
- **眠りをまたいだ往復が失敗すると、そのゴーストは落ちる**。補助プロセスへの依頼は、相手の窓が応答しないと見なされたときと 60 秒を過ぎたときに失敗する。kanade は、定常の間は NOTIFY の失敗でも `Unloading{Fault}` へ進む。眠っていた時間がこの判定に数えられるかは未確認で、M6 で一緒に測る。起きるなら、作る前に開発者へ報告する（話し合いの 5）。

### 復帰の見分け

```mermaid
stateDiagram-v2
    [*] --> Awake
    Awake --> Asleep: Suspending
    Awake --> Deciding: ResumedAuto
    Awake --> Awake: ResumedByUser
    Asleep --> Deciding: ResumedAuto
    Asleep --> Awake: ResumedByUser
    Deciding --> Awake: ResumedByUser or Unlocked or 2 seconds
    Deciding --> Asleep: Suspending
```

| 今 | 届いたもの | 出す変化（この順） |
|---|---|---|
| `Awake` | `Suspending` | `OnSysSuspend` |
| `Awake`・`Asleep` | `ResumedAuto` | 出さない。`届いた時刻 + 2 秒` を期限にして待つ。眠りの知らせが無くても同じ（2.10） |
| `Asleep` | `ResumedByUser` | `OnSysResume`（`normal`）、電池の見直し |
| `Asleep`（前の `Suspending` から 2 秒以内） | `Suspending` | 出さない（二重の知らせ・1.8） |
| `Asleep`（前の `Suspending` から 2 秒を過ぎた） | `Suspending` | `OnSysSuspend`。復帰の知らせを受け損ねたとみなし、`debug!` に残す。`OnSysResume` は後から作らない |
| `Asleep` | ほかの知らせ | そのまま通す |
| `Deciding` | `ResumedByUser` | `OnSysResume`（`normal`）、待たせた知らせ |
| `Deciding` | `Unlocked` | `OnSysResume`（`normal`）、待たせた知らせ、`OnSessionUnlock` |
| `Deciding` | 期限が過ぎた | `OnSysResume`（`auto`）、待たせた知らせ |
| `Deciding` | `Suspending` | `OnSysResume`（`auto`）、待たせた知らせ、`OnSysSuspend` |
| `Deciding` | `ResumedAuto` | 出さない（二重の知らせ） |
| `Deciding` | ほかの知らせ | 列へ入れる |
| `Awake`（起動してから `OnSysResume` をまだ送っていない） | `ResumedByUser` | `OnSysResume`（`normal`）を 1 回、電池の見直し。眠りと自動の復帰の知らせがどちらも無くても待たない（2.10） |
| `Awake`（`auto` を送った後） | `ResumedByUser` | `OnSysResume`（`normal`）を 1 回だけ |
| `Awake`（復帰の知らせから 2 秒以内） | `ResumedAuto` | 出さない（登録の知らせと一斉の知らせの二重。`normal` をすぐ決めた後に来る分を、次の復帰と取り違えない） |
| `Awake`（`normal` を送った後・眠っていない） | `ResumedByUser` | 出さない（二重の知らせ） |

- **2 秒の時計**は `dola::now()`。眠った時間は数えない。期限と同じ時刻までの知らせは「2 秒以内」とする。
- 知らせは届いた時刻で判定する。`on_notice(at, …)` は、`at` より前に過ぎた期限を先に片付ける。列を全部汲んだ後に、今の時刻で期限を見る。UI スレッドが 5 秒塞がり、その間に「自動の復帰」と 1 秒後の「利用者の操作」が届いていれば、`normal` になる。
- 待たせた知らせは、イベントでなく**知らせのまま**並べ、決まった後に判定する。列の先頭に電池の見直しを 1 つ置き、待つ間の電池の知らせは足さない。だから、眠っていた間の変化は今の値 1 回にまとまる（3.9）。
- 待つ間はスクリーンセーバーの知らせも待つので、6 秒（5.1・5.2）より最大 2 秒遅れる。2.8 を優先する。
- 復帰の知らせが来ない PC では、`Asleep` のままになる。ほかのイベントと次の `OnSysSuspend` は送るが、`OnSysResume` は送れない。Microsoft の文書は、モダンスタンバイで復帰の知らせが届く時機を保証していない。M7 で測り、当たれば 9.5 に従う。
- `next_due` は、復帰を待つ間は復帰の期限だけを返す。過ぎた読み直しの期限を返すと、tick が毎回起きるため。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.4, 1.7 | 起きた順に 1 回ずつ・隠れていても送る・1 体の失敗で止めない | seat_broadcast | `broadcast` | 1 つの知らせ |
| 1.2, 1.3, 7.3 | 再生は今の決まり・NOTIFY は再生しない・ロック中も同じ | seat_broadcast | `KanadeMsg::RaiseEvent`（kanade は変えない） | — |
| 1.5 | 順番待ちは変化の始めに 1 回見る | seat_broadcast | `withhold_event` を変化ごとに 1 回 | 1 つの知らせ |
| 1.6 | 起動・終了・切り替えの途中は送らず記録 | seat_broadcast | `unreceptive_reason`・`is_booting`・kanade の `drop_reason` | — |
| 1.8 | 同じ状態は 1 回だけ | OsTracker・SleepGate | `on_notice` | 復帰の見分け |
| 1.9 | 変化より前の値を返さない | NoticeDesk・OsEventOutlet | 状態を書いてから `forward` | 1 つの知らせ |
| 1.10, 8.2 | 起動の時点・登録の成功が初めの状態 | OsTracker | `new`・`on_registered` | — |
| 2.1, 2.10 | `OnSysSuspend`・復帰だけ来た場合 | SleepGate | `on_notice` | 復帰の見分け |
| 2.2 | 合わせて 1 秒まで待つ | OsEventOutlet・os_events driver | `suspending`・`SuspendTicket` | スリープの直前 |
| 2.3 | 過ぎたらやめて記録・取り消さない | OsEventOutlet | `SuspendWait::Over` | スリープの直前 |
| 2.4, 2.5, 2.6, 2.7 | `normal` と `auto` の決め方 | SleepGate | `on_notice`・`on_time` | 復帰の見分け |
| 2.8, 2.11 | 待つ間の知らせの順・また眠るとき | SleepGate | 待たせた知らせの列 | 復帰の見分け |
| 2.9 | `critical` を入れない | SleepGate | `ResumeKind` に値が無い | — |
| 2.12, 8.7 | 終わるとき・Windows の終了の後は送らない | os_events driver | `app_ending` | — |
| 3.1, 4.8 | 起動の `OnBatteryNotify` 1 つだけ | BootBattery・BootHooks・BatteryReader | `BootBatterySource` | 起動の相 |
| 3.2, 3.3, 3.7 | 送る変化・電池の無い PC | BatteryWatch | `on_reading` | — |
| 3.4, 3.5, 3.6, 4.6 | Reference0〜3・同じ値 | BatteryFacts | `references`・向こうの `value/power.rs` | — |
| 3.8 | 値を取れない | BatteryReader・BootBattery | `read` が `None`・相を飛ばす | 起動の相 |
| 3.9 | スリープをまたぐ変化は 1 回 | SleepGate・BatteryWatch | 列の先頭の電池の見直し | 復帰の見分け |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.7 | 低下・充電と、その順 | BatteryWatch | `on_reading` が返す `Change` | — |
| 5.1, 5.2, 5.5, 8.5 | 始まりと終わり・余分に起こさない | 向こうの `Sampler`・ScreenSaverWatch | `OsNotice::ScreenSaver` を変わった時だけ | — |
| 5.3, 5.4, 5.6 | 名前・パス・秒と組の値 | ScreenSaverWatch・`InstantPort` | `ScreenSaverProfile` | — |
| 6.1, 6.2, 6.3, 6.4 | 消灯と点灯・減光・起動の直後 | DisplayWatch | `OsNotice::DisplayPower` | — |
| 7.1, 7.2, 7.5, 7.6 | ロックと切り離し | SessionWatch | `OsNotice::Session` | — |
| 7.4, 7.7 | 続けて来た知らせを、来た順に全部 | OsEventOutlet・SleepGate・SessionWatch | 列は 1 本・印は 2 つ | 復帰の見分け |
| 7.8 | 自分の画面だけ | 向こうの登録 | `NOTIFY_FOR_THIS_SESSION` | — |
| 8.1 | 登録の失敗を警告し、残りは続ける | NoticeDesk | `on_registered` | — |
| 8.3 | 描画・入力・ほかの再生を止めない | os_events driver | UI スレッドは返事を待たない | 1 つの知らせ |
| 8.4 | 決まった間隔で調べない | BatteryWatch | 読み直しは 2 回まで | — |
| 8.6 | 登録を全部外す・待たない | 向こうの `stop` | 登録の一覧に 4 つ足す | — |
| 8.8 | 送った記録は debug | seat_broadcast | `seat_event_sent` | — |
| 9.1, 9.2, 9.3, 9.4 | 先に測り、直し、報告する | pilot-os-events-probe | 「Windows で測ること」 | 作る順 1・2 |
| 9.5 | M5〜M7 は決めを待つ | `sleep.rs`・`suspending`・登録 1 つに分ける | 「作る順」 | 作る順 7 |
| 10.1, 10.2, 10.3, 10.4 | 決定論のテスト | 全部の `_tests.rs` | 「Testing Strategy」 | — |
| 10.5 | 実機の確かめ | 「実機」の手順 | — | 作る順 10 |
| 10.6, 10.7, 10.8 | 台帳と §8 | 「文書」 | — | 作る順 1・10 |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| seat_broadcast | 配り | 1 つの変化を全席へ | 1.1〜1.7, 8.8 | GhostSeats P0・`is_booting` P0 | Service |
| OsEventOutlet | 受け渡し | 知らせに時刻を付けて渡す・スリープの待ち | 1.9, 2.2, 2.3 | NoticeDesk P0・`waking_channel` P0 | Event |
| os_events driver | UI の系 | 列を汲み、判定して配る | 2.12, 8.3, 8.7 | OsTracker P0・seat_broadcast P0 | State |
| OsTracker | 純粋 | 知らせから変化の並びを決める | 1.8, 1.10, 8.2 | 下の 3 つ P0 | State |
| SleepGate | 純粋 | 復帰の見分けと、待つ間の列 | 2, 3.9, 7.4 | 無し | State |
| BatteryWatch・BatteryReader | 純粋・読み | 電池の値と判定 | 3, 4, 8.4 | `InstantPort::power` P0 | Service |
| DisplayWatch・SessionWatch・ScreenSaverWatch | 純粋 | 3 種の状態と差 | 5, 6, 7 | 無し | State |
| BootBattery | kanade | 起動の NOTIFY | 3.1, 3.8, 4.8 | `BootBatterySource` P0 | State |

### 配り（`seat_broadcast.rs`）

```rust
/// 席へ送るイベント 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SeatEvent {
    pub id: &'static str,
    pub references: Vec<String>,
    pub method: ShioriMethod,
}

/// 送った 1 通の処理が済んだことの受け取り。
pub(crate) type SeatReceipt = (GhostSeatId, ReplyReceiver<RaiseOutcome>);

/// 1 つの変化から起きるイベントを、起きているゴーストへ起きた順に配り、送れた席の数を返す。
/// `receipts` を渡すと、送った 1 通ごとの受け取りをそこへ足す。待たない。
pub(crate) fn broadcast(
    world: &World,
    change: &[SeatEvent],
    receipts: Option<&mut Vec<SeatReceipt>>,
) -> usize;

/// 席へ周りの知らせを送らない理由（`None` は送ってよい）。`other_ghost_notice` の `recipients` も使う。
pub(crate) fn unreceptive_reason(world: &World, seat: GhostSeatId) -> Option<&'static str>;
```

- 事前条件: UI スレッドから呼ぶ。`change` は空でなく、名前は許す名前の表に在る。
- 席ごとに、`unreceptive_reason` → `ghost_swap::is_booting` → `withhold_event`（名前は変化の先頭のイベント）の順に**1 回だけ**見る。当たれば、その変化のイベントを 1 つも送らず、`info!(seat_event_skipped, name, seat, ghost, reason)` を残す。`withhold_event` は自分で 1 行残すので重ねない。通れば、途中で見直さずに全部送る。
- 終了・切り替えの前に今の台詞の終わりを待っている席は、kanade の `drop_reason` が断り、`warn!(raise_event_not_steady)` を残す。
- 起動の挨拶が始まってから `basewareversion` の往復が済むまでに送った分は、受信箱に残って定常に入ってから届く。`key-press-event` と同じく許す。
- 送れなければ `warn!(seat_event_send_failed)` を残し、次の席へ進む。
- **後の spec の使い方**: `desktop-change-events` は、自分の変化を `SeatEvent` の列にして `broadcast` を呼ぶ。`now-playing-events` も、本 spec が先に着地していれば同じにする（向こうが先のときは「相手が先に着地しているとき」）。`desktop-change-events` は `OsNotice` の変種を `OsEventOutlet` の通す一覧に足し、UI スレッドの系で自分の判定へ渡す。`now-playing-events` は自分の列を持つ。復帰を待つ間に待たせるかは、それぞれが決める。

### 受け渡し（`os_events/outlet.rs`・`os_events.rs`）

```rust
/// 知らせの出口。`system_env/notice.rs` に置き、`NoticeDesk` が持つ。
pub(crate) trait NoticeOutlet: Send + Sync {
    /// 状態を書き換えた後の知らせを渡す。待たない。
    fn forward(&self, notice: OsNotice);
    /// 登録が成功した（初めても、やり直しの後も）。待たない。
    fn registered(&self, what: Registration);
    /// スリープに入る。ゴーストが知らせを処理し終えるか、上限に達したら戻る。
    /// 呼んでよいのは窓の手続きだけで、錠を持ったまま呼ばない。
    fn suspending(&self);
}
/// `NoticeDesk` を作る時に渡す出口（World の資源・無ければ出口なし）。`system_env/notice.rs` に置く。
#[derive(Resource, Clone)]
pub(crate) struct NoticeOutletSlot(pub Arc<dyn NoticeOutlet>);

pub(crate) enum Signal {
    Notice(OsNotice),
    Registered(Registration),
    Suspending(Option<SuspendTicket>),
}
pub(crate) struct Stamped { pub at: TimePoint, pub signal: Signal }
/// スリープの知らせの券。受け取りの束を 1 回だけ返す。
pub(crate) struct SuspendTicket(ReplySender<Vec<SeatReceipt>>);

/// 全部のゴーストで合わせて待つ上限。
pub(crate) const SUSPEND_WAIT_LIMIT: Duration = Duration::from_secs(1);

impl OsEventOutlet {
    pub(crate) fn new(tx: WakingSender<Stamped>, clock: TalkClock) -> Self;
    /// 上限を引数で受ける本体（テストは 0 を渡せる）。
    pub(crate) fn suspending_within(&self, limit: Duration) -> SuspendWait;
}
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SuspendWait { Done, Over { unfinished: usize }, NotWaited }

/// 出口・列・判定を据え、系を登録する（系の登録のときに 1 回）。
pub(crate) fn install(world: &mut World);
```

- `forward` が UI スレッドへ渡すのは、`DisplayPower`・`Session`・`Power`・`Sleep`・`ScreenSaver` だけ。壁紙・ごみ箱・ネットワークの知らせでは tick を起こさない。
- `install` は `register_systems` の中で走り、`system_env::start` より前に `NoticeOutletSlot` を据える。だから最初の知らせから漏れない。
- 系は `Update` の `ghost_quit_system` の後・`frame_system` の前に置く。同じ tick で決まった終了を見てから配る。
- **系の 1 回**: ⑴ `app_ending` なら、列・待たせた知らせ・券を捨てて戻る。以後も送らない。⑵ `SystemEnv` が無ければ何もしない。⑶ 初めての回は、今の電池の値で `OsTracker` を作る。⑷ 列を順に汲み、`on_notice`・`on_registered` が返した変化を 1 つずつ `broadcast` へ渡す。⑸ 券の付いた知らせなら、最後の変化（`OnSysSuspend`）だけ受け取りを集めて券で返す。変化が無ければ空の束を返す。⑹ `on_time` を今の時刻で呼ぶ。⑺ `next_due` が在れば `TickWaker::wake_at` へ預ける。
- ⑴ は、`WM_ENDSESSION` を受けた時（`begin_app_ending`）と、`quit_app` が終わりを決めた時に真になる。終了してよいかの問い合わせ（`WM_QUERYENDSESSION`）では真にならない。券が落ちると待ちはすぐ解けるので、終わりを遅らせない。待つのをやめた後に返した券と受け取りは、そのまま捨てる。
- `os_suspend_wait_over`（`warn!`）は、返事の無い席の番号と経った時間を持つ。UI スレッドが券を受け取る前に切れたときは、その旨を書く。間に合ったときは `debug!` に経った時間を残す。

### 判定（`os_events/tracker.rs`・`battery.rs`・`watches.rs`・`sleep.rs`）

```rust
/// 1 つの変化から起きるイベント（送る順・空でない）。
pub(crate) type Change = Vec<SeatEvent>;
/// 電池の今の値を読む口（取れなければ `None`）。
pub(crate) type ReadBattery<'a> = &'a dyn Fn() -> Option<BatteryFacts>;

impl OsTracker {
    pub(crate) fn new(battery: Option<BatteryFacts>) -> Self;
    pub(crate) fn on_notice(&mut self, at: TimePoint, notice: OsNotice, read: ReadBattery<'_>) -> Vec<Change>;
    pub(crate) fn on_registered(&mut self, at: TimePoint, what: Registration, read: ReadBattery<'_>);
    pub(crate) fn on_time(&mut self, now: TimePoint, read: ReadBattery<'_>) -> Vec<Change>;
    pub(crate) fn next_due(&self) -> Option<TimePoint>;
}

pub(crate) enum ResumeKind { Normal, Auto }
pub(crate) enum Passed { Notice(OsNotice), Suspended, Resumed(ResumeKind) }
impl SleepGate {
    pub(crate) fn on_notice(&mut self, at: TimePoint, notice: OsNotice) -> Vec<Passed>;
    pub(crate) fn on_time(&mut self, now: TimePoint) -> Vec<Passed>;
    pub(crate) fn due(&self) -> Option<TimePoint>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BatteryFacts {
    pub percent: Option<u8>,
    pub lifetime_secs: Option<u32>,
    pub ac: Option<bool>,
    /// `system.power.battery.flag` と同じ文字。
    pub words: String,
}
impl BatteryFacts {
    /// 値を 1 つも取れなければ `None`。
    pub(crate) fn from_reading(reading: &PowerReading) -> Option<Self>;
    pub(crate) fn references(&self) -> [String; 4];
}
impl BatteryWatch {
    pub(crate) fn on_reading(&mut self, at: TimePoint, now: Option<BatteryFacts>) -> Option<Change>;
    pub(crate) fn due(&self) -> Option<TimePoint>;
}
/// 起動の相と UI スレッドが分け合う読み手。取れなかった最初の 1 回だけ警告する。
#[derive(Clone)]
pub(crate) struct BatteryReader { /* Arc<dyn InstantPort> と警告済みの印 */ }
impl BatteryReader {
    pub(crate) fn new(port: Arc<dyn InstantPort>) -> Self;
    pub(crate) fn read(&self) -> Option<BatteryFacts>;
}
```

**電池**:

| 前 → 今 | 出す変化 |
|---|---|
| ％・電源の種類・語のどれかが違う | `OnBatteryNotify`。続けて、充電の開始か停止 → `low` か `critical` が在れば `OnBatteryLow` → `critical` が在れば `OnBatteryCritical` |
| 残り時間だけが違う・同じ | 無し（残り時間は控えない） |
| `charging` が無かった → 在る | 上の列に `OnBatteryChargingStart` |
| `charging` が在った → 無い・電池が在る | 上の列に `OnBatteryChargingStop` |
| `charging` が在った → `no_battery` | 停止を入れない |
| 前も今も `no_battery` | 電源の種類が違うときだけ `OnBatteryNotify`。`power_saving` だけの変化では出さない |
| 今が取れない | 無し。前の値を保つ |
| 前が無く、今が取れた | 無し。初めの値にする |

- `BatteryReader` は、`system_env::start` の直後・ゴーストを起こす前に、起動の側が `SystemEnv::instant()` から 1 つだけ作り、World の資源に置く（`system_env` は `os_events` を引かない）。UI スレッドの系と 2 つの起動の道は、どれも同じ物の写しを使う（起動の道は `boot_battery_source(world)` で受け取る）。だから「最初の 1 回だけ警告」（3.8）は、アプリ全体で 1 回になる。
- 1 つの変化の Reference は、1 回の読みから作る（4.6）。
- Reference0・1 は、分からなければ `-1`。残り時間は OS の秒のまま。Reference2 は `ac` の `Some(false)`＝`offline`・`Some(true)`＝`online`・`None`＝空。
- **読み直し**: 電源の種類が変わり、同じ読みで `charging` が変わっていなければ、1 秒後と 3 秒後を期限にする。読み直しも上の表に掛ける。`charging` が変わったら残りをやめる。復帰を待つ間に期限が過ぎた分は、決まった後の 1 回の読みで済ませる。
- 電池の無い PC の Reference3 は、節約機能が入っていれば `no_battery,power_saving` になる。3.6 の「`system.power.battery.flag` と同じ値」に従う（話し合いの 1）。

**モニター**: 点灯か消灯かの 1 つの印を持つ（初めは点灯）。登録が成功するまでと、成功から 2 秒は、届いた値を覚えるだけにする。OS が登録の直後に今の状態を知らせない PC でも、2 秒の後の最初の消灯を送れる（知らせるかは未確認・A1）。

**セッション**: ロックと切り離しを、別の `Option<bool>` で持つ（初めは分からない）。届いた値が今と同じなら出さない。分からない状態への 1 通目は出す。OS は変化した時にだけ知らせるので、ロック中に起きた areka が解除を受けたときも送れる。

**スクリーンセーバー**: 初めの 1 回は状態だけを覚える。始まりの Reference を控え、終わりで使う。控えが無ければ、終わりの時に調べた値を使う。Reference0 は、パスの最後の `\` か `/` の後から拡張子を除いたもの。

**`on_registered`**: `Session` は分からない状態へ、`DisplayPower` は 2 秒の数え直し、電池の 3 つは、前の値が無いときだけ今の値を控える（前の値が在れば残し、次の読みで差を出す）、`SuspendResume` は `Awake` へ戻す（復帰を待っている間なら、待ちを続ける）。どれもイベントを出さない（8.2）。復帰を待つ間に来た電池の登録も同じ扱いで、待った後の見直しを妨げない。

**`sleep.rs` が無い段**: `OsTracker` は知らせをそのまま下の判定へ渡す。だから、スリープと復帰を作る前でも、ほかのイベントは全部動く。

### 起動の知らせ（`areka-kanade`・`areka-ghost`）

```rust
/// 起動の `OnBatteryNotify` の Reference0〜3 を返す関数（値が無ければ `None`）。`msg.rs`
pub type BootBatterySource = Box<dyn Fn() -> Option<[String; 4]> + Send>;

pub struct KanadeConfig {
    /* 今の欄 */
    /// 起動の電池の値の源（既定 `None`＝送らない）。
    pub boot_battery: Option<BootBatterySource>,
}
pub struct BootHooks {
    /* gate・on_reader */
    pub boot_battery: Option<areka_kanade::BootBatterySource>,
}
```

```mermaid
stateDiagram-v2
    BootInit --> BootCapability: Notified
    BootCapability --> BootBattery: Notified and value exists
    BootCapability --> BootPrefetch: Notified and no value
    BootBattery --> BootPrefetch: Notified
```

- `boot.rs` に「電池を送るか、飛ばして `username` を問うか」を決める関数を 1 つ置き、`capability` の応答の腕から呼ぶ。`BootCapability` がまだ無ければ `BootInit` の応答の腕から呼ぶ。後から `capability` を入れる側は、呼ぶ場所を 1 つ移すだけで済む。
- 組み立ては今の `events::raise("OnBatteryNotify", …, ShioriMethod::Notify, …)` を使う。`status` は `snapshot_without_talk()` から作る。
- 往復の失敗（通信の断・期限切れ）は `OnInitialize` と同じく `Unloading{Fault}` へ進む。`awaits_reply` に足し忘れると起動が止まるので、期限切れのテストで見張る。
- `boot_origin` のどの値でも、読み直しでも、同じ 1 か所を通る。SHIORI/2.x へも `route` を変えずに届く。
- 関数は kanade のスレッドで、送る直前に 1 回呼ばれる。`BatteryReader` は待たない。
- `areka-session` は、`boot_runtime` と簡易の起動の 2 か所で渡す。`SystemEnv` の無い構成（今のテスト）では `None`。

## 向こうの設計に足すこと

`system-property-values` の設計は、ここからは直さない。実装の時に、次を向こうの部品へ足す。

| # | 向こうの所 | 足すこと |
|---|---|---|
| 1 | 「知らせ」の「窓の手続きは値に直して渡す」「待たない」 | 例外を 1 つ書く。`PBT_APMSUSPEND` のときだけ、`on_notice` を通さず、錠を持たずに `NoticeOutlet::suspending` を呼び、最大 1 秒待つ。`on_notice` は待たないまま |
| 2 | `NoticeDesk` | 作る時に `NoticeOutletSlot` を受け取る。`on_notice` は状態を書いて錠を放し、最後に `forward` を呼ぶ |
| 3 | 登録の表・`Registration` | `RegisterSuspendResumeNotification`（窓の取っ手）と、`RegisterPowerSettingNotification` の `GUID_BATTERY_PERCENTAGE_REMAINING`・`GUID_ACDC_POWER_SOURCE`・`GUID_POWER_SAVING_STATUS`。種類ごとに 1 つの `Registration` |
| 4 | 立て直し・`stop` | 足した 4 つを同じ一覧に入れる |
| 5 | `on_registered` | 成功なら `registered` を呼ぶ。失敗なら、種類ごとに最初の 1 回だけ `warn!(os_notice_register_failed, what, api, code)`、次からは `debug!` |
| 6 | `OsNotice` | 下の 3 つの変種 |
| 7 | `os/notify.rs` の腕 | `PBT_APMRESUMEAUTOMATIC`・`PBT_APMRESUMESUSPEND`・`PBT_APMPOWERSTATUSCHANGE` と、上の 3 つの GUID |
| 8 | `Sampler::tick` | ⑵ の後に `screensaver_running` を聞く。前の刻みと違うとき（初めの 1 回を含む）だけ `screensaver_profile` を読み、`on_notice` へ渡す。聞けなければ前の答えを保つ |
| 9 | `InstantPort` | `screensaver_profile` を足す。`FakeOs` にも足す |
| 10 | `SystemEnv` | `pub(crate) fn instant(&self) -> Arc<dyn InstantPort>` |
| 11 | `value/power.rs` | 電池の語の列を作る関数を `pub(crate)` にし、`BatteryFacts` が同じ物を呼ぶ |
| 12 | `BootHooks` | 欄 `boot_battery`。`boot_wired` が `KanadeConfig` へ移す |

```rust
pub enum SleepNotice { Suspending, ResumedAuto, ResumedByUser }
pub struct ScreenSaverProfile { pub path: Option<PrivateText>, pub wait_secs: Option<u32> }
pub enum OsNotice {
    /* 今の変種 */
    /// 電池・電源の種類・節約機能のどれかが変わったかもしれない。値は運ばない。
    Power,
    Sleep(SleepNotice),
    ScreenSaver { running: bool, profile: ScreenSaverProfile },
}
fn screensaver_profile(&self) -> Result<ScreenSaverProfile, EnvError>;   // InstantPort
```

- `Suspending` は状態を変えないので、窓の手続きは `on_notice` を通さず `suspending` だけを呼ぶ。UI スレッドの系が `OsNotice::Sleep(Suspending)` として判定へ渡す。
- パスは `HKCU\Control Panel\Desktop` の `SCRNSAVE.EXE`、秒は `SPI_GETSCREENSAVETIMEOUT`。フォルダの無い名前にはシステムのフォルダを付ける。`~` を含む短い名前だけ `GetLongPathNameW` で直す。それ以外でディスクに触らない（刻みを止めないため）。
- 刻みは今の 5 秒の 1 本なので、起きる回数は増えない。見つけるまで最大 5 秒・渡して送るまで 1 秒未満で、6 秒に収まる見込み。

### 先に着地するとき

| 隣 | 本 spec を先に実装するなら |
|---|---|
| `system-property-values` | 向こうのタスクのうち、次の中身のものが要る: OS の値を返す 2 つの口と偽の OS・Windows の束縛と本物の口の骨組み・起動の途中で読み口を渡す束・値の持ち主と全部の起動の道での登録・電源とスクリーンセーバーの読み・5 秒の刻みの骨組み・知らせの渡し先と、モニターとセッションの知らせ・知らせの窓の骨組み・知らせの登録の立て直し。向こうの設計の名前と置き場で作り、向こうの `tasks.md` に済みを付ける。別の窓や刻みは作らない。推すのは向こうの実装を先に終えること |
| `shiori-capability-notify` | `BootBattery` を `BootInit` の次に置く。`capability` を後から入れる側が、呼ぶ場所を移す |
| `property-catalog-lists` | `BootHooks` を先に作った側の形に、欄を 1 つ足すだけにする |

### 相手が先に着地しているとき

どちらも後に着地した側がつなぐ。相手がまだ `main` に無ければ、ここでは何も足さず、向こうがつなぐ。

| 相手 | 本 spec が足すこと |
|---|---|
| `tasktray-minimize` | 系の手順 ⑷ で、1 つの変化を `broadcast` へ渡した直後に、先頭のイベントが `OnSessionDisconnect` なら `areka_session::iconify::on_session_connection(world, false)`、`OnSessionReconnect` なら `true` を呼ぶ。OS の知らせに直につながないので、同じ知らせの繰り返しでは呼ばれず、復帰を待つ間は `OnSysResume` の後になる。終わりの途中も手順 ⑴ で呼ばれない |
| `now-playing-events` | `other_ghost_notice::send_get_to_all` の中身を `broadcast`（GET のイベント 1 つ・受け取りなし）に寄せる。名前と引数は変えないので、呼び手（Windows の通知と再生中の曲）は変わらない。起動の途中の席は、kanade の `drop_reason` でなく送る側が除く。Reference を記録に出さない決まりは守る。記録の名前は `broadcast` のもの（`seat_event_sent`・`seat_event_skipped`・`seat_event_send_failed`）に替わる |

## Error Handling

- **登録の失敗**: その種類だけが届かない。60 秒ごとの立て直しに任せる。メッセージボックスは出さない。
- **値が取れない**: `BatteryReader` が最初の 1 回だけ `warn!`。起動は相を飛ばして続く。
- **簡易の起動の途中**: この席は `is_booting` が偽になるので、起動の間のイベントが起動の後に届くことがある。起動に失敗した後のまれな場面なので許す。
- **席へ送れない・断られた**: 記録して次の席へ進む。後から送り直さない。
- **スリープの待ちが切れた**: `warn!` を残して OS へ返す。
- **知らせのスレッドの panic**: 向こうの決まりに従う。UI スレッドの系は `unwrap` を使わない。
- **記録**: 送った記録は `debug!`、送らなかった記録は `info!`（kanade が断った分は今の `warn!`）。スクリーンセーバーのパスは記録に出さない。

## Testing Strategy

本物の電源・画面・時計に頼らない。純粋な 4 つには時刻と値を直に渡す。通しは `TalkClock` の偽の時計・向こうの `FakeOs`・2 席の World・kanade の受信箱で行う。待ちのテストは、返事を先に入れるか上限 0 で呼び、実際には待たない。どれも `areka-session` のテストなので、組み立てと実行には Windows が要る。

### Unit Tests

| 対象 | 確かめること | 要件 |
|---|---|---|
| `battery_tests` | 比べ方の表の全部の行・`low` が付いた回と付いたまま減った回・どちらも無い所から `critical`・充電の開始と停止と取り外し・電池なし・取れない・起動の後に初めて取れた・読み直しが 2 回で止まる・Reference の文字 | 3.2〜3.8, 4.1〜4.7, 8.4, 10.2 |
| `watches_tests` | 減光・登録から 2 秒の前と後・ロックと切り離しの重なり・切り離しの直後の戻り・同じ値の重なり・組の Reference・起動の前から動いていたスクリーンセーバー・後からの登録 | 1.8, 1.10, 5, 6, 7, 8.2 |
| `sleep_tests` | 復帰の見分けの表の全部の行・ちょうど 2 秒・二重の知らせの 4 つの並び・復帰の知らせなしで 2 回眠る（2 秒以内と 2 秒の後）・待つ間の列の順 | 2.1, 2.4〜2.11, 7.4 |
| `tracker_tests` | 眠る前と違う電池が復帰の後に 1 回だけ出る・汲むのが 5 秒遅れても答えが同じ・期限の答え・復帰を待つ間の `next_due` は復帰の期限だけ・待つ間と後からの電池の登録で変化が消えない | 1.8, 3.2, 3.9 |
| `outlet_tests` | 全部の返事で戻る・上限 0 で `Over`・2 席のうち 1 席だけ返る・2 秒以内の 2 通目は待たず、2 秒を過ぎれば待つ・受け手が居ない・券が落ちたらすぐ戻る・壁紙の知らせで起こさない | 2.2, 2.3 |
| `seat_broadcast_tests` | 2 席へ起きた順・隠れている席・順番待ちの席は 1 つの変化の全部を送らない・送り始めた後の順番待ちでも残りを送る・起動／止まりかけ／切り替え中の記録・1 席の失敗・GET と NOTIFY | 1.1〜1.7, 8.8, 10.3 |
| `boot_battery_tests`（kanade） | どの `BootOrigin` でも 1 回だけ、`capability` の後・`username` の前・値なしで相を飛ばす・往復の失敗・`CloseRequest` を控える・関数の有無でほかの起動のイベントの並びと中身が同じ | 3.1, 3.8, 4.8, 10.4 |

### Integration Tests

| テスト | 確かめること | 要件 |
|---|---|---|
| `os_events_tests` | 偽の知らせから 2 席の受信箱までの順（復帰 → 解除、切り離し → ロック、電池 → 低下）。返った台本で再生中の台詞が置き換わり、NOTIFY の台本は再生されない | 1.1〜1.3, 7.1〜7.7 |
| 同上 | 席の返事が無くても系がすぐ戻る。終わりの最中は 1 つも送らず、待たせた知らせと券が落ちる。`end_session_from` の前後で終了のイベントの並びが同じ | 2.12, 8.3, 8.7 |
| 同上 | `forward` を受けた時点で、`system.session.state`・`system.monitor.power` が新しい値を返す | 1.9 |
| `runtime_gate_tests`（areka-ghost）・`runtime_boot_tests` | 通常・簡易・切り替え・読み直し・2 体目で電池の関数が kanade へ届く | 3.1 |
| 向こうの `sampler_tests`・`notice_tests` に足す | スクリーンセーバーは変わった刻みだけ渡す・登録の失敗の警告は種類ごとに 1 回・4 つの登録の立て直しと取り消し | 5.5, 8.1, 8.2, 8.5, 8.6 |

### 実機（開発者の手が要る・10.5）

`log` を debug にして 2 体を起こし、スリープと復帰（キーで起こす・タイマーで起こす）・電源の抜き差し・スクリーンセーバー（パスワードの有無）・消灯・ロック・利用者の切り替えを 1 つずつ行い、`seat_event_sent` の並びと検体（`emo2`・`claudia`・里々）の台詞を見る。続けて、終わるのを遅らせないことと、ふだんの待機の CPU が変わらないことを見る。

## Windows で測ること

最初のタスクで先進坑 `pilot-os-events-probe` を書き、届いた知らせ・`dola::now()`・電池の読みを時刻つきで残す。SSP の側は `ssp_shiori_log.txt` で見る。結果は、SSP と Windows の版・PC の種類・手順と共に `research.md` に書く。今はどれも**未確認**。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| M1 | SSP が `OnBatteryNotify` を送るきっかけ | ％・種類・語の変化。残り時間だけでは送らない | `battery.rs` の比べる欄。要件 3.2・3.3 |
| M2 | `OnBatteryLow`・`OnBatteryCritical` の回数と、5% 以下で両方か | たびに・両方 | `battery.rs` の表。4.1・4.2 |
| M3 | 1 回の変化の順 | `Notify` → 充電 → `Low` → `Critical` | `battery.rs` の並び。4.7 |
| M4 | 電池の無い PC の起動の値 | `-1`・`-1`・`online`・`no_battery` で送る | `BatteryFacts::from_reading`・`references`。3.7 |
| M5 | 復帰の知らせが 2 つに分かれるか・間隔 | 自動の復帰がまず来て、利用者の操作なら 2 秒以内に次が来る | **作る前に報告**。`sleep.rs` の表と 2 秒。2.4〜2.8 |
| M6 | ⑴ `OnSysSuspend` の往復の所要・窓の手続きで 1 秒待てるか。⑵ `OnSysSuspend` で 3 秒止まる辞書を入れ、2 分より長く眠らせて起こしたとき、ゴーストが残るか（ふつうのスリープとモダンスタンバイの両方） | ⑴ 1 秒以内に済む・待てる。⑵ 残る | **作る前に報告**。`SUSPEND_WAIT_LIMIT`。待てなければ `suspending` を待たない形（W3）にする。⑵ で落ちるなら話し合いの 5 |
| M7 | モダンスタンバイで、スリープと復帰の知らせが届くか（登録の有無の両方）・復帰の知らせが欠けないか | 登録すれば届く・欠けない | **作る前に報告**。欠けるなら、`Asleep` を抜ける別の手がかりを決める |
| M8 | スクリーンセーバーの名前とパスの形・設定が無いとき | 拡張子を除いたファイル名・絶対パス・空 | `watches.rs` の名前の作り方・`os/machine.rs`。5.3 |
| M9 | 復帰・ロック・切り替えの知らせの順 | 来た順に送ればよい | 無い見込み（来た順に送る作りは順によらない）。§8 に実測の順を書く |
| M10 | パスワードつきのスクリーンセーバーも、動いていると分かるか | 分かる | `Sampler::tick` の見分け方。分からなければ台帳を `degraded` にして開発者に聞く。5.1・5.2 |

一緒に測る追加の値:

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| A1 | `GUID_SESSION_DISPLAY_STATUS` を登録した直後に今の値が届くか・いつ届くか | 2 秒以内に届く | `watches.rs` の 2 秒 |
| A2 | 電源を抜き差しした知らせから、`charging` の印が変わるまでの時間 | 3 秒以内 | `battery.rs` の 1 秒と 3 秒（2 回の範囲で） |
| A3 | 残量の知らせが届いた時点で、`GetSystemPowerStatus` が新しい値を返すか | 返す | 返さなければ、知らせに載った％を `OsNotice::Power` で運び、読みの％と置き換える |
| A4 | 同じ知らせが二重に届くか・並び。復帰のときに、電池の知らせが復帰の知らせより先に来るか | 届きうる・先に来ない | `sleep.rs` の表は 4 つの並びに耐える。それ以外の並びなら行を足す。電池が先なら `Asleep` の「ほかの知らせ」の行で電池の知らせを待たせる |

**骨組みが変わりうるもの**は M5・M6・M7 の 3 つで、どれも `sleep.rs`・待つ口・登録 1 つに収まる。測れないときも同じく、作る前に開発者へ報告して決めを待つ。ほかの測れない項目は「未確認」と書いて進める。

## 文書

- **始めるとき**: `git show origin/main:` で、「隣の spec」に挙げた全部の設計と実装の有無を見直す。`doc/ukadoc-coverage/ledger/shiori.toml` の 14 行の `owner` を本 spec にする。
- **終わるとき**: 14 行に状態と根拠を書く。許す名前の 14 行の URL は `// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#<名前>:1` の形にする。`briefing.md` と `briefing-shiori.md` の件数を数え直し、`ukadoc-survey` の `report` → `report-summary` → `check` の順に走らせ、`cargo test -p ukadoc-survey` を通す。
- **§8 に書くこと**: 送る細かさ・`Low` と `Critical` をたびに送ること・順・電池なしの値・`normal`／`auto` の決め方と 2 回目・スリープの直前の 1 秒・スクリーンセーバーの名前の形と最大 6 秒の遅れ・切り替えの順・ロック中の再生・隠れているゴースト・`backup` を使わないこと・33% と 5% ちょうどの扱い・起動の途中の知らせが後から届きうる 2 つの短い間・予告なしに眠った後（電池切れなど）は、利用者が起こしてもたいてい `auto` になること。測った値か未確認かを添え、SSP と違う所はその違いも書く。

## 作る順

1. 始める手順と先進坑
2. M1〜M10・A1〜A4 を測り、要件と設計を直す
3. 許す名前 14 行・配りの口
4. 電池の判定・モニターとセッションとスクリーンセーバーの判定
5. 向こうの窓へ足す登録・腕・出口・`OsTracker`・UI スレッドの系・スクリーンセーバーの刻みと読み
6. kanade の相・`BootHooks` と 2 つの起動の道
7. **ここで止まる**: M5〜M7 が測れて仮の答えのとおりなら進む。そうでなければ開発者の決めを待つ
8. `SleepGate`・登録と判定へのつなぎ・スリープの待ち
9. 席の場面の通し・終了と起動の並びの通し
10. 実機の確かめ・台帳と §8

3 の 2 つ、4 の 2 つ、6 は並べて進められる。

## 設計の話し合いで決めたこと

2026-12-23 に、全部を推奨どおり確定した（開発者が親セッションに入力した「条件に当たらない議題は承認せよ」の指示による）。

1. **電池の無い PC で節約機能が入っているときの Reference3**: `no_battery,power_saving` とする。要件 3.7 の文もそれに合わせて直した。
2. **`auto` の後に、利用者の操作の知らせが無いままロックが解除されたとき**: `OnSessionUnlock` だけを送る。両方に迎えの台詞を書いた辞書で、台詞が重ならないようにする。
3. **1 つの変化の台詞の重なり**: 後の台本が前の台本を置き換える。SSP でどう見えるかは M2 で一緒に測る。
4. **短い時間の変化**: 登録から 2 秒以内の消灯は初めの状態とみなして送らない。UI スレッドが塞がった間に戻った電池の変化も送らない。充電の印の読み直しは 1 秒後と 3 秒後とし、秒数は A1・A2 で直す。
5. **眠りをまたいだ往復の失敗でゴーストが落ちるとき**: M6 の ⑵ で測り、起きるなら、作る前に開発者へ報告する。そのとき、この NOTIFY 1 つだけは失敗しても定常を続ける例外を kanade に足す案を添える。測る前には例外を足さない。
6. **実装の順**: `system-property-values` の実装を先に終える。
