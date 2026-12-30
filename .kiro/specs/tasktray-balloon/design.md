# Design Document: tasktray-balloon

## Overview

**Purpose**: 台本の `\![set,trayballoon,…]` で、台本を再生したゴーストのアイコンから Windows の通知を出し、利用者が押した・通知が消えたことを `OnTrayBalloonClick`・`OnTrayBalloonTimeout` でそのゴーストの SHIORI へ返す。

**Users**: キャラクターが見えていない利用者にも知らせたいゴースト作者と、その知らせを受け取る利用者。MCP から台本を送る利用者も同じ書き方で使える。

**Impact**: 今は通知のタグを拾う受け口が無く、Windows から届く通知の知らせは `tray_callback_dropped` の記録を残して捨てられる。この設計は、着地済みの `tasktray-icon` の道（主スレッド → 土台 → 通知領域）に通知を渡す仕事を 1 つ足し、逆向きの道（受ける窓 → 主スレッド）に「通知の終わり」の知らせを 1 つ足す。アイコンの絵・文言・クリックの働きは変えない。

### Goals
- 1 つの通知について、イベントを多くても 1 回だけ、正しい題と本文で、正しいゴーストへ送る。区別できないときは送らない。
- Windows の知らせの読み方を純関数 1 つに閉じ込め、実機の測りで外れても、直す所をその関数と「置き換えの渡し方」だけにする。
- 通知が出ない・イベントを送らないときに、どのゴーストのどの理由かを必ず記録に残す。
- 自分が出した通知を `OnOSNotification` でゴーストへ知らせず、ほかのアプリの通知は落とさない。

### Non-Goals
- トースト通知の専用の仕組み（決定 7）、areka 自身が出す知らせ、`ValueNotify`。
- 通知の履歴・一覧・待ち行列。ゴーストごとに覚えるのは最後の 1 つだけである。
- 通知が出なかったことを、時間を計って推し量ること。

## Boundary Commitments

### This Spec Owns
- 通知のタグの受け口と、4 つのオプションの読み取り。
- 通知を通知領域へ渡す仕事と、Windows の知らせ 4 種（`NIN_BALLOONSHOW`・`NIN_BALLOONHIDE`・`NIN_BALLOONTIMEOUT`・`NIN_BALLOONUSERCLICK`）の読み取り。
- アイコンごとの「今の通知」の状態と、席ごとの「渡した通知・預かった通知」の控え。
- 2 つのイベントを送るかどうかの判定、Reference の組み立て、送った結果の記録。
- 許可表 `ALLOWED_EVENT_IDS` に 2 つの名前を足すこと。
- 出した通知の控え（`OwnNotices`）と、拾った通知との突き合わせ。
- 消費者台帳の `("set", Some("trayballoon"))` の行、網羅台帳の 3 行、説明書と互換の記録の追記。

### Out of Boundary
- アイコンの登録・書き直し・試し直し・消すこと（`tasktray-icon`）。通知が断られても、アイコンの登録には手を出さない。
- アイコンの絵と文言の差し替え（`tasktray-ghost-icon`）・こま送り（`tasktray-icon-animation`）・アイコン化（`tasktray-minimize`）。
- 台本の影響の段と同意（`script-impact-tiers`）、`check_script` の引数の診断（`check-script-arg-checks`）、出どころで制限するタグの表（`areka-P0-script-security-level`）。
- 話の最中に届いた返事の決まり（`value_replaces_active_talk`）と、送れない状態の決まり（`drop_reason`）。呼ぶだけで変えない。
- Windows の通知の設定を読むこと・書くこと。
- `OnOSNotification` の名前・Reference・拾う間隔・許可の求め方（`msix-notification-listener`）。送る前の判定を 1 つ足すだけにする。

### Allowed Dependencies
- 依存の向き: `areka-reactor`（通知領域）← `areka`（本体）→ `areka-session`・`areka-runtime`・`areka-kanade`・`areka-placement`。
- **`areka-reactor` はゴースト・席・イベントを知らない**（着地済みの決まり）。知るのは、アイコンの鍵・通知の通し番号・表示する文字列・種類だけである。
- `areka-kanade` に足すのは名前 2 つだけで、組み立ての関数は足さない。Reference は `KanadeMsg::RaiseEvent` に列のまま渡す。
- 新しい外部クレートは足さない。`Cargo.toml`・`Cargo.lock` に触らない。

### Revalidation Triggers
- `Notice`・`Foundation` の公開の口、`IconShell`（通知領域の代役の口）の形が変わったとき。
- アイコンの鍵が席の番号でなくなったとき、アイコンが席ごとに 1 つでなくなったとき。
- `ScriptCueSinks`（元になる受け口の列）か、`seat_cues` の `open`・`take` の形が変わったとき。
- `withhold_event`・`switch_in_flight`・`is_closing`・`RaiseOutcome` の意味が変わったとき。
- Windows の知らせの届き方が、下の「実機で決まる値」の表と違うと分かったとき。
- 通知の題と本文の切り詰め・行の区切りが変わったとき、`Watcher::send` の判定の順が変わったとき（控えとの突き合わせが外れる）。

## Architecture

### Existing Architecture Analysis

ファイルと行は、作業木（247065e）で読んだ。`os_notification/`・許可表・説明書の置き場は、2026-12-30 に `main`（147f4cc）で読み直した。その後 `main` に入った `popup-menu-redesign`（a083c2d まで）は、ここに挙げる型と関数の形を変えていない。行数は、`areka` と `areka-runtime` の分は 2026-12-31 の作業木で、ほかは a083c2d で数えた。

| 今ある物 | 場所 | この設計での使い方 |
| --- | --- | --- |
| `Job::SetIcon` → `run_job` → `TrayInput` → `TrayIcons::handle` → `Notice` | `areka-reactor/src/bridge.rs:24`・`reactor_thread/mod.rs`（`run_job`・`send_notice`）・`tray.rs:170` | 同じ列に通知の仕事を足す。アイコンの登録との順が保たれる |
| `receiver_proc`・`read_click` | `reactor_thread/receiver.rs:109`・`:173` | `read_click` が読まない種類のうち 4 つを読む |
| `Slot { registered, pending, … }` | `tray.rs:121-141` | 「アイコンが出ている」の判定に使う |
| `Foundation::state`・`send_if_open`・`take_notices` | `foundation.rs:161`・`:324`・`:232` | 送る前に状態を見る。知らせは今の道で受ける |
| `icon_actions::run`・`dispatch` | `areka/src/reactor/icon_actions.rs:21`・`:48` | 腕を 1 つ足す |
| `seat_cues`（機能ごとに 1 つの受け端 `BootInbox`・起動の鍵つきの送り口 `BootSender`） | `areka/src/seat_cues.rs` の `open`・`take` | 通知の頼みの受け端を開く |
| `ScriptCueSinks`（元になる受け口の列） | `areka-interface/src/cue_sinks.rs` | 通知の受け口を自分で登録する |
| `BootCueSink::begin_talk(TalkId, ScriptOrigin, &TalkMeta)` | `areka-ghost/src/sink.rs:43` | 送り手を控える |
| `KanadeMsg::RaiseEvent { id, references, method, reply }`・`RaiseOutcome` | `areka-kanade/src/msg.rs:292`・`change.rs:130` | イベントを送り、結果を受ける |
| `Watcher::send`（自分の家族名なら送らない）・`Desk` | `areka/src/os_notification/watcher.rs:333`・`mod.rs:30` | 控えとの突き合わせを前に足す |
| `withhold_event`・`switch_in_flight`・`is_closing`・`seat_current` | `areka-session/src/ghost_swap/mod.rs:91`・`ghost_switch.rs:165`・`seat_closing.rs:183`・`ghost_seats.rs:130` | 送ってよいかの判定（どれも `pub`） |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Script
        Cue[TrayBalloonCueSink]
    end
    subgraph MainThread
        Cues[seat_cues inbox]
        Desk[tray_balloon desk]
        Actions[icon_actions]
    end
    subgraph ReactorThread
        Tray[TrayIcons]
        Track[BalloonTrack]
        Recv[receiver]
    end
    Shell[Windows shell]
    Kanade[kanade]
    Cue --> Cues
    Cues --> Desk
    Desk --> Tray
    Tray --> Track
    Tray --> Shell
    Shell --> Recv
    Recv --> Tray
    Tray --> Actions
    Actions --> Desk
    Desk --> Kanade
