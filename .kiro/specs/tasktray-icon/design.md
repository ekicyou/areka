# Design Document: tasktray-icon

## Overview

**Purpose**: 起きているゴースト 1 体につき通知領域のアイコンを 1 つ出し、キャラクターが見えないときにも、どのゴーストが動いているかが分かり、そのゴーストのメニューと窓へ届く入口を残す。

**Users**: キャラクターを見失った利用者、2 体以上を並べている利用者、descript の `icon` で自分の絵を用意したゴースト作者。

**Impact**: 今は「文言も絵も固定の、押しても何も起きないアイコン 1 つ」を外部クレート `windows-reactor`（以下「上流」）が出している。この設計は、上流のアイコンを reactor のスレッドを生かすためだけに残して隠し、areka が自分でゴーストごとのアイコンを登録する。あわせて、見えない 2 つの窓に届いた閉鎖要求の行き先を「一番上に見えている窓」から「タスクバーのボタンの『ウィンドウを閉じる』と同じ関数」へ替える。

### Goals
- 席（ゴースト 1 体ごとの識別子）の増減・名前と絵の変化を、起きた時点でアイコンへ写す（毎フレームの照合をしない）。
- 右クリックのメニューは今のメニューの道をそのまま通す。差は「開き元が窓かアイコンか」の 1 点だけにする。
- エクスプローラーの立ち上げ直し・登録の拒み・終了のどれでも、areka を落とさず、アイコンを残さない。

### Non-Goals
- 絵を動かすこと、台本からの差し替え、通知、アイコン化、アイコンを出さない設定（Out of Boundary を見る）。
- メニューの項目・並び・働きを変えること。
- 後の spec のための使わない腕や欄を先に作ること。

## Boundary Commitments

### This Spec Owns
- ゴーストごとのアイコンの一生（登録・書き直し・出し直し・試し直し・消すこと）と、上流のアイコンを隠すこと。
- 上流の受ける窓（題名 `windows-notifyicon`）の窓の処理の差し替え。通知領域の知らせ・`TaskbarCreated`・`WM_CLOSE` をここで受ける。
- アイコンの知らせの読み取りと、右クリック＝メニュー・左クリック＝手前へ出す、の結線。
- `MenuRequest` の開き元（窓かアイコンか）と、アイコンから開いたメニューの生きている条件。
- 見えない窓 2 種（土台の窓・受ける窓）への閉鎖要求の行き先。
- descript の `icon` を読み、ゴーストのフォルダの中のファイルに解き、動かさない絵として出すこと。

### Out of Boundary
- 絵のコマ送りと `icon.interval`（`tasktray-icon-animation`）・`\![set,tasktrayicon]`（`tasktray-ghost-icon`）・`\![set,trayballoon]`（`tasktray-balloon`）・アイコン化とダブルクリックの働き（`tasktray-minimize`）。
- 交代モードの表示の切り替えと、その間のメニューの項目の働き（`resident-ghost-rotation`）。
- キャラクター・バルーン・タスクバーのボタンの窓へ直接届いた閉鎖要求。
- 終了の判定そのもの（`areka-session` の `seat_closing`・`app_exit`）。呼ぶだけで変えない。
- 上流クレートの改造、依存クレートの追加、`Cargo.toml`・`Cargo.lock`、`crates/areka/src/{main.rs,taskbar_button.rs,mcp/resolve.rs}`。

### Allowed Dependencies
- `areka-reactor` → 上流 `windows-reactor` 0.101.0・`windows-core`・`areka-actor`（今と同じ）。**`areka-reactor` はゴースト・席・descript・WIC を知らない**。席は番号と名前の文字列で、絵はファイルの場所と読み手の関数で受け取る。
- `areka` → `areka-reactor`・`areka-placement`（席・窓の表）・`areka-session`（`seat_current`・`GhostSeats`・`app_exit`）・`areka-ghost`（descript の読み）・`areka-sakura`（相対パスの解き方）・`areka-emo-atlas`（PNG などの読み）・`wintf`（`WindowBandQueue`）。どれも今の依存に在る。
- 依存の向きは `areka-reactor` ← `areka`。逆向きは知らせ（`Event`）だけ。
- Win32 の関数は `tool-bindings` が作る関数の表を通す。

### Revalidation Triggers
- 上流か `windows-window` の版を上げる（受ける窓の題名・アイコンの番号 1・窓の処理の作りに頼っている）。
- `TrayIcon`・`Notice`・`Foundation::set_icon` の形が変わる → 後の `tasktray-*` の spec と `tasktray-icon-animation`。
- `MenuRequest`・`MenuOrigin` の形が変わる → `resident-ghost-rotation`・`reactor-popup-menu-followup`。
- `GhostSeatNames`・`GhostSeatCurrent` を入れ直さずに書き換える所が増える、席の entity を壊さずに席を終わらせる道が増える、`FirstExit` を挿す時点が変わる → アイコンの同期が漏れる。
- `seat_windows_epoch` の進む時点が変わる → 3.10 の判定。

## Architecture

### Existing Architecture Analysis

- reactor のスレッドへは仕事（`Job`）、主スレッドへは知らせ（`Event`）の 2 本の線が在り、知らせは送るたびに主スレッドの刻みを起こす（`bridge.rs`・`foundation.rs`）。この橋をそのまま使う。
- 上流が reactor のスレッドを生かす条件は、メモリの中のアイコンの一覧が空でないこと。通知領域に実際に出ているかは見ない。だから隠してもスレッドは生きたままになる（実測済み）。
- 席は `GhostSeatId`（使い回さない番号）で、名前 `GhostSeatNames` と今のゴースト `GhostSeatCurrent` は、起動・切り替え・代わりの起動・読み直しのどれでも**部品の入れ直し**で書かれる。
- メニューの道は `handle_release` → `poll_once` → `reactor_show::begin` の 1 本で、要求 `MenuRequest` を作るのは 1 か所だけ。

**上流の窓の処理を差し替えても正しく止まることの実測**（詳しくは `research.md` 11 章）: 同じスレッドから窓を見つけて処理を差し替え、上流のアイコンを隠し、同じ窓に areka のアイコン 2 つを登録できた。`WM_CLOSE` と `TaskbarCreated` を呑み込んだ後も窓は生きていて、差し替えを戻さずに止めて 45〜60 ミリ秒・終了コード 0・アイコンの残り 0 だった。上流のアイコンが見えていた長さは 0.8〜1.9 ミリ秒（6 回の走り）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Main[主スレッド areka]
        Seats[席の部品]
        Sync[seat_icons 同期]
        Desk[ReactorDesk pump]
        Actions[icon_actions 振り分け]
        Menu[menu tray_open]
        Band[WindowBandQueue]
        Exit[on_taskbar_close]
    end
    subgraph Bridge[橋]
        Jobs[Job SetIcon RemoveIcon ClearIcons ReleaseForeground]
        Events[Event Notice]
    end
    subgraph Reactor[reactor のスレッド areka-reactor]
        Table[tray アイコンの表]
        Picture[tray_picture 絵]
        Receiver[receiver 受ける窓]
        Host[host 土台の窓]
        MenuPart[menu 部品]
    end
    Shell[通知領域]
    Seats --> Sync --> Jobs --> Table
    Table --> Picture
    Table --> Shell
    Shell --> Receiver --> Table
    Table --> Events
    Host --> Events
    Receiver --> Events
    Events --> Desk
    Desk -->|メニューの結果を読んだ後| Actions
    Actions --> Menu --> MenuPart
    Actions --> Band
    Actions --> Exit
