# Design Document: desktop-change-events

> 実物の確認は **2026-12-30・本ブランチ**（`09e46c0`）。コードは定義の名前とファイルで指す。
> この環境は Linux で、Windows の組み立て・テスト・実測はしていない。確かめていない事には **未確認** と書き、「Windows と SSP で測ること」の 1 つの表に、仮の答えと外れたら直す所を置く。測ることを最初のタスクにする。
> `os-state-events`（以下 **OSE**）と `system-property-values`（以下 **SPV**）は未実装である。本書は、その設計とタスクに書かれたファイルと型の名前を使う。実装を始めるときに、着地した名前へ合わせる。
> 調べた経過と比べた案は `research.md`（13 節が設計の段の追記）。結論は本書だけで読める。

## Overview

**Purpose**: モニターの構成・USB の機器の抜き差し・デスクトップの壁紙の変化を、正典の 5 つのイベントとして、起きているゴースト全部の SHIORI へ送る。

**Users**: これらの台詞を書くゴーストの作者と、そのゴーストの利用者。

**Impact**: SPV の知らせの部品に「モニター」「機器」「壁紙を読み終えた」の 3 種の知らせを足し、OSE の 1 本の列・`SleepGate`・配りの口を通す。重なりのまとめと変化の判定は、新しい区画 `desktop_events` の純粋な関数が決める。kanade の起動には相を 1 つ足す。

### Goals

- 5 つのイベントを、1 回の操作につき 1 回、正典の Reference と順で送る。
- 判定を OS・時計・World に触らない関数で決め、偽の値と偽の時刻だけで全部の場面を試せる。
- モニターと機器の 4 つのイベントを、壁紙が無くても作り終えられる。

### Non-Goals

- `OnDisplayHandover`・`OnDarkTheme`・`OnWindowModeChange`・`OnWallpaperChange`・壁紙を替える命令。
- つながっている機器の一覧をゴーストへ渡すこと。USB でない機器。
- モニターが変わったときのキャラクターの置き直し。

## Boundary Commitments

### This Spec Owns

- 5 つのイベントの送る場面・順・Reference と、3 つの起動の知らせ。
- 知らせを 1 秒と 3 秒でまとめる決まりと、最後に知ったモニター・壁紙の値の控え（`DesktopWatch`）。
- USB の機器の知らせの受け口・一覧・値の読み（`system_env/device.rs`・`system_env/os/device.rs`）。
- 壁紙に関わるレジストリの見張り（`system_env/os/registry_watch.rs`）。知らせは SPV の壁紙の読み直しも起こす。
- 壁紙の読みに足す、きっかけの手がかり・モニターの名前・画像の中身の印。
- kanade の起動の相 `BootNotices`。
- 席ごとの、壁紙の `init` の送り具合（`InitState`）。

### Out of Boundary

- 知らせの窓・スレッドの起こし方・列（`QueryLane`）・置き場（`Slot`）・60 秒ごとの立て直しの仕組み（SPV）。
- 受け手の絞り・順番待ち・返事の再生・復帰の見分け（OSE と kanade）。
- `system.monitor.*`・`system.wallpaper.*` の答え方。
- `WM_DISPLAYCHANGE` を受ける wintf の窓の手続き（`crates/wintf/src/ecs/window_proc/lifecycle.rs`）。使わず、変えない。

### Allowed Dependencies

- `desktop_events` → `system_env`（値の型・`InstantPort::monitors`・`value/monitor.rs`・`value/desktop.rs`）・`seat_broadcast::SeatEvent`・`dola::TimePoint`。
- `os_events` → `desktop_events`。逆向きには引かない。
- `system_env` は `desktop_events` も `os_events` も引かない。知らせは OSE の `NoticeOutlet` へ渡す。
- `areka-kanade` と `areka-ghost` は、モニターと壁紙を知らないままにする。受け取るのは「名前と Reference の列を返す関数」だけ。
- モニターと機器のファイルは、`wallpaper.rs`・`registry_watch.rs`・壁紙の印を引かない。
- **外部のクレートもワークスペースの依存の辺も足さない**。`Cargo.lock` は変えない。

### Revalidation Triggers

- OSE の `NoticeOutlet`・`Stamped`・`SleepGate` の `Passed`・`OsTracker`・`broadcast` の形が変わる。
- SPV の `OsNotice`・`Registration`・`NoticeDesk`・`SlowPort`・`QueryLane`・`WallpaperReading`・`MonitorRow` の形か、モニターの並びが変わる。
- `BootBattery` から `BootPrefetch` までの相の並び、または `BootHooks` の形が変わる。
- 席を据える所（`gate::bind_pending` の呼び元 2 つ）が変わる。

## Architecture

### Existing Architecture Analysis

- **送る道**: OSE の `broadcast` が `KanadeMsg::RaiseEvent` を送る。kanade の受け付けは変えない。
- **起動の相**: 今は `BootInit` → `BootPrefetch`。`shiori-capability-notify` が `BootCapability`、OSE が `BootBattery` を間に足す。本 spec は `BootBattery` の次に足す。`Phase` は `Debug` も `Clone` も持たないので、残りの列を相に持たせられる。
- **席と起動の結び付け**: `boot_runtime` は席の番号を知らない。交代モードの門は、起動のときに預かり、席を据えるときに `gate::bind_pending` で結ぶ（`ghost_seats.rs` と `ghost_session_runtime.rs` の 2 か所）。壁紙の印も同じ形にする。
- **すぐ聞ける値**: SPV の `InstantPort::monitors` は、どのスレッドからも呼べる。壁紙と機器は遅れうるので、別のスレッドで読む。
- **知らせを渡す時点**: OSE は「状態を書いてから出口へ渡す」と決めている。壁紙は列（`system-wallpaper`）で読むので、窓の知らせの時点では置き場の値がまだ古い。読み終えたことを別の知らせで渡す。

### Architecture Pattern & Boundary Map

**選んだ形**: 知らせは OSE の 1 本の列に載せ、判定だけを新しい区画に置く。機器の読みとレジストリの見張りは、それぞれ専用のスレッドで待つ。

```mermaid
graph TB
    Window[notify window thread] --> Desk[NoticeDesk]
    CmCallback[CM callback] --> DeviceThread[system-device thread]
    DeviceThread --> Desk
    RegThread[system-registry thread] --> Desk
    Desk --> Lane[wallpaper lane]
    Lane --> Desk
    Desk --> Outlet[OsEventOutlet]
    Outlet --> Driver[os_events driver on UI thread]
    Driver --> Tracker[OsTracker]
    Tracker --> Gate[SleepGate]
    Gate --> Watch[DesktopWatch]
    Watch --> Driver
    Driver --> Broadcast[seat_broadcast]
    Broadcast --> Kanade[kanade per seat]
    BootSource[boot notices source] --> BootPhase[kanade BootNotices phase]
    BootPhase --> Kanade
```

**Key Decisions**

| # | 決め | 理由と、採らなかった案 |
|---|---|---|
| 1 | 受け口・列・`SleepGate`・配りは前の 2 本の物を広げ、判定は `desktop_events` に置く | 順（1.1）と終わりの片付け（7.8・7.9）が 1 か所のまま。別の列を作ると、復帰との順を守れない |
| 2 | 起動の知らせは、相を 1 つ足してイベントの列を順に送る | 相を 3 つ足すより、相を並べるコードとテストの直しが少ない。壁紙を後から足しても kanade は変わらない |
| 3 | 機器は `CM_Register_Notification` で受ける | Microsoft の文書が Windows 8 以降で勧める。型と定数がメタデータに在り、窓が要らない。窓で受ける案は、メタデータに無い構造体を手で書く |
| 4 | 機器の登録・取り消し・値の読みを、1 本のスレッドが全部持つ | 呼び戻しの中で取り消すと止まり合うと文書に書いてある。1 本にすれば、控えの寿命もそのスレッドの中で閉じる |
| 5 | タスクバーの位置は、矩形と作業領域の差から求める | OS への問い合わせが増えず、全部のモニターで同じ決まりになる。ほかのアプリが作った帯もタスクバーに見えるが、許して §8 に書く |
| 6 | 壁紙は、窓の知らせとレジストリの見張りの両方をきっかけにし、同じ読み直しへ合流させる | Windows 11 の設定の画面では窓の知らせが来ない疑いがある（M8）。片方が来なくても、もう片方で動く |
| 7 | 画像が同じかは中身のハッシュで比べ、更新時刻と大きさが同じなら読み直さない | OS が同じ中身を書き直しただけでは送らない（5.14）。ハッシュは標準の `DefaultHasher` で足り、保存しない |
| 8 | 壁紙は、まとまりが終わってから改めて 1 回読む | 知らせの直後の読み（SPV）で判定すると、終わりより前の値で決まる（2.1）。読みは 1 回の変化につき 1 回増える |
| 9 | レジストリで見張る鍵は `Control Panel\Desktop` の 1 つから始める | 知らせが来ない疑いが在るのは壁紙だけの変更である。ほかの鍵は M8 で要ると分かった物だけを足す |
| 10 | 後から送る `init` は、返事を見るまで済みにしない | kanade は定常でない間の依頼を捨てる。受信箱へ入ったことだけでは、届いたか分からない |
| 11 | 機器のまとめも UI スレッドの判定で行う | 復帰を待つ間のつながり直し（2.6）は、まとめる前の知らせが無いと見分けられない |