```

**選んだ形**: 控えを 2 か所に分け、通知の通し番号でつなぐ（`research.md` 6.1 の案 C）。

| 持ち主 | 持つもの | 持たないもの |
| --- | --- | --- |
| reactor のスレッド（`BalloonTrack`） | 今の通知の番号と段階。どの知らせがどの通知のものかの判断 | 題・本文・ゴースト・イベントの名前 |
| 主スレッド（`tray_balloon`） | 番号ごとの題・本文・出したゴースト。送るかどうかと宛先の判断 | Windows の知らせの種類と順番 |

知らせの順を正しく見られるのは reactor のスレッドだけで、宛先を正しく決められるのは主スレッドだけである。

### Technology Stack

| Layer | Choice | Role | Notes |
|-------|--------|------|-------|
| 通知領域 | `Shell_NotifyIconW`（`NIM_MODIFY`＋`NIF_INFO`） | 通知を渡す | 束縛の関数と `NOTIFYICONDATAW` は在る。定数 9 つを `crates/tool-bindings/src/areka-reactor.txt` に足して作り直す |
| 線 | `seat_cues` の `BootSender`・`WakingSender` | 受け口 → 主スレッド → 土台 | 今の形のまま |
| イベント | kanade の汎用の入口 | GET を送る | 許可表に 2 行 |

足す定数: `NIF_INFO`・`NIN_BALLOONSHOW`・`NIN_BALLOONHIDE`・`NIN_BALLOONTIMEOUT`・`NIN_BALLOONUSERCLICK`・`NIIF_NONE`・`NIIF_INFO`・`NIIF_WARNING`・`NIIF_ERROR`。`NIF_REALTIME`（要件 1.7）と `NIIF_RESPECT_QUIET_TIME`・`SHQueryUserNotificationState` は足さない。4 つの `NIN_BALLOON*` を束縛の道具が生成できるかは確かめていない。できなければ `reactor_thread/tray_balloon.rs` に値（`WM_USER`＋2〜5）を `const` で置く。

## File Structure Plan

### 新規のファイル
```
crates/areka-reactor/src/reactor_thread/
├── tray_balloon.rs              # 通知の状態（純関数）・文字の整え・TrayIcons の通知の腕（tray.rs の子モジュール）
└── tray_balloon_tests.rs        # 状態の表・全列挙の性質・文字の整え・代役の通知領域での流れ
crates/areka/src/reactor/
├── tray_balloon.rs              # 席ごとの控え・土台へ渡す・イベントを送る判定と結果の記録
├── tray_balloon_tests.rs        # 上の決定論テスト
├── tray_balloon_cue.rs          # 通知のタグの受け口とオプションの読み取り（純関数）
└── tray_balloon_cue_tests.rs    # オプションの読み取り・送り手の控え
crates/areka/src/os_notification/
├── own.rs                       # 出した通知の控えと突き合わせ（純関数）
└── own_tests.rs                 # 上の決定論テスト
.kiro/specs/tasktray-balloon/
└── measurements.md              # 実機の測りと確かめの記録
```

### 直すファイル

行数は「今 → 見込み」。どれも 1,000 行の上限（`crates/log-capture-kit/tests/file_length_guard_test.rs`）に収まる。

| ファイル | 行数 | 変えること |
| --- | --- | --- |
| `areka-reactor/src/api.rs` | 511 → 570 | `TrayBalloon`・`BalloonSerial`・`BalloonIcon`・`BalloonEnd`・`SilentEnd` と `Notice::BalloonEnded` |
| `areka-reactor/src/bridge.rs` | 68 → 73 | `Job::ShowBalloon` |
| `areka-reactor/src/foundation.rs` | 385 → 392 | `Foundation::show_balloon` |
| `areka-reactor/src/lib.rs` | 33 → 34 | 再公開 |
| `areka-reactor/src/reactor_thread/mod.rs` | 610 → 625 | `run_job` の腕・アイコンの表が無いときの答え・`install_tray` での `take_lost` |
| `areka-reactor/src/reactor_thread/tray.rs` | 793 → 845 | `TrayInput` の腕 2 つ・`Slot::balloon`・`IconShell::balloon` とその本物・立ち上げ直しの後始末・`tip_units` を共有の切り詰めに乗せる |
| `areka-reactor/src/reactor_thread/receiver.rs` | 231 → 250 | `read_balloon` と仕分けの腕 |
| `areka-reactor/src/reactor_thread/tray_tests.rs` | 918 → 935 | 代役 `FakeShell` に `balloon` を足し、新しいテストのファイルが使う型・欄・補助関数を `pub(super)` にする。新しいテストは足さない |
| `areka-reactor/src/reactor_thread/tray_shell_tests.rs` | 128 → 175 | `balloon_data` の中身 |
| `areka-reactor/src/reactor_thread/receiver_tests.rs` | 459 → 490 | 4 つの知らせの読み取り |
| `areka-reactor/src/foundation_tests.rs` | 667 → 690 | 起動中・使えないときの `show_balloon` |
| `areka-reactor/src/bindings.rs` | 生成物 | 作り直す（番人の対象外） |
| `tool-bindings/src/areka-reactor.txt` | 158 → 167 | 定数 9 つ |
| `areka/src/reactor/mod.rs` | 33 → 39 | モジュールの宣言と登録 |
| `areka/src/reactor/icon_actions.rs` | 180 → 184 | `dispatch` の腕 1 つ |
| `areka/src/seat_cues.rs` | 279 → 282 | 捨てた数の記録に通知の数を足す |
| `areka/src/seat_cues_tests.rs`・`seat_cues_test_support.rs` | 445・71 | 登録された受け口の数（3 → 4）。今の補助の戻り（2 つ組）は変えず、通知の送り口は別の補助で渡す（`install/desk_seat_pair_tests.rs` が 2 つ組を分けて受けるため） |
| `areka/src/body_register_tests.rs` | — | 本体が登録する席の消し方の数（4 → 5） |
| `areka-runtime/src/consumer_ledger.rs` | 468 → 477 | 変種 `TrayBalloonSink` と行 1 つ |
| `areka-runtime/src/consumer_ledger_test_support.rs` | 197 → 203 | 見本 1 行 |
| `areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` | 323 → 334 | 受け口 13 → 14 |
| `areka/src/os_notification/mod.rs` | 256 → 273 | 控えを `Desk` と `Watcher` で共有し、`note_own` を置く |
| `areka/src/os_notification/watcher.rs` | 370 → 385 | `send` に控えとの突き合わせを足す |
| `areka/src/os_notification/watcher_tests.rs`・`mod_tests.rs` | 859・501 | 作り方の引数と、突き合わせのテスト |
| `areka-runtime/src/script_restriction_tests.rs` | — | `probe_for` の網羅の `match` に `TrayBalloonSink` を足す（制限の無い組へ） |
| `areka-kanade/src/schedule/events_allowed.rs` | 200 → 206 | 表の末尾に 2 語（移すのは `key-press-event` が済ませた） |
| `areka-kanade/src/schedule/events_tests.rs` | 762 → 764 | 期待の集合に 2 語 |
| `areka-kanade/src/schedule/raise_event_tests.rs` | 202 → 230 | 2 語が GET で通ること |
| `book/src/usage.md`・`book/src/usage-menu.md`・`book/src/authors.md`・`doc/compat-architecture.md` 8 章・`doc/ukadoc-coverage/ledger/{sakura-script,shiori}.toml` と作り直す報告 | — | 要件 7。実装のときに行う |

網羅台帳の `owner` と `roadmap-draft.md` の `owner_count` の登記は、実装を始めるときに行う。この文書だけの段では触らない。

## System Flows

### 出してからイベントが届くまで

```mermaid
sequenceDiagram
    participant S as Script
    participant D as TrayBalloonDesk
    participant T as TrayIcons
    participant W as Windows
    participant K as kanade
    S->>D: BalloonRequest
    D->>D: serial and ghost folder recorded
    D->>T: show_balloon id serial
    T->>W: NIM_MODIFY with NIF_INFO
    W-->>T: BALLOONSHOW
    W-->>T: BALLOONUSERCLICK
    T->>D: BalloonEnded serial Clicked
    D->>D: serial and ghost checked
    D->>K: RaiseEvent OnTrayBalloonClick GET
    K-->>D: RaiseOutcome