```

- **形**: 今の「仕事と知らせ」の橋に、仕事 4 種と知らせ 3 種を足す。新しいスレッドも新しい窓も作らない。
- **境目**: 通知領域に areka のアイコンを出し入れするのは `reactor_thread/tray.rs` だけ（起動の確かめ `notify_icon.rs` は今のまま）。席とゴーストを知るのは `areka` の側だけ。
- **守る決まり**: ログの無い失敗の道を作らない・メッセージボックスを出さない・時間やフレーム数を待つ形にしない（登録の試し直しの間だけが例外）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 通知領域 | `Shell_NotifyIconW`（版 4） | 登録・書き直し・消す | `NIF_SHOWTIP` で標準の文言を出す |
| reactor | `windows-reactor` =0.101.0 | スレッドを生かす・受ける窓を持つ | 改造しない。公開の型の外への頼りは Revalidation Triggers の 1 行目 |
| ECS | `bevy_ecs` 0.20.1 の observer | 席の変化と終了の決まりを、起きた時点で拾う | リソースの挿入でも動く（実測済み） |
| 絵 | `LoadImageW`・`CreateIconFromResourceEx`・`areka-emo-atlas` の `WicDecoderArm` | `.ico`・ANI／そのほか | 依存の追加なし |
| 関数の表 | `crates/tool-bindings` | 足りない Win32 を足して作り直す | `src/areka-reactor.txt`・`src/areka.txt` |

## 設計の決め

`research.md` の 5 章（1〜15）と 7.1 節（16〜18）の項の答え。

| 項 | 決め | 理由 |
|---|---|---|
| 1 出し方・2 上流のアイコン | 上流のアイコン（番号 1）は、土台の窓を作る直前に `NIS_HIDDEN` で隠す。上流の受ける窓の処理を差し替え、**その窓を areka のアイコンの受ける窓としても使う** | 上流の立ち上げ直しの処理は失敗で落ちるので、どのみち窓の知らせを先取りする必要が在る。窓が 1 つなら、知らせ・`TaskbarCreated`・`WM_CLOSE`・試し直しの時計を受ける所も 1 つで済む |
| 3 絵の元と寸法 | 標準のアイコンは exe のリソースの組 2 番。寸法はタスクバー（`Shell_TrayWnd`）の在るモニターの DPI の `SM_CXSMICON` | 通知領域は主モニターのタスクバーに在る。組 2 番は通知領域用に埋めてある |
| 4 番号 | 2 から始まる、空いている一番小さい番号。**知らせの番号（`uCallbackMessage`）は登録ごとに別にする** | 小さい番号を使い回すと、利用者が Windows で選んだ「常に出す」が次の起動でも同じ番号に当たる見込み。知らせの番号が別なので、終わったゴーストのアイコンの遅れた知らせが、番号を継いだ別のゴーストに化けない（4.5） |
| 5 席の変化 | `GhostSeatNames`・`GhostSeatCurrent` の挿入、`GhostSeat` の除去、`FirstExit` の挿入の observer。土台を起こした直後に、在る席を 1 度だけ全部写す | 起動の席は土台より先に据わる（`main.rs:251`・`:264`）。observer なら触っていない間の仕事が 0 になる |
| 6 閉鎖要求 | 知らせ `CloseRequested` → `areka_session::app_exit::on_taskbar_close`。記録は `reactor_close_requested`。今の「見えている窓へ回す」処理は消す | 窓の並びを読まないので、7.2 が作りから成り立つ |
| 7 開き元 | `MenuOrigin::{Window, TrayIcon}`。アイコンの生きている条件は「席が在り、`seat_windows_epoch` が開いた時のまま」 | 世代はゴーストの終わり・切り替え・終了で進み、窓の見え方では進まない |
| 8 標準のメニューの持ち主 | アイコンから開くときはタスクバーのボタンの窓 | ゴーストの窓が隠れていても在り、前面にしてもゴーストの並びを変えない |
| 9 前面を取る時点と戻し | アイコンの右クリックを受けたその場で、今の前面の窓を控えてから土台の窓を前面にする。閉じたとき・開かずに終わったときは、今の「開く前の前面の窓へ戻す」決まりで控えた窓へ戻す。`NIM_SETFOCUS` は使わない | 「前面へ出てよい」権利が在るのは受けた時点。項目名の返事を待つ間（上限 1 秒）に利用者が別の所を触ると無くなりうる |
| 10 最後の 1 体 | `quit_app` は窓を消した直後に `FirstExit` を挿す。その挿入でアイコンを全部消し、後の同期を止める | SHIORI の終了を待つより前に消える（1.4） |
| 11 左クリックの 2 回 | どちらも受ける。手前へ出す働きは繰り返しても結果が同じ | 見分けるために待たない（8.5） |
| 12 試し直し | 断られたアイコンが在る間だけ、2 秒の時計 1 本で全部を試す。`TaskbarCreated` ではその場で全部を当て直す | 時計は 1 本なので重ならない |
| 13 知らせの型 | `Notice` に今使う 3 腕だけを置く。後の spec は腕を足す | 型を作り直さずに足せる |
| 14 テストの差し替え | reactor の側は `IconShell`（シェルの呼び出し・絵の読み・時計）。主スレッドの側は今のメニューの `FakeFoundation` と同じ形の代役 | 先例が在る |
| 15 交代モード | 開いている間に表示が切り替わっても閉じない（項 7 の条件から出る） | 特別な扱いを書かない |
| 16 `.ico`・ANI | どのファイルも先に `LoadImageW`（アイコン・寸法つき）に渡し、読めなければ areka の絵の読み手へ渡す。小さい `.ico` しか無いときの引き伸ばしは Windows に任せる | 拡張子でなく中身で分かれる。ANI は読め、PNG・GIF・WebP は断られることを測った |
| 17 読むスレッド | reactor のスレッド。読み終えてから登録・書き直しをする（仮の絵を出さない） | UI スレッドを止めない。切り替えの間は前の絵が残る（11.10） |
| 18 渡す型 | `TrayIcon.image: Option<PathBuf>` と読み手の関数 | 台本からの差し替えは場所を替えて同じ口を呼べる。コマ送りは reactor の側に閉じて足せる |

## File Structure Plan

### Directory Structure

```
crates/areka-reactor/src/reactor_thread/
├── receiver.rs            # 新: 上流の受ける窓を見つけて処理を差し替える・知らせを仕分けて列へ積む・閉鎖要求
├── receiver_tests.rs      # 新
├── tray.rs                # 新: アイコンの表（番号・登録・書き直し・出し直し・試し直し・消す）と文言の形
├── tray_tests.rs          # 新
├── tray_shell_tests.rs    # 新: 本物のシェルの呼び出しの組み立て
├── tray_picture.rs        # 新: 絵の読み・寸法合わせ・アイコンの取っ手
└── tray_picture_tests.rs  # 新

crates/areka/src/reactor/
├── seat_icons.rs          # 新: 席の変化を拾い、席 1 つ分のアイコンを組んで送る
├── seat_icons_tests.rs    # 新
├── icon_image.rs          # 新: descript の icon をファイルに解く・PNG などの読み手
├── icon_image_tests.rs    # 新
├── icon_actions.rs        # 新: 届いた知らせの振り分け・左クリック・閉鎖要求・土台が終わった記録
└── icon_actions_tests.rs  # 新

crates/areka/src/menu/
├── tray_open.rs           # 新: アイコンの右クリックからメニューの要求を作る・断る判定
├── tray_open_tests.rs     # 新
└── trigger_origin_tests.rs # 新: 開き元ごとの生き死に

