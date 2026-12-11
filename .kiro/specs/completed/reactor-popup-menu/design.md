# 設計: reactor-popup-menu

## Overview

**Purpose**: キャラクターを右クリックして出るメニューを、Windows App Runtime の在る機械では WinUI3 の標準のメニュー（`MenuFlyout`）で出す。並ぶ項目・順・項目名・押した後の動きは今と同じで、Windows App Runtime の無い機械や WinUI3 で出せなかったときは今の Win32 のメニューがそのまま出る。

**Users**: areka の利用者（ゴースト・シェル・バルーンの切り替え・位置の初期化・更新・インストール・置き場・説明書・終了を選ぶ）と、後でこの記述の語彙の上に積む spec（`tasktray-icon`・`reactor-settings-window`・`menu-thumbnail-preview`・`popup-menu-shell-look`）。

**Impact**: 今は `menu/trigger.rs` が UI スレッドの実行器のタスクで `win32::show`（閉じるまで戻らない）を呼ぶ。この spec の後は、計画を記述へ写して `areka-reactor` の土台へ開く仕事を送り、結果を毎刻みの系で読む形が既定の道になる。Win32 の出し方は逃げ道として手を入れずに残る。`areka-reactor` の記述の語彙は、項目だけの平らな形から木の形へ広がる。

### Goals
- 土台が「使える」とき、右クリックメニューが WinUI3 のメニューで出て、サブメニュー・区切り線・チェック・使えない項目・キーボード・外を押す／Esc／別のアプリへ移るで閉じる、が今と同じに働く。アクセスキーは部品の `AccessKey` へ渡し、働くかは部品と reactor の今の扱いに任せる。
- 開いている間も主スレッドの刻みが回り、メニューはプロセス全体で一度に 1 つ、開いている間はキャラクターの窓への押しとキーが SHIORI へ届かない。
- 「使えない」「失敗」のときは同じ計画が同じ点に Win32 のメニューで出る。どちらで出したかと逃げた理由が記録に残る。
- 判断の分岐は決定論テストで固定し、全体テストは Windows App Runtime の無い机でも緑で、メニューを画面に出さない。

### Non-Goals
- メニューに並べるもの・順・項目名・押した後の動き（`plan.rs`・`*_frame.rs`・`captions.rs`）を変えること。
- Win32 のメニュー（`menu/win32.rs`）とその束縛を外すこと・中身に手を入れること。
- タスクトレイのメニュー・通知領域から開く呼び手（`MenuRequest` をキャラクターの窓を持たない呼び手へ広げること）。`tasktray-icon` が持つ。
- サムネイル・シェルの `menu.*` の着せ替え・オーナードロー・アイコンつきの項目・ラジオの項目・キーボードでメニューを開くこと。
- ツールチップに向く部品（`Flyout`・`ToolTip`・`Popup`）の観察。

## Boundary Commitments

### This Spec Owns
- `areka-reactor` のメニューの記述の語彙（`MenuDescription`・`MenuEntry`・`MenuItemDescription`・`SubmenuDescription`・`MenuLabel`・`PopupBounds`）と、その語彙を WinUI3 の `MenuFlyout` へ組む仕事（`reactor_thread/menu.rs`）。
- 開くたびの収める範囲（作業域／画面全体）・色（既定のアプリモード）・前面の取りと戻しの、土台の窓の側の扱い（`reactor_thread/host.rs`・`menu.rs`）。
- 計画（`PlanEntry`）から記述への写しと、項目名の `&` の読み解き（`menu/describe.rs`）。
- 右クリックメニューを WinUI3 で出すか Win32 で出すかの分かれ道・開いているメニューの置き場・結果を読む系・Win32 へ逃げる道と記録（`menu/reactor_show.rs`）。
- `finish` を「記録」と「World への動作」に分けて両方の道で使う形と、`menu_shown` の `via` の欄（`menu/trigger.rs`）。
- 開いている間の入力の門（`areka-input` の `hold`・押しと送りの門・`menu/mod.rs` の離しの門・`menu/shortcut.rs` のキーの門）。
- 実装の最初の実機の確かめ（P1〜P11）とその記録（`measurements.md`）、右クリックからの実機の確かめ、説明書の行、着地のときの steering・決まりの文の書き換え。

### Out of Boundary
- reactor のスレッド・橋・帳簿・土台の起動と停止・Windows App Runtime の在否の確かめ（`reactor-foundation` の持ち物。`foundation.rs`・`ledger.rs`・`bridge.rs`・`app.rs`・`notify_icon.rs`・`runtime_check.rs` は触らない）。
- 計画の作り方・枠・項目名の照会・押した後の動き（`plan.rs`・`captions.rs`・`*_frame.rs`）。`plan.rs` には案内の項目を先頭に足す口（`with_leading_item`）だけを足し、`build` は変えない。
- `menu/win32.rs` の中身と `crates/areka/src/bindings.rs`・`crates/tool-bindings/src/areka.txt`（ウェーブ C40 の約束）。
- `Cargo.toml`・`Cargo.lock`・`main.rs`・`thread_roles.rs`（ウェーブ C40 の約束）。
- `MenuRequest` を通知領域の呼び手へ広げること（`tasktray-icon`）。
- バルーンの窓への押し（要件はキャラクターの窓だけ）。

### Allowed Dependencies
- 依存の向き: `areka`（`menu/`）→ `areka-reactor`（公開の型と `Foundation`）・`areka-input`（`hold`）・`areka-placement`・`wintf`。`areka-reactor` と `areka-input` は互いを知らず、本体を知らない。
- `areka-reactor` が使うのは自分の束縛（指示書 `crates/tool-bindings/src/areka-reactor.txt` に名前を足して作り直す `bindings.rs`）だけ。`windows_reactor` の名を綴るのは `app.rs` のままで、この spec は綴らない。
- 本体の `menu/` は `areka-reactor` の公開の型を使ってよいが、WinUI3 の型には触れない。`ReactorDesk` は `crates/areka/src/reactor/` から `foundation()` で借りる。
- 新しい外部のクレートは足さない。

### Revalidation Triggers
- 記述の語彙（`MenuDescription` ほか）の形が変わる → `tasktray-icon`・`reactor-settings-window`・`menu-thumbnail-preview` と `reactor/trial.rs` の組み立てを確かめ直す。
- 土台の窓が前面を取る扱いが変わる → `reactor-foundation` の在る机の実機の試験（`reactor_real_run.rs`）と、前面に頼る後の部品（設定の窓・ツールチップ）を確かめ直す。
- 入力の門（`areka_input::hold`）の意味が変わる → トレイから開くメニュー（`tasktray-icon`）と、マウスの知らせに頼るゴースト（撫で・ホイール）の確かめ。
- `MenuDesk` の「開いているメニュー」の置き場か `InFlightGuard` の寿命が変わる → `tasktray-icon`（同じ机で 1 つに数える）。
- 通知領域の呼び手が乗る（`tasktray-icon`）→ `OpenMenu` と窓の見張り（`poll_menu_outcome` の手順 2）と Win32 の起こしは今 `MenuRequest` の `entity`・`hwnd` を読む。呼び手がキャラクターの窓でないときに読まない形へ、`reactor_show.rs` の中も直す。
- 逃げ道（Win32）を外す → `ghost_call_real_run.rs`（子が Windows App Runtime の無い道で Win32 のメニューを読む）を直す。

## Architecture

### Existing Architecture Analysis
- 右クリックの流れ: キャラクターの窓の右の離し → `trigger::handle_release`（`InFlightGuard` を立て、項目名の照会を送る）→ 毎刻みの `poll_menu_query`（`Input` 段・`dispatch_pointer_events` の後）が `ReadyMenu` を作る → `spawn_local(show_task)` → `run_show` → `display`（`menu_shown`）→ `win32::show`（閉じるまで戻らない）→ `finish`（外の World を `try_borrow_mut` して動作を 1 回）。
- 土台: `Foundation::open(at, part)` は帳簿の答えで仕事を送るか結果入りの受け口を返す。「起動中」の仕事は送られて「使える」の後に処理される。結果は `pump` で受け口に置かれ、`PendingOutcome::take` で 1 回だけ取れる。汲む系 `pump` は `ReactorPumped` の組。
- `MenuPart` は 1 度に 1 つで、開く前の前面の窓を控えて記録するだけで前面は取らない。土台の窓は `WS_EX_NOACTIVATE`・`ShouldConstrainPopupsToWorkArea(false)`。
- 守る形: 計画は純粋な計算・表示 1 枚の旗は `InFlightGuard` の `Drop` だけが降ろす・テストは差し替え口（`to_screen`・表示の閉包）で OS を出さない・記録の語。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph AREKA[areka 本体]
        Trigger[menu trigger]
        Describe[menu describe]
        ReactorShow[menu reactor show]
        Win32[menu win32]
        Desk[MenuDesk]
        Shortcut[menu shortcut]
        ReactorDesk[reactor desk]
    end
    subgraph INPUT[areka-input]
        Hold[hold]
        Mouse[MouseWiring send]
    end
    subgraph REACTOR[areka-reactor]
        Api[api vocabulary]
        Foundation[Foundation]
        MenuPart[MenuPart]
        Host[XamlHost]
    end
    Trigger --> ReactorShow
    ReactorShow --> Describe
    ReactorShow --> ReactorDesk
    ReactorShow --> Trigger
    Trigger --> Win32
    ReactorShow --> Desk
    Trigger --> Desk
    ReactorShow --> Hold
    Trigger --> Hold
    Shortcut --> Hold
    Mouse --> Hold
    Describe --> Api
    ReactorDesk --> Foundation
    Foundation --> MenuPart
    MenuPart --> Host
