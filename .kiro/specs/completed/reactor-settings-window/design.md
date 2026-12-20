# 設計: reactor-settings-window

## Overview

**目的**: 右クリックメニューの「設定…」と台本の `\![open,configurationdialog,ID]` から、WinUI3 の見た目の設定の窓を開く。窓の左にページの一覧、右に選んだページの中身を出し、`doc/settings-map.md`（以下「地図」）の段 1 の 5 項目（表示倍率・バルーンも連携する・動く絵の 3 つの上限）をその場で変えて覚えさせる。

**使う人**: ゴーストの大きさや動く絵の上限を変えたい利用者。後に続く spec（`areka-usage-stats`・`readme-viewer`・`backlog-viewer` ほか）は、この窓の記述にページと項目を足す。

**変わること**: areka-reactor に「何度も値を受け取る窓」の種類を 1 つ足す。窓は記述を描いて、変わった値を主スレッドへ知らせるだけにする。値の検査・書き込み・記録は本体（`crates/areka`）が持つ。動く絵の上限は、プロセスで 1 回だけ環境変数を読む形から「環境変数 → 覚えた値 → 既定」をその都度解く形に変え、areka の記憶（sylphya の App の範囲）に覚える。表示倍率の書きは、MCP の `set_property` と同じ書きの列に載せる。

### Goals

- メニューと台本から設定の窓を開き、1 つだけ持ち、前へ出し、閉じる（R1・R7・R8・R9）。
- 2 ページ・5 項目を地図のとおりに描き、確定した値をその場で覚えて反映する（R2・R4・R5・R6）。
- 「このゴースト」のページで出すゴーストを、選び替え・切り替え・終わり・増減に合わせる（R3）。
- 後の spec が型を直さずに項目とページを足せる記述の形にする。

### Non-Goals

- 表示倍率を描く大きさに掛ける働きと、表示倍率 × 画面の拡大率を 400% に収める計算（`shell-balloon-scale-setting`・`crates/areka-runtime/src/frame/display_scaling.rs`）。
- 地図の段 2 以降の項目とページ。`OnConfigurationDialogHelp` とヘルプのボタン。
- 動く絵の上限を MCP の `get_property`・`set_property` で読み書きすること。
- WinUI3 で描けないパソコンのための代わりの画面。インストーラー版。
- キャラクターの窓が別の画面へ動いたときに、下げて描いている値の表示を追うこと（4.12）。

## Boundary Commitments

### This Spec Owns

- 設定の窓の部品（`SettingsWindow`）と、その公開の記述・知らせの型（`SettingsWindowDescription`・`SettingsNotice` ほか）。描くことと、利用者の操作を知らせにすることだけを持つ。
- メニューの枠「設定…」（`Frame::Settings`）・その項目名（`configurationbutton.caption`）・区切りの群。
- 本体の設定の窓の窓口（`crates/areka/src/settings/`）: 開く・前へ出す・閉じたことの控え、出しているゴーストの決め方、記述の組み立て、知らせの検査と書き込み、変更の記録、前回のページの控え（起動の間だけ）。
- 表示倍率の書きの列の共有（`crates/areka/src/write_queue.rs`）。MCP の `set_property` から移し、設定の窓と同じ列で書く。
- 動く絵の 3 つの上限の解き方（環境変数 → 覚えた値 → 既定）・覚えた値を差し替える口・出どころの報告（`crates/areka-emo-atlas/src/limits.rs`）。
- 動く絵の上限の App の範囲の鍵 3 つ（`PersistKey`・鍵の表・記憶の名前の表）と、起動の前の読み。
- 台本の `\![open,configurationdialog]` の受け口と、ID からページへの写し。
- 説明書（`dist/README.txt`）・網羅台帳 2 ファイル・地図の 5 行・決定論のテスト・実機の確かめの筋書き。

### Out of Boundary

- 表示倍率の値の形・範囲・既定・書く関数 `write_scaling`・席の大きさの直し（`shell-balloon-scale-setting` の持ち物を呼ぶだけ）。
- `crates/areka-runtime/src/frame/display_scaling.rs`（読むだけ・同じウェーブの `window-timed-directives` が触る）。`crates/areka-emo-present/src/scale.rs` の `DisplayZoom` も呼ぶだけで変えない。
- reactor のスレッド・橋・土台の窓・メニューの表示（`reactor-foundation`・`reactor-popup-menu`）。文章の窓（`reactor_thread/window/text.rs`）は触らない。
- 記憶の書き込みの失敗の扱い（今の致命の道 `write_failure` に任せ、設定の窓だけの別の扱いを作らない・6.3）。
- 上限を超えた動く絵の扱い（`judge` と 1 枚目だけを読む道・5.9）。
- WinUI の部品そのものの振る舞い（NumberBox の確定の時期・キー操作・読み上げ）。windows-reactor 0.101.0 に従う。

### Allowed Dependencies

- `areka-reactor` → `windows-reactor`（`=0.101.0`・公開の宣言だけ・綴るのは `reactor_thread/app.rs` と `reactor_thread/window/` だけ）・`windows-core`・`tracing`・`areka-actor`。ゴースト・SHIORI・sylphya・セッション系の crate へは依存しない。
- `areka`（本体）→ `areka-reactor`・`areka-session`・`areka-runtime`（`write_scaling`・`seat_scaling_sender`）・`areka-placement`（`parse_zoom` が使う `DisplayZoom::new`・席の名前と窓）・`areka-emo-present`（`DisplayZoom` の `is_capped`・`applied`）・`areka-emo-atlas`（上限の口）・`areka-sylphya`（鍵と `Kvs`）。
- `areka-emo-atlas` は sylphya を知らない下の層のまま。覚えた値は本体が読んで渡す。
- 新しい外部クレートは足さない。`Cargo.lock` は動かない。

### Revalidation Triggers

- `SettingsWindowDescription`・`SettingControl`・`SettingsNotice`・`SettingValue` の形が変わったとき（後に項目を足す spec が組む）。
- `Foundation::show_settings_window`・`refresh_settings_window` の振る舞い（開いているときに前へ出すか・ページの要求の解き方）が変わったとき。
- `AnimationLimits::current` の解き方の順（環境変数 → 覚えた値 → 既定）や鍵の名前が変わったとき。
- 共有の書きの列（`write_queue`）の順番の約束（積んだ順に 1 本のスレッドで行う）が変わったとき。
- `Frame::ORDER` の数と区切りの群が変わったとき（枠の数を固定したテスト・`tray_open`・`win32`）。
- windows-reactor の版を上げたとき（`tech.md` の確かめの一覧に設定の窓の項を足す）。

## Architecture

### Existing Architecture Analysis

- 窓を開く道は `version-info-menu` が作った。`ReactorApp::view` が `ApplicationView::window::<TextWindow>(id, input)` で窓を宣言し、`context.show_window(key)` で開くか前へ出す。開いている窓には部品を作り直さずに新しい入力が渡る（上流 `scope.rs` が `PartialEq` で比べ、違えば `input_changed` → `view`）。
- 主スレッドへの知らせは `Event::Notice(Notice)` を `EventSender` で送り、`Foundation::pump` が溜め、本体の `reactor/icon_actions.rs` が `take_notices` で取り出して振り分ける。送るたびに `areka_actor::delivered()` で主スレッドを起こす（プッシュ）。
- 前面の扱いは `reactor_thread/menu.rs` が持つ。窓を開く仕事の直前に控えた前面を捨て（`yield_foreground_to_text_window`）、動作の後に主スレッドが `release_foreground` を送る。開いている文章の窓の取っ手（`window::open_hwnds()`）は「reactor の窓」から外して数える。
- 上流は「制御された入力」を持つ。`Slider.Value`・`NumberBox.Value`・`ToggleSwitch.IsOn`・`RadioButtons.SelectedIndex`・`ComboBox.SelectedIndex`・`NavigationViewItem.IsSelected` は、利用者が変えた値と宣言が違えば、部品の次の描き直しで宣言の値へ戻す。上流の手本（`navigation`・`controlled` の sample）は、知らせの値を部品の状態に入れて宣言し返す。
- 表示倍率の書き口は `areka_runtime::scaling_write::write_scaling`（置き場へ書き、`Written` のときだけ席へ値を運ぶ知らせを送る）。今の書き手は MCP の書きの列（`mcp/set_property.rs` の `WriteQueue`・スレッド 1 本）だけ。
- 動く絵の上限は `AnimationLimits::from_env()` が `OnceLock` でプロセスに 1 回だけ読む。読む所は 10 か所で、どれも読み込みのたびに呼ぶ。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph ReactorThread
        App[ReactorApp]
        Win[SettingsWindow]
        Hwnds[window open hwnds]
        MenuFg[menu foreground]
    end
    subgraph MainThread
        Frame[settings frame]
        Cue[configurationdialog cue]
        Desk[settings desk]
        Model[settings model]
        Apply[settings apply]
        Icon[icon actions]
        Mcp[mcp set property]
    end
    subgraph Workers
        Queue[write queue thread]
    end
    Store[sylphya store]
    Seat[seat scaling phase]
    Limits[emo atlas limits]
    Loaders[image loaders]

    Frame --> Desk
    Cue --> Desk
    Desk --> Model
    Desk -->|show or refresh job| App
    App --> Win
    Win --> Hwnds
    Hwnds --> MenuFg
    Win -->|notice| Icon
    Icon --> Apply
    Apply --> Queue
    Mcp --> Queue
    Queue --> Store
    Queue --> Seat
    Queue --> Limits
    Queue -->|written| Desk
    Loaders --> Limits