```

同じ刻みの中の順は、汲む系（`ReactorPumped`）→ `icon_actions::run`（届いた知らせ）→ `tray_balloon::run`（新しい頼み・預かりの放出・結果の記録）とする。知らせを先に扱うので、前の通知のクリックと次の通知の頼みが同じ刻みに来たら、クリックを送ってから次を出す。

### 通知の状態（reactor のスレッド・アイコンごと）

段階は 7 つある。「前の通知」は、同じアイコンで 1 つ前に渡した通知を指す。

| 段階 | 意味 |
| --- | --- |
| `Idle` | 今の通知は無いか、終わった |
| `Handed` | 渡した。前の通知は残っていない。「出た」はまだ |
| `AwaitShow` | 渡した。画面に出たと分かっている前の通知が、まだ片付いていない |
| `Unseen` | 渡した。前の通知は「出た」を見ないまま置き換えた |
| `Unsure` | `Unseen` の後に「出た」が 1 回来た。どちらが出たのか分からない |
| `Shown` | 今の通知が画面に出た |
| `Stray` | 今の通知は無いが、終わりを見ていない通知が画面に在るかもしれない |

**渡したとき**（`on_handed`）: 番号を新しい通知に替え、段階を次のように移す。

| 前の段階 | `Idle` | `Handed` | `AwaitShow` | `Unseen` | `Unsure` | `Shown` | `Stray` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 次の段階 | `Handed` | `Unseen` | `Unseen` | `Unseen` | `Unseen` | `AwaitShow` | `Unseen` |

番号は、終わりを送ったときと渡せなかったときに消す。番号の無い状態からは終わりを送らない。

**渡せなかったとき**（`on_failed`・断られたか、アイコンが出ていない）: 渡す前の段階が `Idle` で、Windows に届いていないことが確かなら `Idle` のままにする。それ以外（前の通知が残っているかもしれない・時間切れで断られたので後から出るかもしれない）は `Stray` へ移す。`Stray` の次に渡した通知は `Unseen` から始まるので、残っていた通知のクリックを新しい通知のものと取り違えない。

**知らせが来たとき**（`on_raw`）: 各マスは「主スレッドへ送るもの → 次の段階」。「無視」は記録だけを残す。

| 段階 | 出た `SHOW` | 押した `USERCLICK` | 時間切れ `TIMEOUT` | 隠れた `HIDE` |
| --- | --- | --- | --- | --- |
| `Idle` | 記録 → `Stray` | 無視（終わった後） → `Idle` | 無視（終わった後） → `Idle` | 無視（終わった後） → `Idle` |
| `Handed` | 記録 → `Shown` | **`Clicked`** → `Idle` | **`TimedOut`** → `Idle` ※1 | 無視（出る前） → `Handed` ※1 |
| `AwaitShow` | 記録 → `Shown` | 無視（前の通知） → `AwaitShow` | 無視（前の通知） → `AwaitShow` | 無視（前の通知） → `AwaitShow` |
| `Unseen` | 記録 → `Unsure` ※2 | 無視（前の通知） → `Unseen` | 無視（前の通知） → `Unseen` | 無視（前の通知） → `Unseen` |
| `Unsure` | 記録 → `Shown` | `Silent(Ambiguous)` → `Idle` | `Silent(Ambiguous)` → `Idle` | `Silent(Ambiguous)` → `Idle` |
| `Shown` | 無視（2 回目） → `Shown` | **`Clicked`** → `Idle` | **`TimedOut`** → `Idle` | **`TimedOut`** → `Idle` ※3 |
| `Stray` | 無視 → `Stray` | 無視（前の通知） → `Stray` | 無視（前の通知） → `Stray` | 無視（前の通知） → `Stray` |

- ※1 「出た」が必ず届くと測れたら、`Handed` の `TIMEOUT` と `HIDE` を `Silent(NotShown)` → `Idle` に替える（決定 3・要件 5.3）。
- ※2 出る前に置き換えた通知は出ないと測れたら、`Unseen` の `SHOW` を `Shown` に替える。
- ※3 Microsoft の文書は、`HIDE` を「時間切れでもクリックでもない理由で消えたとき」とする。画面に出ている通知でこれに当たるのは、閉じるボタンである。アイコンを消したときの `HIDE` は、先に表から外すので、ここへ届かない。

**知らせのほかの出来事**

| 出来事 | reactor の側 | 主スレッドの側 |
| --- | --- | --- |
| Windows が断った | `Silent(Refused)` を送り、上の「渡せなかったとき」に従う。試し直しの時計に乗せない | 控えを捨てて記録 |
| アイコンが表に無いか、出ていない | Windows を呼ばず `Silent(NoIcon)`。段階は「渡せなかったとき」に従う | 控えを捨てて記録 |
| アイコンの表そのものが無い（受ける窓を得られなかった） | `run_job` が `Silent(NoIcon)` を返す | 控えを捨てて記録 |
| エクスプローラーの立ち上げ直し | 番号の在るアイコンごとに `Silent(ShellRestarted)` を送り、全部のアイコンを（`Stray` も）`Idle` に戻す。通知は渡し直さない | 控えを捨てて記録 |
| アイコンの消去（席の終わり・全部の消去） | 表から外れ、状態も消える。遅れた知らせは表に無い番号なので `tray_balloon_ignored`（`not_registered`） | 席を忘れるとき・終了が決まったときに、控えを捨てて記録 |
| アイコンの書き直し（文言・絵・拡大率） | 状態に触らない。書き直しに `NIF_INFO` は無い | — |
| 土台が使えなくなった・止まった | スレッドごと消える | 次の刻みに、全部の席の控えと預かりを捨てて記録 |

**確かめた性質**（段階の表を写したモデルで、「渡す・断られる・時間切れで断られる・4 つの知らせ」の並びを長さ 7 まで全部試した。同じ検査を決定論テストに入れる）:

1. 1 つの番号について、終わりは多くても 1 回しか出ない。
2. どの段階からでも、「渡す → 出た → 押した」を 2 回続ければ、2 回目は必ず `Clicked` になる。「出た」が欠けても、断られても、イベントを落とすのは次の 1 つまでで、後の通知へ続かない。
3. Windows が前の通知を置き換え、知らせが遅れて届かないなら、断られた通知が混じっても、前の通知の知らせを新しい通知のものと取り違える並びは無い（通知の出方を加えたモデルで 14 手まで試した）。

**取り違えが残る場面**（要件 3.3 を満たすかは測り 6・7 で決まる）:

- Windows が通知を置き換えず、全部を順番に出すとき。最も短い並びは「2 つ続けて渡す → 1 つ目が出て押される → 2 つ目が出る前に 3 つ目を渡す → 2 つ目が押される」である。
- 知らせが列で待っている間に、3 つを続けて渡したとき。例: 1 を渡す → 1 が出る → 2 を渡す → 遅れて「1 が出た」「1 が消えた」を読む → 3 を渡す → 遅れて「2 が出た」「2 が消えた」を読む。

どちらも、通知ごとに知らせの番号を替える形（下の「置き換えの渡し方」）が働けば無くなる。働かず、順番に出すと分かったら、`Unseen`・`Unsure` に残りの数を持たせる（純関数の中で済む）。知らせの遅れだけが残ったら、互換の記録に載せる。

**控えが残り続けないか**: 主スレッドの控えは席ごとに「渡した 1 つ」と「預かった 1 つ」だけで、次の通知・席の終わり・土台の終わり・areka の終わりのどれかで消える。知らせが永遠に来なくても、残るのは 1 席に 1 つで、後の通知の判断には使われない。知らせを待つ時計は置かない。

### 主スレッドの控え（席ごと）

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Held: request while starting
    Held --> Held: newer request replaces
    Held --> Live: foundation usable and same ghost
    Held --> Live: newer request while usable
    Held --> Empty: foundation unusable or ghost changed or seat ended or exiting
    Empty --> Live: request while usable
    Live --> Live: newer request replaces
    Live --> Empty: BalloonEnded with same serial
    Live --> Empty: seat ended or foundation ended or exiting
```

- **頼みを受けたとき**: 預かりが在れば、土台の状態に関わらず先に捨てて記録する（`starting_superseded`）。土台が使えるようになった刻みに新しい頼みが来ても、古い預かりが新しい通知を置き換えない。その後、終了が決まっていれば（`FirstExit`）渡さずに記録する。土台が `Starting` なら預かる。`Usable` なら渡す。`Unavailable`・`Stopped` か、土台の資源が無ければ、理由を記録して捨てる。
- **預かりの放出**: 刻みごとに、今のゴーストが頼んだときと同じかと、土台の状態を見る。ゴーストが違えばその刻みに捨てる（A → B → A と戻っても、預かりは残らない）。同じで `Usable` になっていれば渡す。アイコンを出す仕事は先に列へ入っているので、通知は必ずその後に行われる。起動の上限は 10 秒（`desk.rs:17`）で、過ぎれば `Unavailable` になり、預かりは捨てられる。
- **渡すとき**: 前に渡した控えが在れば「置き換えた」と記録して捨てる。土台へ渡す直前に、切り詰めた後の題と本文を `note_own` で控える（自分の通知を拾い直さないため）。その後に前の番号の終わりが届いても、番号が違うので送らない。

**`BalloonEnded` を受けたときの判定**（上から順に見て、当たった所で終わる）

| # | 見ること | 当たったとき | 要件 |
| --- | --- | --- | --- |
| 1 | 席が無い・控えの番号が違う | 記録だけ（`ghost_gone`・`superseded`） | 3.2・4.4・4.7 |
| 2 | 控えを取り出す。終わりが `Silent` | 理由を記録 | 3.4・5.1〜5.3 |
| 3 | 今のゴーストのフォルダの名前が、渡したときと違う | 記録（`ghost_changed`） | 4.7・4.8 |
| 4 | 切り替えの途中（`switch_in_flight`）・席が止まりかけ（`is_closing`） | 記録（`switching`・`closing`） | 4.8・4.9 |
| 5 | 交代モードで隠れ、台本が順番待ち（`withhold_event`） | 今ある `ghost_swap_event_withheld` の記録 | 4.11 |
| 6 | kanade が居ない・送れない | 記録（`no_kanade`） | 4.8 |
| 7 | 送る | `RaiseEvent`（GET・返信端つき）。結果が `NotSteady` なら、送られなかったと記録 | 4.1・4.2・4.9 |