```

**Architecture Integration**:
- 採る形: 案 C（写しと WinUI3 の段を新しいファイルへ・Win32 の段は今の `trigger.rs` のまま）。結果は系で汲む（`trial.rs` と同じ形）。
- 境界: `areka-reactor` は描いて結果を返すだけ（id の意味・項目名の出どころ・SHIORI を知らない）。`&` の読み解きは本体の写しが行い、記述には表示の文字とアクセスキーの 1 文字だけが渡る。
- 守る形: `plan.rs` の純粋な計算・`InFlightGuard` の寿命の作り・記録の語・テストの差し替え口・`unsafe` の置き場（本体のメニューの `unsafe` は `win32.rs` だけのまま）。
- 新しい部品の理由: `describe.rs`＝純粋な写しを決定論テストで固定するため／`reactor_show.rs`＝非同期の道を同期の Win32 の道（`trigger.rs`）と混ぜないため／`areka_input::hold`＝`areka-input` が本体を見ずに門を知るため。
- steering: 描くことだけ（`structure.md` の Reactor Crate）・失敗は黙らない（`logging.md`）・UI スレッドを塞がない・ファイルは 1,000 行の内。

**依存の向き（違反はレビューで誤りとして扱う）**: `areka-reactor`（api → bridge → ledger → foundation、reactor_thread は api と bindings だけ）／`areka-input`（hold は何も引かない・lib と click が hold を引く）／本体 `menu/`: `plan` ← `describe` ← `reactor_show` → `trigger`（`finish` の 2 つの半分と Win32 の起こし）。`trigger` は `reactor_show` の入口 `begin` を呼ぶ。`describe` は World も OS も触らない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| UI 部品 | WinUI3（Windows App Runtime 2.6.4 以上）`MenuFlyout`・`MenuFlyoutItem`・`ToggleMenuFlyoutItem`・`MenuFlyoutSubItem`・`MenuFlyoutSeparator` | メニューの描画・キーボード・アクセスキーの受け渡し・閉じ方 | 既存の土台の上。新しい依存なし |
| 束縛 | `windows-bindgen` 0.103（`tool-bindings`）・WinUI の winmd（リポジトリの写し） | 足す名前の束縛 | 指示書 `areka-reactor.txt` に名前を足して `cargo run -p tool-bindings` |
| 上流 | `windows-reactor` `=0.101.0` | reactor のスレッドとメッセージループ | 変えない |
| ECS | `bevy_ecs`（ワークスペースの版）・`wintf` の `Input` 段 | 結果を読む系 | 変えない |
| 逃げ道 | Win32 `TrackPopupMenuEx`（`menu/win32.rs`） | 「使えない」「失敗」のとき | 手を入れない |

## File Structure Plan

### Directory Structure
```
crates/areka-reactor/src/
├── api.rs                       # 記述の語彙を木の形へ（MenuEntry ほか・PopupBounds）
├── lib.rs                       # 足した型の再公開
├── bindings.rs                  # 生成物（作り直す）
└── reactor_thread/
    ├── menu.rs                  # 記述を MenuFlyout の木へ組む・収める範囲・テーマ・前面の取りと戻し
    ├── menu_tests.rs            # 純粋な補助（テーマの読み解き・戻すかの判定・アクセスキーの文字）
    └── host.rs                  # 収める範囲の切り替え・anchor のテーマの当て・テーマの読み
crates/tool-bindings/src/areka-reactor.txt  # 足す名前
crates/areka-input/src/
├── hold.rs                      # 新: 入力の門（門の取っ手・飲む印）
├── hold_tests.rs                # 新
└── lib.rs                       # pub mod hold・send_mouse と押しの受け手の門
crates/areka/src/menu/
├── describe.rs                  # 新: 計画から記述への写し・& の読み解き（純粋）
├── describe_tests.rs            # 新
├── reactor_show.rs              # 新: 分かれ道・開く・開いているメニュー・結果を読む系・逃げる道の記録
├── reactor_show_tests.rs        # 新
├── trigger.rs                   # 分かれ道へ渡す・finish の 2 分割・menu_shown の via・Win32 の道の門
├── mod.rs                       # MenuDesk の欄・系の登録・離しの門
├── shortcut.rs                  # キーの門
├── runtime_guide.rs             # 新: Windows App Runtime の案内（項目を足す条件・ダイアログの文言・ページを開く）
├── runtime_guide_tests.rs       # 新
└── plan.rs                      # 先頭に項目を 1 つ足す口（with_leading_item）
crates/areka/src/reactor/
├── mod.rs                       # ReactorPumped の再公開
├── trial.rs                     # 記述の型の追随・確かめの筋書き probe
└── env.rs                       # probe の読み解き
crates/areka/tests/
├── reactor_real_run.rs          # 前面の記録の欄の追随・probe の走り（P1〜P11）
├── reactor_real_run/            # 新: 2 本の実機の走りが #[path] で取り込む分け
│   ├── desktop.rs               # 共有の補助（門・窓の列挙・入力の送出・記録の控えと写し）
│   ├── probe.rs                 # probe の点ごとの測り
│   ├── probe_heading.rs         # 子 0 の使えない見出しが開かないかの測り
│   ├── probe_theme.rs           # 既定のアプリモードの切り替えの測り
│   └── probe_tests.rs・probe_theme_tests.rs  # 読みと答えの決めの純粋な試験
└── reactor_menu_real_run.rs     # 新: 右クリックからの実機の確かめ（在る道・無い道）
```

### Modified Files
- `crates/areka-reactor/src/api.rs` — `MenuDescription` を `entries: Vec<MenuEntry>`＋`bounds: PopupBounds` に。`MenuItemDescription` に `enabled`・`checked`、`label` を `MenuLabel` に。`MenuEntry`・`SubmenuDescription`・`MenuLabel`・`PopupBounds` を足す。
- `crates/areka-reactor/src/lib.rs` — 足した型の再公開の 1 行。
- `crates/areka-reactor/src/reactor_thread/menu.rs` — `build` を再帰にする。開くたびに収める範囲とテーマを当て、`SetForegroundWindow(host)` してから `ShowAt`。閉じたときに前面を戻すかを決めて戻す。記録の欄 `foreground_kept` を `foreground_taken`（開いた）・`foreground_restored`（閉じた）に変える。
- `crates/areka-reactor/src/reactor_thread/host.rs` — `XamlHost` に `set_popup_bounds(PopupBounds)`・`apply_app_theme()` を足す（源の取っ手を名で持つ）。土台の窓の手続きが外からの `WM_CLOSE` をアプリの窓へ回す（`forward_close`・`close_target`、決定論テストは `host_tests.rs`）。
- `crates/areka-reactor/src/{foundation_tests,lib_tests}.rs`・`reactor_thread/reactor_thread_tests.rs` — 記述の型の追随。
- `crates/tool-bindings/src/areka-reactor.txt` と `crates/areka-reactor/src/bindings.rs` — 下の「束縛に足す名前」。
- `crates/areka-input/src/lib.rs` — `pub mod hold;`・`send_mouse` の門・`on_char_pointer_pressed` の門（強制退避の判定の後）。
- `crates/areka/src/menu/trigger.rs` — `poll_menu_query` は `reactor_show::begin` へ渡す。`finish` を `record_result`（記録・選ばれた動作を引く）と `act`（預かりの捨て・窓の在否・動作）に分ける。`menu_shown` に `via`。`run_show` が表示の間だけ入力の門を閉じる。Win32 の起こし（`spawn_win32`）を関数に出す。
- `crates/areka/src/menu/mod.rs` — `MenuDesk` に `open: Option<OpenMenu>`・`fallback_warned: bool`・`spawn_win32: SpawnWin32`（テストの差し替え口）。`register_menu_poll` に `reactor_show::poll_menu_outcome` を足す。`on_char_release` の先頭で飲んだ離しを捨てる。
- `crates/areka/src/menu/shortcut.rs` — 門が閉じている間は近道を消費して何もしない。
- `crates/areka/src/reactor/mod.rs` — `ReactorPumped` を `pub(crate) use` に足す。
- `crates/areka/src/reactor/trial.rs`・`env.rs` — 記述の型の追随と筋書き `probe`。
- `crates/areka/tests/reactor_real_run.rs` — 前面の欄の追随（`pick` は「前面が戻る」を確かめる）と probe の走り。共有の補助と probe の測りは `crates/areka/tests/reactor_real_run/`（`desktop.rs`・`probe.rs`・`probe_heading.rs`・`probe_theme.rs` と試験 2 本）へ分け、`reactor_menu_real_run.rs` も `desktop.rs` を `#[path]` で取り込む。
- `crates/areka-session/src/readme/os_port.rs` — `init_com_for_shell` が成功を `bool` で返す（案内の作業ダイアログのスレッドが対の `CoUninitialize` を決めるため）。今の呼び手（`opener.rs`・`cli/help.rs`）は返り値を使わない。
- `tools/mouse-input.ps1` — 画面の写しを `CAPTUREBLT` 付きの `BitBlt` で取る（`CopyFromScreen` では層の窓の Win32 のメニューが写らない）。
- `crates/areka/src/menu/trigger_*_tests.rs` — `menu_shown` の `via`・Win32 の道の門。
- `crates/areka/src/menu/plan.rs` — `MenuPlan::with_leading_item(label, frame, action) -> MenuPlan`（先頭に項目と区切り線を足し、id は今の最大＋1）。並べ方（`build`）は変えない。
- `README.md`・`dist/README.txt` — メニューの見た目の 2 行と、Windows App Runtime の無い機械でのメニューの先頭の案内。
- 着地のとき（`/kiro-complete` の文書の段）: `.kiro/steering/tech.md`（205 行の「右クリックメニューは OS ネイティブ」）・`structure.md`（289・298・465 行）・`roadmap.md`（生きている決まり 6・windows-reactor の列の「emo2 の台詞で伝える」）・`popup-menu-shell-look` の brief（件 11・12 の書き返し）。