```

**Architecture Integration**:

- 採る形: 「記述を描き、操作を知らせる窓」＋「本体が値の持ち主に書く」。reactor 側は値の意味を知らず、項目の id と生の値だけを運ぶ（`reactor-foundation` の境界）。
- 分け方: 窓の部品（reactor のスレッド）・窓口（主スレッド・開く・出しているゴースト・記述）・書き手（書きの列のスレッド）・上限の解き方（emo-atlas）を別の責任にする。
- 残す先例: 番号つきの窓の道・`Notice` と `take_notices`・`seat_icons.rs` の observer・`info_frame::decide` の土台の状態での分かれ道・`readme_cue.rs` の自己選別・`ghost_swap/memory.rs` の App の範囲の鍵の読み書き。
- 新しく足す理由: 何度も値が行き来する窓はまだ無い。文章の窓を広げる案は役目が違い、`readme-viewer` が触る `text.rs` に当たるので採らない（research.md の案 A）。
- steering との合い方: 窓と部品は上流の公開の宣言だけで作る。外部クレートは今のまま。失敗は記録してから抜ける。メッセージボックスは使わない。

### Technology Stack

| 層 | 選んだ物・版 | この機能での役目 | 備考 |
|---|---|---|---|
| UI | windows-reactor `=0.101.0`（WinUI3） | `NavigationView`・`NavigationViewItem`・`Slider`・`RadioButtons`・`ToggleSwitch`・`NumberBox`・`ComboBox`・`InfoBar`・`TextBlock`・`StackPanel`・`ScrollViewer`・`Border` | 版は変えない。上流の sample `navigation`・`controlled`・`task-manager` の書き方に倣う |
| 本体 | Rust 2024・bevy_ecs 0.20 | 窓口・observer・知らせの振り分け | 既存 |
| 記憶 | areka-sylphya（App の範囲・Ghost の範囲） | 上限 3 つ（App）・表示倍率 2 つ（Ghost・既存） | 新しい鍵 3 つ。ファイルの形は変えない |
| 書きの列 | `std::thread` 1 本＋`mpsc` | 表示倍率と上限の書きを積んだ順に行う | MCP の列を共有に移す |
| 上限 | areka-emo-atlas | 環境変数 → 覚えた値 → 既定の解き方 | `OnceLock` の 1 回読みをやめる |

## File Structure Plan

### Directory Structure

```
crates/areka-reactor/src/
├── api.rs                         # 設定の窓の公開の型を足す（記述・項目・知らせ・値・通し番号）
├── bridge.rs                      # Job::ShowSettingsWindow・Job::RefreshSettingsWindow を足す
├── foundation.rs                  # show_settings_window・refresh_settings_window を足す
├── lib.rs                         # 公開の型の再公開を足す
├── lib_tests.rs                   # 番人のテストの対象に settings.rs が入ることを確かめる（字面の見張りは今のまま）
└── reactor_thread/
    ├── app.rs                     # ReactorApp に設定の窓の状態・宣言・2 つのメッセージを足す
    ├── mod.rs                     # run_job に 2 つの仕事を足す
    ├── menu.rs                    # yield_foreground_to_text_window を yield_foreground_to_window へ改名
    └── window/
        ├── mod.rs                 # settings を足し、open_hwnds を文章の窓と設定の窓の和にする
        ├── settings.rs            # 新: SettingsWindow の部品・開いている窓の取っ手・下書きの解き方
        └── settings_tests.rs      # 新: 下書きの解き方・値の写し（f64 → 整数）・選択肢の位置の決定論テスト

crates/areka/src/
├── main.rs                        # settings・write_queue のモジュール・起動の前の上限の読み・本体の口の差し込み
├── write_queue.rs                 # 新: 共有の書きの列（mcp/set_property.rs から移す）
├── write_queue_tests.rs           # 新: 積んだ順・起こせない／積めないときの記録
├── settings/
│   ├── mod.rs                     # 新: 窓口（SettingsDesk・開く・前へ出す・知らせの受け口・observer・刻みの系）
│   ├── model.rs                   # 新: 純粋な組み立て（記述・ページ・項目の id・ID → ページ・ゴーストの決め方・下げた値の文）
│   ├── apply.rs                   # 新: 知らせの検査・書きの仕事・結果の受け取り・変更の記録
│   ├── limits_memory.rs           # 新: 上限の覚えた値の読み（起動の前）と書き（App の範囲）
│   ├── model_tests.rs             # 新
│   ├── apply_tests.rs             # 新
│   ├── limits_memory_tests.rs     # 新
│   ├── flow_tests.rs              # 新: メニュー・窓・書きの列・MCP・台本を通す World の通しのテスト
│   └── settings_tests.rs          # 新: 窓口の World での流れ（開く・選び替え・席の増減・知らせ）
├── menu/
│   ├── settings_frame.rs          # 新: 枠「設定…」の供給関数と動作
│   └── settings_frame_tests.rs    # 新
└── reactor/
    └── icon_actions.rs            # Notice::Settings を settings へ渡す

crates/areka-emo-atlas/src/
├── limits.rs                      # 解き方の作り直し（current・report・set_remembered・parse_limit）
└── limits_tests.rs                # 解き方の順・読めない環境変数・差し替えの決定論テスト
```

### Modified Files

- `crates/areka-reactor/src/api.rs`・`bridge.rs`・`foundation.rs`・`lib.rs` — 公開の型・線を渡る仕事・取っ手の 2 つの口・再公開。
- `crates/areka-reactor/src/reactor_thread/app.rs` — `ReactorApp` に `settings: Option<SettingsSlot>` を持たせ、`view` で `view.window::<SettingsWindow>("settings", input)` を宣言する。`Message::ShowSettings`・`Message::RefreshSettings` を足す。
- `crates/areka-reactor/src/reactor_thread/mod.rs` — `run_job` に `Job::ShowSettingsWindow`（前面を窓へ渡してから頼む）・`Job::RefreshSettingsWindow` を足す。`send_notice` は私有のまま（子のモジュールの窓の区画から呼べる）。
- `crates/areka-reactor/src/reactor_thread/menu.rs` — 前面を渡す関数の名前だけを `yield_foreground_to_window` に変える（中身は変えない・呼び手 2 か所）。開いている窓の取っ手は `window::open_hwnds()` のまま読む。
- `crates/areka-reactor/src/reactor_thread/window/mod.rs` — `mod settings;` と、`open_hwnds()` を「文章の窓の取っ手＋設定の窓の取っ手」にする関数。`text.rs` は触らない。
- `crates/areka/src/menu/mod.rs` — `Frame::Settings` を「情報」の直前に足し、`ORDER` を 16 にする。`register` に `Frame::Settings` の登記を足す。
- `crates/areka/src/menu/plan.rs` — `group_of` で `Frame::Settings` を「情報」と同じ群（2）にする。
- `crates/areka/src/menu/captions.rs` — `(Some("configurationbutton.caption"), Frame::Settings, "設定…")` の 1 行。
- `crates/areka/src/menu/info_frame.rs` — `VersionInfoStep` を `ReactorWindowStep` へ改名し、設定の窓からも使う（中身は変えない）。
- 枠の数を固定したテスト — `menu/mod_registry_tests.rs`・`menu/plan_tests.rs`・`menu/captions_tests.rs`・`menu/ghost_swap_frame_tests.rs`・`menu/reset_balloon_pos_frame_tests.rs`・`session_tests/ghost_session_restart_tests.rs`（15 → 16・並び）。`menu/info_frame_tests.rs`（改名）。
- `crates/areka/src/mcp/set_property.rs` — `WriteQueue`・`push`・`close` を `write_queue.rs` へ移し、それを呼ぶ。表示倍率の書きの仕事は `Written` のときに設定の窓の窓口へ値を運ぶ知らせを送る。
- `crates/areka/src/mcp/mod.rs` — `set_property::close` の呼び出しを `write_queue::close` へ。`set_property_tests.rs` の列の記録の名前を追う。
- `crates/areka/src/reactor/icon_actions.rs` — `Notice::Settings(n)` を `settings::on_notice` へ渡す。
- `crates/areka-kanade/src/schedule/resources.rs` — `ALLOWED_RESOURCE_IDS` に `configurationbutton.caption`。
- `crates/areka-sylphya/src/persist/mod.rs`・`keytable.rs` — `PersistKey::AnimatedImageMaxFrames`・`AnimatedImageMaxPixels`・`AnimatedImageMaxTotalPixels`（正準の名前 `areka.animated_image.max_frames`・`.max_pixels`・`.max_total_pixels`）と、鍵の表の `file(..)` 3 行（名前で書けない＝MCP から書けない）。
- `crates/areka-session/src/alert.rs` — 記憶の名前の表に「動く絵の上限」。
- `crates/areka-session/src/boot_resolve.rs` — App の範囲の鍵を起動の前に読む公開の口 `read_app_values(app_profile_dir, keys)`（今の `read_last` を包むだけ）。
- `crates/areka-session/src/readme/readme_cue.rs` — `("open", "configurationdialog")` を自己選別し、`ReadmeRequest::Settings { id }` を送る。
- `crates/areka-session/src/readme.rs` — `ReadmeRequest::Settings` を `BodySystems::open_settings` へ振る。
- `crates/areka-session/src/body_systems.rs` — 本体の口 `open_settings: fn(&mut World, GhostSeatId, Option<&str>)`（既定は記録だけ）。
- `crates/areka-runtime/src/consumer_ledger.rs` — `CANONICAL_ROWS` に `("open", Some("configurationdialog"), ReadmeSink)` の 1 行（同じウェーブの `window-timed-directives` も触る・Decisions 3）。
- `crates/areka-emo-atlas/src/lib.rs`・`crates/areka-emo-present/src/balloon.rs`・`shell_target.rs`・`crates/areka-runtime/src/assets.rs` — `AnimationLimits::from_env()` の呼び出しを `AnimationLimits::current()` へ改名に追う（10 か所。`assets.rs` の 3 か所は同じウェーブのどの spec の触るファイルにも無い。emo-atlas の `lib.rs` は `Animation` を組まないので `seriko-animation-options` の 35 本に入らない）。
- `crates/areka/src/reactor/env.rs`・`trial.rs`・`crates/areka/tests/reactor_real_run.rs` — 実機の確かめの筋書き `settings`。
- 文書: `dist/README.txt`（「右クリックメニュー」「大きさの変え方（表示倍率）」「動く絵の上限」の節）・`doc/settings-map.md`（P01・P02・P26〜P28 の「今の変え方」）・`doc/ukadoc-coverage/ledger/shiori.toml`（`configurationbutton.caption`・`OnConfigurationDialogHelp`）・`doc/ukadoc-coverage/ledger/sakura-script.toml`（`\![open,configurationdialog,ダイアログID]`）。

## System Flows

### メニューから開いて値を変える

```mermaid
sequenceDiagram
    participant User
    participant Frame as settings frame
    participant Desk as settings desk
    participant Fd as Foundation
    participant App as ReactorApp
    participant Win as SettingsWindow
    participant Queue as write queue
    participant Seat as seat scaling phase

    User->>Frame: 設定を選ぶ
    Frame->>Desk: open from menu with owner seat
    Desk->>Desk: decide by foundation state
    Desk->>Fd: show settings window with description and page request
    Fd->>App: ShowSettingsWindow job
    App->>Win: declare window and show
    Win-->>Desk: notice opened
    User->>Win: バーを動かす
    Win->>Win: keep draft with serial
    Win-->>Desk: notice edited zoom value serial
    Desk->>Queue: write scaling job
    Queue->>Seat: scaling change when written
    Queue-->>Desk: write result with value and serial
    Desk->>Fd: refresh with new value and acked serial
    Fd->>App: RefreshSettingsWindow job
    App->>Win: new input
    Win->>Win: drop draft at or below acked serial
    User->>Win: バーを離す
    Win-->>Desk: notice settled
    Desk->>Desk: log changed with before and after