crates/areka/tests/reactor_real_run/
├── tray.rs                # 新: アイコンの実機の走り
├── tray_tests.rs          # 新
├── tray_actions.rs        # 新: 操作と閉鎖要求の走り
├── tray_actions_tests.rs  # 新
├── tray_restart.rs        # 新: エクスプローラーの立ち上げ直しと拡大率の走り
└── tray_restart_tests.rs  # 新
```

### Modified Files

- `crates/tool-bindings/src/areka-reactor.txt` → `crates/areka-reactor/src/bindings.rs`（作り直し） — 足す: `SetWindowLongPtrW`・`CallWindowProcW`・`GWLP_WNDPROC`・`GetWindowTextW`・`RegisterWindowMessageW`・`ChangeWindowMessageFilterEx`・`SetTimer`・`KillTimer`・`GetSystemMetricsForDpi`・`CreateIconFromResourceEx`・`NIM_MODIFY`・`NIM_SETVERSION`・`NIF_MESSAGE`・`NIF_ICON`・`NIF_TIP`・`NIF_SHOWTIP`・`NIN_SELECT`・`NIN_KEYSELECT`・`WM_CONTEXTMENU`・`WM_MOUSEMOVE`・`WM_TIMER`・`WM_APP`・`WM_DESTROY`・`WM_DISPLAYCHANGE`・`WM_DPICHANGED`・`WM_SETTINGCHANGE`・`MonitorFromPoint`・`MonitorFromWindow`・`GetMonitorInfoW`・`GetDpiForMonitor`・`ERROR_TIMEOUT`・`MSGFLT_ALLOW`・`MONITOR_DEFAULTTONEAREST`・`MONITOR_DEFAULTTOPRIMARY`・`MDT_EFFECTIVE_DPI`・`NOTIFYICON_VERSION_4`。外す: 使い手が `forward_close` だけの `EnumWindows`・`PostMessageW`。
- `crates/tool-bindings/src/areka.txt` → `crates/areka/src/bindings.rs`（作り直し） — `IsWindowVisible` を足す。`crates/tool-bindings/src/areka.dev.txt` → `crates/areka/tests/support/bindings.rs`（作り直し） — 実機の走りが使う `Shell_NotifyIconGetRect`・`VK_RETURN`・`VK_LWIN`・`VK_DOWN`・`VK_RIGHT`・`GetSystemMetricsForDpi`・`SM_CXSMICON` を足す。`crates/tool-bindings/src/areka-reactor.dev.txt` → `crates/areka-reactor/tests/support/bindings.rs`（作り直し） — アイコンの絵を読み戻すテストが使う `DeleteObject`・`GetBitmapBits`・`GetIconInfo`・`ICONINFO` を足す。
- `crates/areka-reactor/src/api.rs` — `IconId`・`TrayIcon`・`IconPixels`・`TraySource`・`Notice`・`HiddenWindow`、`FoundationConfig.tray`。`src/lib.rs` — 公開の列。`src/lib_tests.rs` — 公開の形の見張りの追随。
- `crates/areka-reactor/src/bridge.rs` — 仕事 `SetIcon`・`RemoveIcon`・`ClearIcons`・`ReleaseForeground`、知らせ `Notice`。
- `crates/areka-reactor/src/foundation.rs` — `set_icon`・`remove_icon`・`clear_icons`・`release_foreground`・`take_notices`。`ledger.rs` — 知らせ `Notice` は帳簿に関わらない腕。それぞれの隣のテスト。
- `crates/areka-reactor/src/reactor_thread/menu.rs`・`menu_tests.rs` — 前面の控え（`hold_foreground`・`release_foreground`）と、`MenuPart::open` が控えを戻し先に使うこと。
- `crates/areka-reactor/src/reactor_thread/mod.rs` — 土台の窓を作る前の受ける窓の手当て、仕事の腕、畳む順の先頭に表の片付け。
- `crates/areka-reactor/src/reactor_thread/host.rs`・`host_tests.rs` — `WM_CLOSE` を知らせ `CloseRequested` に替え、`forward_close`・`close_target`・`TopWindow` とそのテスト 2 件を消す。
- `crates/areka/src/reactor/mod.rs`・`desk.rs` — 新しい module、設定（リソースの番号・読み手の関数）、`register` での observer の登録、`install` の後の全席の写し。
- `crates/areka/src/menu/mod.rs` — module の 1 行と、頭の説明の 1 行、`register_menu_poll` に `icon_actions::run` を足す 1 行。
- `crates/areka/src/menu/trigger.rs` — `MenuOrigin`、要求を預ける共通の後半 `ask`、生き死にの判定、記録の欄。
- `crates/areka/src/menu/captions.rs`・`captions_tests.rs`・`mod_wiring_tests.rs` — `query_ids` と `interpret` が表示可否の名前を `Option<ResourceId>` で受ける（アイコンからは問わない）。
- `crates/areka-reactor/src/reactor_thread/reactor_thread_tests.rs`・`crates/areka/src/reactor/desk_tests.rs` — 新しい腕と全席の写しの追随。
- `crates/areka-ghost/src/catalog_standard_balloon_tests.rs` — `catalog.rs` の追加に伴う追随。
- `crates/areka/src/menu/reactor_show.rs` — `window_alive` を `MenuRequest::alive` へ替える。
- `crates/areka/src/menu/{trigger_tests,trigger_flow_tests,trigger_show_tests,reactor_show_tests,reactor_show_poll_tests}.rs` — 要求の欄の書き換えだけ（`trigger_flow_tests.rs` は 936 行なので行を増やさない）。
- `crates/areka-ghost/src/catalog.rs` — `tray_icon_keys`（`icon` と `icon.interval`）。テストは今の隣のファイル。
- `crates/areka/tests/reactor_real_run.rs`・`reactor_real_run/{desktop,probe}.rs` — 新しい走りをつなぐ。閉鎖要求の記録の語（`FORWARDED`）を頼る所は `reactor_close_requested` へ直す。
- `crates/areka/icon/README.md`・`dist/README.txt`・`README.md`・`doc/COMPAT_ARCHITECTURE.md`・`doc/ukadoc-coverage/ledger/assets.toml`（と、そこから作り直す物）。

**行数**: いちばん増える `menu/trigger.rs`（640）・`reactor_thread/mod.rs`（433）・`foundation.rs`（299）も、足した後 750 行を越えない見込み。

**同じウェーブとの重なり**: `dist/README.txt` と `menu/mod.rs` は `resident-ghost-rotation` と重なる（別々の行・先に着地するのは `resident-ghost-rotation` で、この spec が取り込む。メニューの枠が 1 つ増え、枠の数を固定するテストと説明書のメニューの項目数も相手が替える）。`menu/captions.rs` にも相手が文言の行を足す。C42 の表の ⑥ に無くて触るもの——`crates/areka-ghost/src/catalog.rs`・`crates/tool-bindings/src/areka.txt`・`crates/tool-bindings/src/areka.dev.txt`・`crates/areka/src/bindings.rs`・`crates/areka/tests/support/bindings.rs`・`crates/areka/tests/reactor_real_run*`・`crates/areka/icon/README.md`・`README.md`——は、ほかの 5 本の列に無い。`doc/ukadoc-coverage/ledger/assets.toml` は `seriko-interval-combinations` も別の行を直し、そこから作る報告は後に着地する側が作り直す。`doc/COMPAT_ARCHITECTURE.md` は表の行を足すだけで、ほかの spec も別の行を足しうる。`dist/README.txt` はタグ `v0.3.0` の後に書く。

## System Flows

### アイコンを出す・替える・消す

```mermaid
sequenceDiagram
    participant S as 席
    participant I as seat_icons
    participant F as Foundation
    participant T as tray 表
    participant N as 通知領域
    S->>I: 名前か今のゴーストが入った
    I->>I: descript の icon を読みファイルに解く
    I->>F: set_icon 席の番号 文言 場所
    Note over F,T: 起動の途中なら仕事は線で待つ
    F->>T: Job SetIcon
    T->>T: 絵を今の寸法で読む 読めなければ標準
    T->>N: NIM MODIFY 無ければ NIM ADD と NIM SETVERSION
    alt 断られた
        T->>T: 記録して 2 秒の時計を置く
        T->>N: 時計で試し直す
    end
    S->>I: 席の entity が壊された または FirstExit
    I->>F: remove_icon または clear_icons
    F->>T: Job
    T->>N: NIM DELETE
```

- 切り替えの間は席が残り、部品の入れ直しは次のゴーストが据わる時まで来ない。だから前の文言と絵が残る（1.5・2.4・11.10）。
- 「2 秒」のほかに待ちは無い。

### 右クリック

```mermaid
flowchart TD
    A[受ける窓に WM CONTEXTMENU] --> B{知らせの番号が今の登録か}
    B -- いいえ --> X1[記録して終わり]
    B -- はい --> C[Notice IconMenu 席の番号と位置]
    C --> D{席が在るか}
    D -- 無い --> X2[記録 ghost_gone]
    D -- 在る --> E{表示か問い合わせの途中か}
    E -- 途中 --> X3[記録 menu_in_flight]
    E -- いいえ --> F{セッションと結線が在るか}
    F -- 無い --> X4[記録 no_ghost か not_wired]
    F -- 在る --> G[登記の写しと項目名の問い合わせ]
    G --> H[今のメニューの道]
    H --> I{席と世代が同じか}
    I -- 違う --> X5[閉じて働きをしない]
    I -- 同じ --> J[選んだ項目の働き]