### 束縛に足す名前（`areka-reactor.txt`）
- WinUI: `MenuFlyoutSubItem` の既定の作り（winmd に `IMenuFlyoutSubItemFactory` は無い＝`CreateInstance` でなく既定の活性化の綴り。`tool-bindings` の実行で正しい名に直す）・`IMenuFlyoutSubItem::{get_Items, put_Text}`・`MenuFlyoutSeparator::CreateInstance`・`ToggleMenuFlyoutItem::CreateInstance`・`IToggleMenuFlyoutItem::put_IsChecked`・`Microsoft.UI.Xaml.Controls.IControl::put_IsEnabled`・`Microsoft.UI.Xaml.IUIElement::put_AccessKey`・`Microsoft.UI.Xaml.IFrameworkElement::put_RequestedTheme`・`Microsoft.UI.Xaml.ElementTheme::{Default, Light, Dark}`。
- Win32: `SetForegroundWindow`・`IsWindow`・`GetWindowThreadProcessId`・`RegGetValueW`・`HKEY_CURRENT_USER`・`RRF_RT_REG_DWORD`・`ERROR_FILE_NOT_FOUND`。
- Win32（土台の窓の閉じる知らせの回し・P8 の当て直し）: `EnumWindows`・`PostMessageW`・`SWP_NOMOVE`。
- 確かめの答えで要るときだけ足す: `FlyoutShowOptions`・`IFlyoutBase::ShowAtWithOptions`・`FlyoutShowMode`（P1・P5）・`SetWindowLongPtrW`・`GetWindowLongPtrW`・`GWL_EXSTYLE`・`SetFocus`（P1 の窓の旗とフォーカスの枝）・`MenuFlyout::put_MenuFlyoutPresenterStyle` か根の要素の `put_RequestedTheme`（P7）・`SWP_NOMOVE`（P8）、`IXamlRoot::{add_Changed, get_RasterizationScale}`（P6）。

## System Flows

### 開いてから動作まで（WinUI3 の道）

```mermaid
sequenceDiagram
    participant Poll as poll_menu_query
    participant Show as reactor_show
    participant F as Foundation
    participant RT as reactor thread
    participant Read as poll_menu_outcome
    participant Act as trigger act
    Poll->>Show: begin ReadyMenu
    Show->>Show: route by state
    Show->>F: open point and description
    Show->>Show: hold input and keep OpenMenu
    F->>RT: Job Open
    RT->>RT: bounds theme foreground ShowAt
    RT-->>F: PartOutcome on Closed
    Read->>F: take outcome after pump
    Read->>Act: Selected id or Dismissed
    Act->>Act: action once then drop guard and hold
```

- 開く前に `route` が土台の状態で道を決める（下の状態の図）。開いている間も主スレッドは刻みを回し、読む系は毎刻み「窓が消えたか」と「結果が届いたか」だけを見る。
- reactor のスレッドの中の順: `move_to(at)` → `set_popup_bounds` → `apply_app_theme` → 木を組む → `SetForegroundWindow(host)` → `ShowAt(anchor)`。閉じたら `Closed` で結果を決め、前面を戻すかを決めて戻し、結果を 1 回知らせる。

### 道の分かれ目

```mermaid
stateDiagram-v2
    [*] --> Route
    Route --> WinUi: Starting or Usable
    Route --> Win32: Unavailable or no desk
    Route --> Dropped: Stopped
    WinUi --> Acted: Selected or Dismissed
    WinUi --> Win32: Failed
    WinUi --> Win32: Unavailable after Starting
    WinUi --> Dropped: Stopped
    Win32 --> Acted: closed
    Acted --> [*]
    Dropped --> [*]
```

- `Failed` と、起動中に送った仕事への `Unavailable` は、同じ計画・同じ点で Win32 へ出し直す。Win32 へ移る前に窓が消えていたら出し直さず `menu_window_gone` で終える（持ち主の窓が無い）。
- どの道でも `InFlightGuard` は動作を終えるまで（Win32 へ移るときは Win32 のタスクへ移して）生き、`Dropped` で落ちる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 使えるとき WinUI3 で出す | ReactorShow・MenuPart | `begin`・`route`・`Foundation::open` | 開いてから動作まで |
| 1.2 | 同じ並び・順・名 | Describe | `describe` | — |
| 1.3 | 標準の見た目 | MenuPart | `build`（標準の部品だけ） | — |
| 1.4 | 既定のアプリモード | XamlHost | `apply_app_theme`・`theme_from` | — |
| 1.5 | DPI に合う文字 | MenuPart・XamlHost | P6 の枝 | — |
| 2.1 | サブメニュー | Describe・MenuPart | `MenuEntry::Submenu`・`MenuFlyoutSubItem` | — |
| 2.2 | 区切り線 | Describe・MenuPart | `MenuEntry::Separator` | — |
| 2.3 | チェック | Describe・MenuPart | `checked`・`ToggleMenuFlyoutItem` | — |
| 2.4 | 使えない項目と見出し | Describe・MenuPart | `enabled`・`IControl::put_IsEnabled` | — |
| 2.5 | アクセスキー | Describe・MenuPart | `parse_label`・`MenuLabel::access_key`・`put_AccessKey` | — |
| 2.6 | `&&` | Describe | `parse_label` | — |
| 2.7 | 押した後の動きを 1 回 | ReactorShow・Trigger | `poll_menu_outcome`・`record_result`・`act` | 開いてから動作まで |
| 2.8 | id をそのまま運ぶ | Describe | `ItemId(plan id)` | — |
| 3.1 | 離した点に左上 | ReactorShow・MenuPart | `Foundation::open(point)`・`BottomEdgeAlignedLeft` | — |
| 3.2 | 画面の中・タスクバーに隠れない | MenuPart・XamlHost | `PopupBounds::WorkArea`・`set_popup_bounds` | — |
| 3.3 | DPI の違う画面 | MenuPart | P6 の枝 | — |
| 3.4 | 手前に出る | MenuPart・XamlHost | 土台の窓の `HWND_TOPMOST`・P8 の枝 | — |
| 3.5 | 収める範囲を開くたびに選ぶ | Api・ReactorShow | `MenuDescription::bounds` | — |
| 4.1 | 外を押して閉じる | MenuPart | WinUI3 の軽い閉じ（P2） | — |
| 4.2 | 押しとキーを SHIORI へ届けない | Hold・Mouse・Desk・Shortcut | `hold::engage`・`send_mouse`・`take_swallowed_release`・`on_ghost_key_down` | — |
| 4.3 | Esc | MenuPart | WinUI3 の標準（P1） | — |
| 4.4 | 別のアプリへ移って閉じる | MenuPart | 前面を取る形の非活性化（P3） | — |
| 4.5 | 矢印と Enter | MenuPart | `SetForegroundWindow(host)`（P1） | — |
| 4.6 | 前面を戻す | MenuPart | `restore_wanted`・`SetForegroundWindow(before)` | — |
| 4.7 | 何も残さない | MenuPart・XamlHost | 不透明度 0・`WS_EX_TRANSPARENT`・前面を戻す | — |
| 4.8 | 重なりの順を変えない | MenuPart | 前面の戻し（P11） | — |
| 5.1 | 刻みを止めない | ReactorShow | 系で汲む | 開いてから動作まで |
| 5.2 | 印は動作まで | ReactorShow・Trigger | `OpenMenu.ready.guard`・Win32 のタスクへ移す | 道の分かれ目 |
| 5.3 | 表示中の離しを無視 | Trigger・Desk | `in_flight`・`menu_release_ignored` | — |
| 5.4 | 右ダブルクリックの預かり | Trigger | `act`（取り出して捨てる）・`decide` | — |
| 5.5 | 窓が無くなっていた | Trigger | `act` の `menu_window_gone` | — |
| 5.6 | 開いている間に窓が閉じた | ReactorShow | `poll_menu_outcome` → `Foundation::close` | — |
| 5.7 | 終了で閉じる・待たない | ReactorShow | `Outcome::Stopped` → 落とす | 道の分かれ目 |
| 6.1 | 使えない→Win32 | ReactorShow・Trigger | `route`・`spawn_win32` | 道の分かれ目 |
| 6.2 | 起動中→待つ | ReactorShow | `route`（Starting は送る）・帳簿の答え | 道の分かれ目 |
| 6.3 | 失敗→記録して Win32 | ReactorShow | `outcome_step(Failed)`・`menu_display_failed` | 道の分かれ目 |
| 6.4 | 止まった→何もしない | ReactorShow | `route`・`outcome_step(Stopped)` | 道の分かれ目 |
| 6.5 | 伝えない | ReactorShow | 記録だけ（`menu_fallback`） | — |
| 6.6 | 同じ並び・動き | Describe・Trigger | 同じ計画と `act` | — |
| 7.1 | 記録の語を保つ | Trigger | `record_result`・`log_shown` | — |
| 7.2 | `menu_shown` に出し方 | Trigger・ReactorShow | `via` の欄 | — |
| 7.3 | 逃げた理由・初回 warn | ReactorShow | `record_fallback`・`fallback_warned` | — |
| 7.4 | 失敗を `menu_display_failed` | ReactorShow | `error!`（`via=winui3`・`detail`） | — |
| 7.5 | 閉じた結果の記録 | Trigger | `record_result` | — |
| 8.1 | 公開の語彙 | Api | `MenuDescription` ほか | — |
| 8.2 | 描くことだけ | Api・MenuPart | `&` の読み解きは本体 | — |
| 8.3 | 並び・動きを変えない | Describe・Trigger | `plan.rs`・`*_frame.rs` に触れない | — |
| 8.4 | Win32 を外さない | Trigger | `win32.rs` に触れない・分かれ道だけ | — |
| 8.5 | 席・スコープ・点だけで動く | ReactorShow・Describe | `MenuRequest` の使う欄の決め | — |
| 9.1 | 決定論テスト | 全部 | 下の Testing Strategy | — |
| 9.2 | 全体テストで出さない | ReactorShow・Trigger | 差し替え口・土台の無い World | — |
| 9.3 | 在る机の実機 | Probe・E2E | `reactor_menu_real_run.rs` | — |
| 9.4 | 無い道の実機 | E2E | `AREKA_REACTOR_RUNTIME=absent` | — |
| 9.5 | 件 11・12 の書き返し | 文書 | `popup-menu-shell-look` の brief | — |
| 9.6 | 説明書 | 文書 | `README.md`・`dist/README.txt` | — |
| 10.1・10.2 | 案内を足す条件 | RuntimeGuide・ReactorShow | `guide_wanted(&FallbackReason)`・`with_leading_item` | 道の分かれ目 |
| 10.3 | ほかの項目を変えない | Plan | `with_leading_item`（id は最大＋1） | — |
| 10.4 | ダイアログの文言 | RuntimeGuide | `guide_text(&UnavailableReason)` | — |
| 10.5 | UI スレッドの外 | RuntimeGuide | 専用のスレッド `runtime-guide` | — |
| 10.6・10.7 | ページを開く・失敗の記録 | RuntimeGuide | `areka_session` の OS の開く口・`runtime_guide_open_failed` | — |
| 10.8 | 抑える設定 | RuntimeGuide | `alert::suppressed()` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| MenuVocabulary（`api.rs`） | areka-reactor 公開の型 | 描くものの木と収める範囲 | 2.1〜2.6, 2.8, 3.5, 8.1, 8.2 | なし | State |
| MenuPart（`menu.rs`） | reactor のスレッド | 記述を `MenuFlyout` に組んで出し、結果を 1 回返す | 1.1, 1.3, 1.5, 2.1〜2.5, 3.1〜3.4, 4.1, 4.3〜4.8 | XamlHost (P0)・束縛 (P0) | Service |
| XamlHost（`host.rs`） | reactor のスレッド | 範囲とテーマを開くたびに当てる | 1.4, 3.2, 4.7 | 束縛 (P0) | Service |
| Hold（`areka-input` `hold.rs`） | 入力 | 開いている間の押し・キー・知らせの門 | 4.2 | なし | State |
| Describe（`menu/describe.rs`） | 本体・純粋 | 計画→記述・`&` の読み解き | 1.2, 2.1〜2.6, 2.8, 6.6, 8.2, 8.3 | MenuVocabulary (P0)・`plan` (P0) | Service |
| ReactorShow（`menu/reactor_show.rs`） | 本体・系 | 分かれ道・開く・結果を読む・逃げる | 1.1, 2.7, 5.1, 5.2, 5.6, 5.7, 6.1〜6.5, 7.2〜7.4, 8.5 | ReactorDesk (P0)・Trigger (P0)・Hold (P1) | Service・State |
| Trigger（`menu/trigger.rs`） | 本体 | Win32 の道・閉じた後の記録と動作の共通の半分 | 2.7, 5.2〜5.5, 6.1, 6.3, 7.1, 7.2, 7.5, 8.4 | `win32` (P0)・Hold (P1) | Service |
| MenuDesk と門（`menu/mod.rs`・`shortcut.rs`） | 本体 | 開いているメニューの置き場・系の登録・離しとキーの門 | 4.2, 5.3 | Hold (P1) | State |
| Probe と実機（`reactor/trial.rs`・`env.rs`・`tests/*real_run.rs`） | 確かめ | P1〜P11 と右クリックからの確かめ | 9.3, 9.4, 9.5 | real-run-kit (P1) | Batch |