```

- 窓の中の値は「下書き」（利用者が変えた値と通し番号）と「宣言の値」（主スレッドが覚えた値）の 2 つで決める。下書きの番号が記述の「受けた番号」より大きい間は下書きを出し、受けた番号に追いついたら下書きを捨てて宣言の値を出す。1 フレーム遅らせる仕組みは使わない。
- バーは動かすたびに（上流が束ねた `ValueChanged` ごとに）書きの列へ積む。列は 1 本のスレッドで積んだ順に行うので、最後に覚える値はバーの最後の値になる（4.4）。席は `Written` の知らせで大きさを直す（4.3）。
- 「動かし終えた」の知らせは記録（6.7）の区切りにだけ使い、覚える値には関わらない。

### 「設定…」を選んだときの分かれ道

```mermaid
flowchart TD
    Start[設定を選ぶ] --> State{土台の状態}
    State -->|Starting| Queue1[仕事を溜めて準備ができしだい開く]
    State -->|Usable| Check{開く前の確かめ}
    State -->|RuntimeMissing or RuntimeTooOld| Guide[ランタイムの案内]
    State -->|StartFailed or EndedWhileRunning or Stopped or no desk| Skip[記録だけ]
    Check -->|ok| Show[窓を開くか前へ出す]
    Check -->|owner seat gone or no seat| Skip2[記録だけで次はまた開こうとする]
```

- 台本から開くときは `Guide` の枝も「記録だけ」にする（8.6）。メニューの見た目ではなく、選んだ時点の土台の状態で決める（9.5）。

### 出しているゴーストの移り変わり

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Showing: open with seat
    Showing --> Showing: menu again sets owner seat
    Showing --> Showing: user selects another seat
    Showing --> Showing: seat switches ghost keeps seat
    Showing --> Showing: shown seat ends moves to first awake seat
    Showing --> Closed: window closed
    Closed --> [*]
```

- 出しているゴーストは席（`GhostSeatId`）で持つ。席のゴーストが切り替わると、同じ席の新しいゴーストを出す（3.5）。

## Requirements Traceability

| 要件 | 概要 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 「情報」の直前に「設定…」・16 項目 | `Frame::Settings`・`plan::group_of` | `Frame::ORDER` | — |
| 1.2 | 項目名に `configurationbutton.caption` | `captions.rs`・kanade の許可 | `ALLOWED_RESOURCE_IDS` | — |
| 1.3 | 値なし・空・失敗は「設定…」 | `captions.rs`（既存の落ち方） | — | — |
| 1.4 | 選ぶと開き、出すゴーストはメニューの持ち主 | `settings_frame`・`SettingsDesk` | `open_from_menu` | メニューから開く |
| 1.5 | 前回のページ・無ければ「このゴースト」 | `SettingsDesk.last_page`・`PageRequest::Keep` | `show_settings_window` | — |
| 1.6 | 3 つのメニューで同じ位置と名前 | `plan.rs` の共通の計画 | — | — |
| 2.1 | 題「設定」・左に一覧・右に中身 | `SettingsWindow`（`NavigationView`） | `SettingsWindowDescription.title` | — |
| 2.2 | 一覧は 2 ページをこの順 | `model::build_description` | `pages` | — |
| 2.3 | 「大きさ」の下に 2 項目 | `model` | `SettingsSection` | — |
| 2.4 | 「動く絵の上限」の下に 3 項目 | `model` | `SettingsSection` | — |
| 2.5 | 地図の名前・段 1 の外は出さない | `model`（名前の定数） | — | — |
| 2.6 | 選んだページを右に出す | `SettingsWindow.page` | `on_selected_tag_changed` | — |
| 2.7 | キーボードだけで操作・読み上げの名前 | `SettingsWindow`（WinUI の既定のキー操作・`automation_name`） | — | — |
| 3.1 | 出しているゴーストの名前をページの上に | `model`・`SettingsSelector` | `subject_label` | — |
| 3.2 | 2 体以上なら選び替え | `SettingsWindow`（`ComboBox`） | `SettingsSelector.options` | 出しているゴースト |
| 3.3 | 1 体なら選び替えの印を出さない | `SettingsWindow`（`options.len() < 2` は名前だけ） | — | — |
| 3.4 | 選び替えるとその値を出す | `apply::on_selector`・`SettingsDesk.shown` | `SettingsNotice::Changed` | 出しているゴースト |
| 3.5 | 切り替わったら切り替わった先 | `settings::register` の observer | `Insert<DisplayScaling>`（新しいゴーストの値が席に着いた時点） | 出しているゴースト |
| 3.6 | 終わったら別の起きているゴースト | observer・`model::next_shown_seat` | `Remove<GhostSeat>` | 出しているゴースト |
| 3.7 | 増減に一覧をそろえる | observer | `Insert<DisplayScaling>`・`Remove<GhostSeat>` | — |
| 3.8 | ゴーストの分の値だけ | `model`（Ghost の範囲の 2 鍵だけ） | — | — |
| 4.1 | バーと 4 つの選択肢・覚えた値・既定 100 | `SettingsWindow`（`Slider`・`RadioButtons`）・`model` | `SettingControl::Slider` | — |
| 4.2 | 連携の入・切・既定は入 | `SettingsWindow`（`ToggleSwitch`）・`model` | `SettingControl::Toggle` | — |
| 4.3 | 動かしている間その場で大きさが変わる | `apply`・`write_queue`・`write_scaling` | `SettingsNotice::Changed` | メニューから開く |
| 4.4 | 動かし終えた後はバーの最後の値 | `write_queue`（積んだ順）・`apply` の畳み | — | メニューから開く |
| 4.5 | 選択肢を選ぶとバーが動き覚える | `SettingsWindow`（下書き）・`apply` | `SettingValue::Slider` | — |
| 4.6 | 選択肢に無い値は選ばれていない形 | `window::settings::preset_index` | `selected_index(None)` | — |
| 4.7 | 連携を切り替えると覚えてその場で変わる | `apply`・`write_scaling` | `SettingValue::Toggle` | — |
| 4.8 | 25 未満・400 超・整数でない値を作れない | `Slider`（`minimum`・`maximum`・`step_frequency`）・`DisplayZoom::new` | — | — |
| 4.9 | MCP と同じ場所・書式・検査 | `apply`（`DisplayZoom::new`・`write_scaling`） | `ScalingChange` | — |
| 4.10 | 画面と MCP が続けて書くと最後の値 | `write_queue`（共有の 1 本）・`ZoomCoalescer` | — | — |
| 4.11 | 下げて描いているとき実際の値を示す | `model::capped_notes`（`DisplayZoom::is_capped`・`applied`） | `SettingsItem.notes` | — |
| 4.12 | 求め直すのは開いた・変えた・選び替えたときだけ | `SettingsDesk::refresh` の呼び手 | — | — |
| 5.1 | 上限を単位つきで出す・既定 | `model`・`AnimationLimits::report` | `SettingControl::Integer` | — |
| 5.2 | areka 全体に覚え次の起動でも使う | `limits_memory`・App の鍵 3 つ・`main.rs` の起動の前の読み | `read_app_values`・`set_remembered` | — |
| 5.3 | 変えた後の読み込みで効く | `AnimationLimits::current`（その都度解く） | — | — |
| 5.4 | 読み直さず「次に読み込むときから」を示す | `model`（見出しの文） | `SettingsSection.notes` | — |
| 5.5 | 1 未満・整数でないは覚えず戻す | `window::settings::integer_entry`・`apply::check_limit` | `IntegerEntry` | — |
| 5.6 | 環境変数があれば効かせ・変えられない形・名前を示す | `limits::report`（`LimitSource::Env`）・`model` | `SettingsItem.enabled`・`notes` | — |
| 5.7 | 読めない環境変数は無いものとして記録 | `limits::env_values` | — | — |
| 5.8 | 覚えた値が読めないときは既定・記録・台詞なし | `limits_memory::read_remembered`・`limits::parse_limit` | — | — |
| 5.9 | 超えた絵の扱いは今のまま | `limits::judge`（変えない） | — | — |
| 5.10 | 範囲をいつも示す | `model`（項目のそばの文） | `SettingsItem.notes` | — |
| 6.1 | 確定でその場で覚え・適用ボタンなし | `SettingsWindow`・`apply` | — | メニューから開く |
| 6.2 | 確定していない入力は WinUI に合わせる | `SettingsWindow`（`NumberBox` の既定）・記述の値は常に覚えた値 | — | — |
| 6.3 | 書けないときは今の致命の決まり | sylphya の番人と `write_failure`（既存）・`apply` は記録して受けた番号を返す | `WriteOutcome::Failed` | — |
| 6.4 | 読み取りだけは変えられない形と知らせ | `model`（`enabled=false`・`banner`）・`readonly::of` | `SettingsWindowDescription.banner` | — |
| 6.5 | 外から変わったらそろえる | `mcp/set_property.rs` の書きの仕事 → `SettingsChangeSender` | `SettingsWritten` | — |
| 6.6 | 書いている間も止めない | `write_queue`（UI スレッドの外） | — | — |
| 6.7 | 覚えたこと・書けなかったことの記録 | `apply::log_changed`・`ZoomAdjustment` | — | メニューから開く |
| 7.1 | 同時に 1 つまで | 鍵 `"settings"` 1 つの宣言 | — | — |
| 7.2 | 開いていれば前へ出し持ち主に替えページはそのまま | `PageRequest::Keep`・`show_window` | `show_settings_window` | 出しているゴースト |
| 7.3 | 閉じるボタン・Alt＋F4・Esc で窓だけ閉じる | `SettingsWindow`（Esc は `close_window`・ほかは WinUI の既定） | — | — |
| 7.4 | 閉鎖要求で窓だけ閉じる | WinUI の `Window` の既定（文章の窓と同じ） | — | — |
| 7.5 | 開いている間もゴーストは今のまま | 別スレッドの窓・書きは列のスレッド | — | — |
| 7.6 | areka の終わりで閉じプロセスを残さない | 上流の `exit`・`FirstExit` の後は知らせを捨てる | — | — |
| 7.7 | ゴーストの窓として数えない | reactor のスレッドの窓（wintf の窓でない） | — | — |
| 7.8 | タスクバーと Alt＋Tab | 上流の `Window` の既定 | — | — |
| 7.9 | メニューで最前面に変えない | `window::open_hwnds()` に設定の窓を足す | — | — |
| 7.10 | ほかの窓と別々 | 鍵が別（文字列と番号） | — | — |
| 8.1 | ID なしで開く・前回のページ・台本のゴースト | `readme_cue`・`BodySystems::open_settings`・`SettingsDesk` | `open_from_script` | — |
| 8.2 | `ghost2` は「このゴースト」 | `model::page_for_dialog_id` | — | — |
| 8.3 | `developer` は「詳しい設定」 | `model::page_for_dialog_id` | — | — |
| 8.4 | ほかの ID は ID なしと同じ | `model::page_for_dialog_id` | — | — |
| 8.5 | 開いていれば前へ出し ID に従いゴーストを替える | `PageRequest::Select`／`Keep` | — | — |
| 8.6 | 開けない状態は記録だけで台本を進める | `SettingsDesk::open_from_script`（案内の枝を記録へ） | — | 分かれ道 |
| 8.7 | `OnConfigurationDialogHelp` を送らずヘルプのボタンなし | 送る所を作らない・台帳の行 | — | — |
| 9.1 | ランタイムの無い状態は案内 | `ReactorWindowStep::Guide` → `runtime_guide::open_guide` | — | 分かれ道 |
| 9.2 | 起動の失敗・止まったは記録だけ | `ReactorWindowStep::Skip` | — | 分かれ道 |
| 9.3 | 起動の途中は準備ができしだい | `Foundation::send_if_open` が溜める（既存） | — | 分かれ道 |
| 9.4 | 渡す前の確かめで開けない | `SettingsDesk::open`（席が無い・記述が空）・`app::showable_settings` | — | 分かれ道 |
| 9.5 | 選んだ時点の土台の状態で決める | `info_frame::decide`（共有） | — | 分かれ道 |
| 9.6 | 開いた・前へ出した・閉じたの記録 | `SettingsWindow`・`app.rs` | — | — |
| 10.1 | 説明書の「右クリックメニュー」 | `dist/README.txt` | — | — |
| 10.2 | 説明書の表示倍率と動く絵の上限の節 | `dist/README.txt` | — | — |
| 10.3 | 網羅台帳 3 行 | `shiori.toml`・`sakura-script.toml` | — | — |
| 10.4 | 地図の 5 行 | `doc/settings-map.md` | — | — |
| 10.5 | 決定論のテスト | 各 `*_tests.rs` | — | — |
| 10.6 | 実機の確かめの記録 | `reactor/trial.rs`・`tests/reactor_real_run.rs` | — | — |