- 同じゴーストかどうかは、フォルダの最後の名前を `areka_ghost::same_folder_name`（`catalog_roots.rs:556`）で比べる。同梱のゴーストは更新のときに利用者ごとの置き場へ写され、フォルダの場所が変わる。場所全体を比べると、読み直した同じゴーストを別物と見てしまう。`ghost_seats.rs` の `seat_running` と同じ比べ方である。
- A → B → A と切り替えて戻ったときは「同じ」と見て送る。その通知を出したのは A なので、要件 4.7 に反しない。
- 切り替えても、出ている通知は消さない。押しても何も起きないだけで、記録が残る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | タグで通知を 1 つ出す | TrayBalloonCueSink, TrayBalloonDesk, TrayIcons | `show_balloon` | 出してから届くまで |
| 1.2 | 台本を待たせない | TrayBalloonCueSink | `BootSender::send` だけで戻る | 同上 |
| 1.3 | ほかのゴーストを変えない | seat_cues, TrayIcons | 席ごとの受け端・`IconId` | 測り 10 |
| 1.4 | 窓が見えなくても出す | TrayBalloonDesk | 渡すときに窓と交代モードを見ない | 主スレッドの控え |
| 1.5 | アイコンを変えない | OsShell | `NIF_INFO` だけの `NIM_MODIFY` | 測り 11 |
| 1.6 | 書き直しで再び出さない | TrayIcons | 書き直しと出し直しに `NIF_INFO` を付けない | 知らせのほかの出来事 |
| 1.7 | 捨てる指定を付けない | OsShell | `balloon_data` が `NIF_REALTIME` を立てない | — |
| 2.1 | 複数の `--text` | parse_tray_balloon | `lines` を書かれた順に | — |
| 2.2 | `--title` | parse_tray_balloon | 無ければ空 | — |
| 2.3 | `--icon` の 4 語 | parse_tray_balloon, OsShell | `BalloonIcon` → `NIIF_*` | — |
| 2.4 | `--icon` なし | parse_tray_balloon | `BalloonIcon::None` | — |
| 2.5 | 一覧に無い語 | parse_tray_balloon | `BalloonNote::UnknownIcon`（warn） | — |
| 2.6 | `--timeout` | parse_tray_balloon | `BalloonNote::TimeoutIgnored`（info） | — |
| 2.7 | 長すぎる文字列 | tray_balloon（reactor） | `cut_units`・`tray_balloon_text_shortened` | — |
| 2.8 | 本文なし | TrayBalloonCueSink | 送らない・`tray_balloon_no_text`（warn） | — |
| 2.9 | 知らないオプション | parse_tray_balloon | `BalloonNote::UnknownOption`（info） | — |
| 2.10 | 2 つ以上の `--title`・`--icon` | parse_tray_balloon | 最後の値 | — |
| 2.11 | 順によらない | parse_tray_balloon | 1 回なめて組む | — |
| 2.12 | 改行・NUL | parse_tray_balloon | `BalloonNote::BreaksRemoved`（info） | — |
| 3.1 | 置き換え | TrayBalloonDesk, BalloonTrack | `on_handed`・`NIM_MODIFY` 1 回 | 渡したとき |
| 3.2 | 前の通知のイベントを送らない | TrayBalloonDesk | 番号の違い・`tray_balloon_replaced` | 判定 1 |
| 3.3 | 新しい題と本文 | TrayBalloonDesk, BalloonTrack | 番号で控えを引く | 状態の表 |
| 3.4 | 区別できなければ送らない | BalloonTrack | `Silent(Ambiguous)`・無視 | `Unseen`・`Unsure` |
| 4.1 | 押した | BalloonTrack, TrayBalloonDesk | `OnTrayBalloonClick` GET | 判定 7 |
| 4.2 | 消えた | BalloonTrack, TrayBalloonDesk | `OnTrayBalloonTimeout` GET | 状態の表 ※3 |
| 4.3 | 遅れを足さない | TrayBalloonDesk | 受けた刻みに送る | 判定 7 |
| 4.4 | 多くても 1 回 | BalloonTrack, TrayBalloonDesk | `Idle` で無視・控えを取り出してから送る | 性質 1 |
| 4.5 | Reference | BalloonRequest | `references` | — |
| 4.6 | バイト値 1 | BalloonRequest | `references` | — |
| 4.7 | 替わった・終わった | TrayBalloonDesk | 判定 1・3 | 席の終わり |
| 4.8 | 同じゴーストの読み直し | TrayBalloonDesk | 判定 3・4・6 | — |
| 4.9 | 返事の決まりと送らない間 | TrayBalloonDesk, kanade | `RaiseOutcome::NotSteady`・許可表 | 判定 4・7 |
| 4.10 | 左クリックにしない | receiver | `read_balloon` と `read_click` は別の種類を読む | 測り 2 |
| 4.11 | 交代モード | TrayBalloonDesk | `withhold_event` | 判定 5 |
| 5.1 | アイコンが無い | TrayBalloonDesk, TrayIcons | `Silent(NoIcon)`・`tray_balloon_not_handed` | — |
| 5.2 | 断られた | TrayIcons | `Silent(Refused)`・`tray_balloon_refused`（warn） | — |
| 5.3 | 出なかったと分かる | BalloonTrack | `Silent(NotShown)` | ※1・測り 8・9 |
| 5.4 | 別の手段で出さない | 全部 | 出し直す道を作らない | — |
| 5.5 | 続ける | TrayBalloonCueSink, TrayIcons | 失敗を返さず記録する | — |
| 5.6 | 待たずに終わる | TrayBalloonDesk | 終了の道に何も足さない | — |
| 5.7 | 記録 | 全部 | 下の記録の表 | — |
| 5.8 | 起動中は預かる | TrayBalloonDesk | `held` | 主スレッドの控え |
| 5.9 | 預かりを捨てる | TrayBalloonDesk | 状態・ゴーストの比べ・席の終わり | 同上 |
| 6.1 | 外から来た台本 | TrayBalloonCueSink | 出どころで分けない | — |
| 6.2 | 出どころの記録 | TrayBalloonCueSink, TrayBalloonDesk | `TalkSender`・`origin`・`sender` | — |
| 6.3 | 外の台本のイベント | TrayBalloonDesk | 席だけで宛先を決める | 判定 |
| 6.4 | `check_script` | consumer_ledger | `("set", Some("trayballoon"))` | — |
| 7.1 | 説明書 | 文書 | `book/src/usage.md` | 文書の節 |
| 7.2 | 互換の記録 | 文書 | `doc/compat-architecture.md` 8 章 | 同上 |
| 7.3 | 網羅台帳 | 文書 | 3 行と持ち主 | 同上 |
| 8.1 | 先に測る | 測り | `measurements.md` | 実機で決まる値 |
| 8.2 | 変えてよい所 | BalloonTrack | `on_raw` | 同上 |
| 8.3 | 決定論テスト | テスト | — | Testing Strategy |
| 8.4 | 実機の確かめ | 測り | `measurements.md` | 実機の手順 |
| 9.1 | 自分の通知を知らせない | OwnNotices, Watcher | `take`・`os_notification_own_skipped` | 自分の通知の見分け |
| 9.2 | ほかのアプリは送る | Watcher | 控えに無ければ今の道 | 同上 |
| 9.3 | 見分けられなければ送る | OwnNotices | 一致しなければ偽 | 同上 |
| 9.4 | 1 つの控えで 1 つまで | OwnNotices | 一致した控えを取り出す | 同上 |
| 9.5 | 控えを残さない | OwnNotices | メモリだけ・`Debug` を付けない | 記録 |
| 9.6 | 先に測る | 測り | `measurements.md` | 測り 13 |
| 9.7 | テストと実機 | テスト・測り | — | Testing Strategy・実機の手順 |
| 9.8 | 説明と互換の記録 | 文書 | `book/src/usage-menu.md`・`book/src/authors.md`・`doc/compat-architecture.md` 8 章 | 文書の節 |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| TrayBalloonCueSink | 本体・台本 | タグを読み、頼みを席の線へ送る | 1.1〜1.3, 2, 6.1, 6.2 | seat_cues (P0), BootCueSink (P0) | Service |
| TrayBalloonDesk | 本体・主スレッド | 控え・渡す・イベントの判定 | 1.4, 3〜6 | Foundation (P0), kanade (P0), areka-session (P0) | State, Event |
| BalloonTrack | reactor・純関数 | 知らせをどの通知の何と読むか | 3, 4.1〜4.4, 5.3, 8.2 | なし | State |
| TrayIcons の通知の腕 | reactor | 通知領域へ渡す・終わりを返す | 1.1, 1.5〜1.7, 2.7, 5.1, 5.2 | IconShell (P0) | Service |
| 許可表 | kanade | 2 つの名前を通す | 4.1, 4.2, 4.9 | events_allowed.rs (P0) | — |
| OwnNotices | 本体・通知の拾い | 出した通知の控えと突き合わせ | 9.1〜9.5 | areka-reactor の `shown_text` (P0), Watcher (P0) | State |

`TrayBalloonDesk` は `crates/areka/src/reactor/tray_balloon.rs` のモジュール全体を指す呼び名で、その名の型は作らない。

### 本体・台本

#### TrayBalloonCueSink（新規・`reactor/tray_balloon_cue.rs`）

```rust
/// 通知のタグ 1 つの頼み（長さで省く前の値）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BalloonRequest {
    pub(crate) title: String,
    /// 1 行以上。どれかは空でない。改行と NUL を含まない。
    pub(crate) lines: Vec<String>,
    pub(crate) icon: BalloonIcon,
    pub(crate) talk_id: TalkId,
    pub(crate) sender: TalkSender,
}

impl BalloonRequest {
    /// Ref0＝題・Ref1＝本文の行をバイト値 1 で連ねたもの。
    pub(crate) fn references(&self) -> Vec<String>;
}

/// 読み取りで見つけた、記録に残すこと。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BalloonNote {
    UnknownIcon(String),
    TimeoutIgnored(String),
    /// `--名前=値` の形なら名前だけ、それ以外は `None`。値は持たない（割れた本文が入りうる）。
    UnknownOption { name: Option<String>, units: usize },
    BreaksRemoved { option: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParsedBalloon {
    /// `--text` が 1 つも無いか全部空なら `None`。
    pub(crate) content: Option<BalloonContent>,
    pub(crate) notes: Vec<BalloonNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BalloonContent {
    pub(crate) title: String,
    pub(crate) lines: Vec<String>,
    pub(crate) icon: BalloonIcon,
}

/// `set,trayballoon` の後ろの引数を読む（純関数）。
pub(crate) fn parse_tray_balloon(options: &[&str]) -> ParsedBalloon;

pub(crate) struct TrayBalloonCueSink { /* tx, talk_id, ghost, sender */ }
impl TrayBalloonCueSink {
    pub(crate) fn new(tx: BootSender<BalloonRequest>) -> Self;
}
```

- `BootCueSink` を自分で実装し、`begin_talk` で `TalkId`・`meta.sender`・記録に使うゴーストの名前（`meta.runner.name`）を控える。手本は `other_ghost_cue.rs:122-142`。`Clone` は実装しない（一括の実装とぶつかるため）。`clone_box` は送り口を写し、`bind_boot` は受けた起動の鍵を送り口へ渡す（`window_open_cue.rs` の `WindowOpenCueSink` と同じ）。
- 拾うのは `as_command_carrier()` が `("set", ["trayballoon", …])` を返す合図だけである。
- 読み方: `--text=`・`--title=`・`--icon=`・`--timeout=` の頭で見分け、残りを値とする。大小は区別する。`=` の無い `--text` は知らないオプションとして扱う。
- 改行（CR・LF）と NUL を取り除いてから、空かどうかを見る。空の行は、ほかに空でない行が在ればそのまま 1 行として残す。
- `--icon` を 2 つ以上書いたときは、最後の値だけを判定する。前の値が一覧に無くても警告しない。
- カンマを含む値は `"--text=a,b"` と全体を引用符で囲む。`--text="a,b"` は字句解析が 2 つの引数に分け（`lexer.rs:410`）、後ろの `b"` は知らないオプションになる。記録に残すのは単位数だけで、文字は残さない。互換の記録に書く。