### 依存の向き

`system_env/notice.rs`（知らせの型）→ `desktop_events/batch.rs` → `desktop_events/{monitor,device,wallpaper}.rs`（純粋）→ `desktop_events.rs`（`DesktopWatch`・純粋）→ `os_events/tracker.rs`（純粋）→ `os_events.rs`（World）。`desktop_events/boot.rs` だけは World に触り、純粋な物から引かれない。

### スレッドの構成

SPV の表に 2 本を足す。どちらも `CarriedLog` と名簿の役割名を SPV と同じ形で付け、何も無いときは起きない。

| スレッド | する仕事 | 返らないとき止まるもの |
|---|---|---|
| `system-device` | 機器の登録と取り消し・一覧・値の読み | 機器の 2 つのイベントだけ |
| `system-registry` | `Control Panel\Desktop` の書き換えを待つ | 壁紙の知らせの片方だけ |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 実行系 | Rust 2024・`std::sync::mpsc`・`std::hash::DefaultHasher` | 機器の列・画像の比べ | 新しい同期の部品は作らない |
| Windows の束縛 | `windows-bindgen` 0.103.1・指示書 `areka-session.system_env.txt` | 名前を足す | 下の名前から束縛を作れることを Linux で確かめた（2026-12-30） |
| 新しい依存 | 無し | — | — |

**指示書に足す名前**:

- 機器: `CM_Register_Notification`・`CM_Unregister_Notification`・`CM_NOTIFY_FILTER`・`CM_NOTIFY_EVENT_DATA`・`CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE`・`CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL`・`CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL`・`CM_Get_Device_Interface_List_SizeW`・`CM_Get_Device_Interface_ListW`・`CM_GET_DEVICE_INTERFACE_LIST_PRESENT`・`CM_Get_Device_Interface_PropertyW`・`CM_Locate_DevNodeW`・`CM_LOCATE_DEVNODE_NORMAL`・`CM_Get_DevNode_PropertyW`・`GUID_DEVINTERFACE_USB_DEVICE`・`DEVPKEY_Device_{InstanceId,Class,FriendlyName,BusReportedDeviceDesc,DeviceDesc,Manufacturer}`
- 壁紙: `RegNotifyChangeKeyValue`・`REG_NOTIFY_CHANGE_LAST_SET`・`KEY_NOTIFY`・`CreateEventW`・`SetEvent`・`WaitForMultipleObjects`・`DSS_ENABLED`・`DSS_SLIDESHOW`（`IDesktopWallpaper` とレジストリの読みは前の 2 本が足す）

## File Structure Plan

### Directory Structure

```
crates/areka-session/src/
├── desktop_events.rs              # DesktopWatch（知らせと時刻から変化の並びを返す・純粋）
├── desktop_events_tests.rs        # 3 種の順と期限
├── desktop_events_flow_tests.rs   # モニターと機器の、知らせから 2 席の受信箱までの通し
├── desktop_events_wallpaper_flow_tests.rs  # 壁紙の通し
├── desktop_events/
│   ├── batch.rs                   # Batch（1 秒と 3 秒）
│   ├── monitor.rs                 # 画面の値の比べ・タスクバーの辺・Reference
│   ├── device.rs                  # 機器のまとめ・つながり直しの差し引き・Reference
│   ├── wallpaper.rs               # 壁紙の比べ・きっかけの決め・Reference
│   └── boot.rs                    # 起動の値の源・席ごとの壁紙の init の状態
└── system_env/
    ├── device.rs                  # DeviceFacts・機器のスレッドの中身（OS に触らない）
    └── os/
        ├── device.rs              # CM の登録・一覧・値の読み（unsafe はここだけ）
        └── registry_watch.rs      # レジストリの見張り
crates/areka-kanade/src/schedule/boot_notices_tests.rs   # BootNotices の相
crates/pilot/examples/pilot-desktop-events-probe/        # M1〜M9 の先進坑
```

テストは同じフォルダの `<stem>_tests.rs` に置く。どのファイルも 400 行より短い見込み。

### Modified Files

「予定」は前の 2 本が作る物を指す。「壁」は壁紙の段（作る順の D）で直す。

| ファイル | 変えること |
|---|---|
| `crates/areka-session/src/lib.rs` | モジュールの宣言 1 つ |
| `system_env/notice.rs`（予定） | `OsNotice` に `Display`・`Device`、`Registration` に `Window`・`Device`。壁: `WallpaperRead`・`Registration::WallpaperRegistry`・`Registration::WallpaperSource` |
| `system_env/os/notify.rs`（予定） | `WM_DISPLAYCHANGE` を `Display` に写す。窓を作れたか・作れなかったかを `on_registered(Window, …)` へ渡す |
| `system_env/port.rs`・`os.rs`・`fake_test_support.rs`（予定） | `SlowPort` に機器の 3 つ。壁: `wallpaper` の読みの欄・`image_mark`・`watch_wallpaper_registry`。「`QueryLane` のスレッドからだけ呼ぶ」という口の説明に、機器の 3 つ（`system-device` から）と見張りを始める口（待たずに戻る）の例外を書く |
| `system_env/sampler.rs`・`../system_env.rs`（予定） | 立て直しと `start`・`stop` に機器のスレッドを足す。壁: レジストリの見張り・壁紙の列の仕事の終わりの知らせ・壁紙の読みを頼む口 `request_wallpaper`（列の `request_now` を呼ぶだけ） |
| `system_env/os/shell.rs`・`value/desktop.rs`（予定） | 壁: 手がかりとモニターの名前の読み・画像の印。今のパスとスタイルと色の文字を作る関数を `pub(crate)` にする |
| `system_env/value/monitor.rs`（予定） | 壁: 主の画面の矩形を引く関数を `pub(crate)` にする |
| `os_events/outlet.rs`・`outlet_tests.rs`（予定） | `forward` が通す一覧に `Display`・`Device`。壁: `Wallpaper`・`WallpaperRead`（「壁紙の知らせで起こさない」のテストを直す） |
| `os_events/tracker.rs`・`os_events.rs`（予定） | `DesktopWatch` を持ち、`SleepGate` を通った知らせを渡す。壁: 壁紙の読みの頼みと、`init` の済んでいない席の扱い |
| `seat_broadcast.rs`（予定） | 壁: 1 席だけへ送る `send_to_seat` を `broadcast` の中から取り出し、除く席を受ける `broadcast_except` を足す |
| `runtime_boot.rs`（264 行）・`ghost_session.rs`（792 行） | 起動の束に値の源を渡す（各 1 か所）。壁: 起動の失敗の腕で、預かった `init` の印を捨てる（`gate::discard_pending` の隣と、倒れ先の `Err`） |
| `ghost_seats.rs`・`ghost_session_runtime.rs` | 壁: `gate::bind_pending` の隣で印を席へ結ぶ 1 行ずつ |
| `crates/areka-kanade/src/msg.rs`（770 行）・`lib.rs` | `KanadeConfig` の欄 1 つと型の公開 |
| `crates/areka-kanade/src/schedule/types.rs`・`mod.rs`（831 行）・`boot.rs`（372 行） | 相 `BootNotices`。`phase_label`・`is_live_phase`・`dispatch_phase`・`awaits_reply` にも足す |
| 同じ `schedule/` の相を並べるテストと `actor_resources_tests.rs`・`tests/kanade/failure_test.rs` | OSE が `BootBattery` を足す所と同じ所に 1 行ずつ |
| `crates/areka-kanade/src/schedule/events_allowed.rs`・`events_tests.rs` | 4 語。壁: 1 語 |
| `crates/areka-ghost/src/runtime_gate.rs`・`runtime.rs`（940 行） | `BootHooks` に欄 1 つ・`KanadeConfig` へ移す 1 行。着手のときに行数を数え直す |
| `crates/tool-bindings/src/areka-session.system_env.txt`・`pilot.dev.txt` と生成物・`crates/pilot/Cargo.toml` | 名前と先進坑の宣言 |
| `doc/ukadoc-coverage/`・`doc/compat-architecture.md` §8・`doc/shiori/` | 「文書」の節のとおり |

`steady.rs`・`actor.rs`・`seat_closing.rs` は変えない。

## System Flows

### モニターと機器

```mermaid
sequenceDiagram
    participant OS as Windows
    participant D as system-device
    participant N as NoticeDesk
    participant U as UI thread driver
    participant K as kanade of each seat
    OS->>D: arrival path from CM callback
    D->>D: read facts and remember
    D->>N: Device notice with facts
    N->>U: stamped notice and wake tick
    U->>U: open or extend batch
    U->>U: 1 second quiet or 3 seconds total
    U->>K: OnDeviceArrival once
```