## Components and Interfaces

| 部品 | 層 | 役目 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| 設定の窓の公開の型 | areka-reactor `api.rs` | 記述と知らせの形 | 2.1〜2.7・3.1〜3.3・4.1・4.2・4.6・5.1・5.6・5.10・6.4 | なし | State |
| `Foundation` の 2 つの口 | areka-reactor `foundation.rs` | 開く・中身を替える仕事を送る | 1.4・1.5・7.2・8.5・9.3 | bridge（P0） | Service |
| `ReactorApp` の設定の窓の宣言 | areka-reactor `app.rs` | 窓の宣言・開く・前へ出す・ページの要求 | 7.1・7.2・9.4・9.6 | windows-reactor（P0） | State |
| `SettingsWindow` | areka-reactor `window/settings.rs` | 描く・操作を知らせる・下書き | 2.1〜2.7・3.1〜3.3・4.1・4.2・4.5・4.6・4.8・5.5・6.1・6.2・7.3・9.6 | windows-reactor（P0） | Event・State |
| 開いている窓の取っ手 | areka-reactor `window/mod.rs` | 前面の数え方に設定の窓を入れる | 7.9 | `menu.rs`（P1） | — |
| `SettingsDesk`（窓口） | areka `settings/mod.rs` | 開く・出しているゴースト・知らせの受け口・中身の送り直し | 1.4・1.5・3.4〜3.7・4.12・6.5・7.2・8.1・8.5・8.6・9.1〜9.5 | Foundation（P0）・observer（P1） | Service・State |
| `settings::model` | areka `settings/model.rs` | 記述の純粋な組み立て | 2.2〜2.5・3.1・3.8・4.1・4.2・4.11・5.1・5.4・5.6・5.10・6.4・8.2〜8.4 | `DisplayZoom`（P1）・`LimitsReport`（P1） | Service |
| `settings::apply` | areka `settings/apply.rs` | 知らせの検査・書き・結果・記録 | 4.3〜4.5・4.7・4.9・4.10・5.2・5.5・6.1・6.3・6.7 | `write_queue`（P0）・`write_scaling`（P0）・`Kvs`（P0） | Service |
| `settings::limits_memory` | areka `settings/limits_memory.rs` | 上限の覚えた値の読み書き | 5.2・5.8 | `boot_resolve::read_app_values`（P0）・`Kvs`（P0） | Service |
| 共有の書きの列 | areka `write_queue.rs` | 書きを積んだ順に 1 本で行う | 4.10・6.6 | `std::thread`（P0） | Batch |
| 上限の解き方 | areka-emo-atlas `limits.rs` | 環境変数 → 覚えた値 → 既定 | 5.1〜5.3・5.6〜5.9 | なし | Service・State |
| 枠「設定…」 | areka `menu/settings_frame.rs` | 枠の供給と動作 | 1.1〜1.4・1.6・9.1・9.2・9.5 | `SettingsDesk`（P0） | — |
| 台本の受け口 | areka-session `readme_cue.rs`・`readme.rs`・`body_systems.rs` | `\![open,configurationdialog]` を本体の口へ | 8.1〜8.6 | 消費者台帳（P1） | Event |

### areka-reactor

#### 設定の窓の公開の型（`api.rs`）

| 項目 | 中身 |
|---|---|
| 役目 | 本体が組む記述と、窓が送る知らせの形を決める。土台は文字列と id の意味を知らない |
| 要件 | 2.1〜2.7・3.1〜3.3・4.1・4.2・4.6・5.1・5.6・5.10・6.4 |

**責任と制約**

- 項目の種類は 3 つ（入り切り・バーと選択肢・整数の欄）。後の spec は種類の中で項目を足し、新しい種類が要るときだけ列挙に 1 つ足す。
- 窓は値を検査しない。部品の性質で決まる写し（バーの `f64` を整数へ・整数の欄の `f64` を 0〜`MAX_INTEGER_ENTRY` の整数か否かへ）だけを行う。

**Contracts**: State [x]

```rust
/// 設定の窓のページの鍵（呼び手が決める）。
pub struct SettingsPageId(pub u32);
/// 設定の項目の鍵（呼び手が決める）。
pub struct SettingId(pub u32);
/// 利用者の変更 1 回ごとの通し番号（窓が振る・単調に増える）。
pub struct EditSerial(pub u64);

pub struct SettingsWindowDescription {
    pub title: String,
    pub pages: Vec<SettingsPage>,
    /// 窓の上に出す知らせ（読み取りだけの走りなど）。
    pub banner: Option<SettingsBanner>,
}
pub struct SettingsBanner { pub title: String, pub message: String }

pub struct SettingsPage {
    pub id: SettingsPageId,
    pub label: String,
    /// ページの上の「値を出している相手」。無ければ出さない。
    pub subject: Option<SettingsSubject>,
    pub sections: Vec<SettingsSection>,
}
pub struct SettingsSubject {
    /// 選び替えの読み上げの名前と見出し。
    pub label: String,
    /// 選べる相手の名前。2 つ以上のときだけ選び替えの部品を出す。
    pub options: Vec<String>,
    pub selected: usize,
    /// 相手を区別する鍵。変わると窓は項目の下書きを全部捨てる。
    pub key: u64,
    pub acked: EditSerial,
}
pub struct SettingsSection { pub heading: String, pub notes: Vec<String>, pub items: Vec<SettingsItem> }
pub struct SettingsItem {
    pub id: SettingId,
    pub label: String,
    pub control: SettingControl,
    pub enabled: bool,
    /// 項目のそばに出す文（範囲・環境変数・下げて描いている値）。
    pub notes: Vec<String>,
    /// この項目について呼び手が受け終えた最後の通し番号。
    pub acked: EditSerial,
}
pub enum SettingControl {
    Toggle { on: bool, on_label: String, off_label: String },
    Slider { min: u32, max: u32, value: u32, suffix: String, presets: Vec<u32> },
    Integer { value: u64, unit: String },
}

pub enum SettingsNotice {
    Opened,
    Closed,
    PageSelected(SettingsPageId),
    SubjectSelected { page: SettingsPageId, index: usize, serial: EditSerial },
    Changed { item: SettingId, value: SettingValue, serial: EditSerial },
    /// バーを動かし終えた（記録の区切りにだけ使う）。
    Settled { item: SettingId },
}
pub enum SettingValue { Toggle(bool), Slider(u32), Integer(IntegerEntry) }
pub enum IntegerEntry { Value(u64), NotInteger }
/// 整数の欄が受ける最大の値（10 桁。上流の `NumberBox` は 11 桁以上を丸めて出す）。
pub const MAX_INTEGER_ENTRY: u64 = 9_999_999_999;

pub enum PageRequest {
    /// 開いている窓はページを変えない。新しく開くときはこのページ。
    Keep(SettingsPageId),
    /// 開いていてもこのページを選ぶ。
    Select(SettingsPageId),
}

// 既存の Notice に 1 つ足す。
pub enum Notice { /* 既存 3 つ */ Settings(SettingsNotice) }
```