### areka-reactor

#### MenuVocabulary（`crates/areka-reactor/src/api.rs`）

| Field | Detail |
|-------|--------|
| Intent | 描くものの木（項目・サブメニュー・区切り線・チェック・使えない印・アクセスキー）と収める範囲を、どの呼び手（右クリック・トレイ）も使える公開の形で持つ |
| Requirements | 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.8, 3.5, 8.1, 8.2 |

**Contracts**: State [x]

```rust
pub struct MenuDescription {
    pub entries: Vec<MenuEntry>,
    pub bounds: PopupBounds,
}

pub enum MenuEntry {
    Item(MenuItemDescription),
    Submenu(SubmenuDescription),
    Separator,
}

pub struct MenuItemDescription {
    pub id: ItemId,
    pub label: MenuLabel,
    pub enabled: bool,
    pub checked: bool,
}

pub struct SubmenuDescription {
    pub label: MenuLabel,
    pub enabled: bool,
    pub entries: Vec<MenuEntry>,
}

/// 表示の文字（`&` の綴りを含まない）とアクセスキーの 1 文字。
pub struct MenuLabel {
    pub text: String,
    pub access_key: Option<char>,
}

/// 収める範囲。
pub enum PopupBounds {
    /// 作業域（タスクバーを除く）。
    WorkArea,
    /// 画面全体。
    Monitor,
}
```
- 全部 `Debug, Clone, PartialEq, Eq`。`ItemId`・`ScreenPoint`・`Outcome`・`Foundation::open(at, PartDescription)` は変えない。
- Invariants: id の一意は呼び手の責め（土台は解釈しない）。`entries` が空なら `Outcome::Failed`（今と同じ）。子 0 の `Submenu` は許す（`enabled=false` で出る）。
- `MenuLabel.text` は Win32 の `&` の綴りを持たない。土台は `text` をそのまま `put_Text` に、`access_key` を 1 文字の文字列にして `put_AccessKey` に渡す。

#### MenuPart（`crates/areka-reactor/src/reactor_thread/menu.rs`）

| Field | Detail |
|-------|--------|
| Intent | 記述を `MenuFlyout` の木に組み、範囲・テーマ・前面を整えて出し、閉じたら前面を戻して結果を 1 回返す |
| Requirements | 1.1, 1.3, 1.5, 2.1, 2.2, 2.3, 2.4, 2.5, 3.1, 3.2, 3.3, 3.4, 4.1, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8 |

**Responsibilities & Constraints**
- 組み方（再帰）: `Item` → `checked` なら `ToggleMenuFlyoutItem`（`IsChecked=true`）、でなければ `MenuFlyoutItem`。`Text`・`IsEnabled`・`AccessKey`（在れば）・`Click`→`Verdict::pick`。`Submenu` → `MenuFlyoutSubItem`（`Text`・`IsEnabled`・`AccessKey`・子を同じ関数で `Items` へ）。`Separator` → `MenuFlyoutSeparator`。上流の `build_menu_items` と同じ形。
- 開く順: `move_to(at)` → `host.set_popup_bounds(menu.bounds)` → `host.apply_app_theme()` → 組む → 前面の控え（`GetForegroundWindow`）→ `SetForegroundWindow(host)`（断られても続けて記録だけ）→ `ShowAt(anchor)`。置き方は今の `BottomEdgeAlignedLeft`＋`ShouldConstrainToRootBounds(false)`。
- 閉じたとき（`on_closed`・`retire_shown`）: `restore_wanted(before, now_is_reactor_window)` が真なら `SetForegroundWindow(before)`。`now_is_reactor_window` は今の前面の窓が null か、このスレッドの窓（`GetWindowThreadProcessId` が自分のスレッド）か。
- 1 度に 1 つ・`Verdict`・`fail` の形・`reactor_job_failed` の記録は今のまま。
- 記録: `reactor_part_opened` の `foreground_kept` を `foreground_taken`（土台の窓が前面になったか）に、`reactor_part_closed` の `foreground_kept` を `foreground_restored`（戻したか・戻さなかった理由）に変える（`debug!` のまま）。

**Dependencies**
- Inbound: `reactor_thread/mod.rs` の `run_job` — 開く・閉じる（P0）
- Outbound: XamlHost — 範囲・テーマ・anchor（P0）
- External: WinUI3 の `MenuFlyout` 系・Win32 の前面の API（P0）

**Contracts**: Service [x]