モニターは、窓の手続きが `Display` を渡し、まとまりが終わった時に UI スレッドが `monitors()` を 1 回読んで比べる。

### 壁紙

```mermaid
sequenceDiagram
    participant S as window or registry
    participant N as NoticeDesk
    participant L as wallpaper lane
    participant U as UI thread driver
    S->>N: Wallpaper
    N->>L: request for system property
    N->>U: Wallpaper opens batch
    U->>U: batch ends
    U->>L: record time then request now
    L->>L: read COM and hints and store slot
    L->>L: mark images
    L->>N: WallpaperRead with start time
    N->>U: WallpaperRead
    U->>U: judge when read started at or after recorded time
```

- 置き場（`Slot`）へ書いてから `WallpaperRead` を渡すので、イベントを受けたゴーストが読む `system.wallpaper.*` は古い値にならない（1.6）。
- 知らせの直後の読みは `system.wallpaper.*` のために残し、判定には使わない。
- 時刻を控えてから頼む。列が走っていれば次の 1 回が走るので、控えた時刻以後に始まる読みが必ず 1 回在る。
- 所要の見込みは、まとまり（1〜3 秒）＋ 走っている読みの残り ＋ 読み 1 回で、10 秒（5.1）に収まる。

### 起動

```mermaid
stateDiagram-v2
    BootBattery --> BootNotices: Notified and list not empty
    BootBattery --> BootPrefetch: Notified and list empty
    BootNotices --> BootNotices: Notified and rest remains
    BootNotices --> BootPrefetch: Notified and rest empty
```

`BootBattery` を飛ばすときも、同じ決めを通る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 全席へ起きた順に 1 回 | DesktopWatch・seat_broadcast | `broadcast` | モニターと機器 |
| 1.2 | 返事は今の決まりで再生 | seat_broadcast | `RaiseEvent`（変えない） | — |
| 1.3 | NOTIFY は再生しない | seat_broadcast | `SeatEvent::method` | — |
| 1.4 | 順番待ち・起動の途中は送らない | seat_broadcast | `unreceptive_reason`・`is_booting`・`withhold_event` | — |
| 1.5 | 1 体の失敗で止めない | seat_broadcast | `broadcast` | — |
| 1.6 | 変化より前の値を返さない | NoticeDesk・壁紙の列 | `Slot::finish` の後に `WallpaperRead` | 壁紙 |
| 1.7 | 番号の並びが同じ | MonitorWatch・WallpaperWatch | どちらも `monitors()` の並び | — |
| 2.1 | まとまりの後に読んで比べる | Batch・DesktopWatch・driver | `on_time`・`wallpaper_request` | 壁紙 |
| 2.2 | 戻っていたら送らない | MonitorWatch・WallpaperWatch | 最後に知った値との比べ | — |
| 2.3 | 検出と取り外しが続いた | DeviceBatch | `push` が前のまとまりを返す | モニターと機器 |
| 2.4 | 初めの値 | DesktopWatch | `new`・初めの `WallpaperRead` | — |
| 2.5 | 復帰を待つ間は待たせる | SleepGate・OsTracker・DesktopWatch | `Passed::Notice`・`on_resumed` | — |
| 2.6 | つながり直しは送らない | DesktopWatch・DeviceBatch | `take_open`・`drop_rejoined` | — |
| 3.1, 3.2, 3.3 | 2 つのイベントの条件と順 | MonitorWatch | `on_rows` が 1 つの変化で返す | モニターと機器 |
| 3.4 | タスクバー・拡大率だけ | MonitorWatch | 比べる欄に入れない | — |
| 3.5, 3.6 | Reference の形 | monitor | `display_refs`・`display_ex_refs` | — |
| 3.7, 3.8 | 区切りの座標・無いとき | monitor | `taskbar_edge` | — |
| 3.9, 3.10, 3.11 | 読めないとき | MonitorWatch | `on_rows` | — |
| 4.1, 4.2 | 検出と取り外し | DeviceDesk・DeviceBatch | `OsNotice::Device` | モニターと機器 |
| 4.3 | 複数台を 1 回で・重なりを除く | DeviceBatch | パスを鍵に除く | — |
| 4.4, 4.5 | 4 項目と空 | DeviceFacts | `device_refs` | — |
| 4.6 | 外れたときも同じ値 | DeviceDesk | 控え `known` | — |
| 4.7 | USB だけ | os/device | `GUID_DEVINTERFACE_USB_DEVICE` の登録だけ | — |
| 4.8 | 起動の時の機器は送らない | DeviceDesk | 一覧は控えるだけ | — |
| 5.1 | 変化を 10 秒以内に送る | NoticeDesk・RegistryWatch・WallpaperWatch | `OsNotice::Wallpaper`・`WallpaperRead` | 壁紙 |
| 5.2, 5.14 | 中身で決める | ImageMark・WallpaperWatch | `image_mark` | — |
| 5.3, 5.4, 5.5, 5.6, 5.7, 5.8 | きっかけ | WallpaperWatch | `cause` | — |
| 5.9, 5.10, 5.11, 5.12 | Reference | wallpaper | `wallpaper_refs` | — |
| 5.13 | モニターだけの変化 | WallpaperWatch | モニターの名前での比べ | — |
| 6.1 | 起動の 3 つ | BootNotices・boot | `BootNoticesSource` | 起動 |
| 6.2, 6.3 | 起動の Reference | monitor・wallpaper | `boot_events`・`init_refs` | 起動 |
| 6.4 | 間に合わない壁紙 | boot（InitFlags）・driver | `InitState`・`owed`・`send_to_seat` の受け取り | — |
| 6.5 | モニターを読めない | monitor | `boot_events` が空 | 起動 |
| 6.6 | ほかの起動を変えない | BootNotices | 既定 `None`・空なら飛ばす | 起動 |
| 7.1 | 受けられないときの警告 | NoticeDesk・DeviceDesk・RegistryWatch | `on_registered` | — |
| 7.2 | 後から受けられたとき | DesktopWatch・NoticeDesk・DeviceDesk | `on_registered`・`WallpaperSource` | — |
| 7.3 | 読めない警告は 1 回 | DesktopWatch・DeviceDesk | 種類ごとの印 | — |
| 7.4 | 止めない | driver・各スレッド | UI スレッドは `monitors()` だけを読む | — |
| 7.5 | 決まった間隔で調べない | RegistryWatch・DeviceDesk | 知らせを待つ | — |
| 7.6 | 記録に書かない | DeviceFacts・WallpaperReading | `PrivateText` | — |
| 7.7 | 送った記録は debug | seat_broadcast | `seat_event_sent` | — |
| 7.8 | 終わるとき | SystemEnv・driver | `stop`・`app_ending` | 終わり方 |
| 7.9 | Windows の終了の後 | driver・boot | `app_ending`・`ended` の印 | 終わり方 |
| 8.1, 8.2, 8.3, 8.4, 8.5, 8.6 | 測って直し、報告する | pilot-desktop-events-probe | 「Windows と SSP で測ること」 | 作る順 A・D |
| 9.1, 9.2, 9.3, 9.4, 9.5 | 決定論のテスト | 全部の `_tests.rs` | 「Testing Strategy」 | — |
| 9.6 | 実機の確かめ | 「実機」の手順 | — | 作る順 E |
| 9.7, 9.8, 9.9, 9.10 | 台帳・§8・契約の一覧 | 「文書」 | — | 作る順 A・E |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| Batch・DesktopWatch | 純粋 | まとめと、変化の並び | 1.1, 2 | 下の 3 つ P0 | State |
| MonitorWatch | 純粋 | 画面の値の比べと Reference | 3 | `MonitorRow` P0 | State |
| DeviceBatch | 純粋 | 機器のまとめと差し引き | 2.3, 2.6, 4 | `DeviceFacts` P0 | State |
| WallpaperWatch | 純粋 | 壁紙の比べ・きっかけ・Reference | 5 | `WallpaperReading` P0 | State |
| DeviceDesk | スレッド | 機器の登録・控え・読み | 4, 7 | `SlowPort` P0・CM P0 | Event |
| RegistryWatch | スレッド | 鍵の書き換えの知らせ | 5.1, 7 | NoticeDesk P0 | Event |
| 壁紙の読み（ImageMark） | 列の仕事 | 手がかりと画像の印 | 1.6, 5 | `QueryLane` P0 | Batch |
| BootNotices | kanade | 起動の NOTIFY の列 | 6 | `BootNoticesSource` P0 | State |
| boot（InitFlags） | World | 起動の値の源と、後からの `init` | 6, 7.9 | `SystemEnv` P0 | Service |

### 知らせの型（`system_env/notice.rs`・`system_env/device.rs`）