#### seat_cues（直す）

通知の道は、インストール・更新・窓を開く要求と同じ形で、機能の側から登録する。`reactor/tray_balloon.rs` の `register` が、`seat_cues::open::<BalloonRequest>` で受け端を開き、返った送り口を持たせた `TrayBalloonCueSink` を `ScriptCueSinks` へ登録する。登録は、`register_body` が呼ぶ `reactor::register` の中で、プロセスに 1 回行う。

- **書く側**: ゴーストを起こすたびに、`areka-session` の `runtime_sinks` が、登録された受け口の複製に起動の鍵を渡し、自分の受け口の列の後ろに並べる。受け口は頼みに鍵を添えて送る。`areka-session` の側に直す所は無い。
- **読む側**: `tray_balloon` の `run` が、`seat_cues::take::<BalloonRequest>(&mut World) -> Vec<(GhostSeatId, BalloonRequest)>`（既存・席を起きた順）で取り出す。
- 受け口は自分宛のタグだけを拾い、文字の合図の前後に依らないので、列の中の位置は問わない。

席を据え直すときに汲み残しが在れば、`bind` が残す今の `seat_cue_requests_dropped` の記録に、`tray_balloon` の数（`unread::<BalloonRequest>`）を足す。

### 本体・主スレッド

#### TrayBalloonDesk（新規・`reactor/tray_balloon.rs`）

```rust
/// 渡したか預かっている通知 1 つ（席が消えた後も記録できるよう、名前を持つ）。
struct Entry {
    serial: BalloonSerial,
    ghost: String,
    /// 出したゴーストのフォルダの最後の名前。
    folder: String,
    request: BalloonRequest,
}

/// 席の控え（`GhostSeatMap` に置く）。
#[derive(Default)]
struct SeatBalloons { held: Option<Entry>, live: Option<Entry> }

/// 受け端・受け口・系・資源・席の忘れ方を登録する（プロセスに 1 回）。
pub(super) fn register(world: &mut World);
/// 頼みを受け、預かりを放し、送った結果を記録する（`icon_actions::run` の後の系）。
pub(super) fn run(world: &mut World);
/// 土台から届いた通知の終わり（`icon_actions::dispatch` から呼ぶ）。
pub(super) fn on_ended(world: &mut World, id: IconId, serial: BalloonSerial, end: BalloonEnd);
```

- 通し番号は `BalloonSerial(u64)` をプロセスで 1 から順に配る。使い回さない。
- 席の忘れ方は `GhostSeatForgetters`（`areka-placement` の `seat.rs`）に登録する。`main.rs` と `body_register.rs` は変えない。
- イベントの名前は `BalloonEnd::Clicked` → `OnTrayBalloonClick`、`TimedOut` → `OnTrayBalloonTimeout`。
- 送った結果は `areka_actor::reply_channel` で受け、`run` が `try_recv` で見る。kanade の記録 `raise_event_not_steady` にはゴーストの名前が載らないので、席と名前つきの記録をここで残す（要件 5.7）。答えの前に kanade が落ちたら `kanade_gone` と記録して捨てる。
- 試験では、土台の状態と渡した仕事を持つ代役の資源（`#[cfg(test)]`）を World に置く。`seat_icons.rs` の `FakeTray` と同じやり方である。

**Event Contract**
- 送るもの: `OnTrayBalloonClick`・`OnTrayBalloonTimeout`（GET）。Ref0＝題（無ければ空）、Ref1＝本文の行をバイト値 1 で連ねたもの。どちらも長さで省く前の値。
- 回数: 1 つの通知に多くても 1 回。送り直さない。溜めない。
- 順: 土台の知らせが届いた順。

### 通知領域（areka-reactor）

#### 公開の型と口（`api.rs`・`foundation.rs`）

```rust
/// 通知の通し番号（呼び手が配る・使い回さない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BalloonSerial(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BalloonIcon { #[default] None, Info, Warning, Error }

/// アイコンから出す通知 1 つ（長さは受け手が整える）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayBalloon {
    pub serial: BalloonSerial,
    pub title: String,
    pub lines: Vec<String>,
    pub icon: BalloonIcon,
}

impl TrayBalloon {
    /// Windows へ渡す題と本文（切り詰めた後・行は CRLF でつなぐ）。
    pub fn shown_text(&self) -> (String, String);
}

/// 通知の終わり。1 つの番号につき多くても 1 回届く。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BalloonEnd {
    Clicked,
    /// 時間切れか閉じるボタン。
    TimedOut,
    Silent(SilentEnd),
}

/// 利用者の反応として扱わない終わりの理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilentEnd { NoIcon, Refused, NotShown, Ambiguous, ShellRestarted }

// Notice に足す変種
BalloonEnded { id: IconId, serial: BalloonSerial, end: BalloonEnd },

impl Foundation {
    /// アイコンから通知を出す。前の通知は置き換えを頼む。使えない・止まったときは送らない。
    pub fn show_balloon(&mut self, id: IconId, balloon: TrayBalloon);
}
```

- **事前の条件**: 呼び手は `state()` が `Usable` のときに呼ぶ。`Starting` のときも列に溜まるが、溜めた全部が順に出るので、「最後の 1 つだけ」は主スレッドの預かりで守る。
- **事後の条件**: 置き換えられた通知と、知らせが来ないままの通知には、終わりが届かないことがある。
- `shown_text` は、通知領域へ渡す中身と同じ切り詰めを通す。控えと実際の通知の文字がずれないよう、作り方を 1 つにする。省いた記録を残すのは通知領域へ渡す側だけで、`shown_text` は記録しない。
- `NotShown` は、※1 の直しをしたときに使う。測りの結果で使わないと決まったら、変種ごと削る。

#### BalloonTrack と通知の腕（新規・`reactor_thread/tray_balloon.rs`）

`tray.rs` から `#[path = "tray_balloon.rs"] mod balloon;` で子モジュールとして読む。子なので `TrayIcons` の欄を公開せずに使え、`tray.rs` に増えるのは腕と欄だけになる。

```rust
/// Windows から届く通知の知らせ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RawBalloon { Shown, Clicked, TimedOut, Hidden }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase { #[default] Idle, Handed, AwaitShow, Unseen, Unsure, Shown, Stray }

/// アイコン 1 つの今の通知。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct BalloonTrack { serial: Option<BalloonSerial>, phase: Phase }

enum Reading { Ignored(&'static str), Seen, Ended(BalloonEnd) }

/// 渡したときの段階の移り（純関数）。
fn on_handed(phase: Phase) -> Phase;
/// 渡せなかったときの移り（純関数）。`before` は渡す前の段階、`maybe_queued` は時間切れで断られた印。
fn on_failed(before: Phase, maybe_queued: bool) -> Phase;
/// 知らせの読み方（純関数）。実機の測りで変えてよいのはここだけ。
fn on_raw(phase: Phase, raw: RawBalloon) -> (Phase, Reading);

/// 上限に収める。越えたら末尾を「…」にし、サロゲートの組と CRLF を割らない。真は省いた印。
pub(super) fn cut_units(units: Vec<u16>, max: usize) -> (Vec<u16>, bool);

/// 通知領域へ渡す形。
pub(crate) struct BalloonData {
    pub(super) title: [u16; 64],
    pub(super) text: [u16; 256],
    pub(super) icon: BalloonIcon,
}

impl<S: IconShell> TrayIcons<S> {
    pub(super) fn show_balloon(&mut self, id: IconId, balloon: TrayBalloon) -> Option<Notice>;
    pub(super) fn balloon_raw(&mut self, message: u32, raw: RawBalloon) -> Option<Notice>;
    /// 立ち上げ直しで消えた通知の終わりを、アイコンの順に溜める。
    pub(super) fn lose_balloons(&mut self);
    /// 溜めた終わりを取り出す。
    pub(crate) fn take_lost(&mut self) -> Vec<Notice>;
}
```

- **長さ**: 終端の NUL を除き、題は 63 単位、本文は 255 単位。越えたら 1 単位を「…」に使う。文字の途中で切らない処理は、今の `tip_units`（`tray.rs:608-622`）から `cut_units` へ出して共有する。
- **行の区切り**: `\r\n` でつなぐ。Reference の区切り（バイト値 1）とは別に組む。Tab などの制御文字はそのまま渡す。
- **「アイコンが出ている」の判定**: `slot.registered && !slot.pending`。`registered` で `pending` のとき（出ているアイコンの書き直しが断られ、試し直しを待っている）は、記録の理由を `icon_pending` とする。`registered` だけでは、時間切れで断られた登録も真になる（`tray.rs:336-341`）。
- **渡す順**: 判定 → 文字の整え → `on_handed` で段階を移す → `IconShell::balloon`。断られたら、渡す前の段階を `on_failed` に渡して移す。呼び出しの最中に届いた知らせは列に積まれ（`tray::drain` の入れ子の守り）、段階を移した後に読まれる。
- **断られたとき**: 1 回だけ渡し、試し直さない。前の通知の控えも戻さない。前の通知が画面に残っていて押されても、イベントは送らない（渡そうとした時点で「出ている通知」ではなくなる）。
- **立ち上げ直し**: `TrayIcons::handle` の戻りは `Option<Notice>` で 1 つしか返せないが、立ち上げ直しでは終わりが 2 つ以上になりうる。戻りの形は変えず、終わりを `TrayIcons` の中に溜め、`install_tray` の閉包が `handle` の後に `take_lost` で取り出して順に送る。今の `tray_tests.rs` は書き換えずに済む。