```rust
impl MenuPart {
    pub(super) fn open(&self, host: &XamlHost, ticket: Ticket, at: ScreenPoint, menu: &MenuDescription);
    pub(super) fn close(&self, ticket: Ticket);
}
/// 閉じた後に前面を戻すか（純粋）。
fn restore_wanted(before: HWND, now_is_reactor_window: bool) -> bool;
```
- Preconditions: reactor のスレッドの上・土台の窓が在る。
- Postconditions: 結果を `report` でちょうど 1 回。閉じた後、前面が reactor のスレッドの窓に残っていれば開く前の窓へ戻っている（その窓が既に無ければ戻さない）。
- Invariants: `PARTS` を借りたまま `ShowAt`・`Hide`・`SetForegroundWindow` を呼ばない（同期で `Opened`／`Closed` が来うる）。

**Implementation Notes**
- Integration: 確かめの答えで足す枝（下の「実装の最初の確かめ」）: P1 でキーが届かなければ `FlyoutShowOptions{ShowMode=Standard}` の `ShowAt` へ／P6 で倍率が古ければ `XamlRoot.Changed` を待ってから `ShowAt`／P8 は `Opened` で `thread_popups` の窓へ `HWND_TOPMOST` を 1 回当て直す（開いた後の出し直しは覆わない）／P10 で `Closed` が `Click` より先なら結果の決めを `DispatcherQueue::TryEnqueue` で 1 回遅らせる。
- Validation: 純粋な補助（`restore_wanted`・アクセスキーの文字列化）は `menu_tests.rs`。
- Risks: 前面を取ることでキャラクターの窓に `WM_ACTIVATE(WA_INACTIVE)` が届く（wintf の沈みの観測は読むだけ・ドラッグは取り消される）。P11 で重なりの順を確かめる。

#### XamlHost（`crates/areka-reactor/src/reactor_thread/host.rs`）

| Field | Detail |
|-------|--------|
| Intent | 開くたびに、ポップアップを収める範囲と anchor の色を当てる |
| Requirements | 1.4, 3.2, 4.7 |

**Contracts**: Service [x]

```rust
impl XamlHost {
    /// WorkArea なら ShouldConstrainPopupsToWorkArea(true)、Monitor なら false。
    pub(super) fn set_popup_bounds(&self, bounds: PopupBounds) -> windows_core::Result<()>;
    /// AppsUseLightTheme を読み、anchor の RequestedTheme を当てる。読めなければ Default のまま進める。
    pub(super) fn apply_app_theme(&self);
}
/// AppsUseLightTheme の読みの答え（純粋）: 0→Dark・それ以外→Light・値が無い→Default・失敗→Default。
fn theme_from(status: u32, value: u32) -> ElementTheme;
```
- `set_popup_bounds` の失敗は組み立ての失敗として `fail`（`Failed`）へ。`apply_app_theme` の読みの失敗は `warn!`（`reactor_theme_unreadable`）を残して `Default` で進める（色が合わないだけでメニューは出せる）。
- 外からの閉じる知らせの回し: 土台の窓の手続きは外からの `WM_CLOSE`（`/F` の無い `taskkill`・Restart Manager）で窓を壊さず、`forward_close` でアプリの窓へ回す。`taskkill` はプロセスの窓の 1 つへ送り、メニューを開くと土台の窓が最前面の帯の一番上に上がるので、捨てるとアプリが終わらない。`forward_close` は `EnumWindows` でこのプロセスの最上位の窓を Z の順に集め、`close_target`（純粋）が reactor のスレッドの外で見えている一番上の窓を選び、`PostMessageW(WM_CLOSE)` を送る。送れたら `reactor_close_forwarded`（info）、先が無い・送れなかったら `reactor_close_not_forwarded`（warn）を残す。土台の窓の寿命は今までどおり reactor の停止だけが決める。
  - 既知の限り: `close_target` は reactor のスレッドの外で見えている一番上の窓を取るので、そこがゴーストの窓でない窓（自分のスレッドで出す Windows App Runtime の案内の作業ダイアログ・wintf のツールチップなど）だと、`WM_CLOSE` はその窓へ届いてアプリは終わらない（`reactor_close_forwarded` の記録は残る）。直すなら、メニューを開いたときに控える前面の窓（前面を戻す先）を回す先に優先する。
- 生成の作りは変えない（`ShouldConstrainPopupsToWorkArea(false)` の初期値は残し、開くたびに上書き）。ただし P1 の枝 ⑵ を選んだときは、開いている間だけ拡張の旗（`WS_EX_NOACTIVATE`・`WS_EX_TRANSPARENT`）を外して閉じたら戻す口を足す（窓の作りの違いが上流の手本との唯一の差のため）。

### areka-input

#### Hold（`crates/areka-input/src/hold.rs`）

| Field | Detail |
|-------|--------|
| Intent | メニューが開いている間、キャラクターの窓への押し・キー・マウスの知らせを SHIORI へ届けない門 |
| Requirements | 4.2 |

**Contracts**: State [x]

```rust
/// 門を閉じる取っ手。落とすと門が開く（飲む印は残す）。
pub struct HoldGuard { /* !Send */ }
pub fn engage() -> HoldGuard;
pub fn is_held() -> bool;
/// 押しの受け手から呼ぶ。門が閉じていれば押された釦を飲む印に足して true。
/// 開いていれば押された釦の飲む印を消して false。
pub fn note_press(state: &PointerState) -> bool;
/// 離しの受け手から呼ぶ。離された釦に飲む印があれば消して true（この離しは捨てる）。
pub fn take_swallowed_release(state: &PointerState) -> bool;
```
- State model: UI スレッドの局所の値（`thread_local!` の `Cell<bool>` と釦 5 つの印）。触るのは UI スレッドだけ。`engage` は閉じている門へ呼ばない（`debug_assert!`・メニューは 1 つ）。
- 門の当て場所:
  - `MouseWiring::send_mouse`: 閉じていれば送らず `trace!`（`mouse_held_by_menu`・種別）して `false`。移動・出入り・ホイール・クリック・ダブルクリック・ドラッグの全部が通る出口。
  - `on_char_pointer_pressed`: 強制退避（Ctrl+Shift+左ダブルクリック）の判定の後で `note_press` が真なら控えを作らず預かりもせず `true` を返す（強制退避は門の外に残す）。
  - 本体の `menu/mod.rs` の `on_char_release`: 先頭で `take_swallowed_release` が真なら、クリックの判定もメニューの引き金も呼ばない。
  - 本体の `menu/shortcut.rs` の `on_ghost_key_down`: 近道の組み合わせで `is_held()` なら消費して何もしない（`position_shortcut_ignored`・`reason=menu_open`）。
- 根拠: 今の Win32 のメニューは開いている間マウスを捕まえ、キャラクターの窓に移動も押しも届かない。全部の知らせを止めるのが今と同じ（OPEN QUESTION 4）。

### areka 本体 `menu/`

#### Describe（`crates/areka/src/menu/describe.rs`）

| Field | Detail |
|-------|--------|
| Intent | 計画（`PlanEntry`）を記述へ写し、項目名の Win32 の `&` の綴りを表示の文字とアクセスキーに読み解く（純粋） |
| Requirements | 1.2, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.8, 6.6, 8.2, 8.3 |

**Contracts**: Service [x]

```rust
pub(crate) fn describe(entries: &[PlanEntry], bounds: PopupBounds) -> MenuDescription;
pub(crate) fn parse_label(win32_text: &str) -> MenuLabel;
```
- `describe`: 要素ごとに 1 対 1（`Item{id}`→`ItemId(id)`・`enabled`・`checked` はそのまま・`Submenu` は子へ再帰・`Separator`）。順を変えず、足しも引きもしない。
- `parse_label` の規則: `&&`→文字の `&`。`&` の後の 1 文字はその文字として表示し、**最初の 1 つだけ**をアクセスキーにする（大文字にそろえる）。2 つ目からの `&X` は `X` として表示しキーにしない。末尾の `&` は捨てる。例: `"&Ghost"`→(`"Ghost"`, `Some('G')`)・`"A&&B"`→(`"A&B"`, `None`)・`"&&&X"`→(`"&X"`, `Some('X')`)・`"終了(&Q)"`→(`"終了(Q)"`, `Some('Q')`)。
- 根拠: 計画の項目名は Win32 の綴り（SHIORI のリソースは `&` を素通し・既定名は `escape_ampersand` 済み）。読み解きを本体に置くと、`areka-reactor` は Win32 の綴りを知らずに済み、トレイも同じ写しを使える。

#### ReactorShow（`crates/areka/src/menu/reactor_show.rs`）

| Field | Detail |
|-------|--------|
| Intent | 右クリックメニューを WinUI3 で出すか Win32 で出すかを決め、WinUI3 なら開いて結果を毎刻み読み、届いた結果で動作するか Win32 へ逃げる |
| Requirements | 1.1, 2.7, 3.5, 5.1, 5.2, 5.6, 5.7, 6.1, 6.2, 6.3, 6.4, 6.5, 7.2, 7.3, 7.4, 8.5 |

**Dependencies**
- Inbound: `trigger::poll_menu_query` — 計画のできた `ReadyMenu`（P0）
- Outbound: `ReactorDesk::foundation()`（P0）・`describe`（P0）・`trigger::{record_result, act, log_shown}`（P0）・`MenuDesk::spawn_win32`（P0）・`areka_input::hold`（P1）

**Contracts**: Service [x] / State [x]