```rust
pub enum OsNotice {
    /* 前の 2 本の変種 */
    /// モニターの構成が変わったかもしれない。値は運ばない。
    Display,
    Device(DeviceNotice),
    /// 壁紙の読みが 1 回終わった（置き場へ書いた後）。
    WallpaperRead(WallpaperRead),
}
#[derive(Clone, Debug)]
pub struct DeviceNotice { pub arrived: bool, pub facts: Arc<DeviceFacts> }

/// USB の機器 1 台の値（取れない項目は空）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceFacts {
    /// 機器を開くときのパス。小文字にした物を、同じ機器かの比べに使う。
    pub path: PrivateText,
    pub class: String,
    pub name: PrivateText,
    pub manufacturer: String,
}
```

- `NoticeDesk::on_notice(Display)` は、SPV が決めたとおり壁紙の読み直しも頼み、出口へは `Display` だけを渡す。壁紙のまとまりは開かない。
- `Registration::Window` は、窓とスレッドの両方が在ることを表す。モニターの知らせには登録が無いので、受けられない場合はこれで分かる。
- `Registration::WallpaperSource` は、窓とレジストリの見張りの両方が途切れた後に、初めて片方が戻ったことを表す。`NoticeDesk` が 2 つの失敗の印から決めて、`registered` で渡す（起動して初めて片方ができたときも同じ）。片方が生きている間は渡さない。

### まとめと判定の入口（`desktop_events.rs`・`desktop_events/batch.rs`）

```rust
pub(crate) struct Batch { /* 初めと最後の知らせの時刻 */ }
impl Batch {
    pub(crate) fn open(at: TimePoint) -> Self;
    pub(crate) fn extend(&mut self, at: TimePoint);
    /// 最後の知らせの 1 秒後か、初めの知らせの 3 秒後の早い方。
    pub(crate) fn due(&self) -> TimePoint;
}

pub(crate) type ReadMonitors<'a> = &'a dyn Fn() -> Option<Vec<MonitorRow>>;
impl DesktopWatch {
    pub(crate) fn new(read: ReadMonitors<'_>) -> Self;
    pub(crate) fn on_notice(&mut self, at: TimePoint, notice: OsNotice, read: ReadMonitors<'_>) -> Vec<Vec<SeatEvent>>;
    /// 復帰の種類が決まった。`held` は待たせた知らせ（届いた順）。
    pub(crate) fn on_resumed(&mut self, at: TimePoint, held: Vec<OsNotice>, read: ReadMonitors<'_>) -> Vec<Vec<SeatEvent>>;
    pub(crate) fn on_registered(&mut self, at: TimePoint, what: Registration, read: ReadMonitors<'_>);
    pub(crate) fn on_time(&mut self, now: TimePoint, read: ReadMonitors<'_>) -> Vec<Vec<SeatEvent>>;
    /// 壁紙の読みが要るなら `now` を控えて真を返す。呼び手はその後で読みを頼む（壁紙の段で足す）。
    pub(crate) fn wallpaper_request(&mut self, now: TimePoint) -> bool;
    /// 開いているまとまりの期限。壁紙の読みを待つだけの間は `None`。
    pub(crate) fn next_due(&self) -> Option<TimePoint>;
}
```

- `on_notice` は、`at` までに期限の来たまとまりを先に終わらせてから、知らせを足す。だから UI スレッドが塞がっていても答えは変わらない。
- 複数の種類の期限が過ぎていれば、期限の早い順に終わらせる。
- `OsTracker` は `DesktopWatch` を 1 つ持ち、`SleepGate` を通った後の 3 種（と `Wallpaper`）を渡す。返った並びをそのまま自分の変化に足す。
- 系は、知らせと時刻を渡し終えるたびに `wallpaper_request` を 1 回聞き、真なら `request_wallpaper` を呼ぶ。`OsTracker` はこの関数をそのまま外へ出す。復帰を待つ間は聞かない。
- **復帰を待つ間**: 知らせは `SleepGate` が並べる。この間は `DesktopWatch::on_time` を呼ばず、期限も返さない（開いていたまとまりも終わらせない）。復帰を待っていない間は、`OsTracker` がスリープと復帰の知らせを `SleepGate` へ渡す前に、その知らせの時刻で `on_time` を呼ぶ。だから、待ち始める前に期限の来ていたまとまりは先に送られる。
- **復帰が決まった時**: `Resumed` と同じ束で続く知らせを `on_resumed` へ渡す。中の順は次のとおり。
  1. まだ開いている `DeviceBatch` の中身を取り出し、待たせた機器の知らせの前につないで `drop_rejoined` に掛ける。残った物は、復帰が決まった時刻で新しいまとまりにする。
  2. 待たせた `WallpaperRead` は待つ間の値なので捨てる。捨てた物が在るか、読みを待っていたなら、読みを頼み直す。
  3. ほかの知らせは、復帰が決まった時刻で `on_notice` と同じに扱う。待たせた `Wallpaper` はまとまりを開き、終わりに新しく読む。
- `sleep.rs` がまだ無い段では、知らせがそのまま届く。2.5・2.6 のほかは全部動く。
- `on_registered(Window)` は、モニターの値を読んで控え直し、開いている**モニターの**まとまりだけを捨てる。イベントは出さない（7.2）。機器と壁紙のまとまりには触らない。

### モニター（`desktop_events/monitor.rs`）

```rust
impl MonitorWatch {
    pub(crate) fn on_rows(&mut self, rows: Option<&[MonitorRow]>) -> Option<Vec<SeatEvent>>;
}
/// 起動の知らせ（名前と Reference）。読めた分だけ返す。
pub(crate) fn boot_events(rows: Option<&[MonitorRow]>) -> Vec<(&'static str, Vec<String>)>;
pub(crate) enum TaskbarEdge { Left, Top, Right, Bottom, Unknown }
pub(crate) fn taskbar_edge(rect: ScreenRect, work: ScreenRect) -> (TaskbarEdge, i32);
```

| 読めた物 | `OnDisplayChange` | `OnDisplayChangeEx` |
|---|---|---|
| 全部の矩形 | 主の画面の幅・高さ・色深度が違えば | 画面の値の集まりが違えば。並び順だけの違いでは送らない |
| 主の画面は読め、ほかに読めない 1 台が在る | 同上 | 送らず、控えも変えない |
| 主の画面を読めない・1 台も読めない | 送らず、控えも変えない | 同左 |

- 色深度が `None` のときは「変わった」とみなさず、前の値を控えたままにする。ほかの欄が違って送るときは、その欄を空にする（`OnDisplayChange` の Reference0 も同じ）。
- 両方が起きるときは、1 つの変化に `OnDisplayChange`・`OnDisplayChangeEx` の順で入れる。席ごとの順番待ちは 1 回だけ見られ、後の台本が前の台本を置き換える。
- `taskbar_edge` は、4 辺の差のいちばん大きい辺を返す。差が無ければ `Unknown` と `0`。同じ大きさの差が 2 辺に在るときも `Unknown` と `0`。

### 機器の受け口（`system_env/device.rs`・`system_env/os/device.rs`）

```rust
pub(crate) enum DeviceSignal { Arrived(String), Removed(String), Retry, Stop }

// SlowPort に足す 3 つ。`system-device` のスレッドからだけ呼ぶ。
/// USB の機器の知らせを `out` へ流す。戻り値を落とすと取り消す。
fn watch_devices(&self, out: Sender<DeviceSignal>) -> Result<Box<dyn std::any::Any>, EnvError>;
fn device_paths(&self) -> Result<Vec<String>, EnvError>;
fn device_facts(&self, path: &str) -> Result<DeviceFacts, EnvError>;

impl DeviceDesk {
    /// 登録してから一覧を読み、控えを作り直す。知らせは出さない。
    pub(crate) fn register(&mut self);
    /// 1 つの合図を処理する。`Stop` なら偽。
    pub(crate) fn on_signal(&mut self, signal: DeviceSignal) -> bool;
}
```

- **登録と一覧の間**: 先に登録し、次に一覧を読む。間につながった機器は一覧にも合図にも出る。合図が来た機器は、控えに在っても検出として渡す（登録の後に本当につながったため）。間に外れた機器は、一覧に在れば控えの値で、無ければパスだけで取り外しを渡す。どちらも失われない。
- **検出**: `device_facts` を 1 回読み、控えてから `OsNotice::Device` を渡す。読みが失敗しても、パスだけの値で渡す。**取り外し**: 控えから値を取り出して渡す。外れた後の OS には聞かない。だから検出と同じ値になる（4.6）。
- 値を読み終えてから渡すので、届いた時刻は読みの分だけ遅れる。順は保たれる。
- **登録の失敗**: `on_registered(Device, Err)` を渡し、スレッドは残す。60 秒ごとの立て直しが `Retry` を送り、`register` をやり直す。スレッドが無ければ起こし直す。成功したら控えを一覧で作り直し、知らせは出さない（7.2）。
- **4 項目の読み**（M5）: パスから `DEVPKEY_Device_InstanceId` を引き、機器の節を開いて読む。タイプ＝`DEVPKEY_Device_Class`。名前＝`FriendlyName`、無ければ `BusReportedDeviceDesc`、無ければ `DeviceDesc`。製造者名＝`Manufacturer`。無い項目は空にする。