```

- 別れの台詞の間はセッションも結線も在るので開く。キャラクターの右クリックと同じ（4.1）。
- 「途中か」の旗はキャラクターのメニューと同じ 1 本（3.6・3.7）。

### エクスプローラーの立ち上げ直しと拡大率の変化

`TaskbarCreated` は、タスクバーが作られたときに届く。受けたら上流へ渡さず、寸法を測り直し、絵を読み直し、全部のアイコンを当て直す。当て直しは「書き直しを先に試し、断られたら登録」の順なので、無くなっている立ち上げ直しでは登録になる。上流のアイコンは、渡さないので登録し直されない。

主モニターの拡大率の変化では、Microsoft の文書と違い、Windows 11 の実機で `TaskbarCreated` が届かなかった。そこで同じ窓で `WM_DISPLAYCHANGE`・`WM_DPICHANGED`・`WM_SETTINGCHANGE` も受け、寸法を測り直す（寸法はタスクバーの窓でなくモニターの DPI から読む。窓の DPI は知らせより後で替わり、窓の DPI で読んだ実機ではどの知らせでも当て直しが起きなかった）。今の絵を読んだ寸法と違うときだけ、上と同じに絵を読み直して全部を当て直す（アイコンはまだ在るので書き直しで通る）。同じなら `tray_rescale_skipped`（debug）を残すだけなので、頻繁な `WM_SETTINGCHANGE` でも手間は寸法の問い合わせだけ。この 3 つは上流へもそのまま渡す。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 1 体に 1 つ | seat_icons・tray | `set_icon` | 出す |
| 1.2 | 数の一致・上流のアイコンを見せない | receiver・tray | `NIS_HIDDEN` | 出す |
| 1.3 | 増えた分だけ足す | seat_icons・tray | 席ごとの仕事 | 出す |
| 1.4 | 窓が消えるのに合わせて消す（最後の 1 体も） | seat_icons | 席の除去・`FirstExit` の observer | 出す |
| 1.5 | 切り替えの間も出し続ける | seat_icons | 席が残る | 出す |
| 1.6 | 同じアイコンを使い続ける | seat_icons・tray | 席の番号＝`IconId` | 出す |
| 1.7 | 窓を見せていない間も出す | seat_icons | 窓を読まない | 出す |
| 1.8 | 終わるときに全部消す | seat_icons・tray | `clear_icons`・停止の片付け | 出す |
| 1.9 | 出さない設定を持たない | seat_icons | 設定を作らない | — |
| 2.1 | 文言 | seat_icons | `TrayIcon.tip` | 出す |
| 2.2 | 名前の元 | seat_icons | `GhostSeatNames.name` | 出す |
| 2.3 | 名前の書き直し | seat_icons・tray | 部品の入れ直し | 出す |
| 2.4 | 切り替えの間は前の名前 | seat_icons | 同上 | 出す |
| 2.5 | 長い名前の省略 | tray | `tip_units` | — |
| 2.6 | 制御文字を除く | tray | `tip_units` | — |
| 3.1 | 同じメニュー | tray_open・trigger | `ask`（スコープ 0） | 右クリック |
| 3.2 | 同じ働き | trigger | `act` | 右クリック |
| 3.3 | 窓が見えなくても開く | tray_open | 窓を読まない | 右クリック |
| 3.4 | アイコンの近く・画面の内 | receiver・reactor_show | 知らせの位置・`PopupBounds::WorkArea` | 右クリック |
| 3.5 | キーボード | receiver | `WM_CONTEXTMENU` | 右クリック |
| 3.6 | 一度に 1 つ | tray_open | `MenuDesk.in_flight` | 右クリック |
| 3.7 | 閉じたと分かる前の右クリック | tray_open | 記録 `menu_in_flight` | 右クリック |
| 3.8 | 閉じ方と前面の戻し | receiver・reactor_thread の menu・tray_open | `hold_foreground`・`release_foreground`・`restore_foreground` | 右クリック |
| 3.9 | 標準の見た目へ逃げる | reactor_show・trigger | `MenuRequest::owner` | 右クリック |
| 3.10 | ゴーストが替わったら閉じる | trigger・reactor_show | `MenuRequest::alive` | 右クリック |
| 3.11 | 抑止を当てない | tray_open | 表示可否を問わない | 右クリック |
| 3.12 | SHIORI へマウスを送らない | tray_open・trigger | 預かりを送らない | 右クリック |
| 3.13 | キャラクターの側を変えない | trigger | `MenuOrigin::Window` | — |
| 4.1 | 別れの台詞の間 | tray_open | 判定がキャラクターと同じ | 右クリック |
| 4.2 | 居ない間は開かない | tray_open | `no_ghost` | 右クリック |
| 4.3 | 結線が無いとき | tray_open | `not_wired` | 右クリック |
| 4.4 | 切り替えの後 | tray_open | 席の今の結線 | 右クリック |
| 4.5 | 終わったゴーストの知らせ | receiver・tray・icon_actions | 登録ごとの知らせの番号・席の有無 | 右クリック |
| 5.1 | 手前へ出す | icon_actions | `BandOp::Raise` | — |
| 5.2 | ほかを変えない | icon_actions | その席の窓だけ | — |
| 5.3 | 見せていないときは記録だけ | icon_actions | `IsWindowVisible` | — |
| 5.4 | ダブルクリック | receiver・icon_actions | `WM_LBUTTONDBLCLK` を受け持たない | — |
| 5.5 | Enter・スペース | receiver | `NIN_KEYSELECT` | — |
| 6.1 | 立ち上げ直し | receiver・tray | `TaskbarCreated` | 立ち上げ直し |
| 6.2 | 拒みと試し直し | tray | 2 秒の時計 | 出す |
| 6.3 | ほかを働かせる | tray | アイコンごとの状態 | 出す |
| 6.4 | 書き直し・消す失敗 | tray | 記録して続ける | 出す |
| 6.5 | 土台が途中で終わった | icon_actions | `tray_icons_lost` | — |
| 6.6 | メッセージボックスなし | tray・icon_actions | 記録だけ | — |
| 6.7 | 起動の拒みは今の決まり | `notify_icon::prepare`（変えない） | — | — |
| 7.1 | 全部を閉じて終わる | receiver・host・icon_actions | `CloseRequested` → `on_taskbar_close` | — |
| 7.2 | 見えている窓に左右されない | receiver・host・icon_actions | 窓を列挙しない | — |
| 7.3 | 重ねた要求 | icon_actions | `close_all_duplicate`（変えない） | — |
| 7.4 | 席が無いとき | icon_actions | `quit_app`（変えない） | — |
| 7.5 | 窓を壊さない | receiver・host | `WM_CLOSE` を呑む | — |
| 7.6 | 渡した・渡せなかった記録 | receiver・host・icon_actions | `reactor_close_requested`・`reactor_close_not_delivered` | — |
| 7.7 | 直接の閉鎖要求は今のまま | 変えない | `on_ghost_os_close` | — |
| 8.1 | ランタイムが無いとき | seat_icons | 使えない土台への仕事は何も起こさない | — |
| 8.2 | 新しいイベントなし | tray_open | 今の項目名の問い合わせ | 右クリック |
| 8.3 | 前面・ボタン・Alt+Tab を変えない | tray・receiver | 窓を作らない | — |
| 8.4 | 触っていない間は動かない | seat_icons・tray | observer・知らせ | — |
| 8.5 | 待ちで形を作らない | tray | 試し直しの時計だけ | — |
| 9.1 | 記録と欄 | tray・icon_actions・tray_open | Monitoring の表 | — |
| 9.2 | メニューの記録の欄 | trigger・reactor_show | `origin="tray_icon"` | — |
| 9.3 | 決定論テスト | Testing Strategy | — | — |
| 9.4 | 実機の確かめ | Testing Strategy | `reactor_real_run` | — |
| 9.5 | 隠れているインジケーターの開き方 | 実機の手順 | — | — |
| 9.6 | 今のテスト | Testing Strategy | — | — |
| 10.1 | 説明書の使い方 | `dist/README.txt`・`README.md` | — | — |
| 10.2 | 説明書の制限 | `dist/README.txt`・`README.md` | — | — |
| 10.3 | 互換の記録 | `doc/COMPAT_ARCHITECTURE.md` | — | — |
| 10.4 | 網羅台帳 | `doc/ukadoc-coverage/ledger/assets.toml` | — | — |
| 11.1 | `icon` の絵 | seat_icons・icon_image・tray_picture | `tray_icon_keys`・`TrayIcon.image` | 出す |
| 11.2 | 無い・空 | seat_icons・icon_image | `image: None` | 出す |
| 11.3 | 受け付ける形式 | tray_picture・icon_image | `LoadImageW`・`decode` | 出す |
| 11.4 | 1 コマ目 | tray_picture・icon_image | 同上 | 出す |
| 11.5 | 探す順 | icon_image | `talk_path::resolve` | 出す |
| 11.6 | 使えない絵 | icon_image・tray | 標準へ戻す・記録 | 出す |
| 11.7 | 寸法 | tray・tray_picture | `icon_size` | 立ち上げ直し |
| 11.8 | 正方形でない絵 | tray_picture | `fit` | — |
| 11.9 | 済んだ後の差し替え | seat_icons | 部品の入れ直し | 出す |
| 11.10 | 切り替えの間は前の絵 | seat_icons・tray | 読み終えてから替える | 出す |
| 11.11 | `icon.interval` | seat_icons | `tray_icon_interval_ignored` | — |

## Components and Interfaces

| Component | Domain | Intent | Req Coverage | Key Dependencies | Contracts | タスクの見立て |
|-----------|--------|--------|--------------|------------------|-----------|---|
| 公開の型と橋 | areka-reactor | 仕事 4 種・知らせ 3 種 | 1.1, 1.4, 3.8, 7.1 | Foundation（P0） | Service, Event | 2（関数の表を含む） |
| receiver | areka-reactor | 受ける窓の知らせを仕分ける | 1.2, 3.5, 3.8, 4.5, 6.1, 7.5 | 上流の窓（P0） | State | 3（前面の控えを含む） |
| tray | areka-reactor | アイコンの表と登録 | 1.2, 2.5, 4.5, 6.1, 6.2 | 通知領域（P0） | Service, State | 3 |
| tray_picture | areka-reactor | 絵を寸法どおりの取っ手にする | 11.3, 11.4, 11.7, 11.8 | USER32（P0）・読み手の関数（P1） | Service | 2 |
| host | areka-reactor | 閉鎖要求の行き先を替える | 7.1, 7.2, 7.5, 7.6 | 橋（P0） | Event | 1 |
| seat_icons | areka | 席の変化を仕事に写す | 1.1, 1.4, 2.3, 8.4, 11.9 | 席の部品（P0）・Foundation（P0） | Event | 2 |
| icon_image | areka | `icon` をファイルに解く・読む | 11.2, 11.5, 11.6 | `talk_path`・`WicDecoderArm`（P1） | Service | 2 |
| icon_actions | areka | 知らせの振り分け・左クリック・閉鎖 | 4.5, 5.1, 6.5, 7.1 | `WindowBandQueue`・`app_exit`（P0） | Event | 2 |
| menu の開き元と tray_open | areka | アイコンからメニューを開く | 3.1, 3.10, 4.1, 9.2 | `MenuDesk`・`MenuWiring`（P0） | Service | 3 |
| 実機の走り（`reactor_real_run/tray.rs`） | areka tests | 9.4 の確かめ | 9.4, 9.5 | `reactor_real_run`（P0） | — | 3 |
| 文書と台帳 | doc | 使い方・制限・裁量の決め | 10.1, 10.2, 10.3, 10.4 | — | — | 2 |

見立ての計は **25**（上限 30）。

### areka-reactor（主スレッドの側）

#### 公開の型と橋

| Field | Detail |
|-------|--------|
| Intent | 主スレッドがアイコンを頼み、知らせを受け取る口 |
| Requirements | 1.1, 1.3, 1.4, 1.8, 2.1, 7.1, 11.1 |

##### Service Interface
```rust
/// アイコン 1 つの鍵（呼び手が決める・使い回さない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IconId(pub u32);