- 不変条件: `SettingsWindowDescription.pages` が空なら窓を開かない（記録だけ）。`SettingsSubject.selected < options.len()`（外なら 0 と読む）。`Slider` は `min ≤ value ≤ max`・`presets` は `min..=max` の中。
- 型はどれも `Debug + Clone + PartialEq + Eq`（`Notice` と同じ）。`f64` は線を渡らない。

#### `Foundation` の 2 つの口（`foundation.rs`）

**Contracts**: Service [x]

```rust
impl Foundation {
    /// 設定の窓を開くか、開いていれば中身を記述に合わせて最小化から戻し前へ出す。
    /// 起動中は溜め、使えない・止まったときは送らない。結果は返さない。
    pub fn show_settings_window(&mut self, window: SettingsWindowDescription, page: PageRequest);
    /// 窓を前へ出さずに中身だけを記述に合わせる。閉じているときは次に開く宣言だけが替わる。
    pub fn refresh_settings_window(&mut self, window: SettingsWindowDescription);
}
```

- 事前条件: 主スレッドから呼ぶ（`Foundation` は主スレッドだけが持つ）。
- 事後条件: `Starting`・`Usable` の間だけ `Job::ShowSettingsWindow(Box<..>, PageRequest)`・`Job::RefreshSettingsWindow(Box<..>)` を送る（`send_if_open`）。

#### `ReactorApp` の設定の窓の宣言（`app.rs`）

**Contracts**: State [x]

- 状態: `settings: Option<SettingsSlot { window: Rc<SettingsWindowDescription>, page: PageCall }>`。`PageCall { serial: u64, request: PageRequest }` は「ページの要求」を通し番号つきで持つ。
- `Message::ShowSettings(desc, page)`: 記述が空なら `reactor_settings_window_failed`（step=`empty`）を warn して何もしない。それ以外は記述を差し替え、`page.serial` を 1 つ進め、開いていれば `reactor_settings_window_raised`（info）、閉じていれば `reactor_settings_window_requested`（debug）を残して `context.show_window("settings")`。
- `Message::RefreshSettings(desc)`: 記述だけを差し替える（ページの要求と `show_window` は触らない）。
- `view`: `settings` が在れば `view.window::<SettingsWindow>("settings", SettingsWindowInput { window, page })` を足す。鍵は文字列なので `TextWindowId` の番号と混ざらない（7.10）。
- 送れなかったとき（`slot.sender` が無い）は `reactor_settings_window_failed`（step=`send`）を error で残す（文章の窓と同じ形）。

#### `SettingsWindow`（`reactor_thread/window/settings.rs`）

| 項目 | 中身 |
|---|---|
| 役目 | 記述を WinUI3 の部品で描き、利用者の操作を `SettingsNotice` にして主スレッドへ送る |
| 要件 | 2.1〜2.7・3.1〜3.3・4.1・4.2・4.5・4.6・4.8・5.5・6.1・6.2・7.3・9.6 |

**責任と制約**

- 部品の木: `window_frame(title, Border(on_preview_key_down=Esc).content(NavigationView))`。`NavigationView` は `pane_display_mode(Left)`・`is_settings_visible(false)`・`is_pane_toggle_button_visible(false)`・戻るボタンを出さない。ページごとに `NavigationViewItem::new().tag(id).content(label).automation_name(label).is_selected(self.page == id)`。選んだページを `content` に出す（2.1・2.6）。
- ページの中: 上に `SettingsSubject`（`options.len() ≥ 2` なら `ComboBox`、1 なら名前の `TextBlock`・3.2・3.3）、見出しごとに `TextBlock`（見出し・`automation_heading_level`）と `notes`、項目ごとに部品と `notes` の `TextBlock`。全体を `ScrollViewer` に入れる。
- 項目の部品（どれも `header(label)`・`automation_name(label)`・`is_enabled(enabled)`）:
  - `Toggle` → `ToggleSwitch::is_on(shown).on_content(on_label).off_content(off_label).on_toggled(..)`。
  - `Slider` → `Border`（後述の「動かし終えた」の受け口）の中に `Slider::minimum(min).maximum(max).step_frequency(1.0).value(shown)`、そばに `"{shown}{suffix}"` の `TextBlock`、下に `RadioButtons::items_source(presets を "{p}{suffix}" に).selected_index(preset_index(shown, presets))`（4.1・4.6・4.8）。
  - `Integer` → `NumberBox::value(Some(shown as f64)).spin_button_placement_mode(Hidden)`、そばに単位の `TextBlock`。`minimum`・`maximum` は渡さない（渡すと WinUI が範囲の外の値を端へ寄せ、0 が 1 として覚えられてしまう・5.5）。
- 下書き: 項目ごとに `drafts: BTreeMap<SettingId, (EditSerial, DraftValue)>`、相手の選び替えに `subject_draft: Option<(EditSerial, usize)>`。出す値は純粋な関数 `shown(declared, draft, acked)` で決める（下書きの番号 > `acked` なら下書き、そうでなければ宣言の値）。`input_changed` で `acked` 以下の下書きを捨て、`SettingsSubject.key` が変わったら項目の下書きを全部捨てる。窓は宣言の値が届くまで利用者の値を出し続けるので、上流の制御された入力が古い宣言へ戻すことはない。
- 値の写し（純粋）: `slider_value(f64) -> u32`（丸めて `min..=max` へ収める）、`integer_entry(Option<f64>) -> IntegerEntry`（有限・整数・`0..=MAX_INTEGER_ENTRY` なら `Value`、それ以外は `NotInteger`）、`preset_index(value, presets) -> Option<usize>`。
- ページ: `page: SettingsPageId` を部品の状態で持つ。`create` で `input.page.request` のページ、`input_changed` で `page.serial` が進んでいて `Select(p)` なら `p` に替える（`Keep` は替えない）。`on_selected_tag_changed` で状態を替え、`PageSelected` を送る。
- 「動かし終えた」: バーを包む `Border` の `on_pointer_released`・`on_pointer_capture_lost`・`on_pointer_canceled`・`on_key_up`・`on_lost_focus` で `Settled { item }` を送る（上流 sample `task-manager` の書き方）。上流の `Slider` に終わりの知らせが無いため。届くかは実機で確かめる（Decisions 1）。
- 閉じる: Esc は `close_window()`。閉じるボタン・Alt＋F4・閉鎖要求は WinUI の `Window` の既定に任せる（7.3・7.4）。
- 取っ手: `run_window` で HWND を受け、`SETTINGS_HWND`（thread_local）に控える。`Drop` で外し、`reactor_settings_window_closed`（info）を残して `Closed` を送る。開いたときは `reactor_settings_window_opened`（info・`open_ms`）を残して `Opened` を送る（9.6）。
- 知らせの送り先: `crate::reactor_thread::send_notice(Notice::Settings(..))`。送れないとき（窓が閉じかけ）は warn を残す（文章の窓と同じ）。
- 窓の大きさ: `window_visuals(client_size(720, 560))`。

**Contracts**: Event [x] / State [x]

- 送る知らせ: `SettingsNotice` の 6 種。送った順に主スレッドへ届く（`mpsc` 1 本）。
- 状態: `page`・`drafts`・`subject_draft`・`next_serial`・`own: Option<HWND>`・`created: Instant`。

**Implementation Notes**

- 統合: `window/mod.rs` の `open_hwnds()` を `text::open_hwnds()` と `settings::open_hwnd()` の和にし、`menu.rs` は今のまま `window::open_hwnds()` を読む。これで設定の窓はメニューの前面の控えとポップアップの最前面の持ち上げの対象から外れる（7.9）。
- 確かめ: `settings_tests.rs` で `shown`・`slider_value`・`integer_entry`・`preset_index`・ページの要求の解き方を固定する。
- 危うさ: `NumberBox` の既定の書式・確定の時期・数でない文字の戻し方、`Border` へ届く知らせ、`ComboBox` の開いた一覧の中の Esc は実機でしか分からない（Testing Strategy の実機の確かめ）。

### areka（本体）

#### `SettingsDesk`（`settings/mod.rs`）

| 項目 | 中身 |
|---|---|
| 役目 | 設定の窓の窓口。開く・前へ出す・出しているゴースト・知らせの受け口・中身の送り直し |
| 要件 | 1.4・1.5・3.4〜3.7・4.12・6.5・7.2・8.1・8.5・8.6・9.1〜9.5 |

**責任と制約**