**呼び戻しの安全**（`os/device.rs`）

| 決まり | 中身 |
|---|---|
| 呼び戻しがすること | 種類と `EventDataSize` を確かめ、パスを `EventDataSize` の範囲で写し、`Sender` へ送って `ERROR_SUCCESS` を返すだけ。錠・読み・記録・panic しうるコードを置かない |
| 控えの寿命 | `Sender` を `Box` に入れ、そのポインターを渡す。登録の取っ手と `Box` は 1 つの見張りの型が持ち、`Drop` で取り消しが成功してから `Box` を落とす。取り消しに失敗したら `Box` を落とさず、`warn!` を残す |
| 取り消すスレッド | 見張りは `system-device` のスレッドだけが持つ。呼び戻しからは取り消さない。取り消しは走っている呼び戻しの終わりを待つが、呼び戻しは送るだけなので、すぐ戻る |
| 同時の呼び戻し | `Sender` は `Sync` なので、複数のスレッドから同時に呼ばれてもよい |

### 機器の判定（`desktop_events/device.rs`）

```rust
impl DeviceBatch {
    /// 種類が替わったら、前のまとまりを 1 つの変化にして返す。
    pub(crate) fn push(&mut self, at: TimePoint, notice: DeviceNotice) -> Option<Vec<SeatEvent>>;
    /// 開いているまとまりの中身を知らせに戻して取り出す。
    pub(crate) fn take_open(&mut self) -> Vec<DeviceNotice>;
}
/// `open`（待つ前に開いたまとまり）と `held`（待たせた知らせ）から、つながり直した機器の知らせを除いて 1 本にする。
pub(crate) fn drop_rejoined(open: Vec<DeviceNotice>, held: Vec<DeviceNotice>) -> Vec<DeviceNotice>;
pub(crate) fn device_refs(items: &[Arc<DeviceFacts>]) -> Vec<String>;
```

- 1 つのまとまりの中で同じパスが 2 回来たら、初めの 1 つだけを残す。
- `drop_rejoined` は、`open` と `held` をつないだ並びを機器ごとに見る。検出と取り外しの両方が在り、最後が検出なら、その機器の `held` の全部と、`open` の取り外しを除く。`open` が検出なら、眠りの前に本当に挿した分なので残す。最後が取り外しなら、つながっていないので全部残す。
- 除けるのは、取り外しと検出のどちらかが待ちの列に在る場合だけである。両方が復帰の知らせより先に着いた場合と、待ちが終わった後に着いた場合は、ふつうの抜き差しとして送られる。起きるかは M4 の 2 行目で測り、起きるなら作る前に報告する。要件 2.6 の「待つ間」を設計だけでは広げない。
- 機器の文字は USB の機器が自分で名乗る値なので、`device_refs` は制御文字（バイト値 1 と改行を含む）を除いてからつなぐ。バイト値 1 が残ると Reference の区切りが壊れる。改行と NUL は kanade の `clean_references` も取り除くが、そのたびに `warn!` が出るので先に除く。

### 壁紙の読み（`system_env` の壁紙の列）

```rust
pub struct WallpaperReading {
    pub position: Fit,
    pub color: (u8, u8, u8),
    pub per_monitor: Vec<WallpaperOfMonitor>,   // SPV の組（矩形・パス）に名前を足す
    pub hints: WallpaperHints,
}
pub struct WallpaperOfMonitor { pub device: String, pub rect: ScreenRect, pub path: PrivateText }
/// きっかけの手がかり。`None` は読めなかった。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallpaperHints {
    pub slideshow: Option<bool>,
    pub spotlight: Option<bool>,
    pub theme: Option<PrivateText>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageMark { pub modified: Option<SystemTime>, pub bytes: u64, pub hash: u64 }
#[derive(Clone, Debug)]
pub struct WallpaperRead {
    pub started: TimePoint,
    pub result: Result<Arc<WallpaperSeen>, EnvError>,
}
pub struct WallpaperSeen { pub reading: Arc<WallpaperReading>, pub images: HashMap<String, ImageMark> }

// SlowPort に足す 2 つ
/// 画像の印。更新時刻と大きさが `known` と同じなら、中身を読まずに `known` を返す。読めなければ `None`。
fn image_mark(&self, path: &str, known: Option<ImageMark>) -> Option<ImageMark>;
/// 壁紙に関わる鍵を見張る。戻り値を落とすと止める（待たない）。
fn watch_wallpaper_registry(&self, out: Box<dyn Fn(RegistrySignal) + Send>) -> Box<dyn std::any::Any + Send>;
```

- 列の仕事の順: ⑴ 始めた時刻を控える → ⑵ 値と手がかりを 1 回で読む → ⑶ 置き場へ書く → ⑷ 画像の印を作る → ⑸ `WallpaperRead` を渡す。大きい画像の読みは ⑶ の後なので、その回の `system.wallpaper.*` を遅らせない。
- 時刻は、`Stamped` と同じ `dola` の時計で採る。
- 前回の画像の印は列の仕事が持ち、次の `image_mark` の `known` に渡す。
- 画像が応答しないネットワークのドライブに在ると、同じ列の次の読みが待ち、SPV の決まりで 10 秒の後に `system.wallpaper.*` が値なしになる。まれなので許し、§8 に書く。
- 手がかり（M6）:

| 手がかり | 読み方 |
|---|---|
| `slideshow` | `IDesktopWallpaper::GetStatus` に `DSS_ENABLED` と `DSS_SLIDESHOW` の両方が在る |
| `spotlight` | `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers` の `BackgroundType` が 3。値が無ければ偽 |
| `theme` | `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes` の `CurrentTheme`。値が無ければ空の文字 |

### レジストリの見張り（`system_env/os/registry_watch.rs`）

```rust
pub enum RegistrySignal { Registered(Result<(), EnvError>), Changed }
```

- 見張る鍵は `HKCU\Control Panel\Desktop` の 1 つだけ。下の鍵は見ず、値の書き換えだけを見る。背景色だけの変化は、窓の `WM_SYSCOLORCHANGE` と `WM_SETTINGCHANGE` で見つける（仮・M8）。
- 1 本のスレッドが、鍵の合図と終わりの合図を `WaitForMultipleObjects` で待つ。登録はそのスレッドで行う（登録したスレッドが終わると合図が立つと文書にあるため）。
- **合図の後の順**: 先に登録し直し、次に `Changed` を渡す。壁紙の読みは必ず登録し直した後に始まるので、間の書き換えを失わない。
- `Changed` は `on_notice(Wallpaper)` へつなぐ。窓の知らせと同じ読み直しとまとまりに合流する。関わりの無い値の書き換えでも読み直すが、比べて同じなら何も送らない。
- 鍵を開けない・登録できないときは、`on_registered(WallpaperRegistry, Err)` を渡して終わり、60 秒ごとの立て直しが起こし直す。
- 終わりの合図の取っ手は `Arc` で分け合い、見張りの戻り値を落とした側が合図を立てる。スレッドの終わりは待たない。

### 壁紙の判定（`desktop_events/wallpaper.rs`）

```rust
pub(crate) enum Cause { User, Slideshow, Spotlight, Theme, Unknown }
pub(crate) fn cause(prev: &WallpaperHints, now: &WallpaperHints) -> Cause;
impl WallpaperWatch {
    pub(crate) fn on_notice(&mut self, at: TimePoint);
    pub(crate) fn on_read(&mut self, read: WallpaperRead, rows: Option<&[MonitorRow]>) -> Option<Vec<SeatEvent>>;
    /// 期限の来たまとまりを終わらせ、読みが要る状態にする。
    pub(crate) fn on_time(&mut self, now: TimePoint);
    pub(crate) fn request(&mut self, now: TimePoint) -> bool;
}
pub(crate) fn init_refs(reading: &WallpaperReading, rows: &[MonitorRow]) -> Vec<String>;
```

**比べる時点**: まとまりが終わると「読みが要る」になり、`request` が時刻を控えて「読み待ち」になる。

| 届いた読み | 読み待ちのとき | まとまりが開いているだけのとき | どちらでもないとき |
|---|---|---|---|
| 成功・控えた時刻以後に始めた | 比べて、待ちを終える | 使わない（終わりに読む） | その場で比べる |
| 成功・それより前に始めた | 使わない | 同上 | その場で比べる |
| 失敗・控えた時刻以後に始めた | 比べずに待ちを終える。控えは変えない | 使わない | 使わない |