`IconShell`（`tray.rs:108`）に足す口:

```rust
/// 通知 1 つを渡す（`NIM_MODIFY`・`NIF_INFO` だけ）。
fn balloon(&mut self, uid: u32, data: &BalloonData) -> Result<(), ShellRefusal>;
```

`OsShell` は純関数 `balloon_data(window, uid, &BalloonData) -> NOTIFYICONDATAW` で中身を組む。`uFlags` は `NIF_INFO` だけとし、絵・文言・知らせの番号を渡さない。

**置き換えの渡し方**: 中身を入れた `NIM_MODIFY` を 1 回渡す。空の本文で消してから渡す形は採らない。出した直後に消すと新しい通知まで出ないという報告が在り、余分な `HIDE` も届く。測り 6 で前の通知が順番待ちになると分かったときだけ、この渡し方を替える。

**通知ごとに知らせの番号を替える形**（測り 6 で働くと分かったときに採る）: `NIF_INFO | NIF_MESSAGE` で、通知を渡すたびに `uCallbackMessage` を新しい値にする。前の通知の知らせが古い番号で届くなら、番号だけで通知を見分けられ、上の 2 つの取り違えが無くなる。古い番号で届いたアイコンのクリックは、今までどおりアイコンの操作として受ける。エクスプローラーが通知の番号を覚えず、アイコンの今の番号を使うなら働かない。どちらかは文書に見つからず、測るまで採らない。採るときに変わるのは、`balloon_data`・番号の表（`tray.rs`）・`on_raw` の前の仕分けだけで、公開の口と主スレッドは変わらない。

#### receiver（直す）

```rust
/// 版 4 の知らせのうち、通知の 4 種を読む。
pub(crate) fn read_balloon(lparam: LPARAM) -> Option<RawBalloon>;
```

`receiver_proc` は `read_click` → `read_balloon` の順に見る。通知なら `TrayInput::BalloonRaw { message, raw }` を積む。どちらでもないものは、今のとおり `tray_callback_dropped` を残す。

`tray.rs` に `pub(crate) fn installed() -> bool`（新規・表の置き場 `tray::RUN` は非公開のため）を足す。`run_job` は、アイコンの表が据わっていないとき（`receiver::adopt` の失敗）に、`Job::ShowBalloon` を列へ積まず `Silent(NoIcon)` を返す。積むと `tray_input_dropped`（debug）だけを残して消え、主スレッドが理由を記録できない。

### 本体・通知の拾い

#### OwnNotices（新規・`os_notification/own.rs`）

```rust
/// この起動で出した通知の控え。中身を持つので Debug を付けない。
#[derive(Default)]
pub(super) struct OwnNotices(VecDeque<String>);

impl OwnNotices {
    /// 出す通知の題と本文を、比べる形にして覚える。64 件を越えたら古い物から捨てる。
    pub(super) fn note(&mut self, title: &str, body: &str);
    /// 拾った通知の文の要素が控えに在れば、その控えを 1 つ取り出して真を返す。表示名を条件に足すと決めたら、引数を足す。
    pub(super) fn take(&mut self, texts: &[String]) -> bool;
}

/// 出す通知を控える（`tray_balloon` が、土台へ渡す直前に呼ぶ）。
pub(crate) fn note_own(world: &World, title: &str, body: &str);
```

- **比べる形**: 題と本文（拾った側は文の要素の全部）を順につなぎ、CR と LF を除いた文字列。題が無い通知でも、行が 1 つの要素で届いても別々の要素で届いても、同じ文字列になる。
- **置き場**: `Arc<Mutex<OwnNotices>>` を `Desk` と `Watcher` が持つ。`Command` で送る形は採らない。一覧を読んでいる最中に出した通知では、命令が汲まれる前に突き合わせが行われ、控えが間に合わない。
- **控える時機**: 土台へ渡す**前**。後にすると、控える前に一覧へ現れることがある。渡した後に断られた控えは消さない（時間切れで断られた通知は後から出ることがある）。
- **判定の順**: `Watcher::send` は、中身を読んだ後、①控えと突き合わせる（一致したら控えを取り出す）→ ②今ある家族名の比べ → ③送る、の順に見る。①と②は zip 版と MSIX 版で分けない。MSIX 版で家族名が付かなくても①で除ける。
- **選択との関係**: 「通知を受け取る」が切れていても控える。拾う働きが無い（窓口が無い）ときは何もしない。拾う働きは、通知を出すことと 2 つのイベントに影響しない。
- **時間で消さない**: 順番待ちの通知はいつ出るか分からないため、数だけで抑える。
- **残る危うさ**: 出たのに拾われなかった通知の控えが残っている間に、ほかのアプリが同じ題と本文の通知を出すと、その 1 件を落とす。受け取った通知の題と本文を、ゴーストがそのまま通知のタグで出し直し、zip 版の 5 秒の間隔がその自分の通知を拾いそびれると起きうる。設定が切・集中モードなどで画面に出なかった通知の控えも残る。測り 13 で、areka の通知の送り元の表示名がいつも同じで、areka が自分で求められる値だと分かったら、必ず表示名の一致も条件に足す。使えなければ、この危うさを互換の記録に書く。

**見分け方の候補と、測りの後の選び方**

公式の文書で決まること（2026-12-30 に原文を読んだ。`research.md` 12 章）: 明示の AUMID を設定していないアプリは、Windows が付けた AUMID を取得できない。明示の AUMID を設定するなら、窓・ショートカット・ジャンプリストにも同じ値を付ける必要が在る。`Shell_NotifyIcon` の通知の送り元に何が入るかと、通知の一覧に現れるかは、書かれていない。

このため、送り元の情報だけで見分ける形は、自分の値を前もって知る公の手段が無い。**控えと突き合わせる形を先に採り、測り 13 の結果で次のように決める**（上から見て、最初に当てはまる行を採る）。

- 1 つの通知が 2 件以上の番号で現れたら、表を見ずに止めて開発者に諮る。控えは 1 件分しか消えず、2 件目が漏れるためである。
- 結果は版ごとに見る。MSIX 版で areka の通知に自分の家族名が付くなら、その版は今の比べで足りる。残りの版の結果で表を引く。
- 「現れない」と言えるのは、通知が出てから消えるまでの間に一覧を 1 回以上読めていて、そこに無かったときだけである。zip 版は 5 秒ごとにしか読まないので、読みが間に合わなかった回は数えず、出し直す。

| 測り 13 の結果 | 採る形 |
| --- | --- |
| 見る版のどれでも、areka の通知が一覧に現れない | 見分けを作らない。`own.rs` と `note_own` を足さず、要件 9.1 は一覧に現れないことで満たす |
| 文の要素が、渡した題と本文に CR・LF を除いて一致する | **控えと突き合わせる形**（上の設計のまま） |
| 一致しないが、違い方がいつも同じ（空白の詰め方・決まった長さでの切り詰めなど） | 控えと突き合わせる形。違い方を「比べる形」に足す |
| 文の要素が読めないか、違い方が定まらない。送り元の AUMID が、起動し直しても同じで、ほかの exe が同じ出し方で出した通知とは違い、areka の exe の場所から文字列の比べだけで求められる | **送り元の情報で見る形**。`Content` に AUMID を足して比べ、控えは使わない |
| どれでもない | 止めて開発者に諮る。見分けられない通知をまとめて捨てる形にはしない |

採らない形: 明示の AUMID の設定（タスクバーのまとまり方とピン留めが変わる・通知の送り元に効くと書いた文書が無い）、通知の一覧から自分の通知を消すこと（利用者の通知センターを変える）、通知を出した後の一定の時間は全部捨てること（ほかのアプリの通知を落とす）。

### kanade の許可表

許可表は `key-press-event` が `schedule/events_allowed.rs` へ移し終えた。表の末尾に次を足す。

```rust
    // 通知領域の通知の 2 語。汎用の入口から送る。Ref0=題・Ref1=本文の行をバイト値 1 で連ねたもの。
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnTrayBalloonClick:1
    "OnTrayBalloonClick",
    // ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnTrayBalloonTimeout:1
    "OnTrayBalloonTimeout",
```

- `events.rs` は変えない。冒頭の表の「汎用の入口（許可表の名前）」の行がこの 2 語を含む。
- `value_replaces_active_talk` は変えない。2 語は偽の一覧に無いので、話の最中の返事は今の話を置き換える（決定 10）。

### 消費者台帳

`CommandConsumer::TrayBalloonSink`（新規）と、`CANONICAL_ROWS` の `("set", Some("trayballoon"), TrayBalloonSink)` を足す。変種の説明に正典の URL を置く。`set` は選別子つきの行だけなので、二重の登記にならない。`strict_judges` と `check_script` は同じ表を引くので、要件 6.4 はこの行で満たされる。

## 実機で決まる値

この節の仮の答えは、Microsoft の文書（GitHub の `MicrosoftDocs/sdk-api` の写しを、読み取りの道具の抜き書きで見た）と、`research.md` 3 章の報告から選んだ。**測ることを最初のタスクにする。** そのタスクは、`Shell_NotifyIconW`・`NOTIFYICONDATAW`・`SHQueryUserNotificationState` の 3 ページを原文で読み直すことから始める。