- World の `NonSend` の資源 `SettingsDesk`（受け口の `Receiver` を持つため）がプロセスに 1 つ。席にもゴーストにも結ばない。
- 状態: `open: bool`（`Opened`／`Closed` の知らせで替える）・`shown: Option<GhostSeatId>`・`last_page: Option<PageKind>`（起動の間だけ）・`acked: BTreeMap<SettingId, EditSerial>`・`subject_acked: EditSerial`・`zoom_adjustment: Option<ZoomAdjustment>`・`changes: Receiver<SettingsWritten>`（書きの列から戻る値の知らせ・`waking_channel`）。
- 開くときの分かれ道は `info_frame::decide`（`ReactorWindowStep` に改名）を使う。メニューは `Guide` で `runtime_guide::open_guide`、台本は `Guide` も記録だけ（8.6・9.1・9.2）。`Starting` は `Foundation` が仕事を溜めるので、そのまま送る（9.3）。
- 開く前の確かめ（9.4）: 持ち主の席がもう無い・起きている席が 1 つも無いときは `settings_window_unavailable`（warn・理由つき）を残して何もしない。次の頼みでまた確かめる。
- 中身の送り直し（プッシュ）: 窓が開いている間だけ、次のときに記述を組み直して `refresh_settings_window` を送る。⑴ 書きの結果が戻ったとき（画面からも MCP からも） ⑵ 席が増えた・減った・ゴーストが切り替わったとき ⑶ 相手の選び替えを受けたとき。閉じている間は送らない（次に開くときに組む）。
- 席の変化は observer で拾う。値の送り直しの引き金は、席の部品 `DisplayScaling` が入った時点（`Insert<DisplayScaling>`）に結ぶ。`DisplayScaling` は席が起きたとき・ゴーストが切り替わったとき・表示倍率の書きが席に届いたとき（MCP からの書きを含む）に `put_seat_state` で入れ直されるので、この時点では席の値が新しいゴーストの値（または書いた後の値）にそろっている。`GhostSeatCurrent` の入れ替えに結ぶと、bevy の `insert` の終わりの `flush` で observer がその場で走り、新しいセッションを置く前（`ghost_seats.rs` の `reseat_session`・`seat_session`）の前のゴーストの値か既定を出してしまう。席の終わりは `Remove<GhostSeat>`、areka の終わりは `Insert<FirstExit>`。observer は仕事を積むだけ。
- 出しているゴーストが終わったら `model::next_shown_seat`（起きた順で最初の席）へ移る（3.6）。`FirstExit` の後は知らせを捨て、何も送らない（7.6）。
- 下げて描いている値の文は、開いたとき・表示倍率の値が変わったとき・相手を選び替えたときに組み直す（4.12）。窓が別の画面へ動いたことは追わない。

**Contracts**: Service [x] / State [x]

```rust
/// メニューの「設定…」の動作（出すゴーストはメニューの持ち主）。
pub(crate) fn open_from_menu(world: &mut World, owner: GhostSeatId);
/// 台本の `\![open,configurationdialog,ID]`（本体の口 `BodySystems::open_settings`）。
pub(crate) fn open_from_script(world: &mut World, seat: GhostSeatId, id: Option<&str>);
/// 土台からの知らせを受ける（`reactor/icon_actions.rs` が呼ぶ）。
pub(crate) fn on_notice(world: &mut World, notice: SettingsNotice);
/// 書きの列から戻った値を取り出し、窓へ送り直す系（毎刻み・受け口が空なら何もしない）。
pub(crate) fn drain_written(world: &mut World);
/// observer と系を登録する。
pub(crate) fn register(world: &mut World);
/// 書きの仕事が「書けた」を本窓口へ返す送り口（MCP の書きの仕事も使う）。
pub(crate) fn change_sender(world: &World) -> Option<SettingsChangeSender>;
```

- 事前条件: 主スレッド。`ReactorDesk` が無ければ「記録だけ」の枝（`NoReactorDesk`）。
- 事後条件: 開く頼みは `settings_window_requested`（info・起点 `menu`／`script`・席・土台の状態）を 1 行残す。

#### `settings::model`（`settings/model.rs`）

**Contracts**: Service [x]

```rust
pub(crate) enum PageKind { ThisGhost, Advanced }
pub(crate) struct SettingsView {
    pub seats: Vec<(GhostSeatId, String)>,   // 起きた順の席と名前
    pub shown: GhostSeatId,
    pub zoom: DisplayZoom,                    // 出しているゴーストの覚えた値（無ければ FULL）
    pub balloon_sync: bool,                   // 無ければ true
    pub character_dpis: Vec<u32>,             // 出しているゴーストのキャラクターの窓の DPI
    pub limits: LimitsReport,
    pub readonly: bool,
    pub acked: BTreeMap<SettingId, EditSerial>,
    pub subject_acked: EditSerial,
}
pub(crate) fn build_description(view: &SettingsView) -> SettingsWindowDescription;
pub(crate) fn page_id(kind: PageKind) -> SettingsPageId;
pub(crate) fn page_for_dialog_id(id: Option<&str>) -> Option<PageKind>; // ghost2 / developer だけ
pub(crate) fn next_shown_seat(awake: &[GhostSeatId], ended: GhostSeatId) -> Option<GhostSeatId>;
pub(crate) fn capped_notes(zoom: DisplayZoom, dpis: &[u32]) -> Vec<String>;
```

- 項目の id は定数（`ZOOM`・`BALLOON_SYNC`・`MAX_FRAMES`・`MAX_PIXELS`・`MAX_TOTAL_PIXELS`）。名前・見出し・単位・ページ名は地図の 4 節の文をそのまま定数に置く（2.5）。
- 「このゴースト」: `subject`（`label`＝「表示中のゴースト」・`options`＝起きている席の名前・`key`＝席の番号）、見出し「大きさ」の下に `Slider { 25, 400, zoom, "%", [100,125,150,200] }` と `Toggle { balloon_sync, "入", "切" }`。表示倍率の `notes` は `capped_notes`（下げている DPI ごとに 1 文「拡大率 R% の画面では N% で描いています」・R と N は整数に丸める・4.11）。
- 「詳しい設定」: 見出し「動く絵の上限」の `notes` に「変えた値は、次に絵を読み込むときから効きます。」（5.4）。3 項目は `Integer { value, unit }`（単位「枚」「画素」）。`notes` に「1〜9999999999 の整数」（5.10）。出どころが環境変数なら `enabled=false` と「環境変数 NAME で決まっています」（5.6）。
- 読み取りだけ: 全項目 `enabled=false`、`banner` に「読み取りだけで起動しているので、値を変えられません。」（6.4）。相手の選び替えは見るための操作なので使えるままにする。
- `page_for_dialog_id`: `ghost2` → `ThisGhost`、`developer` → `Advanced`、それ以外（地図の 6 節で「無い」ID・`display`・`talk`・`network2`・15 個に無い ID）と `None` は `None`（＝ID なしと同じ・8.2〜8.4）。

#### `settings::apply`（`settings/apply.rs`）

| 項目 | 中身 |
|---|---|
| 役目 | 窓からの値を検査し、値の持ち主へ書く仕事を共有の列へ積み、結果を受けて記録し、受けた番号を進める |
| 要件 | 4.3〜4.5・4.7・4.9・4.10・5.2・5.5・6.1・6.3・6.7 |

**責任と制約**

- 表示倍率: `SettingValue::Slider(v)` → `DisplayZoom::new(v)`（`parse_zoom` が使うのと同じ範囲の検査）→ `ScalingChange::Shell` → 共有の列で `write_scaling(&kvs, &seat_scaling_sender(world, shown), change)`。書式は `write_scaling` が `zoom.percent().to_string()` で決めるので MCP と同じ（4.9）。`Kvs` は MCP と同じ取り方（席の実行系の `sylphya_reader().kvs(ghost_asker_id(..))`）。
- 連携: `SettingValue::Toggle(b)` → `ScalingChange::BalloonSync(b)` → 同じ（4.7）。
- 上限: `SettingValue::Integer(IntegerEntry::Value(n))` で `n ≥ 1` なら、`limits_memory::write` で App の範囲へ `n.to_string()` を書く仕事を積む。`NotInteger`・`0` は `setting_rejected`（warn・項目・値）を残し、書かずにその番号を受けたことにする → 窓は宣言の値（覚えた値）へ戻る（5.5）。環境変数で決まっている項目への値も同じく断る（窓は変えられない形なので本来届かない）。
- 畳み（`ZoomCoalescer`）: バーの書きは「その席の最新の値と番号」を共有の控え（`Arc<Mutex<..>>`）に置き、列の仕事は走るときに控えの番号が自分より新しければ書かずに抜ける。列は積んだ順なので、MCP の書きを挟んでも最後に書くのは最後に積んだ値（4.4・4.10）。
- 結果: 列の仕事は `WriteOutcome` を `SettingsWritten { seat, item, serial: Option<EditSerial>, value, outcome }` にして `change_sender` で返す（MCP の書きは `serial: None`）。主スレッドの `drain_written` が受けた番号を進め、窓へ送り直す。畳みで書かずに抜けた仕事は何も返さない（後の番号が同じ項目の受けた番号を進める）。
- 今の値の読み: 記述を組むときは、出しているゴーストの 2 つの値を席の部品 `DisplayScaling`（`seat_display_scaling`）から読む。これはゴーストを描いている値そのもので、記憶の番人へ問い合わせないので UI スレッドを待たせない（6.6）。`Kvs::get_in` は番人の返事を待ち、番人はバーを動かしている間の書きも受け持つので、記述を組む道では使わない。
  - `Written`: 表示倍率以外は `setting_changed`（info・項目・ゴースト・前の値・後の値）を残す。表示倍率は `ZoomAdjustment { seat, before, last }` に畳み、`Settled`・窓の `Closed`・相手の選び替え・ほかの項目の変更のどれかで 1 行の `setting_changed` にする（6.7「動かし終えた値」）。
  - `Withheld`（読み取りだけ）: `setting_withheld`（warn）。窓は変えられない形なので本来起きない。
  - `Failed`: `setting_write_failed`（error・項目・ゴースト・値）。その後は sylphya の番人が `write_failure` の致命の道へ送り、areka は今の決まりで終わる（6.3）。設定の窓だけの別の扱いは作らない。
- 上限の `Written` は、列のスレッドの中で `AnimationLimits::set_remembered` を呼んでから知らせる（覚えた値と効く値がそろう）。

**Contracts**: Service [x]

```rust
pub(crate) fn on_changed(world: &mut World, item: SettingId, value: SettingValue, serial: EditSerial);
pub(crate) fn on_settled(world: &mut World, item: SettingId);
pub(crate) fn check_zoom(value: u32) -> Result<DisplayZoom, Rejected>;
pub(crate) fn check_limit(entry: IntegerEntry) -> Result<u64, Rejected>;
```