- 待つ間に来た知らせは次のまとまりを開き、今の待ちを延ばさない。待つ間にそのまとまりが終わったら「もう 1 回要る」の印だけを立て、待ちが終わった時に読みを頼む。
- 読み待ちには期限を置かない。だから `next_due` は過ぎた時刻を返さず、tick を起こし続けない。読みが失敗しても panic しても `WallpaperRead` は届くので、待ちは終わる。
- 失敗で終わった変化は、SPV が 60 秒以内に頼み直した読みか、次の知らせの読みが、控えと比べて見つける。返らない読みは同じ列の全部を止めるので、返った時に比べる。
- モニターの並びを読めない（`rows` が `None`）ときは、比べずに待ちを終え、控えを残す。次に両方を読めた時に比べる。モニターが戻ると `WM_DISPLAYCHANGE` が壁紙の読み直しも頼む。

**比べ方**（前＝最後に比べた読み）

| 比べる物 | 変わったとみなす時 |
|---|---|
| 表示スタイル・背景色 | 値が違う |
| 前と今の両方に在るモニター（名前で突き合わせる）の画像 | パスが違う、またはパスが同じでハッシュが違う。片方でも印が無ければ、パスだけで決める |
| 片方にだけ在るモニター・主の画面の入れ替わり | 変わったとみなさない（5.13） |

- 比べた後は、送っても送らなくても、控えを今の読みに替える。ただし今の読みにモニターごとの画像が 1 つも無ければ、画像の控えは残す。
- 初めの成功した読みは、上の表によらず控えるだけにする。`on_registered(WallpaperSource)` は、控えを空にし、まとまりを捨てて読みを頼むので、その後の初めの読みも同じになる（7.2）。片方の知らせが生きている間は控えを取り直さない。
- 控えには、比べた時に作った Reference2 の文字も残し、次の Reference3 に使う。前の読みを今の並びで引き直すと、解像度が変わった後に矩形が合わず、空になるためである。

**きっかけ**（上から順に当てる）

| # | 条件 | Reference1 | 送り方 |
|---|---|---|---|
| 1 | `CurrentTheme` が前と違い、今のファイルの名前が `Custom.theme` でない | `theme` | GET |
| 2 | 前も今も `slideshow` が真 | `slideshow` | NOTIFY |
| 3 | 前も今も `spotlight` が真 | `spotlight` | NOTIFY |
| 4 | 読めない手がかりが 1 つでも在り、それで 1〜3 のどれかが決まらない | `unknown` | GET |
| 5 | ほか | `user` | GET |

- `Custom.theme` を除くのは、壁紙だけを替えたときに OS がこの名前へ書き換える疑いがあるため（知識・未確認・M6）。
- `self` に当たる値は型に持たない（5.8）。

**Reference**: 2・4・5 は、SPV の `system.wallpaper.path`・`.fit`・`.color` と同じ関数で作る。6 以降は `monitors()` の並びに番号を振り、矩形の合う画像を引く。合わないモニターは画像を空にする。読みに画像が 1 つも無ければ 6 以降を付けない。

### 起動の知らせ（`areka-kanade`・`areka-ghost`・`desktop_events/boot.rs`）

```rust
/// 起動の NOTIFY 1 つ。`msg.rs`
pub struct BootNotice { pub id: &'static str, pub references: Vec<String> }
/// 起動の知らせの列を返す関数。送る直前に 1 回呼ばれる。
pub type BootNoticesSource = Box<dyn Fn() -> Vec<BootNotice> + Send>;
// KanadeConfig と BootHooks に欄を 1 つずつ: boot_notices: Option<BootNoticesSource>（既定 None）
// Phase に 1 つ: BootNotices { rest: std::vec::IntoIter<BootNotice> }

/// `areka-session`: 起動の値の源を作る（`SystemEnv` が無ければ `None`）。
pub(crate) fn boot_notices_source(world: &mut World) -> Option<BootNoticesSource>;
```

- `boot.rs` に「次の起動の知らせを送るか、`username` を問うか」を決める関数を 1 つ置き、`BootBattery` の応答・`BootBattery` を飛ばす所・`BootNotices` の応答の 3 か所から呼ぶ。`BootBattery` がまだ無ければ、その前の相から呼ぶ。
- 組み立て・往復の失敗・`CloseRequest` の扱い・SHIORI/2.x への送りは、`BootBattery` と同じにする。
- 関数は kanade のスレッドで走り、`monitors()` の読みと置き場の読みだけをする。待たない。
- 3 つの知らせの後の変化は送り直さない（1.4）。

**壁紙の `init` の状態**（壁紙の段で足す）

```rust
/// 1 席の壁紙の `init` の送り具合。
pub(crate) enum InitState {
    /// 起動の関数がまだ呼ばれていない。系は触らない。
    NotAsked,
    /// 系が送る必要が在る。`retry_at` が在れば、その時刻までは送らない。
    Owed { retry_at: Option<TimePoint> },
    /// 送って、処理の結果を待つ。
    Awaiting(ReplyReceiver<RaiseOutcome>),
    Done,
}
/// 預かり 1 つと、席 → `Arc<Mutex<InitState>>`。World の資源。
pub(crate) struct InitFlags { /* … */ }
pub(crate) fn bind_pending(world: &mut World, seat: GhostSeatId);
/// 起動に失敗した実行系の預かりを捨てる。
pub(crate) fn discard_pending(world: &mut World);
/// `Owed` で、実行系の在る席（起きた順）。
pub(crate) fn owed(world: &World) -> Vec<GhostSeatId>;
/// `Done` でない席（`update` を送らない）。
pub(crate) fn unfinished(world: &World) -> Vec<GhostSeatId>;
```

```mermaid
stateDiagram-v2
    [*] --> NotAsked
    NotAsked --> Done: boot function added init
    NotAsked --> Owed: wallpaper not readable at boot
    Owed --> Awaiting: driver sent with receipt
    Awaiting --> Owed: NotSteady
    Awaiting --> Done: any other outcome
```

- `boot_notices_source` は状態を 1 つ作り、関数と `InitFlags` の預かりが分け合う。席を据える所が `bind_pending` で席へ結ぶ。読み直しと切り替えでも新しい `NotAsked` に替わる。起動に失敗したら、`gate::discard_pending` と同じ所と、倒れ先の起動の `Err` で `discard_pending` を呼ぶ。
- 起動の関数は、置き場から壁紙を読めたら 3 つ目の知らせを列に足して `Done` にし、読めなければ `Owed` にする。系は `NotAsked` に触らないので、2 つが取り合わない。
- 系は 1 回ごとに、変化を配った後で次をする。どれも待たない。
  1. `Awaiting` の席を `try_recv` で見る。`NotSteady` なら 1 秒後を `retry_at` にして `Owed` へ戻す。ほかの結果は `Done` にする。返信端が落ちたときは実行系が止まっているので、これも `Done` にする。
  2. `owed` のうち、`retry_at` を過ぎ、送れる席（`unreceptive_reason`・`is_booting`・`withholds_events` のどれにも当たらない）へ、置き場の値で `init` を `send_to_seat` で送る。受け取りは OSE の `receipts` で受け、`Awaiting` にする。送れなければ 1 秒後を `retry_at` にする。壁紙を読めない間は送らない。
  3. `Awaiting` か `retry_at` の在る席が残っていれば、1 秒後か `retry_at` の早い方を `wake_at` へ預ける。残っている間だけの見直しで、変化を調べるものではない（7.5）。
- `OnDesktopWallpaperChange` の `update` は、`broadcast_except` で `unfinished` の席を除いて送る。`init` は送る時点の値を運ぶので、`Owed` の間の変化は失われない。
- 起動や順番待ちの終わりが、そのまま tick を起こすとは限らない。そのときは次の tick で送る。6.4 に期限は無い。

### 配りの口に足す物（`seat_broadcast.rs`）

```rust
/// 1 席へ 1 つの変化を送る（送ってよいかを見て、記録する）。`broadcast` の中身を取り出した物。
/// 真は受信箱へ入ったことだけを表す。処理の結果は `receipts` の受け取りで見る。
pub(crate) fn send_to_seat(world: &World, seat: GhostSeatId, change: &[SeatEvent], receipts: Option<&mut Vec<SeatReceipt>>) -> bool;
/// `except` の席を除いて配る。`broadcast` は空の列でこれを呼ぶ。
pub(crate) fn broadcast_except(world: &World, change: &[SeatEvent], except: &[GhostSeatId], receipts: Option<&mut Vec<SeatReceipt>>) -> usize;
```

### 終わり方

- OSE の系が、終わりが決まっていれば列・待たせた知らせ・まとまりを捨て、以後は送らない。同じ所で `ended` の印を立て、起動の関数はそれが立っていれば空の列を返す（7.9）。
- `system_env::stop` は、機器のスレッドへ `Stop` を送り、レジストリの見張りの戻り値を落とす。どちらも待たない。機器の読みが返らなくても、控えの `Box` は落ちないので、呼び戻しは安全なままプロセスが終わる。

## Error Handling