/// 通知領域に出すアイコン 1 つの中身。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIcon {
    /// 重ねたときの文言（長さと制御文字は受け手が整える）。
    pub tip: String,
    /// 記録に載せる名前。
    pub label: String,
    /// 絵のファイル。`None` は標準のアイコン。
    pub image: Option<PathBuf>,
}

/// 左上から隙間なく並ぶ、α を掛けた BGRA8 の画素（行の余りは読み手が詰める）。
pub struct IconPixels { pub width: u32, pub height: u32, pub bgra: Vec<u8> }

/// 通知領域のアイコンの元。
#[derive(Debug, Clone)]
pub struct TraySource {
    /// 標準のアイコンの、exe のリソースの組の番号。
    pub standard_icon: u16,
    /// Windows のアイコンとして読めないファイルの読み手（reactor のスレッドで呼ぶ・COM は初期化済み）。
    pub decode: fn(&Path) -> Result<IconPixels, String>,
}

/// 結果を待つ相手の居ない知らせ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// 左クリック・Enter・スペース。
    IconActivated { id: IconId },
    /// 右クリック・メニューを開くキー。
    IconMenu { id: IconId, at: ScreenPoint },
    /// 見えない窓に届いた閉鎖要求。
    CloseRequested { window: HiddenWindow },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenWindow { Host, IconReceiver }

impl Foundation {
    /// 在れば中身を替え、無ければ足す。
    pub fn set_icon(&mut self, id: IconId, icon: TrayIcon);
    pub fn remove_icon(&mut self, id: IconId);
    /// 全部を消す。
    pub fn clear_icons(&mut self);
    /// アイコンの右クリックで取った前面を、メニューを開かずに戻す。
    pub fn release_foreground(&mut self);
    /// `pump` が受け取った知らせを、届いた順に取り出す。
    pub fn take_notices(&mut self) -> Vec<Notice>;
}
```
- Preconditions: 主スレッドだけが呼ぶ。
- Postconditions: 起動の途中に送った仕事は、使えるようになった時に送った順で行われる（今の `Open` と同じ線）。使えない・止まった後の仕事は何も起こさない。
- Invariants: 知らせは `pump` の中でしか溜まらない。`stop` の待ちの間に届いた知らせは捨てて `debug` で記録する。

**Implementation Notes**
- Integration: `FoundationConfig` に `tray: TraySource` を足す。関数の指し先の比べは意味を持たないので、`FoundationConfig` の `PartialEq`・`Eq` は外す（使うテストが在れば欄で比べる）。

### areka-reactor（reactor のスレッド）

#### receiver

| Field | Detail |
|-------|--------|
| Intent | 上流の受ける窓を見つけ、処理を差し替え、知らせを読み取った形にして列へ積む |
| Requirements | 1.2, 3.4, 3.5, 4.5, 5.4, 5.5, 6.1, 7.1, 7.5, 7.6 |

**Responsibilities & Constraints**
- `build_host` の中、`XamlHost::create` より前に、同じスレッドの最上位の窓から題名 `windows-notifyicon` の 1 つを見つける。1 つでなければ `tray_receiver_missing` を `error` で残し、アイコンなしで土台を続ける（メニューは働く）。
- `SetWindowLongPtrW(GWLP_WNDPROC)` で静的な関数に替える。**元へ戻さない**。窓が壊されるまで（`WM_NCDESTROY` を含めて）、受け持たない知らせは全部 `CallWindowProcW` で元へ渡す。戻す時点を作らないので、畳む途中に上流の `TaskbarCreated` の処理が走る隙間も無い。
- 受け持つ知らせ:

| 知らせ | すること |
|---|---|
| アイコンの知らせ（`WM_APP` より上の、表が配った番号） | `LOWORD(lParam)` が `NIN_SELECT`・`NIN_KEYSELECT`＝左クリック、`WM_CONTEXTMENU`＝右クリック（位置は `wParam`）。ほかは捨てる |
| `TaskbarCreated` | 当て直し。上流へ渡さない |
| `WM_DISPLAYCHANGE`・`WM_DPICHANGED`・`WM_SETTINGCHANGE` | 寸法が替わっていれば当て直し（記録の why は `display_change`・`dpi_changed`・`setting_change`）。上流へも渡す |
| `WM_TIMER`（areka の番号） | 試し直し |
| `WM_CLOSE` | 知らせ `CloseRequested`（`IconReceiver`）。0 を返し、窓を壊させない |
| `WM_DESTROY` | 登録済みのアイコンが残っていれば消し、上流へ渡す |

- **右クリックの位置**: 届く座標はアイコンの上＝作業域の外に在る。メニューの開く位置を測ってあるのは作業域の内の端までなので、その点のモニターの作業域の一番近い点へ寄せてから知らせに入れる（`clamp_to_work_area`・純粋な関数）。Windows の標準のメニューへ逃げたときも同じ点を使う。
- **前面の控え**: `WM_CONTEXTMENU` を受けたら、知らせを送る前に `menu::hold_foreground(土台の窓)` を呼ぶ。今の前面の窓を控え（前面がすでに reactor のスレッドの窓なら前の控えのまま）、土台の窓を前面にする。断られたら今と同じに `debug` を残して続ける。`MenuPart::open` は控えが在ればそれを取り出して戻し先に使い、無ければ今と同じに開く直前の前面を控える（キャラクターからのメニューは変わらない）。`release_foreground` は控えを取り出し、今の `restore_foreground` の決まり（利用者が別のアプリへ移っていれば触らない）で戻す。控えが無ければ何もしない。
- **入れ子の安全**: `Shell_NotifyIconW` はエクスプローラーへ知らせを送って待つので、その間に同じスレッドの窓の処理が入れ子で走りうる。窓の処理は表を触らず、読み取った形を列に積んで `tray::drain` を呼ぶだけにする。`drain` は走っている最中なら何もせず、走っている側が列の残りを取る（今の `reactor_thread::drain` と同じ形）。主スレッドからの仕事も同じ列を通る。

##### State Management
```rust
/// 列に積むもの。
enum TrayInput {
    Set { id: IconId, icon: TrayIcon },
    Remove { id: IconId },
    Clear,
    /// 通知領域の知らせ（登録ごとの番号と種類）。
    Callback { message: u32, click: Click },
    ShellRestarted,
    RetryDue,
}
enum Click { Activate, Menu(ScreenPoint) }