#### `settings::limits_memory`（`settings/limits_memory.rs`）

**Contracts**: Service [x]

```rust
/// 起動の前に App の範囲から 3 つを読み、`AnimationLimits::set_remembered` へ渡す（1 回だけ）。
pub(crate) fn load_at_boot(app_profile_dir: &Path);
/// App の範囲の書き手の席の `Kvs` で 1 項目を書く仕事を作る（書けたら set_remembered）。
pub(crate) fn write_job(world: &World, seat: GhostSeatId, kind: LimitKind, value: u64, serial: Option<EditSerial>, done: SettingsChangeSender) -> Option<Job>;
```

- 読み: `boot_resolve::read_app_values(dir, &[3 つの鍵])`。値が `limits::parse_limit`（1 以上の整数）で読めないとき、または `MAX_INTEGER_ENTRY` を超えるときは `animation_limit_memory_unreadable`（warn・鍵・値）を残し、その項目は覚えていないものとして既定へ（5.8）。記憶のファイルそのものが読めないときの記録は `load_scope` が既に残す。ゴーストの台詞では伝えない。
- 書き: `app_scope_writer_seat` の席の実行系の `Kvs::put(PersistScope::App, ..)`（`WriteOutcome` を返すので記録と受けた番号に使える）。書き手の席が無いときは `setting_write_unavailable`（warn）を残して書かず、番号を受けたことにする（窓は覚えた値へ戻る）。
- 呼ぶ場所: `main.rs` で `BootContext` を据えた後、最初のゴーストを起こす前に 1 回。

#### 共有の書きの列（`write_queue.rs`）

**Contracts**: Batch [x]

- 引き金: `pub(crate) fn push(world: &mut World, job: Job) -> Result<(), ()>`（`Job = Box<dyn FnOnce() + Send>`）。初めて積むときにスレッド `areka-write-queue` を起こす。
- 入力: 呼び手が検査を済ませた書きの仕事。記録の文脈（`CarriedLog`）を一緒に運ぶ。
- 出力: 仕事の中で結果を呼び手の受け口へ返す。
- 失敗: 起こせない・積めないときは `write_queue_failed`（error・`reason`）を 1 件残して `Err`。仕事の panic は `catch_unwind` で受け、結果の送り手が落ちたことを受け手の側が error で答える（今の MCP と同じ）。
- 順番: 積んだ順に 1 本のスレッドで行う。MCP の `set_property`・設定の窓のどちらも使う。
- `close(world)`: 資源を外す（スレッドは今の仕事を終えて抜ける）。`mcp::close` から呼ぶ。

#### 枠「設定…」（`menu/settings_frame.rs`）

- 供給関数 `settings_item(world, ctx) -> MenuItem`: 名前は `captions::default_label(Frame::Settings)`、リソースは `captions::resource_for(Frame::Settings)`、いつも `enabled`。動作は `settings::open_from_menu(world, ctx.seat)`。
- 位置: `Frame::ORDER` で `Info` の直前。`group_of` は `Info` と同じ群 2（区切り線は「ネットワーク更新〜置き場を外す」の群と「設定… 情報」の群の間）。
- 1 つの枠を足せば、WinUI3 のメニュー・Windows の標準の見た目のメニュー・通知領域のアイコンのメニューに同じ位置と名前で並ぶ（1.6・共通の計画）。

### areka-emo-atlas

#### 上限の解き方（`limits.rs`）

| 項目 | 中身 |
|---|---|
| 役目 | 項目ごとに「環境変数 → 覚えた値 → 既定」で上限を解き、出どころを返す |
| 要件 | 5.1〜5.3・5.6〜5.9 |

**Contracts**: Service [x] / State [x]

```rust
pub enum LimitKind { Frames, Pixels, TotalPixels }
pub enum LimitSource { Env(&'static str), Remembered, Default }
pub struct LimitItem { pub value: u64, pub source: LimitSource }
pub struct LimitsReport { pub frames: LimitItem, pub pixels: LimitItem, pub total_pixels: LimitItem }

impl AnimationLimits {
    /// 今の上限（読み込みのたびに呼ぶ・旧 from_env）。
    pub fn current() -> Self;
    /// 項目ごとの値と出どころ。
    pub fn report() -> LimitsReport;
    /// 覚えた値を差し替える（None は覚えていない）。
    pub fn set_remembered(kind: LimitKind, value: Option<u64>);
}
/// 覚えた値の文字を読む（1 以上の整数だけ）。
pub fn parse_limit(text: &str) -> Option<u64>;
pub(crate) fn resolve(env: Option<u64>, remembered: Option<u64>, default: u64) -> LimitItem; // 純粋
```

- 状態: 環境変数は `OnceLock<[Option<u64>; 3]>` でプロセスに 1 回だけ読む（起動している間に変えても効かない今の約束のまま）。読めない値（数でない・0・負・UTF-8 でない）は `None` にして `warn!`（名前と値）を 1 回出す（5.7・今の「既定にする」を変える）。覚えた値は `static REMEMBERED: [AtomicU64; 3]`（0 は覚えていない）。
- `current()` は呼ぶたびに `resolve` で解く。呼ぶ所（10 か所）は読み込みのたびに呼んでいるので、変えた値は次の読み込みから効き、読み込み済みの絵は読み直さない（5.3・5.4）。
- `judge` と上限を超えた絵の扱いは変えない（5.9）。

### areka-session

#### 台本の受け口（`readme_cue.rs`・`readme.rs`・`body_systems.rs`）

**Contracts**: Event [x]

- `ReadmeCueSink::emit` が `(name, selector) == ("open", "configurationdialog")` を自己選別し、`ReadmeRequest::Settings { id: Option<String> }`（第 2 引数）を送る。3 つ目より後の引数は読まない。
- `readme.rs` の取り出しが `(BodySystems::of(world).open_settings)(world, seat, id.as_deref())` を呼ぶ。既定の口（本体を差し込まない走り）は `settings_open_skipped`（debug）を残すだけ。
- 台本の残りは止めない（送るだけ・8.6）。
- 消費者台帳に `("open", Some("configurationdialog"), ReadmeSink)` を 1 行足す。

## Data Models

### Domain Model

- 値の持ち主: 表示倍率と連携＝ゴーストの記憶（Ghost の範囲・既存の鍵）。動く絵の上限＝areka の記憶（App の範囲・新しい鍵 3 つ）。窓は持たない。
- 起動の間だけ持つもの: 前回開いていたページ（`SettingsDesk.last_page`）。記憶には書かない。
- 不変条件: 窓に出す宣言の値は、主スレッドが覚えた値か、まだ受けていない利用者の下書きのどちらか。受け終えた後は必ず覚えた値。

### Logical Data Model

| 鍵（正準の名前） | 範囲 | 値の書式 | 既定 | 名前で書けるか |
|---|---|---|---|---|
| `areka.scaling.shell` | Ghost | 25〜400 の整数の文字 | `100` | MCP だけ（既存） |
| `areka.scaling.balloonsync` | Ghost | `true`／`false` | `true` | MCP だけ（既存） |
| `areka.animated_image.max_frames` | App | 1〜9999999999 の整数の文字（先頭の 0 なし） | 無し（既定は emo-atlas の 1,024） | 書けない（`file`） |
| `areka.animated_image.max_pixels` | App | 同上 | 無し（67,108,864） | 書けない |
| `areka.animated_image.max_total_pixels` | App | 同上 | 無し（268,435,456） | 書けない |