- **受けられない**: `on_registered` の失敗は、OSE の決まり（種類ごとに初めの 1 回だけ `warn!(os_notice_register_failed, what, api, code)`）に従う。残りの種類は続く。
- **読めない**: モニターと壁紙は `DesktopWatch` を持つ系が、機器は `DeviceDesk` が、種類ごとに初めの 1 回だけ `warn!` を残し、次からは `debug!` にする。SPV の「項目ごとの警告」は、プロパティを読んだ時だけ出る別の記録で、変えない。機器の項目が「無い」のは失敗に数えない。
- **権利に関わる文字**: パス・機器の名前・テーマのパスは `PrivateText` で運ぶ。`DeviceNotice` と `WallpaperRead` を `Debug` で書いても中身は出ない。`WallpaperSeen` の `Debug` は、鍵のパスを出さない形で手で書く。
- **列の仕事の panic**: SPV の決まりで失敗の読みになる。`WallpaperRead` も失敗で渡す。
- 本番のコードで `unwrap` は使わない。

## Testing Strategy

本物のモニター・機器・壁紙・時計に頼らない。純粋な物には時刻と値を直に渡し、通しは `TalkClock` の偽の時計・`FakeOs`・OSE の 2 席の支えで行う。組み立てと実行には Windows が要る。

### Unit Tests

| 対象 | 確かめること | 要件 |
|---|---|---|
| `batch_tests` | 1 秒ちょうどで分かれる・続く知らせを 3 秒で区切る・汲むのが 5 秒遅れても答えが同じ | 2.1 |
| `monitor_tests` | 主だけ・ほかだけ・数の増減・主の入れ替え・タスクバーだけ・拡大率だけ・並び順だけ・1 台も読めない間・1 台だけ読めない間・色深度だけ読めない・上下左右と隠すときの辺・負の座標・Reference の文字 | 3.1〜3.11, 6.2, 6.5, 9.2 |
| `desktop_events/device_tests` | 1 台の重なり・2 台の同時・検出→取り外しと逆・取れない項目で区切りの数が同じ・制御文字を除く・`drop_rejoined` の並び（外れて戻る・挿して抜く・片方だけ・別の機器・取り外しだけが `open` に在る・`open` の検出が残る） | 2.3, 2.6, 4.3〜4.5, 9.3 |
| `system_env/device_tests` | 起動の前からの機器の取り外しに同じ値が入る・一覧の機器で知らせが出ない・登録と一覧の間の検出と取り外し・登録の失敗から戻る・記録に名前とパスが出ない | 4.1, 4.2, 4.6, 4.8, 7.1, 7.2, 7.6, 9.3 |
| `wallpaper_tests` | きっかけの表の全部の行と GET・NOTIFY・パスが同じで中身が違う／同じ・スタイルだけ・色だけ・単色・モニターごとに違う画像・画像なし・モニターの増減と主の入れ替え・まとまりの終わりより前に始めた読みで比べない・待つ間の知らせが今の待ちを延ばさず、もう 1 回頼む・失敗で待ちが終わり次の成功で見つかる・モニターを読めない間・解像度が変わった後の Reference3・片方の知らせだけが戻っても控えを取り直さない・Reference の文字 | 2.2, 2.4, 5.1〜5.14, 6.3, 7.2, 9.4 |
| `desktop_events_tests` | 3 種の期限の順・`next_due`・`on_registered(Window)`・機器と壁紙のまとまりは残る・読みを待つ間の `next_due` は `None`・`on_resumed` で開いていた取り外しと待たせた検出が消える・待ち始める前に期限の来たまとまりは先に出る・待つ間の壁紙の読みを使わず頼み直す | 1.1, 2.1, 2.4〜2.6, 7.2 |
| `boot_notices_tests`（kanade） | 列の順に 1 回ずつ、`OnBatteryNotify` の後・`username` の前・空なら相を飛ばす・往復の失敗と期限切れ・関数の有無でほかの起動のイベントの並びと中身が同じ | 6.1, 6.5, 6.6, 9.5 |
| `boot_tests` | 4 つの状態の移り方の全部・`NotSteady` の後は 1 秒おきに送り直す・`Done` まで `update` を送らない・`NotAsked` の席と実行系の無い席に送らない・起動の失敗で預かりが落ちる・読み直しで新しい状態になる・読めない間は送らない・順番待ちと起動の途中の席は終わってから・終わりの後は空の列 | 6.4, 7.9, 9.4 |

### Integration Tests

| テスト | 確かめること | 要件 |
|---|---|---|
| `desktop_events_flow_tests` | 偽の知らせから 2 席の受信箱までの順。`OnDisplayChange` → `OnDisplayChangeEx`。返った台本の置き換え。順番待ち・起動の途中・1 席の失敗。復帰を待つ間のモニターと機器（取り外しが復帰の知らせより先に着く並びを含む）。終わりの最中に送らない。モニターを読めなくても機器が届く | 1.1〜1.5, 2.5, 2.6, 3.3, 7.1, 7.3, 7.4, 7.8, 7.9, 9.1 |
| `desktop_events_wallpaper_flow_tests` | `Wallpaper` → まとまりの終わり → 頼んだ読み → イベントの順。列が走っている間に頼んでも、後に始まる読みで決まる。切り替えの保留中に捨てられた `init` が、取りやめの後に届く。イベントの時点で `system.wallpaper.path` が新しい値。6 以降の番号と `OnDisplayChangeEx` と `system.monitor.index(ID)` の並びが同じ。`init` → `update` の順。NOTIFY の台本を再生しない | 1.3, 1.6, 1.7, 2.1, 5.9, 5.10, 6.4, 9.1 |
| `runtime_gate_tests`（areka-ghost）・`runtime_boot_tests` | 通常・簡易・切り替え・読み直し・2 体目で関数が kanade へ届く | 6.1 |
| `os_tests`（`#[ignore]`・Windows） | 機器の登録と取り消しが成功し、始めてすぐ止めても残らない。一覧と 4 項目が読める。レジストリの見張りが、自分で作った試しの鍵の書き換えを知らせる | 4.1, 7.5, 7.8 |

### 実機（開発者の手が要る・9.6）

`log` を debug にして 2 体を起こし、要件 9.6 の操作を 1 つずつ行って、`seat_event_sent` の並びと検体の台詞を見る。続けて、終わるのが遅れないこと・待機の CPU が変わらないこと・起動の時間が目立って延びないことを見る。

## Windows と SSP で測ること

最初のタスクで先進坑 `pilot-desktop-events-probe` を書き、窓の知らせ・CM の呼び戻し・レジストリの合図・壁紙の読みと手がかりを、時刻つきで残す。SSP の側は `ssp_shiori_log.txt` で見る。結果は、版・機器の種類・手順と共に `research.md` に書く。**今はどれも未確認**。

「止めて報告」の「はい」は、仮の答えと違ったら、その部分を作る前に開発者へ報告して決めを待つことを表す。「いいえ」の項目も、測った値が正典の記述と違えば、値を決める前に報告する。