/// 版 4 の知らせを読む。受け持たないものは `None`。
fn read_click(wparam: WPARAM, lparam: LPARAM) -> Option<Click>;

/// 点を作業域の一番近い点へ寄せる。
fn clamp_to_work_area(at: ScreenPoint, work: RECT) -> ScreenPoint;
```

**Implementation Notes**
- Validation: `read_click` は純粋な関数として、負の座標（左や上のモニター）を含めてテストする。
- Risks: 上流が窓の題名や番号を替えると見つからない。実機の走りに「受ける窓が 1 つ見つかる・上流のアイコンが隠れている」を入れ、版を上げるときに捕まえる。

#### tray

| Field | Detail |
|-------|--------|
| Intent | アイコンの表を持ち、通知領域との食い違いを無くす |
| Requirements | 1.1, 1.2, 1.3, 1.6, 1.8, 2.3, 2.5, 2.6, 4.5, 6.1, 6.2, 6.3, 6.4, 9.1, 11.6, 11.7, 11.10 |

**Responsibilities & Constraints**
- 番号は 2 から空いている最小。知らせの番号は登録するアイコンごとに `WM_APP + 1` から順に進め、使っているものを飛ばし、上限で先頭へ戻る。番号ごとに `ChangeWindowMessageFilterEx` で通す（管理者で動かしたとき用）。
- 当てる手順は 1 つだけ: ⑴ `NIM_MODIFY`、⑵ 断られたら `NIM_ADD`（版の印を下ろす）、⑶ 版の印が無ければ `NIM_SETVERSION`。どこかで断られたら「要る」の印を残し、時計が無ければ 2 秒の時計を置く。はじめての登録・書き直し・出し直し・試し直しの全部がこの手順を通る。
- 上流のアイコンを隠す仕事も「要る」の印を持ち、断られたら同じ時計で試し直す。
- **待たされて断られる場合**: `Shell_NotifyIconW` はエクスプローラーの返事を待つので、エクスプローラーが詰まっていると数秒かかって断られうる（見立て・測っていない）。このスレッドはメニューも出すので、時間切れで断られたらその回の残りのアイコンは試さず、次の時計で続きのアイコンから始める。すぐに断られたときは、その回で全部を試す。時計は呼び出しが戻ってから置き直す。全部を消すときも、時間切れが 1 回出たらそこでやめ、やめたことを記録に残して窓を壊す（アイコンは Windows が片付ける）。
- 絵を読み替える間は前の取っ手を持ち、`NIM_MODIFY` の後に前のものを壊す。試し直しでは、読めている取っ手を使い回す。読み直すのは、中身の変化・寸法の変化・立ち上げ直しのときだけ（使えない絵の記録が 2 秒ごとに繰り返されない）。

##### Service Interface
```rust
/// 通知領域に断られた理由。
struct ShellRefusal {
    /// 記録に載せる理由（`GetLastError` の文と番号）。
    error: String,
    /// エクスプローラーの返事を待ちきれずに断られた（`ERROR_TIMEOUT`）。
    timed_out: bool,
}

trait IconShell {
    type Picture;
    /// `Shell_NotifyIconW`。
    fn shell(&mut self, op: ShellOp, entry: &Entry<'_, Self::Picture>) -> Result<(), ShellRefusal>;
    /// 通知領域のアイコンの一辺。
    fn icon_size(&mut self) -> u32;
    /// 絵を寸法つきで読む（`None` は標準のアイコン）。
    fn load(&mut self, image: Option<&Path>, size: u32) -> Result<Self::Picture, String>;
    fn arm_retry(&mut self);
    fn disarm_retry(&mut self);
}

impl<P: IconShell> TrayIcons<P> {
    /// 列の 1 つを行い、主スレッドへ送る知らせが在れば返す。
    fn handle(&mut self, input: TrayInput) -> Option<Notice>;
}

/// 文言を Windows の受け付ける形にする（制御文字を除き、127 単位を越えたら末尾を「…」にし、サロゲートの組を割らない）。
fn tip_units(tip: &str) -> [u16; 128];
```
- Invariants: 通知領域に出ているもの＝表に在るもの（「要る」の印の付いたものを除く）。表に無い知らせの番号は記録して捨てる。
- 停止: `shut_down` の先頭で `Clear` を行い、時計を止める。その後は今の順（部品 → 土台の窓 → 上流へ終了の頼み）。思わぬ終わり方では、上流が受ける窓を先に壊してから `teardown` が走る。持ち主の窓が無くなった後では消せない見込みなので、差し替えた処理が `WM_DESTROY` を受けた時点（窓がまだ在る）で、登録済みのものを消してから上流へ渡す。

#### tray_picture

| Field | Detail |
|-------|--------|
| Intent | 標準のアイコンかファイルから、求めた一辺のアイコンの取っ手を作る |
| Requirements | 11.3, 11.4, 11.7, 11.8 |

- 標準: `LoadImageW(GetModuleHandleW(null), リソースの番号, IMAGE_ICON, 一辺)`。
- ファイル: `LoadImageW(LR_LOADFROMFILE, IMAGE_ICON, 一辺)` → 断られたら `decode` → `fit` → `CreateIconFromResourceEx`（32 ビットの DIB のバイト列から作る）。取っ手は持ち主の型が落ちるときに `DestroyIcon` する。
- `fit(pixels, size) -> Vec<u8>` は純粋な関数: 縦横の比を保って中央に収め、余りは透明。画素は α を掛けた色の面積平均で求め、最後に α で割り戻す（アイコンの形式は α を掛けない色を求める）。
- α を持たない絵は不透明のまま出す（シェルの絵のような「左上の色を抜く」処理はしない）。
- 一辺: `GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForMonitor(MonitorFromWindow(Shell_TrayWnd, MONITOR_DEFAULTTOPRIMARY), MDT_EFFECTIVE_DPI))`。窓が無ければ主モニター、DPI が読めなければ `GetSystemMetrics(SM_CXSMICON)`。モニターの DPI は、拡大率の変化でエクスプローラーが窓を直すより先に替わる。DPI 192 で 32 になることを測った。
- 寸法が変わったときと立ち上げ直しのときは、ファイルを読み直す（画素を抱えておかない）。

#### host（変更）

`host_window_proc` の `WM_CLOSE` は知らせ `CloseRequested`（`Host`）を送って 0 を返す。送り先が閉じていれば `reactor_close_not_delivered`（理由つき）を `warn` で残す。receiver も同じ関数で送る。

### areka（主スレッド）

#### seat_icons

| Field | Detail |
|-------|--------|
| Intent | 席の変化を、起きた時点で `Foundation` への仕事に写す |
| Requirements | 1.1, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 2.1, 2.2, 2.3, 2.4, 8.1, 8.4, 11.1, 11.9, 11.10, 11.11 |

##### Event Contract
| きっかけ（observer） | すること |
|---|---|
| `Insert<(GhostSeatNames, GhostSeatCurrent)>`（どちらかが入れば 1 回） | 席を 1 つ写す `sync_seat(world, seat)`。両方の部品が揃っていなければ何もしない |
| `Remove<GhostSeat>` | `remove_icon` |
| `Insert<FirstExit>` | `clear_icons`。以後 `sync_seat` は `FirstExit` を見て何もしない |
| 土台を起こした直後（`reactor::install`・observer ではない） | 在る席を起きた順に全部写す |

- observer は `Commands::queue` で仕事を積むだけにする。積んだ仕事は、World への入れ直しの呼び出しが戻る前に行われる（実測済み）。
- 文言は `areka/名前`。要件の「areka/[…]」の角かっこは名前の入る所を示す印で、文字としては出さない（ukadoc の例は「SSP/Emily/Phase4.5」）。
- `sync_seat`: 名前は `GhostSeatNames.name`、フォルダは `GhostSeatCurrent` の `ghost.dir`。`tray_icon_keys` を読み、`icon_image::resolve` で場所に解き、文言と合わせて `set_icon` する。中身が前と同じでも送る（読み直しでは、同じ名前のファイルの中身だけが替わりうる）。
- 席の窓もセッションも読まない。だから窓を見せていない席・交代モード・結線のできなかった席でも同じに出る。
- テストの代役: `#[cfg(test)]` で World に置いた代役が在れば、そこへ `set`・`remove`・`clear` を記録する（`reactor_show.rs` の `FakeFoundation` と同じ形）。