```rust
/// 開く前の道（純粋）。
pub(crate) enum Route { WinUi, Win32(FallbackReason), Drop }
pub(crate) fn route(state: Option<&FoundationState>) -> Route;
// None（土台の資源が無い）→ Win32(NoReactorDesk)・Starting|Usable → WinUi
// Unavailable(r) → Win32(Unavailable(r))・Stopped → Drop

pub(crate) enum FallbackReason {
    Unavailable(UnavailableReason),
    DisplayFailed,
    NoReactorDesk,
}

/// 届いた結果の道（純粋）。
pub(crate) enum OutcomeStep { Closed(Option<u32>), Fallback(FallbackReason), Drop }
pub(crate) fn outcome_step(outcome: &Outcome) -> OutcomeStep;
// Selected(id)→Closed(Some(id.0))・Dismissed→Closed(None)・Failed→Fallback(DisplayFailed)
// Unavailable(r)→Fallback(Unavailable(r))・Stopped→Drop

/// 計画のできたメニューを道に乗せる（poll_menu_query から）。
pub(crate) fn begin(world: &mut World, ready: ReadyMenu);
/// 毎刻みの系（Input 段・ReactorPumped と poll_menu_query の後）。
pub(crate) fn poll_menu_outcome(world: &mut World);

/// 開いているメニュー（MenuDesk に高々 1 つ）。
pub(crate) struct OpenMenu {
    ready: ReadyMenu,            // 要求・計画・InFlightGuard
    source: OutcomeSource,
    close_sent: bool,
    hold: Option<HoldGuard>,     // 起動中に送ったときは「使える」を見るまで None
}
pub(crate) enum OutcomeSource {
    Reactor(PendingOutcome),
    #[cfg(test)]
    Fake(Rc<RefCell<FakeOutcome>>),   // 結果を置く・close の回数を数える
}
```
- `begin`: `route(ReactorDesk の状態)` →
  - `WinUi`: `describe(&plan.entries, PopupBounds::WorkArea)`・`Foundation::open(ScreenPoint(screen_pos), PartDescription::Menu(..))`・`log_shown(scope, items, Via::WinUi3)`・`MenuDesk.open = Some(OpenMenu)`。入力の門は、土台が「使える」状態で送ったときだけここで取る（`hold::engage()`）。「起動中」に送ったときは門を取らずに置き、`poll_menu_outcome` が土台の「使える」を見た最初の刻みで取る（メニューが見えない間はキャラクターへの押しを止めない＝要件 4.2 は開いている間だけ）。
  - `Win32(reason)`: `record_fallback` → `(desk.spawn_win32)(world, ready)`。
  - `Drop`: `ready` を落とす（旗が降りる）。
- `poll_menu_outcome`（`MenuDesk.open` が無ければ最初の判定で戻る）:
  1. 門をまだ取っていなければ、土台が「使える」なら取る（起動中に送った仕事）。
  2. 窓（`request.entity` の `WindowHandle`）が無く `close_sent` でなければ、`Foundation::close` を送り `close_sent = true`（5.6）。
  3. `source.take()` が `None` なら戻る。
  4. `OpenMenu` を取り出し、`outcome_step` で分ける:
     - `Closed(r)`: `record_result(scope, &plan, Ok(r))` → `act(world, &request, selected)`（窓が無ければ `menu_window_gone`）→ 落として旗と門が開く。
     - `Fallback(DisplayFailed)`: `error!(menu_display_failed, via=winui3, detail)` → 下の Win32 へ。
     - `Fallback(Unavailable(r))`: 下の Win32 へ。
     - Win32 へ: 窓が無ければ `menu_window_gone`（`debug!`）を残して出し直さずに終える（Win32 の持ち主が無い・`act` は選ばれていないと窓を見ないので、ここで記録する）。在れば `record_fallback` → `OpenMenu` を落として門を開けてから `(desk.spawn_win32)(world, ready)`（Win32 の道は `run_show` で自分の門を閉じる）。
     - `Drop`: 何もせず落とす（5.7・6.4）。
- `record_fallback(desk, scope, reason)`: `menu_fallback`（`scope`・`reason`）を、`fallback_warned` が偽なら `warn!` で出して真にする・真なら `debug!`（7.3）。
- 使う欄の決め（8.5）: `describe`・`route`・`outcome_step`・`begin` の開く仕事は `scope`・`seat`・`screen_pos` と計画だけを使う。`entity` は窓の見張り（5.5・5.6）、`hwnd` は Win32 の持ち主にだけ使う。
- Preconditions: `begin` は `in_flight` が立ち `MenuDesk.open` が空のときだけ呼ばれる（旗が 1 つを保つ）。
- Postconditions: どの道でも動作は高々 1 回、旗は動作の後に降りる、門は結果を読んだ後に開く。

**Implementation Notes**
- Integration: `register_menu_poll` に `reactor_show::poll_menu_outcome.after(ReactorPumped).after(trigger::poll_menu_query)` を足す（同じ刻みで、帳簿が即答した「使えない」も読める）。`TickWaker` は足さない（結果は reactor のスレッドの知らせで刻みが起きる）。
- Validation: `route`・`outcome_step` は純粋なテスト。World を通すテストは `OutcomeSource::Fake` と `spawn_win32` の差し替え口で、OS のメニューを出さない。
- Risks: 「起動中」の間に送った仕事は、門を取らないまま最長 `START_LIMIT`（10 秒）待つ。その間のキャラクターへの押しは今までどおり SHIORI へ届く（メニューはまだ見えない）。

#### Trigger の変え方（`crates/areka/src/menu/trigger.rs`）

| Field | Detail |
|-------|--------|
| Intent | Win32 の道を今のまま保ち、閉じた後の仕事を両方の道が使える 2 つの半分に分ける |
| Requirements | 2.7, 5.2, 5.3, 5.4, 5.5, 6.1, 6.3, 7.1, 7.2, 7.5, 8.4 |

**Contracts**: Service [x]

```rust
pub(crate) enum Via { WinUi3, Win32 }
/// menu_shown（info!・scope・items・via）。
pub(crate) fn log_shown(scope: u32, items: usize, via: Via);
/// 結果の記録（menu_build_failed・menu_display_failed・menu_dismissed・menu_selected・
/// menu_selected_unknown_id）と、選ばれた動作の引き当て。今の finish の前半そのまま。
pub(crate) fn record_result(scope: u32, plan: &MenuPlan, outcome: ShowResult) -> Option<(u32, MenuAction)>;
/// 預かりの捨て → 選ばれていなければ終わり → 窓が無ければ menu_window_gone → 動作。今の finish の後半そのまま。
pub(crate) fn act(world: &mut World, request: &MenuRequest, selected: Option<(u32, MenuAction)>);
/// Win32 の道を実行器のタスクで起こす（今の poll_menu_query の後半）。MenuDesk の既定の spawn_win32。
pub(crate) fn spawn_win32(world: &mut World, ready: ReadyMenu);
```
- `poll_menu_query` は `poll_once` の後に `reactor_show::begin(world, ready)` を呼ぶだけになる。
- `run_show` は `display` の前に `hold::engage()` を取り、`finish` の後で落とす。`display` は `log_shown(.., Via::Win32)` を使う。`finish`（Win32 の道）は `record_result` → 外の World を借りる → `act` の順で、記録の語・水準・`menu_world_unavailable` の道は変えない。
- `ReadyMenu`・`MenuRequest` の形は変えない（`ReadyMenu` の欄を `reactor_show` から動かせるよう `pub(crate)` にする）。

#### MenuDesk と門（`crates/areka/src/menu/mod.rs`・`shortcut.rs`）

| Field | Detail |
|-------|--------|
| Intent | 開いているメニューと逃げた記録の印を机に持ち、系を登録し、離しとキーの門を当てる |
| Requirements | 4.2, 5.3, 7.3 |

**Contracts**: State [x]

```rust
pub(crate) type SpawnWin32 = fn(&mut World, ReadyMenu);

pub(crate) struct MenuDesk {
    in_flight: Rc<Cell<bool>>,
    pending: Option<PendingQuery>,
    to_screen: ToScreen,
    open: Option<OpenMenu>,        // 新
    fallback_warned: bool,         // 新（その起動で最初の逃げを warn にしたか）
    spawn_win32: SpawnWin32,       // 新（本番は trigger::spawn_win32・テストは記録するだけの関数）
}
```
- 机はプロセスに 1 つ。トレイから開くメニューも同じ机の `in_flight` と `open` に乗る（1 つに数える）。
- `on_char_release`: 先頭で `areka_input::hold::take_swallowed_release(state)` が真なら `false` で戻る（`trace!`・`menu_release_ignored`・`reason=swallowed_by_menu`）。
- テストの差し替え口 `use_spawn_win32_for_test` を `use_to_screen_for_test` と同じ形で足す。

#### RuntimeGuide（`crates/areka/src/menu/runtime_guide.rs`）

| Field | Detail |
|-------|--------|
| Intent | Windows App Runtime の無い（版が古い）機械の Win32 のメニューの先頭に案内の項目を足し、選ばれたらダイアログで知らせてダウンロードのページを開く |
| Requirements | 10.1, 10.2, 10.3, 10.4, 10.5, 10.6, 10.7, 10.8 |

**Contracts**: Service [x]