| # | 測ること | 仮の答え | 外れたら直す所 | 骨組みが変わり、止めて報告する結果 |
| --- | --- | --- | --- | --- |
| 1 | 1 つ出す（題あり・題なし・3 行） | 画面に出れば `SHOW` が 1 回届く。`\r\n` で行が分かれる。題なしではアイコンが出ない | 行の区切りの定数 | 画面に出ても `SHOW` が届かない（3.3・3.4 の境が無くなる） |
| 2 | 押す | `USERCLICK` が 1 回。`NIN_SELECT` は届かない | `USERCLICK` の後に `SELECT` か `HIDE` が続くなら、`on_raw` で読み飛ばす | `SELECT` か `HIDE` が `USERCLICK` より先に届く（待たないと見分けられない・4.1・4.10） |
| 3 | 閉じるボタン | `HIDE` が 1 回 | `TIMEOUT` でも表のまま働く | 何も届かない（4.2） |
| 4 | 時間切れ | `TIMEOUT` が 1 回 | `HIDE` でも表のまま働く | 何も届かない（4.2） |
| 5 | 通知センターから押す・消す | 何も届かないか、`Idle` で無視できる | — | 別の通知が出ている間に、古い通知のクリックが `USERCLICK` で届く（3.3・4.4） |
| 6 | 出ている間に次を渡す（番号を替えない形と、通知ごとに替える形の両方） | 前の通知の終わりは、次の `SHOW` より前に届くか、届かない。番号を替えたときに古い番号で届くかは決めない | 古い番号で届くなら、番号を替える形を採る。次の `SHOW` の後に届くなら、`on_raw` に段階を 1 つ足し、最初の終わりを曖昧とする。順番待ちになるなら、置き換えの渡し方を替える | どちらの渡し方でも、前の通知と新しい通知の知らせを分けられない（3.1・3.3） |
| 7 | 出る前に 2 つ・3 つ続けて渡す | 決めない。表は「1 つ目が出るかもしれない」とする | `SHOW` が 1 回なら ※2 に替える。渡した数だけ届くなら、`Unseen`・`Unsure` に残りの数を持たせる | — |
| 8 | 集中モード | `NIM_MODIFY` は成功し、`SHOW` は届かない | 測り 1 で `SHOW` が必ず届き、ここで届かないなら ※1 に替える | `SHOW` も `TIMEOUT` も届く（出なかったと分からない。5.3 は「分かるとき」なので反しないが、見ていない通知の `OnTrayBalloonTimeout` が届くことを報告する） |
| 9 | areka の通知の設定が切 | 8 と同じ | 断られるなら `Silent(Refused)` で済む | 8 と同じ |
| 10 | 2 体が続けて出す | 知らせはアイコンごとに届き、互いに影響しない | — | 1 体の通知が、もう 1 体の通知で消える（1.3） |
| 11 | 出ている間に文言か絵を書き直す | 通知は残る | — | 書き直しで消える（1.5・1.6） |
| 12 | 出ている間にアイコンを消す・エクスプローラーを立ち上げ直す・画面の拡大率を変える | 表に無い番号の `HIDE` が届くか、何も届かない。`TaskbarCreated` は立ち上げ直しのときだけ届く | 拡大率の変更でも `TaskbarCreated` が届くなら、続く `NIM_MODIFY` が通ったアイコンの通知は終わらせない | — |
| 13 | 「通知を受け取る」を選んだまま 1 つ出す（題あり・題なし・3 行・上限を越える長さ）。zip 版と MSIX 版で行い、起動し直しても繰り返す。別の exe から同じ出し方（`Shell_NotifyIcon`）でも 1 つ出す。一覧に現れるか・番号の数・文の要素の数と渡した文字との一致・AUMID・家族名・表示名・出ている間に一覧を読めた回数と、通知センターへ移った後も番号が同じかを見る | 1 つの通知が 1 件として現れ、文の要素は題と本文に CR・LF を除いて一致する。zip 版に家族名は無い | 「見分け方の候補と、測りの後の選び方」の表に従う | 表の「どれでもない」・1 つの通知が 2 件以上の番号で現れる（9.4） |

「止めて報告する」に当たったら、実装を進めず、要件 8.2 に従って開発者に諮る。

**測りの道具**: 確かめの走り（`AREKA_REACTOR_TRIAL`）に、通知を決まった数と間隔で渡す筋書きを一時的に足す。知らせの種類は、今ある `tray_callback_dropped`（debug）の `code` で読める。必要なのは束縛の定数・`TrayBalloon`・`show_balloon`・`IconShell::balloon` だけで、受け口もイベントも要らない。測り 13 では、拾った通知の AUMID・家族名・表示名・要素の数・渡した文字と一致したかと、一覧を読み終えた時刻・件数を書く一時の記録と、AUMID を読む束縛も足す。題と本文の文字は書かない。測り終えたら筋書きと一時の記録を消す（`tasktray-icon` の `tray` の筋書きと同じ）。

## Error Handling

どの失敗でも台本は続き、ほかのゴーストに及ばない。出し直しも試し直しもしない。

### 記録

`target` は今の決まりどおりモジュールの場所。通知の番号は `serial`、席は `seat`、ゴーストは `ghost`。

| 記録 `event` | 水準 | 出す所 | 主な欄 |
| --- | --- | --- | --- |
| `tray_balloon_option` | `UnknownIcon` は warn、ほかは info | 受け口 | `note`・`talk_id`・`ghost` |
| `tray_balloon_no_text` | warn | 受け口 | `talk_id`・`ghost` |
| `tray_balloon_unopenable` | warn | 受け口 | 開けない `set` の荷物（既存の受け口と同じ扱い） |
| `tray_balloon_send_failed` | warn | 受け口 | 席の線が閉じている |
| `tray_balloon_requested` | info | 本体 | `origin`（`ghost`・`other_ghost`・`tool`）・`sender`・行数 |
| `tray_balloon_held` | info | 本体 | 起動中なので預かった |
| `tray_balloon_not_handed` | info。`no_foundation` と土台の `Unavailable` は warn | 本体 | `reason`（`starting_superseded`・`ghost_changed`・`foundation_unavailable`・`foundation_stopped`・`no_foundation`・`exiting`・`ghost_gone`） |
| `tray_balloon_replaced` | info | 本体 | 前の `serial` |
| `tray_balloon_handed` | info | reactor | `uid`・題と本文の単位数 |
| `tray_balloon_text_shortened` | info | reactor | `part`・元の単位数 |
| `tray_balloon_refused` | warn | reactor | `reason`（`no_icon`・`icon_pending`・`shell`）・`error` |
| `tray_balloon_shown` | info | reactor | 段階 |
| `tray_balloon_ignored` | `Idle` と `not_registered` は debug、ほかは info | reactor | `raw`・`reason` |
| `tray_balloon_ended` | info | 本体 | `end` |
| `tray_balloon_event_sent` | info | 本体 | `id` |
| `tray_balloon_event_withheld` | info | 本体 | `id`・`reason`（`superseded`・`ghost_changed`・`switching`・`closing`・`no_kanade`・`kanade_gone`・`not_steady`・`silent`） |
| `tray_balloon_discarded` | info | 本体 | 渡した後の控えを捨てた理由（`ghost_gone`・`foundation_gone`・`exiting`） |
| `os_notification_own_skipped`（今ある記録） | info | 通知の拾い | `id`・`by`（`noted`＝控え・`family`＝家族名） |

題と本文の中身は記録に載せない。利用者の私的な文が入りうるためで、単位数だけを残す。

「外から来た台本」の見分けは `TalkMeta::sender` で行う。`TalkSender::Tool(名)` を `origin="tool"`・`sender=名` と書く。MCP の台本は `ScriptOrigin::is_external_treated()` が偽になるので使えない（`areka-talk/src/origin.rs:138-161`）。

## Testing Strategy

どのテストも Windows の通知を出さず、時計を待たない。

### 決定論テスト