| # | 測ること | 仮の答え | 外れたら直す所（ファイル／関数） | 止めて報告 |
|---|---|---|---|---|
| M1 | SSP の起動の 3 つの知らせの順と、`OnBatteryNotify`・起動の台詞との前後。areka で往復が 3 回増えたときの起動の時間 | `OnBatteryNotify` の後、起動の台詞の前に、`OnDisplayChange`・`OnDisplayChangeEx`・`OnDesktopWallpaperChange` | 3 つの順は `desktop_events/boot.rs`／`boot_notices_source`。前後は `schedule/boot.rs` の呼ぶ場所 | いいえ |
| M2 | SSP が起動の後に 2 つを送るきっかけ（主でない画面だけ・タスクバーだけ・拡大率だけ）と順。配置と主の画面だけを替えたときに `WM_DISPLAYCHANGE` が届くか | 主の画面の変化で `OnDisplayChange`、画面の値の変化で `OnDisplayChangeEx`。タスクバーと拡大率だけでは送らない。`OnDisplayChange` が先。届く | 条件と順は `desktop_events/monitor.rs`／`on_rows`。届かなければ `system_env/os/notify.rs` で、`WM_SETTINGCHANGE` の `SPI_SETWORKAREA` も `Display` に写す（同じ値なら送らないので害は無い） | いいえ |
| M3 | タスクバーが上・下・左・右に在るときの区切りの座標。隠すとき・無いモニターの位置と座標。正典の例の 1560 の意味 | 作業領域の端の座標。隠すときと無いときは `unknown`・`0` | `desktop_events/monitor.rs`／`taskbar_edge` | はい（`OnDisplayChangeEx` だけ） |
| M4 | SSP が知らせる機器の種類。USB メモリ・キーボード・複数の機能を持つ機器・ハブを 1 回挿したときのイベントと Reference の数。同じ操作で `GUID_DEVINTERFACE_USB_DEVICE` の知らせが来る数 | USB の機器だけ・1 台に 1 つ・ハブは来ない | 範囲は `system_env/os/device.rs`／`watch_devices` と `device_paths` の GUID。数は `desktop_events/device.rs`／`DeviceBatch::push` | はい（機器だけ） |
| M4（復帰） | USB の機器を挿したまま眠らせて起こしたときの、取り外しと検出の知らせの、`PBT_APMRESUMEAUTOMATIC`・`PBT_APMRESUMESUSPEND` に対する順と間隔。利用者の操作と自動の復帰の両方で測る | つながり直しは、OSE が復帰の種類を待つ間に終わる | つながり直しを差し引く範囲（復帰の後に機器の知らせを待つ長さ）。`desktop_events.rs`／`on_resumed` と `desktop_events/device.rs`／`drop_rejoined`。広げるなら要件 2.6 も直す | はい（機器だけ） |
| M5 | SSP の 4 項目の文字。areka の側で、検出の知らせの直後に 4 項目が読めるか（初めて挿す機器を含む） | クラスの名前・表示用の名前・製造者の名前・開くときのパス。直後に読める | 文字は `system_env/os/device.rs`／`device_facts`。直後に読めなければ `system_env/device.rs`／`DeviceDesk::on_signal` で、検出の読みを 0.5 秒遅らせてから渡す | はい（機器だけ）。遅らせるだけなら、いいえ |
| M6 | SSP のきっかけ（設定の画面・テーマ・スライドショーの自動送りと「次の背景」・スポットライト・ほかのアプリ）。そのときの 3 つの手がかりの前と後の値。壁紙だけを替えたときの `CurrentTheme` | 「きっかけ」の表のとおり。スポットライトの `BackgroundType` は 3。壁紙だけなら `Custom.theme` | 決まりは `desktop_events/wallpaper.rs`／`cause`。値の意味は `system_env/os/shell.rs` の手がかりの読み | はい（壁紙だけ） |
| M7 | 表示スタイルだけ・背景色だけを変えたときに SSP が送るか | 送る | `desktop_events/wallpaper.rs` の比べる欄。要件 5.1 | いいえ |
| M8 | Windows 11 の設定の画面・「背景に設定」・テーマ・スライドショー・スポットライト・ほかのアプリのそれぞれと、表示スタイルだけ・背景色だけの変更で、窓の知らせと `Control Panel\Desktop` の合図のどちらが来るか。先進坑では `Control Panel\Colors`・`Explorer\Wallpapers`・`Themes` の合図も残す。画像が替わってもパスが同じことがあるか | 操作ごとに、少なくとも片方は来る。背景色だけの変更は `WM_SYSCOLORCHANGE` か `WM_SETTINGCHANGE` が来る。パスが同じことがある | どちらも来ない操作が在り、ほかの鍵の合図なら来るときは、`system_env/os/registry_watch.rs` の見張る鍵にそれだけを足す。SPV が捨てる `WM_SETTINGCHANGE` が要るなら `system_env/os/notify.rs` の条件 | はい（鍵を足しても何も来ない操作が在るとき。`OnDesktopWallpaperChange` だけを止め、4 つのイベントは進める） |
| M9 | 1 回の操作（解像度・抜き差し・テーマの切り替え）で来る知らせの数と間隔。テーマの切り替えで、テーマの値と壁紙が替わる間の時間 | 1 秒の間隔と 3 秒の上限で 1 つにまとまる | `desktop_events/batch.rs` の 2 つの定数。要件の「まとまり」 | いいえ |

機材が無くて測れない項目は「未確認」と書いて進める（8.4）。SSP を測れなければ、M3〜M6 は「違う」と分かったことにはならないので、仮の答えのまま作り、§8 にも未確認と書く。M8 は Windows 11 の 1 台で測れるので、壁紙の段を始める前に必ず測る。

## 文書

- **始めるとき**: `origin/main` で OSE・SPV・`shiori-capability-notify`・同じ表を触る spec の着地を見て、名前と置き場を合わせる。網羅台帳に在る本書のイベントの行（今は 4 行）の `owner` を本 spec にし、`roadmap-draft.md` の件数を合わせる。
- **終わるとき**:
  - 台帳の行に状態と根拠を書き、OSE の「文書」の節と同じ順で台帳の道具を走らせる。`OnDesktopWallpaperChange` の行が無ければ `ukadoc-catalog-refresh` へ申し送る。
  - `doc/shiori/fragments/events/27.os_state.toml`: `OnDisplayChangeEx` に Reference1 以降の可変長の欄、`OnDeviceArrival`・`OnDeviceRemove` に可変長の欄を足し、`OnDesktopWallpaperChange` の項目を足す。書き方は `04.network_update.toml` の `reference_variadic` に倣う。
  - 数を書いた所（`doc/shiori/README.md`・`fragments/_shared.toml` の説明と家族の裁定 `sr_dispatch_os_startup_notify_other_get` の対象・`equivalence-evidence.toml`）を検索し、項目と欄の数を数え直す。
  - `OnDesktopWallpaperChange` を止めたまま終えるときも、契約の一覧は正典どおりに書き、台帳には止めた理由を書く。
- **§8 に書くこと**: 1 秒と 3 秒のまとめ・寸法は実際の画素・タスクバーの辺の決め方と、ほかのアプリの帯もそう見えること・読めないモニターの扱い・USB だけを知らせ内蔵を区別しないこと・4 項目の中身と制御文字を除くこと・復帰のつながり直し・きっかけの表と `self` を使わないこと・画像の同じさは中身で決めること・`init` が後から届きうること・壁紙の画像が応答しないドライブに在ると `system.wallpaper.*` が 10 秒の後に値なしになること。測った値か未確認かを添え、SSP との違いも書く。

## 作る順とタスクの見込み

壁紙を最後に置く。A〜C は `wallpaper.rs`・`registry_watch.rs`・`InitFlags`・`WallpaperRead` を引かず、D を作らなくても 4 つのイベントと起動の 2 つの知らせが完成する。

| 段 | タスク | 数 |
|---|---|---|
| A 着手と土台 | 始める手順と先進坑・M1〜M9 を測って直す・許す名前 4 語・`Batch` と `Display`／`Window` の知らせ | 4 |
| B モニターと起動 | `MonitorWatch`・`DesktopWatch` を `OsTracker` と系へつなぐ・kanade の `BootNotices`・起動の 2 つの道（モニターの 2 つだけの列） | 4 |
| C 機器 | CM の登録と束縛・一覧と 4 項目の読み・`DeviceDesk` と立て直し・`DeviceBatch` とつなぎ・復帰を待つ間の扱い・モニターと機器の通し | 6 |
| D 壁紙 | **始める前に M6・M8 の結果を見る**。読みの手がかりとモニターの名前・画像の印と `WallpaperRead`・レジストリの見張り・比べ方ときっかけと Reference・どの読みで比べるか・つなぎと許す名前 1 語・起動の 3 つ目と `InitState`・後からの `init` の送りと送り直し・壁紙の通し | 9 |
| E 終わり | 実機の確かめ・台帳と §8・契約の一覧 | 3 |
| **合計** | | **26** |

- B の `MonitorWatch` と kanade の相、C の登録の側と `DeviceBatch` は並べて進められる。
- M3 で止まる間は `OnDisplayChangeEx` を除いて、M4（復帰の行を含む）・M5 で止まる間は C を飛ばして、先へ進める。M6・M8 で止まるのは D だけ。
- 復帰を待つ間の扱い（2.5・2.6）は、OSE の `SleepGate` が無ければ始められない。OSE がそこで止まっているときは、このタスクだけを残して進める。
- E は、D が止まっていれば 4 つのイベントの分だけ先に行う。

## 設計で決めたこと

要件と `research.md` に答えが無く、設計で置いた決めである。設計の話し合い（2026-12-30）で、全部をこのとおりに決めた。

1. **テーマの見分け**: `CurrentTheme` が変わり、今の名前が `Custom.theme` でなければ `theme`。`WM_THEMECHANGED` は使わない（M6）。
2. **手がかりの一部だけ読めないとき**: 読めた手がかりがスライドショーかスポットライトに当たれば、それを使う。テーマの手がかりが読めないことを理由に `unknown`（GET）にすると、スライドショーのたびに話しかけるため。
3. **機器の「名前」の順**: `FriendlyName` → `BusReportedDeviceDesc` → `DeviceDesc`（M5）。
4. **タスクバーの帯が 2 辺に見えるとき**: 差の大きい辺。同じなら `unknown`・`0`（M3）。
5. **主の画面の色深度だけを読めないとき**: `OnDisplayChange` の Reference0 も空にする。3.11 は `OnDisplayChangeEx` だけを書いている。
6. **復帰を待つ間に「挿す → 抜く → 挿す」となった機器**: 2.6 の文のとおり、何も送らない。眠る直前に挿してまとまりが開いたままだった機器は、検出を 1 回送る。
7. **復帰でのつながり直し**: 復帰の種類を待つ間に終わるとみなす（M4 の復帰の行）。違えば、2.6 の範囲を広げるかを開発者が決める。
8. **`init` の結果を待つ間の壁紙の変化**: その席へ `update` を送らず、送り直さない。間は往復 1 回分と短く、1.4 の起動の途中の変化と同じ扱いにする。