```rust
/// 逃げた理由が案内を要するか（純粋）: Unavailable(RuntimeMissing | RuntimeTooOld) だけ真。
pub(crate) fn guide_wanted(reason: &FallbackReason) -> bool;
/// ダイアログの題と本文（純粋）。
pub(crate) fn guide_text(reason: &UnavailableReason) -> (String, String);
/// 計画の先頭に案内の項目を足す（guide_wanted が真のときだけ ReactorShow が呼ぶ）。
pub(crate) fn add_guide(plan: MenuPlan, reason: UnavailableReason) -> MenuPlan;
```
- 足す所: `reactor_show` が Win32 へ逃げる直前（`begin` の `Win32(reason)`・`poll_menu_outcome` の `Fallback(Unavailable(r))`）。`ReadyMenu.plan` を `add_guide` で差し替えてから `spawn_win32`。WinUI3 の道と、ほかの理由の逃げでは足さない。
- 項目名は `Windows App Runtime のご案内...`（Win32 の綴り・`&` 無し）。動作（`MenuAction`）は World を触らず、専用のスレッド `runtime-guide` を起こして `areka_session::alert::ask_yes_no(題, 本文, alert::suppressed())` を出し、「はい」なら `areka_session` の OS の開く口（説明書を開く `ShellExecuteEx` の口・COM の初期化つき）で下の URL を開く。開けなければ `runtime_guide_open_failed`（`error!`）。新しい束縛は足さない（ウェーブ C40 の約束）。
- URL: `https://learn.microsoft.com/windows/apps/windows-app-sdk/downloads`（Microsoft の公式のダウンロードのページ・開く人の言語に合わせて切り替わる・版が上がっても変わらない）。定数 1 つ。
- 文言は下の「案内のダイアログの文言」のとおり（`guide_text` の決定論テストで固定する）。

**案内のダイアログの文言**（設計討議で確定・Claudia の口調・ボタンはタスクダイアログの標準の「はい」「いいえ」）

- 項目名: `Windows App Runtime のご案内...`（上の項目名の綴りもこれに合わせる）
- 無いとき（`RuntimeMissing`）:
  - 題: `Windows App Runtime が入っておりませんわ`
  - 本文の 1 段目: `あら、このパソコンには Windows App Runtime が入っておりませんのね。ですから右クリックメニューは、ひとまず簡易表示でお出ししておりますわ。`
- 版が足りないとき（`RuntimeTooOld { found }`・`{found}` は見つけた版 `a.b.c`）:
  - 題: `Windows App Runtime の版が古うございますわ`
  - 本文の 1 段目: `あら、このパソコンの Windows App Runtime（{found}）は、少々古うございますわね。ですから右クリックメニューは、ひとまず簡易表示でお出ししておりますわ。`
- 本文の 2 段目から（両方で同じ・`{required}` は `REQUIRED_RUNTIME` の `a.b.c`＝今は 2.6.4）:
  ```
  Windows App Runtime（{required} 以上）を入れていただければ、メニューは Windows 11 らしい装いになって、設定の画面なども使えるようになりますの。入れた後は、areka を起動し直してくださいましね。

  ダウンロードのページ（Microsoft）をお開きになりますこと？
  ページでは、お使いのパソコンに合う「Windows App Runtime」のインストーラー（ふつうは x64）をお選びなさいな。

  ……べ、別に、入れてほしくて申し上げているわけではありませんのよ？
  ```
- 段の間は空行 1 つ。

### 確かめ

#### Probe と実機（`reactor/trial.rs`・`env.rs`・`tests/reactor_real_run.rs`・`tests/reactor_menu_real_run.rs`）

| Field | Detail |
|-------|--------|
| Intent | 実装の最初に実機でしか分からない点を短く確かめ、着地の前に右クリックからの道を記録と画面で示す |
| Requirements | 9.3, 9.4, 9.5 |

**Contracts**: Batch [x]

- Trigger: 開発者の机で `AREKA_REACTOR_REAL_RUN` を立て、排他テストの机を取って回す（`--test-threads=1`）。全体テストでは環境変数が無いので即 return する。
- 筋書き `probe`（`AREKA_REACTOR_TRIAL=probe:x,y`）: 全部の語彙（項目・チェック・使えない項目・子 0 の使えない見出し・サブメニュー・区切り線・アクセスキー）を持つ記述を点に開き、結果を `reactor_trial_outcome` で残す。走りの側が `SendInput`（矢印・Enter・Esc・Alt と文字・外の押し・Alt+Tab）と窓の列挙・`GetForegroundWindow`・画面の写しで P1〜P11 を測る。
- 右クリックからの走り（`reactor_menu_real_run.rs`）: 検体 emo2 の子の areka を在る道で起こし、キャラクターの窓を `SendInput` で右クリック → `menu_shown via=winui3` → 項目を押して `menu_selected` と動作の記録が 1 回 → 外を押す／Esc／Alt+Tab で `menu_dismissed`・前面の窓・重なりの順。無い道（子の既定の `AREKA_REACTOR_RUNTIME=absent`）では `menu_shown via=win32` と `menu_fallback`（`warn!`）と Win32 のメニューの窓（`#32768`）。
- Output: `.kiro/specs/reactor-popup-menu/measurements.md`（P1〜P11 の答えと選んだ枝・件 11・12 の結果）と、`popup-menu-shell-look` の brief への書き返し（9.5）。
- 既存の `ghost_call_real_run.rs` は子が無い道で走るので Win32 のまま緑を保つ（直さない）。

## 実装の最初の確かめ（P1〜P11）

実装の最初のタスクで、記述の語彙と組み立て（MenuVocabulary・MenuPart の再帰・前面の取りと戻し・範囲・テーマ）と筋書き `probe` を先に作り、排他テストの机で短く回す（1 回の走りは 10 分の内）。設計は各点の答えのどちらにも立つ形にしてあり、枝はその点の答えでだけ選ぶ。

| 点 | 確かめること | 既定の枝（見込み） | 外れたときの枝 |
|----|--------------|--------------------|----------------|
| P1 | `SetForegroundWindow(host)` の後、押さずに矢印・Enter・Esc・右左が効くか（4.3・4.5） | そのまま | 順に試す: ⑴ `ShowAt` を `FlyoutShowOptions{ShowMode=Standard}` で ⑵ 開いている間だけ土台の窓の `WS_EX_NOACTIVATE`・`WS_EX_TRANSPARENT` を外し（`SetWindowLongPtrW`・閉じたら戻す）、上流の窓の作りにそろえる ⑶ XAML の島へフォーカスを移す（`SetFocus`）。なお効かなければ開発者に戻す（要件 4.3・4.5） |
| P2 | 外を押すと閉じるか・その押しが下の窓（キャラクター・別のアプリ）へ届くか（4.1・4.2） | 閉じる・届いても門が捨てる | 閉じなければ土台の窓の `WM_ACTIVATE(WA_INACTIVE)` で `Hide` |
| P3 | Alt+Tab・Windows キー・別の窓を押すで閉じるか（4.4） | 閉じる | P2 と同じ `Hide` の枝 |
| P4 | `AccessKey`: Alt で札が出て文字で選べるか・見出しで子が開くか（2.5） | 標準のまま（記録だけ） | 枝を入れない。働くことは求めず、答えを記録する（要件 2.5） |
| P5 | 作業域の範囲で画面の端・タスクバーの近くで向きが変わるか・サブメニューも収まるか（3.1・3.2） | そのまま | 置き方を `FlyoutShowOptions` の位置指定へ。なお収まらなければ開発者に戻す（要件 3.2） |
| P6 | DPI の違う画面へ動いた直後の `ShowAt` の倍率と文字のにじみ（1.5・3.3） | そのまま | `XamlRoot.Changed` で倍率が変わるのを待ってから `ShowAt`（上限つき） |
| P7 | anchor の `RequestedTheme` がメニューの色に効くか・走っている途中の切り替えが次に開いたときに効くか（1.4） | そのまま | 当て先を島の根の要素か `MenuFlyoutPresenterStyle`（メニューの背景を描く部品）へ（項目ごとの当てでは背景に乗らない） |
| P8 | 開いた時点で、常に手前のキャラクターの窓より手前か（3.4）。開いた後にキャラクターの窓が出し直されたときの様子は記録だけで、この spec の外 | そのまま | `Opened` でメニューの窓へ `HWND_TOPMOST` を 1 回当て直す |
| P9 | 子 0 の使えない見出しが薄く出て開かないか（2.4） | そのまま | 子 0 の見出しを使えない `MenuFlyoutItem` で出す |
| P10 | サブメニューの項目の `Click` が根の `Closed` より先か（2.7） | 先（上流も頼る） | `Closed` の決めを `TryEnqueue` で 1 回遅らせる |
| P11 | 閉じた後の前面の窓・キャラクターとバルーンの重なりの順（4.6・4.8）・件 11（黒い四角）・件 12（見えずに閉じる）（9.5） | 戻る・変わらない | 変わるなら開発者に戻す（A4） |

## Error Handling

### Error Strategy
- 土台の結果ごとの扱いは「道の分かれ目」の図のとおり。どの失敗でもメッセージボックス・タスクダイアログ・ゴーストの台詞を出さない（6.5）。
- reactor のスレッドの中の失敗（組み立て・範囲・`ShowAt`）は今の `fail` が `reactor_job_failed`（`error!`）を残して `Failed` を返す。本体はそれを `menu_display_failed`（`error!`）で残して Win32 へ出し直す。`error!` が 2 行になるのは層が違うため（土台＝何が失敗したか・本体＝どのメニューで何をしたか）。
- 前面の取りと戻しの拒否（`SetForegroundWindow` が偽）はメニューを止めない（`debug!`）。テーマの読みの失敗は `warn!` を残して既定の色で出す。

### Monitoring（記録の語）