#### icon_image

```rust
/// descript の `icon` を、ゴーストのフォルダの中の在るファイルに解く。
fn resolve(ghost_dir: &Path, written: &str) -> Result<PathBuf, IconUnusable>;

enum IconUnusable {
    NotFound { last_tried: PathBuf },
    OutsideGhost { path: PathBuf },
    Unreadable { path: PathBuf, error: String },
}

/// `TraySource.decode` に渡す読み手。
fn decode(path: &Path) -> Result<IconPixels, String>;
```
- `resolve`: `areka_sakura::talk_path::resolve`（`ghost/master` → ゴーストのフォルダ）で解き、`canonicalize` した場所がゴーストのフォルダの下のファイルであることを確かめる（`..`・絶対パス・リンク・フォルダをまとめて断る）。`canonicalize` の結果は囲いの判定にだけ使い、返すのは解いたままのパス（`\\?\` で始まるパスを `LoadImageW` が読めるかに頼らない）。
- `decode`: `WicDecoderArm` で、動く絵（見出しが在るもの）は 1 コマ目、そのほかは普通の読み。動く絵の 1 コマ目が読めなければ普通の読みへ落とす（今のシェルの絵と同じ順）。
- `areka_ghost::catalog::tray_icon_keys(ghost_dir) -> TrayIconKeys { icon: Option<String>, interval: Option<String> }`。空の値は無しとして扱う。

#### icon_actions

| Field | Detail |
|-------|--------|
| Intent | 届いた知らせを、届いた刻みの中で行う |
| Requirements | 4.5, 5.1, 5.2, 5.3, 5.4, 6.5, 7.1, 7.2, 7.3, 7.4, 7.6, 9.1 |

- `desk::pump` は今までどおり知らせを受け取るところまで。振り分けは別の system `icon_actions::run` が、`Input` 段で `reactor_show::poll_menu_outcome` の後に `take_notices` を取り、届いた順に行う（登録は `menu/mod.rs` の `register_menu_poll` に 1 行）。「メニューが閉じた」と「アイコンの右クリック」が同じ刻みに届いたとき、先に「表示中」の旗が降りて新しいメニューが開く（3.7 が捨ててよいのは、閉じたことを受け取る前に届いた右クリックだけ）。手前へ出す働きと閉鎖要求も同じ刻みのうちに済む。`IconId` から席は、席の一覧を番号で引いて見つける。無ければ `tray_icon_click_ignored`（`reason="ghost_gone"`）。
- 左クリック: `seat_windows` の全スコープのキャラクターとバルーンのうち、`IsWindowVisible` が真の窓を集めて `WindowBandQueue::push(BandOp::Raise, …)`。0 枚なら `reason="no_visible_window"` で記録だけ。重なりの変更は同じ刻みの後の段で行われる（`\v` と同じ道）。
- 閉鎖要求: `reactor_close_requested`（どの窓か）を `info` で残し、`on_taskbar_close(world, Entity::PLACEHOLDER)` を呼ぶ（第 2 引数は使われていない）。
- 土台が「使える」から「使えない」へ移ったら、`tray_icons_lost`（消えたアイコンの数）を `error` で 1 回残す。

#### menu の開き元と tray_open

| Field | Detail |
|-------|--------|
| Intent | メニューの要求を、キャラクターの窓のほかにアイコンからも作れるようにする |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.6, 3.7, 3.9, 3.10, 3.11, 3.12, 3.13, 4.1, 4.2, 4.3, 4.4, 8.2, 9.2 |

##### Service Interface
```rust
/// メニューの開き元。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuOrigin {
    Window { entity: Entity, hwnd: HWND },
    /// 通知領域のアイコン（開いた時の窓の組の世代）。
    TrayIcon { windows_epoch: u64 },
}

pub(crate) struct MenuRequest {
    pub scope: u32,
    pub seat: GhostSeatId,
    pub origin: MenuOrigin,
    pub screen_pos: (i32, i32),
}

impl MenuRequest {
    /// 開き元のゴーストがまだ同じか。
    pub(crate) fn alive(&self, world: &World) -> bool;
    /// Windows の標準のメニューの持ち主の窓。
    pub(crate) fn owner(&self, world: &mut World) -> Option<HWND>;
    /// 記録の欄。窓なら無し（今の行を変えない）。
    pub(crate) fn origin_field(&self) -> Option<&'static str>;
}