- 置き場は今の `profile\areka\` の App の範囲のファイル。ファイルの形も依存も変わらない。
- 「覚えていない」は鍵が無い状態。既定の値は書かない（既定が後で変わったときに追うため）。

### Data Contracts & Integration

- 窓 → 主スレッドの知らせ: `Notice::Settings(SettingsNotice)`。届いた順に `take_notices` で取り出す。
- 主スレッド → 窓: `Job::ShowSettingsWindow`・`Job::RefreshSettingsWindow`。届いた順に reactor のスレッドで行う。
- 書きの列 → 主スレッド: `SettingsWritten`（受けた番号と結果を運ぶ・置き場を読み直さない）。窓に出す表示倍率の値は席の `DisplayScaling` から取る。`waking_channel` で主スレッドを起こす。

## Error Handling

### Error Strategy

| 起きること | 扱い | 記録 |
|---|---|---|
| ランタイムの無い状態で「設定…」 | ランタイムの案内（9.1） | `settings_window_requested`＋既存の案内の記録 |
| 同じ状態で台本 | 記録だけ・台本は進む（8.6） | `settings_window_unavailable`（warn） |
| 起動の失敗・止まった | 記録だけ（9.2） | `settings_window_unavailable`（warn・Stopped は debug） |
| 持ち主の席が無い・起きている席が無い | 記録だけ・次の頼みでまた確かめる（9.4） | `settings_window_unavailable`（warn・`reason`） |
| 記述が空・送れない | reactor 側で記録（9.4） | `reactor_settings_window_failed`（warn／error・`step`） |
| 上流の中で窓を作る・前へ出す・閉じるのに失敗 | windows-reactor に従う（9.4・上流の `drain` の panic はプロセスを止める） | 上流の panic の記録（既存） |
| 範囲の外・整数でない上限 | 書かずに欄を覚えた値へ戻す（5.5） | `setting_rejected`（warn） |
| 環境変数の値が読めない | 無いものとして扱う（5.7） | `animated_image_limit_env_unreadable`（warn・名前・値・1 回） |
| 覚えた上限が読めない | 既定・動かし続ける・台詞なし（5.8） | `animation_limit_memory_unreadable`（warn） |
| 書けない | 今の致命の決まり（6.3） | `setting_write_failed`（error）＋既存の `memory_write_failed` |
| 書きの列を起こせない・積めない | 書かない・番号を受けて欄を戻す | `write_queue_failed`（error） |
| 書きの仕事が答えずに消えた | 番号を受けて欄を戻す | `setting_write_lost`（error） |

### Monitoring

- 記録の target は `areka::settings`・`areka::menu::settings_frame`・`areka_reactor`（窓）・`areka_emo_atlas`（上限）。どの失敗の道も、抜ける前に 1 行残す。

## Testing Strategy

決定論のテストは、本番のファイルと同じディレクトリの兄弟の `*_tests.rs` に置く（`structure.md`）。

### 決定論のテスト（10.5）

- `menu/plan_tests.rs`・`mod_registry_tests.rs` ほか: 最上位の並びが 16 で「設定…」が「情報」の直前・区切り線の位置（1.1・1.6）。
- `menu/captions_tests.rs`: `configurationbutton.caption` が空でなければその文、値なし・空・照会の失敗は「設定…」（1.2・1.3）。
- `settings/model_tests.rs`: ページの一覧の順と名前、見出しと項目の並びと名前と単位（2.2〜2.5）、`page_for_dialog_id`（`ghost2`・`developer`・6 節の「無い」ID・`display`・`talk`・`network2`・知らない ID・`None`・8.2〜8.4）、`next_shown_seat`（3.6）、選び替えの印は 2 体以上のときだけ（3.2・3.3）、読み取りだけで全項目が変えられない形と知らせ（6.4）、環境変数の項目が変えられない形と名前の文（5.6）、範囲の文（5.10）、`capped_notes`（100% 以下は下げない・384 DPI を超える画面・境目・4.11）。
- `settings/apply_tests.rs`: `check_zoom`（24・25・400・401）、`check_limit`（0・1・`MAX_INTEGER_ENTRY`・`MAX_INTEGER_ENTRY + 1`・`NotInteger`）、選択肢と覚えた値の対応、畳みの規則（新しい番号が控えに在れば書かない・MCP を挟んだ順で最後の値が残る・4.4・4.10）、`ZoomAdjustment` の 1 行の記録（`Settled`・閉じた・選び替え）、`Failed` の記録の後に別の扱いをしないこと（6.3）。
- `settings/limits_memory_tests.rs`: 覚えた値の読み（無い・`0`・`abc`・`1024`）と記録（5.8）。
- `settings/settings_tests.rs`（World）: メニューから開くと出すゴーストが持ち主、開いていれば持ち主だけ替えてページは `Keep`、席の切り替え・終わり・増減で送り直す記述（3.4〜3.7・7.2）、ランタイムの無い状態でメニューは案内・台本は記録だけ（8.6・9.1）、`FirstExit` の後は何も送らない（7.6）。ゴーストを切り替えた直後・席を足した直後に送る記述が、新しいゴーストの表示倍率と連携を出すこと（前のゴーストの値や既定を出さない・3.5・3.7）。記述を組む道が記憶の番人へ問い合わせないこと。
- `areka-emo-atlas/src/limits_tests.rs`: `resolve` の順（環境変数 → 覚えた値 → 既定）、読めない環境変数は無いもの、`set_remembered` の後の `current`（5.2・5.3・5.6・5.7）。
- `areka-reactor/src/reactor_thread/window/settings_tests.rs`: `shown`（下書きと受けた番号）、相手の鍵が変わると下書きを捨てる、`slider_value`・`integer_entry`（NaN・小数・負・`MAX_INTEGER_ENTRY + 1`・`2^53`）・`preset_index`、ページの要求（`Keep` と `Select`）。
- `areka-reactor/src/foundation_tests.rs`: `Starting` の間は 2 つの仕事を溜め、使えない・止まったときは送らない。`Notice::Settings` が `take_notices` に届いた順に出る。
- `areka-reactor/src/lib_tests.rs`: `windows_reactor` を綴るのが今の 2 か所だけ（新しい `window/settings.rs` は区画の中）。
- `areka-session/src/readme/readme_cue_tests.rs`: `\![open,configurationdialog]`・`\![open,configurationdialog,ghost2]` を送り、他の選別子は読み飛ばす（8.1）。消費者台帳の一意性の檻が通る。
- `mcp/set_property_tests.rs`: 共有の列に移っても積んだ順と記録が今のまま。表示倍率の `Written` で設定の窓の窓口へ値が届く（6.5）。

### 実機の確かめ（10.6・排他テストの机）

- `crates/areka/tests/reactor_real_run.rs` に筋書き `settings` を足す（`reactor/env.rs` の `TrialScenario`・`reactor/trial.rs`）。メニューから開く・Esc・閉じるボタン・閉鎖要求（`WM_CLOSE`）・areka の終わりで閉じる・プロセスが残らないことを記録で確かめる。
- 手で確かめて日付つきで残す: 表示倍率のバー・選択肢・連携でその場でゴーストの大きさが変わる、上限を変えた後の読み込み、起動し直した後に値が残る、`NumberBox` の確定（Enter・フォーカス・閉じる）と数でない文字の戻り方、`Border` に「動かし終えた」が届くか、`ComboBox` の一覧の中の Esc、キーボードだけの操作と読み上げの名前（2.7）、メニューを開いても設定の窓が最前面にならない（7.9）、タスクバーと Alt＋Tab（7.8）。

## Performance & Scalability

- バーを動かしている間の書きは、上流が束ねた `ValueChanged` ごとに 1 件で、列の畳みで書き込みは列の速さまでに減る。書きは列のスレッドで行い、UI と描画を止めない（6.6）。
- 記述の送り直しは窓が開いている間だけで、変わった時点が分かるとき（書けた・席が変わった・選び替えた）にだけ送る。毎フレーム比べる仕組みは作らない。

## Decisions / Risks

設計の討議で決めた事柄。12 だけは実機の確かめに残る。

1. **バーを動かし終えたことの知り方**（6.7 の記録の区切り）: 上流の `Slider` には終わりの知らせが無い。決め＝バーを包む `Border` の `on_pointer_released`・`on_pointer_capture_lost`・`on_pointer_canceled`・`on_key_up`・`on_lost_focus` で `Settled` を送る（上流 sample `task-manager` の書き方）。`Slider` のつまみが知らせを「済み」にして `Border` へ届かないときのために、窓の `Closed`・相手の選び替え・ほかの項目の変更でも 1 行に畳んで記録する。覚える値（4.4）はこの知らせに関わらない。実機で届かないと分かったときも、この区切りで足りる。
2. **バーを動かしている間の書きの量**: 決め＝上流が束ねた `ValueChanged` ごとに書きの列へ積み、列の畳みで古い値を書かずに飛ばす。書き込みの回数は列の速さまでに収まる。動かしている間は席へ大きさだけを送り、動かし終えた値だけを覚える案は、席へ値を送る新しい道（`display_scaling.rs` の近く）を要り、終わりの知らせ（1）に覚える値が頼ることになるので採っていない。
3. **消費者台帳への 1 行**: `\![open,configurationdialog]` を受け口が担当するには `crates/areka-runtime/src/consumer_ledger.rs` の `CANONICAL_ROWS` に 1 行が要る。同じウェーブの `window-timed-directives` もこのファイルを触る（ウェーブの約束の一覧に無い）。決め＝表に 1 行だけ足し、着地の順で行の位置を合わせる。後から着地する方が先の行を取り込む。`window-timed-directives` のセッションへ知らせた。
4. **`AnimationLimits::from_env` の改名**（決めた）: 中身が「環境変数だけ」でなくなるので `current` へ改める。呼ぶ所は 10 か所（`areka-emo-atlas/src/lib.rs` 2・`areka-emo-present/src/balloon.rs` 2・`shell_target.rs` 3・`areka-runtime/src/assets.rs` 3）。同じウェーブの `seriko-animation-options` の 35 本とも `window-timed-directives` の触るファイルとも重ならない。
5. **区切り線の群**: 決め＝「設定…」を「情報」と同じ群に入れ、群は {ゴースト〜バルーン位置初期化}{ネットワーク更新〜置き場を外す}{設定… 情報}{終了 すべて終了}。
6. **整数の欄の最大の値と範囲の文**: 決め＝欄が受ける最大の整数は 9,999,999,999（10 桁・`MAX_INTEGER_ENTRY`）。上流の `NumberBox` は 11 桁以上の値を丸めて出し、書式の口が無いため（実機の測り・12）。これを超える値は「整数でない」と同じに断って記録し、欄のそばの文は「1〜9999999999 の整数」を出す。覚えた値がこれを超えるときは読めない値と同じに扱う（5.8）。環境変数の値には最大を設けない（その欄は変えられない形で出す）。
7. **出しているゴーストが終わったときの移り先**: 決め＝起きた順で最初の席（`GhostSeatIndex::in_boot_order`）。選び替えの一覧も起きた順に並べる。
8. **下げて描いている値の示し方**: 決め＝出しているゴーストのキャラクターの窓の DPI のうち、上限に掛かるものごとに「拡大率 R% の画面では N% で描いています」を 1 文ずつ出す。
9. **読み取りだけの走りの相手の選び替え**: 決め＝項目はすべて変えられない形にし、相手の選び替え（見るだけの操作）は使えるままにする。
10. **App の範囲の鍵の名前**: 決め＝`areka.animated_image.max_frames`・`areka.animated_image.max_pixels`・`areka.animated_image.max_total_pixels`（環境変数の名前にそろえる）。
11. **書きの列の名前**: 共有にするので、スレッドの名前を `mcp-set-property` から `areka-write-queue` へ、記録の名前を `mcp_set_property_queue_failed` から `write_queue_failed` へ改める。決め＝改める（今の記録を読む道具は `crates/areka` の試験だけ）。
12. **実機でしか分からない上流の振る舞い**: `NumberBox` の既定の書式（大きな数の表示・桁区切り。2026-12-20 の実機の測りで 11 桁以上が丸めて出ると分かり、6 の最大を 10 桁にした）と、窓を閉じるときの確定していない入力（6.2）、`NavigationView` の既定のキー操作と読み上げ（2.7）、`ComboBox` の開いた一覧の中の Esc。設計は「どちらでも覚えた値と出す値が食い違わない」形にしてあり、実機の答えで記述の形は変わらない。

## Supporting References

- 調べの記録・案の比べ・上流のソースの行は `research.md` の「設計の段の調べ」の節。