| 語 | 水準 | 欄 | 出す所 |
|----|------|----|--------|
| `menu_shown` | info | `scope`・`items`・`via`（新） | Trigger・ReactorShow |
| `menu_fallback`（新） | 初回 warn・以後 debug | `scope`・`reason` | ReactorShow |
| `menu_display_failed` | error | WinUI3: `scope`・`via=winui3`・`detail`／Win32: 今のまま `hresult` | ReactorShow・Trigger |
| `menu_selected`・`menu_dismissed`・`menu_selected_unknown_id`・`menu_build_failed`・`menu_window_gone`・`menu_world_unavailable`・`menu_release_ignored` | 今のまま | 今のまま（`menu_release_ignored` に `reason=swallowed_by_menu` の値が増える） | Trigger・mod |
| `mouse_held_by_menu`（新） | trace | `kind` | Hold の門 |
| `reactor_part_opened`・`reactor_part_closed` | debug | `foreground_kept` → `foreground_taken`・`foreground_restored` | MenuPart |
| `reactor_theme_unreadable`（新） | warn | `error` | XamlHost |
| `reactor_close_forwarded`（新） | info | `target` | XamlHost（土台の窓の手続き） |
| `reactor_close_not_forwarded`（新） | warn | 送れなかったときだけ `error` | XamlHost（土台の窓の手続き） |

## Testing Strategy

### Unit Tests（決定論・全体テストに入る）
- `describe_tests.rs`: 計画の 3 種の要素が同じ順・同じ id・同じ `enabled`／`checked` で写る／子 0 の使えない見出しがそのまま写る／`bounds` が記述に載る／`parse_label` の `&` の表（`&X`・`&&`・`&&&X`・末尾の `&`・2 つ目の `&`・`&` 無し・全角の文字）。
- `runtime_guide_tests.rs`: `guide_wanted` の理由ごとの真偽／`add_guide` の後の計画（先頭が案内・次が区切り線・案内の id が最大＋1・ほかの項目の順と id と動作が同じ）／`guide_text` の無い・版が古い〔見つけた版が本文に出る〕の 2 通り。`reactor_show_tests.rs` に、「使えない（無い）」で逃げたときだけ `spawn_win32` に渡る計画の先頭が案内であること。
- `reactor_show_tests.rs`（純粋）: `route` の 5 つの入力（無い・起動中・使える・使えない〔理由ごと〕・止まった）と `outcome_step` の 5 つの結果。
- `reactor_show_tests.rs`（World・`OutcomeSource::Fake`・`spawn_win32` の差し替え）: 起動中に送ったときは門が開いたままで、「使える」を見た刻みで閉じる／結果が届くまで `in_flight` と門が立ち、届いたら倒れる／`Selected` で動作がちょうど 1 回・`menu_selected`／`Dismissed` で動作なし・`menu_dismissed`／`Failed` で `menu_display_failed`（error）の後に `spawn_win32` が同じ計画と点で 1 回／`Unavailable` で `menu_fallback` が初回 warn・2 回目 debug／`Stopped` で動作も Win32 も無く旗が倒れる／開いている間に窓を消すと close が 1 回だけ送られ、後の `Selected` は `menu_window_gone`／開いている間の右の離しは `menu_release_ignored`／`menu_shown` に `via=winui3`。
- `hold_tests.rs`: 取っ手で閉じて落として開く／閉じている間の押しは飲まれ、門が開いた後の離しが捨てられる／門が開いている間の新しい押しで飲む印が消える／閉じている間 `send_mouse` が送らない（受け口に何も来ない）。
- `trigger_*_tests.rs`: Win32 の道の `menu_shown` が `via=win32`／表示の閉包の中で `hold::is_held()` が真・終わった後は偽／今の記録の語と水準が変わらない。
- `shortcut_tests.rs`: 門が閉じている間は近道を消費して位置初期化を起こさない。
- `areka-reactor` の `menu_tests.rs`: `restore_wanted`（前が null・今が自分の窓・今が別のアプリ）・`theme_from`（0・1・値が無い・失敗）・アクセスキーの文字列化。`foundation_tests`・`lib_tests`・`reactor_thread_tests` は木の形の記述で今の確かめを保つ。

### Integration Tests
- `trial_tests.rs`: 筋書き `probe` の読み解き（`env.rs`）と、記述の組み立てが全部の語彙を持つこと。
- 全体テスト（`tools/test-all.ps1`）は Windows App Runtime の無い机でも緑で、単体テストの World には `ReactorDesk` が無く（道は Win32）、Win32 の起こしは外の World への参照が無いので出さずに捨てる（今と同じ）。束縛の確かめ（`cargo run -p tool-bindings -- --check`）が通る。

### E2E（実機・排他テストの机・`AREKA_REACTOR_REAL_RUN`）
- P1〜P11（上の表）を筋書き `probe` で。
- 右クリック → WinUI3 のメニュー → 項目を押して動作が 1 回（`menu_selected` と枠の動作の記録）。
- 外を押す・Esc・Alt+Tab で閉じ、前面の窓が開く前に戻り（Alt+Tab のときは移った先のまま）、キャラクターとバルーンの重なりの順が変わらない。開いている間のキャラクターへの押しが SHIORI に届かない（マウスの知らせの記録が出ない）。
- 無い道で右クリック → `menu_fallback`（warn）・`menu_shown via=win32`・`#32768` の窓・項目を押して動作が 1 回。
- 在る机の `reactor_real_run.rs` の `cycle`・`pick`・`block` が前面の新しい欄で緑（`pick` は前面が開く前の窓に戻る）。

## Security Considerations
- 新しい外の入力の口は無い。確かめの筋書き `probe` は今の `AREKA_REACTOR_TRIAL` の読み（説明書と `--help` に載せず、台本・MCP・SHIORI から届かない）に乗る。
- 前面を取るのはメニューが開いている間だけで、閉じたら戻す。別のアプリへ移って閉じたときは奪い返さない。

## Performance & Scalability
- 毎刻みの費用は、開いているメニューが無ければ `MenuDesk.open` の有無の判定 1 回だけ。開いている間は窓の在否と受け口の `take` だけ。
- 開くたびの増える仕事はレジストリの値 1 つの読みと、範囲の設定 1 回。描画は WinUI3 に任せる（GPU）。

## Migration Strategy
- 段: ⑴ 語彙と組み立てと probe → 実機の確かめ P1〜P11 → 枝の決め ⑵ 本体の写し・分かれ道・読む系・門 ⑶ 実機の確かめ・説明書 ⑷ 着地のときの steering・決まりの文の書き換え。
- 戻し方: WinUI3 の道で問題が出たときは、`route` が `Win32` を返すようにするだけで今の振る舞いに戻る（Win32 の道は手を入れていない）。
- 文書（着地のとき）: `tech.md` の「右クリックメニューは OS ネイティブ」を「WinUI3 の `MenuFlyout`（Windows App Runtime の無い機械・出せなかったときは Win32 標準）」へ。`structure.md` の `menu/` の説明に `describe`・`reactor_show` を、`reactor/` の「右クリックメニューは今の Win32 の出し方のまま触らない」を外し、Reactor Crate の「マウスも前面も取らない」を「マウスは取らない・前面はメニューが開いている間だけ取り、閉じたら戻す」へ。`roadmap.md` の生きている決まり 6 と windows-reactor の列（要件の Adjacent expectations の文のとおり）。

## 設計討議で確定した仮定

入力から決めきれなかった点は、設計討議で下のとおり確定した（1・3〜7 は推奨案のまま・2 は自明な直し）。

1. **別のアプリへ移って閉じたときの前面**（4.4 と 4.6）: 閉じた時点の前面の窓が reactor のスレッドの窓（土台の窓・メニューの窓）か無いときだけ、開く前の窓へ戻す。利用者が Alt+Tab などで別のアプリへ移って閉じたときは、移った先を奪い返さない。
2. **起動中の待ちの間の入力の門**（4.2 と 6.2）: 設計討議で解決（自明な直し）。門は土台が「使える」を見てから取る。メニューが見えない間はキャラクターへの押しを止めない。
3. **記録の形**（7.2・7.3）: WinUI3 の道の `menu_shown`（`via=winui3`）は仕事を送った時点で出す。逃げたら Win32 の道の `menu_shown`（`via=win32`）がもう 1 行出る。逃げた記録は新しい語 `menu_fallback`（`reason`）で、「使えない」からも「失敗」からも、その起動の最初の 1 回だけ `warn!`・後は `debug!`。
4. **門で止める知らせの範囲**（4.2）: 押し・キーだけでなく、`send_mouse` を通る全部（移動・出入り・ホイールを含む）を止める。今の Win32 のメニューは開いている間マウスを捕まえ、キャラクターの窓に移動も届かないため。
5. **アクセスキーとチェックの細部**（2.3・2.5）: 最初の `&` だけをキーにし、キーは大文字にそろえ、末尾の `&` は捨てる。兄弟でキーが重なっても手当てしない（WinUI3 の標準のまま）。チェックの付いた項目は `ToggleMenuFlyoutItem` で出す（押すと印が一瞬反転してから閉じる）。
6. **収める範囲の置き場**（3.5）: 開く関数の引数ではなく記述（`MenuDescription::bounds`）に持たせる（`Foundation::open` の形を変えない）。
7. **実機の答えで要件に戻る点**: P1（キー）・P5（画面の端）が標準の作りと表の枝で満たせないときは、実装を止めて要件（4.3・4.5・3.2）を開発者と見直す。P4（アクセスキー）は記録だけで、働くことを求めない。