/// アイコンの右クリック 1 回分。断ったら理由を記録して偽。
pub(crate) fn open_from_tray(world: &mut World, seat: GhostSeatId, at: ScreenPoint, now: Instant) -> bool;
```
- `trigger::ask`: 登記の写し・項目名の問い合わせ・返事待ちを預ける所を、`handle_release` と共有する。
- 断る順: 表示中か問い合わせ中 → セッションが無い（`no_ghost`）→ `MouseWiring` か `MenuWiring` が無い（`not_wired`）。
- 生きている条件の違いだけが `alive` に入る。窓の開き元は今と同じ「窓のハンドルが在る」。返事を待つ間・開いている間・選んだ後の 3 か所が `alive` を呼ぶ。
- 表示可否（`popupmenu.visible`）は、アイコンの要求では問い合わせに入れない。答えを当てないものを問わないので、「抑止した」の記録も出ない。
- 預かっている右ダブルクリックは、アイコンの要求の決着では送らずに捨てる。
- 開かずに終わる道——断ったとき・席の無い知らせ・待つ間にゴーストが終わったか替わったとき——では `Foundation::release_foreground` を呼ぶ。開いた後は `MenuPart` が戻す。標準のメニューへ逃げるときは呼ばない（標準のメニューが自分の持ち主の窓を前面にする・控えは次の右クリックで上書きされる）。
- `owner`: 窓の開き元は今の HWND。アイコンはタスクバーのボタンの窓。World を離れて表示する前に求めておく。無ければ `menu_display_failed` を残して終える。

**Implementation Notes**
- Integration: `menu_shown`・`menu_selected`・`menu_dismissed`・`menu_window_gone*`・`menu_fallback`・`menu_display_failed` に `origin` の欄を足す。欄の値が無いときは行に出ないので、キャラクターの行は今と同じになる。
- Risks: 受けた時点で前面を取れることは測っていない。メニューを結線するより前に、本物のアイコンの右クリックで確かめる（返事を遅らせ、待つ間にマウスを動かし、外を押して閉じるか・開いた矩形・開かずに終わったときの前面の戻り）。

## Error Handling

### Error Strategy
- 通知領域・絵・descript の失敗は、そのアイコン 1 つの中で閉じる。areka もゴーストもほかのアイコンも止めない。利用者へのメッセージボックスは出さない。
- 続けて断られる間は、はじめの 1 回だけ `warn`、後は `debug`。戻ったら `info` の `tray_icon_shown`（試した回数つき）。

### Error Categories and Responses

| 起きること | 受け方 |
|---|---|
| 受ける窓が見つからない・差し替えられない | `error`。アイコンなしで土台とメニューを続ける |
| 登録・書き直しを断られた | `warn` と 2 秒ごとの試し直し |
| 消すのを断られた | `warn`。表からは外す（Windows が持ち主の窓の消滅で片付ける） |
| `icon` が使えない | `warn`（ゴースト・ファイル・理由）。標準のアイコンを出す |
| 標準のアイコンも作れない | `error`。登録せず、試し直しに乗せる |
| 土台が途中で終わった | `error` 1 回。メニューは標準の見た目へ逃げる（今の道） |
| 起動の一瞬に上流の登録が断られる | 上流の作りで落ちうる。0 にできない既知の制限（今の土台の起動の確かめで狭めている） |

### Monitoring

| 記録 | 重さ | 欄 |
|---|---|---|
| `tray_icon_shown`・`tray_icon_updated`・`tray_icon_removed` | info | seat・ghost・uid・picture（`ghost`／`standard`）・size・attempts（試した回数）・why（`new`／`changed`／`shell_restarted`／`display_change`／`dpi_changed`／`setting_change`／`retry`） |
| `tray_rescale_skipped` | debug | why・size・current |
| `tray_icon_refused`・`tray_icon_remove_failed` | warn | seat・ghost・uid・op・error |
| `tray_icon_image_unusable` | warn | seat・ghost・file・reason |
| `tray_icon_interval_ignored` | info | seat・ghost・value |
| `tray_icon_click` | info | seat・ghost・action（`raise`／`menu`） |
| `tray_icon_click_ignored` | info | seat・ghost（分かるとき）・action・reason（`not_registered`／`ghost_gone`／`no_visible_window`／`menu_in_flight`／`no_ghost`／`not_wired`） |
| `tray_upstream_hidden` | info | uid・attempts |
| `tray_icons_clear_stopped`・`tray_message_filter_failed`・`tray_retry_timer_failed` | warn | left／message・error／op・error |
| `tray_callback_dropped`・`tray_input_dropped`・`tray_work_area_unknown`・`reactor_notice_discarded` | debug | callback・code・uid／input／x・y・error／notice |
| `tray_icons_lost`・`tray_receiver_missing` | error | 数・理由 |
| `reactor_close_requested` | info | window（`host`／`icon_receiver`） |
| `reactor_close_not_delivered` | warn | window・reason |

## Testing Strategy

### Unit Tests（本物の通知領域なし）
- `tray_tests.rs`（代役の `IconShell`）: 足す・替える・消すで、呼び出しが対象の 1 つだけに出ること（1.3・1.4）／番号が空いている最小から配られること／消した後に同じ番号を継いだアイコンへ、前の知らせの番号が届かないこと（4.5）／断られたアイコンだけが試し直され、ほかは触られないこと（6.2・6.3）／時間切れで断られた回は残りを次の時計へ回し、続きのアイコンから始まること・消すときの時間切れ 1 回で残りをやめること（6.3・6.4）／試し直しで絵を読み直さないこと／立ち上げ直しの後に全部が今の絵と文言で当て直され、上流の番号 1 は登録されないこと（6.1）／DPI の変化で書き直しが通れば登録を呼ばないこと（11.7）／使えない絵で標準に戻ること（11.6）。
- `tray_tests.rs` の `tip_units`: 127 単位ちょうど・越えたとき・境目がサロゲートの組の真ん中・改行入り・空の名前（2.5・2.6）。
- `receiver_tests.rs`: 左クリック・Enter とスペース・右クリック・ダブルクリックの知らせの読み取りと、負の座標（3.4・3.5・5.4・5.5）。入れ子で積まれたものが順に処理されること。控えが無いときの `release_foreground` が何もしないこと・前面がすでに reactor の窓なら控えを替えないこと（3.8・判定は純粋な関数で見る）。タスクバーが上下左右のどこに在っても、`clamp_to_work_area` の点が作業域の内に入ること（3.4）。
- `tray_picture_tests.rs`: 縦長・横長・1 画素・拡大・縮小の `fit`、透明の縁に色がにじまないこと、作ったバイト列から取っ手ができること、ANI と複数寸法の `.ico` が読めること（11.3・11.4・11.7・11.8）。
- `icon_image_tests.rs`: 探す順・無い・空・`..`・絶対パス・外を指すリンク・フォルダ（11.2・11.5・11.6）、GIF・APNG・WebP の 1 コマ目（11.4）。検体は `areka-emo-atlas` の `src/testdata/animated` を使う。

### Integration Tests（World を使う）
- `seat_icons_tests.rs`: 席を足す・1 席だけ降ろす・切り替える・読み直す・代わりが起きる・`FirstExit` のそれぞれで、代役に届いた仕事が要件どおりであること（1.1・1.3・1.4・1.5・1.6・1.8・2.3・11.9）。土台より前に据えた席も後に据えた席も写ること。何も変わらない刻みでは仕事が 0 であること（8.4）。
- `tray_open_tests.rs`: 2 体で、アイコンの席だけの登記で開くこと（3.1）／`popupmenu.visible` が 0 でも開き、マウスのイベントが 0 件であること（3.11・3.12）／表示中・居ない間・結線なしで断る理由が残り、どれも前面を戻す頼みが 1 回出ること（3.7・3.8・4.2・4.3）／別れの台詞の間は開くこと（4.1）／「閉じた」と右クリックが同じ刻みに届いたら新しいメニューが開くこと（3.1・3.7）／世代が進むと閉じて働きをしないこと、見え方だけの変化では閉じないこと（3.10）。
- `icon_actions_tests.rs`: 手前へ出す窓の組がその席の見えている窓だけであること・2 回でも同じであること・0 枚なら積まないこと（5.1・5.2・5.3・5.4）。見えている窓の組み合わせを替えても `CloseRequested` が同じ結果になること（7.2）、終了の途中で重ねても送り直さないこと（7.3）、席 0 で終わること（7.4）。
- 今のテスト: キャラクターの側（`trigger_*`・`reactor_show_*`）は要求の欄の書き換えだけで、意図を変えずに通す（3.13・9.6）。`host_tests.rs` の 2 件は消える処理のテストなので消す。

### E2E（Windows 11 の実機・`reactor_real_run/tray.rs`）
手順には、新しいアイコンが入る「隠れているインジケーター」（時計の左の `^`）の開き方を書く（9.5）。
1. 2 体を起こし、アイコンの位置の問い合わせ（`Shell_NotifyIconGetRect`）で 2 つ在り、1 体を終わらせると 1 つ、全部終わると 0 になる。
2. 切り替えの前後で番号が同じで、名前と絵が替わる。`emily4`（`icon` あり）と `emo2`（なし）の絵を目で見る。ANI（検体は自前で作る）の絵が 1 コマ目で止まっているかも見る。止まらないか出ないときは、1 コマ目だけを `DrawIconEx` で画素へ起こして普通のアイコンにする。
3. 右クリックとキーボードから、アイコンの近くに、画面とタスクバーからはみ出さずにメニューが開き、外を押すと閉じる。項目名の返事をわざと遅らせて、待つ間にマウスを動かした場合も見る。左クリックで手前に出る。
4. 見えない窓 2 つへ、名指しで `WM_CLOSE` を送り、それぞれ 7.1 のとおりに終わる。`/F` を付けない `taskkill` がどの窓に当たったかを記録する。
5. 上流のアイコンが見えていた長さを測って記録する。
6. エクスプローラーの立ち上げ直しと、主モニターの拡大率の変化は、利用者の机に触るので区切って 1 回だけ行い、アイコンが戻ること・寸法が合うことを見る。

### まだ測っていないこと
本物のクリックで届く知らせの数と順、Enter で 2 回届くか、右クリックを受けた時点で前面を取れるか、文言の `&` の見え方、拡大率の変化で `TaskbarCreated` が届くこと（文書では届く）。前面とメニューの位置は、メニューの結線より前の実機の走りで確かめる（外れたら結線の前に直せる）。ほかは設計の形を変えないので、上の E2E で確かめる。拡大率の変化では実機で `TaskbarCreated` が届かなかったので、同じ窓で `WM_DISPLAYCHANGE`・`WM_DPICHANGED`・`WM_SETTINGCHANGE` も当て直しのきっかけに加えた（寸法はモニターの DPI から読み、替わったときだけ当て直す）。どれが届いたかは記録の why と `tray_rescale_skipped` で測る。

## 受け入れた制限

- 受ける窓を上流と共有するので、上流の作りが変わって窓が見つからなくなると、アイコンが全部出なくなる。版は固定してあり、上げるときは実機の走りで見る。
- 2 体以上では、起きた順が変わると、利用者が Windows で選んだ「常に出す」が別のゴーストのアイコンに付く。v0.3.0 の番号 1 で選んだ人は、一度だけ選び直しになる見込み。
- α の無い絵は、地の色を抜かずに不透明で出す。ukadoc の `icon` と `\![set,tasktrayicon]` の項に抜く決まりは無い。