| ファイル | 確かめること | 要件 |
| --- | --- | --- |
| `reactor/tray_balloon_cue_tests.rs` | 3 つの `--text` が順に並ぶ・題なし・`--icon` の 4 語と省略と一覧に無い語・`--timeout` の記録・本文なしと全部空で送らない・知らないオプションを飛ばして残りで組む・最後の値を採る・オプションの順を入れ替えても同じ・改行と NUL を除いて記録する・改行だけの `--text` は空 | 2.1〜2.6, 2.8〜2.12 |
| 同上 | `references` が題とバイト値 1 区切りを返す・題なしは空・`begin_talk` の送り手が頼みに載る | 4.5, 4.6, 6.2 |
| `reactor_thread/tray_balloon_tests.rs` | 状態の 3 つの表を 1 マスずつ固定する・長さ 7 までの全列挙で上の性質 1・2 が成り立つ・置き換えるモデルに断られる場面を加えて取り違えが 0 件・知らせが遅れるモデルでは、残る並びを「取り違えが残る場面」のとおりに固定する | 3.3, 3.4, 4.1, 4.2, 4.4 |
| 同上 | 63・64・255・256 単位の境・サロゲートの組と CRLF を割らない・省いた記録 | 2.7 |
| 同上 | 代役の通知領域で、未登録・保留中のアイコンは Windows を呼ばず `NoIcon`・断られたら `Refused` で時計を置かない・別のアイコンに触らない・立ち上げ直しで `ShellRestarted` が 1 回届き通知を渡し直さない・消したアイコンの遅れた知らせを捨てる | 1.3, 1.6, 5.1, 5.2, 5.5 |
| `reactor_thread/tray_shell_tests.rs` | `balloon_data` の `uFlags` が `NIF_INFO` だけ・3 種と無しの `dwInfoFlags`・終端の NUL | 1.5, 1.7, 2.3 |
| `reactor_thread/receiver_tests.rs` | 4 つの知らせの読み取り・`read_click` がそれらを拾わない・`NIN_SELECT` を `read_balloon` が拾わない | 4.10 |
| `foundation_tests.rs` | 使えない・止まったときに送らない・知らせが届いた順に出る | 5.1 |
| `reactor/tray_balloon_tests.rs` | 押した・消えたで正しいイベントと Reference が、出した席の kanade にだけ 1 回届く・同じ番号の 2 回目は送らない | 1.1〜1.4, 4.1〜4.6, 6.1, 6.3 |
| 同上 | 置き換えた後に前の番号の終わりが届いても送らない・新しい番号なら新しい題と本文 | 3.1〜3.3 |
| 同上 | 起動中は預かり、最後の 1 つだけを使えるようになった刻みに渡す・使えるようになった刻みに新しい頼みが来たら、預かりを捨てて新しい方だけを渡す・使えないと決まったら捨てる・預かりの間に替わったか終わったら捨てる（A → B → A と戻った場合も） | 5.8, 5.9 |
| 同上 | 別のゴーストへ替わったら送らない・フォルダの場所だけが変わった同じゴーストには送る・切り替え中・止まりかけ・kanade なし・交代モードの順番待ち・`NotSteady` の答え、それぞれの記録・順番待ちの台本が無い隠れた席には送る | 4.7〜4.9, 4.11, 5.7 |
| 同上 | 土台が途中で終わったら全部の控えを捨てる・終了が決まったら渡さず待たない | 5.1, 5.6 |
| `schedule/events_tests.rs`・`raise_event_tests.rs` | 許可表の集合・2 語が定常で GET になり、返事が今の話を置き換え、定常以外と保留中は送られない | 4.1, 4.2, 4.9 |
| `consumer_ledger_agreement_tests.rs`（2 か所）・`script_restriction_tests.rs`・`seat_cues_tests.rs` | 台帳の行と受け口が一致し、登録された受け口が 4 つで、席ごとの受け端へ届く | 1.3, 6.4 |
| `crates/areka/src/mcp/check_script_tests.rs` に 1 件 | 通知のタグが「担当なし」に出ない | 6.4 |
| `os_notification/own_tests.rs` | 題あり・題なし・複数行を 1 つの要素と別々の要素で受けても一致する・1 文字でも違えば一致しない・同じ中身を 2 回控えると 2 回まで一致し 3 回目は一致しない・65 件目で最も古い控えが消える | 9.1〜9.4 |
| `os_notification/watcher_tests.rs`・`mod_tests.rs` | 控えに在る通知は届け物にならず `by=noted` が残る・無い通知は届く・家族名の比べは今のまま・記録に題と本文が出ない・窓口が無いときの `note_own` は何もしない | 9.1〜9.3, 9.5, 9.7 |
| `reactor/tray_balloon_tests.rs` | 土台へ渡すより先に、切り詰めた後の題と本文が控えられる・預かりの間と捨てた頼みでは控えない | 9.1, 9.4 |

### 実機の手順（要件 8.1・8.4・9.6・9.7）

結果は `measurements.md` に残す。機械は Windows 11。Windows 10 で測れたら併記する。

1. **設定を見る**: 「設定」→「システム」→「通知」で、「通知」が入で、集中モード（応答不可）が切であること。送信元の一覧に areka が在れば、入であること。一覧に載るのは 1 度出した後の見込みなので、載っていなければその旨を記録する。
2. **走らせる**: `RUST_LOG=info,areka_reactor=debug,areka=debug` で起動し、ゴーストを 2 体出す。
3. **測り（最初のタスク）**: 上の表の 1〜13 を順に行い、届いた `code` の順と時刻、画面の見え方を書く。2 体の測りと集中モードの測りの後は、設定を元へ戻す。
4. **確かめ（最後のタスク）**: MCP の `sakurascript` から次を送り、押す・閉じるボタン・時間切れを 1 回ずつ行う。

```
\![set,trayballoon,--title=更新,--text=1 行目,--text=2 行目,--icon=info]\e
```

5. `--icon` を `warning`・`error` に替え、題なし・長い本文も送る。`tray_balloon_event_sent` がちょうど 1 件で、`shiori_request` の Reference が題と本文であることを見る。
6. 集中モードで送り、出ないこと・ほかの手段で出ないこと・記録が残ることを見る。
7. 外から来た台本の記録に `origin="tool"`・`sender="sakurascript"` が載ることを見る。
8. 「通知を受け取る」を選び、`OnOSNotification` に通知のタグを返す試しのゴーストで、台本から 1 つ出す。`OnOSNotification` が 0 件で、通知が増え続けないことを 30 秒見る。通知が出ている間に一覧を読んだ回が在ることも見て、間に合わなければ出し直す。読んだ証拠は、`os_notification_own_skipped` が出たことで見る。見分けを作らない版では、自分の通知が出ている間に別のアプリの通知も出し、そのイベントだけが届いたことで見る。続けて別のアプリの通知を 1 つ出し、`OnOSNotification` が 1 件だけ届き、その返事で出した通知では届かないことを見る。zip 版と MSIX 版で行う。試しのゴーストは繰り返しに備え、出す数を 5 までに限る。

## 文書（実装のときに書く）

- **`book/src/usage.md`**（「通知領域のアイコン」の節に追記。`dist/README.txt` の節はここへ移った）: ゴーストが通知を出すことがある・アイコンの出ているパソコンでだけ出る・Windows の通知の設定か集中モードで出なくなる・設定の見方（「設定」→「システム」→「通知」）。未公開の機能の印は `book/AUTHORING.md` に従う。
- **`book/src/usage-menu.md` と `book/src/authors.md`**（どちらも「届かない通知」の一覧）: 「Microsoft Store から入れた areka では、areka 自身が出した通知」を、どの入れ方でも areka 自身が出した通知、に直す。
- **`doc/compat-architecture.md` 8 章**: 「議題と決定」の 12 行と理由。加えて、時間切れの台詞が通知の消えるより早く始まることがある・話の最中の時間切れの返事が今の話を置き換える・カンマを含む本文の書き方・続けて出したときに区別できない知らせは送らないこと。`OnOSNotification` の表の「拾わない通知」の行は、zip 版でも除くことと、見分けられない通知は送ることに合わせて直す。
- **網羅台帳**: 3 行の `owner` を `tasktray-balloon` にする。タグは `degraded`（SSP 2.9.14 のトースト通知で出さないため）、2 つのイベントは `implemented` とし、`note` の壊れ方の文を実物に合わせる。測りの結果で正典と違う所が残ったら、イベントも `degraded` にする。`briefing-shiori.md` の「許可表に載っていない」一覧から 2 語を外す。報告は道具で作り直す。

## ほかの spec との分け合い

| spec | 重なるファイル | 頼ってよいこと・気を付けること |
| --- | --- | --- |
| `tasktray-ghost-icon` | `consumer_ledger.rs` と見本・一致のテスト、`seat_cues.rs`、`reactor/mod.rs` | 台本のタグを席ごとに受ける道は `seat_cues` に在り、どちらも自分の受け口を `ScriptCueSinks` へ登録する。後に実装する側は、登録された受け口の数（4 → 5）と台帳のテストの数（14 → 15）を直す。絵と文言の差し替えは `set_icon` を通り、出ている通知の状態に触らない |
| `tasktray-icon-animation` | `tray.rs`・`tray_tests.rs` | `tray.rs` は約 845 行、`tray_tests.rs` は約 935 行になる。こま送りは新しい子モジュールに置く。こまの書き直しに `NIF_INFO` を付けない。こまの書き直しで通知が消えないかは、測り 11 の答えを使う |
| `tasktray-minimize` | `reactor/icon_actions.rs`・`events_allowed.rs`・`consumer_ledger.rs` | イベントの名前は `events_allowed.rs` に足せる。通知を押しても `IconActivated` は届かないので、クリックで戻す働きと混ざらない |
| `key-press-event`・`shiori-capability-notify` | `events.rs`・`events_allowed.rs`・`events_tests.rs` | 上の「kanade の許可表」のとおり。後の方は末尾に行を足す |
| `script-impact-tiers` | — | `BalloonRequest.sender` と `origin` の記録を使える |

実装は 1 本ずつ進める。先に別の 1 本が着地していたら、行数と受け口の数を測り直してから始める。

## 設計の討議の決定（2026-12-23・開発者が全件を推奨案で承認）／Risks

1. **続けて渡した通知の後の 1 つを落とす**。集中モードなどで「出た」が来なかった通知の次の通知は、押されてもイベントを送らない（`Unseen` → `Unsure`）。*決定*: 取り違えるより落とす方がよい（決定 2）。測り 7 で「出る前に置き換えた通知は出ない」と分かれば、※2 で落とさなくなる。
2. **「出た」が無いまま届いた時間切れを送る**。*決定*: 測りで「必ず届く」と分かるまでは送る（決定 3 の書き方に従う）。
3. **切り替えのときに、前のゴーストの通知を消さない**。*決定*: 残し、押されても何もしない。消すには空の本文を渡す道と、そのときの知らせの見分けが要る。
4. **題と本文を記録に載せない**。*決定*: 単位数だけを残す。作者が調べるときは SHIORI の要求の記録で見られる。
5. **網羅台帳のタグの状態**。*決定*: `degraded`。
6. **通知ごとに知らせの番号を替える形を測るか**。*決定*: 測り 6 に含め、働くときだけ採る。働かなければ「取り違えが残る場面」を受け入れるかを開発者に諮る（要件 8.2）。
7. **自分の通知の拾い直し**（2026-12-30・要件の決定 13）。*決定*: 知らせない。見分け方は控えとの突き合わせを先に採り、測り 13 の結果で「見分け方の候補と、測りの後の選び方」の表に従って決める。この項だけは親セッションの判断で、開発者の承認は確かめていない。

リスク:
- 時間切れで断られた通知（エクスプローラーが答えないとき）が後から画面に出ると、押してもイベントは届かない。断られた通知のイベントは送らない決まり（要件 5.2）どおりである。
- 測りは Windows の版で変わりうる。記録に版を書き、`tray_balloon_ignored`・`tray_balloon_shown` から後で読み直せるようにする。
