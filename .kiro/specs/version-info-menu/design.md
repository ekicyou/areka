# 設計: version-info-menu

## Overview

**目的**: 右クリックメニューの「説明書」の位置に「情報」サブメニューを置き、その中に「説明書」と「バージョン情報」を並べる。「バージョン情報」を選ぶと、areka の版・CPU の種別・本体のライセンス・リポジトリの URL・第三者のライセンスの全文を 1 つの WinUI3 の窓に出す。

**利用者**: 不具合を報告する人は、窓のボタン 1 つで `areka 0.4.0 (x64)` の 1 行を写す。ライセンスを読みたい人は、配布物のファイルを探さずに全文を読む。ゴーストの作者は `inforootbutton.caption`・`firststaffbutton.caption` で項目名を決める。

**影響**: メニューの最上位の「説明書」（`Frame::Readme`）を「情報」（`Frame::Info`）に置き換える。`areka-reactor` に、初めての長く開いたままの窓「文章の窓」を足す。後の窓の spec（`reactor-settings-window`・`readme-viewer`）は、この窓を開く道（`Foundation::show_text_window`）と reactor のスレッドの窓の置き方に乗る。

### Goals
- 最上位の項目を 15 のまま保ち、「情報」の中に「説明書」「バージョン情報」を並べる（WinUI3 と Win32 の両方のメニュー・キャラクターと通知領域の両方の右クリック）。
- 文章の窓を、開けないときも panic せず、記録を残して areka を動かし続ける作りで足す。
- 版とライセンスの全文を exe に埋め込み、版上げで手で直す所を増やさない。

### Non-Goals
- 設定の窓・窓との値の受け渡し（`reactor-settings-window`）。文章の窓は値を返さず、`Notice` に腕を足さない。
- Markdown の整形・ゴーストの説明書を窓で読むこと（`readme-viewer`）。
- 窓の大きさ・位置の記憶、窓のアイコンの指定（OS の既定のまま）。
- OS の版・Windows App Runtime の版・ゴーストの情報・組み立ての日時とコミットを窓に出すこと。
- 配布の zip・`tools/` の変更。

## Boundary Commitments

### This Spec Owns
- メニューの枠 `Frame::Info`（「情報」サブメニュー）と、その子 2 つ（「説明書」「バージョン情報」）の供給関数と動作。
- 照会の許可表への `inforootbutton.caption`・`firststaffbutton.caption` の追加。
- 窓に出す文章の組み立て（題・上の部分・報告の情報の 1 行・写すボタンの文言・第三者のライセンスの全文）。純粋な関数として `crates/areka` に置く。
- 「バージョン情報」を選んだときの分かれ道（窓を開く・ランタイムの案内・記録だけ）。選んだ時点の土台の状態で決める。
- `areka-reactor` の公開の口 `Foundation::show_text_window` と型 `TextWindowDescription`・`CopyButton`。
- reactor のスレッドの文章の窓（作る・前へ出す・閉じる・畳む順・クリップボードへ写す・記録）。
- メニューの最前面の処理（`reactor_thread/menu.rs`）から文章の窓を外すこと。
- `dist/README.txt` の 3 か所・網羅台帳の 3 行・実機の確かめの筋書き `info`・測りの記録。

### Out of Boundary
- メニューのほかの整理（置き場・位置初期化のサブメニュー化）。
- 窓の在否・閉じたことの呼び手への知らせ（`Notice` の腕）。要る spec が足す。
- 窓の種類を複数持つための鍵（窓ごとの key）。文章の窓は reactor 全体で 1 つ。
- 生成物 `THIRD-PARTY-NOTICES.md` の作り方の変更（根のファイルは zip のファイルの上位集合で、要件 4.5 はそのまま満たす）。
- 上流 `windows-reactor` の窓の口（`ApplicationView::window`）の利用。

### Allowed Dependencies
- `crates/areka` → `areka-reactor` の公開の口（`Foundation`・`FoundationState`・`UnavailableReason`・新しい `TextWindowDescription`・`CopyButton`）。
- `crates/areka` → `areka-session::readme`（「説明書」の今の開き方）・`menu/runtime_guide.rs` の `guide_action`。
- `areka-reactor` → 自前の束縛（`src/bindings.rs`・指示書 `crates/tool-bindings/src/areka-reactor.txt`）。WinUI の名前は名前空間つきで書く。
- 新しい外部クレートは足さない。`Cargo.toml`・`Cargo.lock` は変えない。
- `windows_reactor` の綴りは `reactor_thread/app.rs` の外に出さない（文章の窓は上流の型を使わない）。

### Revalidation Triggers
- `TextWindowDescription`・`CopyButton` の形、`Foundation::show_text_window` の振る舞い（1 つだけ・開いていれば前へ出す・結果を返さない）を変えたとき → `reactor-settings-window`・`readme-viewer` が確かめ直す。
- 文章の窓の `Stage` の畳む順を変えたとき → 要件 5.7 の実機の確かめをやり直す。
- 上流の XAML の `Application` の `DispatcherShutdownMode` が `OnExplicitShutdown` でなくなったとき（`windows-reactor` の版上げ）→ 文章の窓を閉じると reactor のスレッドが終わる。`tech.md` の「上流に頼る所」に足して版上げの確かめに入れる。
- `Frame` の並び・`group_of` を変えたとき → メニューの並びのテストと `dist/README.txt` の 172 行目。

## Architecture

### Existing Architecture Analysis
- メニューは枠ごとに供給関数を登記する作り（`MenuRegistry`）で、`ItemBody::Submenu`・子の `caption_resource` の照会・WinUI3 と Win32 の描き分けが在る。「情報」はこの作りに乗り、計画・描き分けのコードは変えない。
- `areka-reactor` は主スレッドから `Job` を線で送り、reactor のスレッドの `drain` が順に走らせる。結果を待たない仕事（`SetIcon` など）は `send_if_open` を通り、「起動中」の仕事は線に溜まって「使える」になった後に走る。文章の窓はこの形に乗るので、帳簿（`ledger.rs`）は変えない。
- reactor のスレッドの持ち物は thread_local の `Stage { menu, host }` で、`close_stage` が畳む。部品の状態は部品のファイルの thread_local（`menu.rs` の `PARTS`）に置き、WinUI の呼び出し（イベントを同期で起こしうる）の間は借りを持たない。文章の窓も同じ決まりで作る。
- 上流の `ApplicationView::window`＋`show_window` は、窓を作る失敗を `drain` の中で `open_component_window(..).unwrap()`、前へ出す失敗を `restore_and_activate().unwrap()` で panic にする。失敗するのは窓を作る・`Closed` を付ける・`Activate` の COM の呼び出しそのもので、呼ぶ前に確かめる手段が無い。呼び戻しの中の panic はプロセスを止めるので、要件 7.2 と areka の決まり（panic は致命のときだけ）を守れない。よって上流の窓の口は使わず、自前の束縛で WinUI の `Window` を作る（詳しくは `research.md` の 11 章）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph AREKA_MAIN[areka main thread]
        Plan[menu plan and describe]
        InfoFrame[info_frame]
        VersionInfo[version_info]
        Guide[runtime_guide]
        Desk[ReactorDesk]
    end
    subgraph REACTOR[areka-reactor]
        Foundation[Foundation]
        Bridge[Job line]
        Drain[reactor_thread drain]
        TextWindow[text_window]
        MenuPart[menu]
        Host[host]
    end
    Plan --> InfoFrame
    InfoFrame --> VersionInfo
    InfoFrame --> Guide
    InfoFrame --> Desk
    Desk --> Foundation
    Foundation --> Bridge
    Bridge --> Drain
    Drain --> TextWindow
    Drain --> MenuPart
    MenuPart --> TextWindow
    MenuPart --> Host
```

- **選んだ型**: 今の「主スレッド → 線 → reactor のスレッドの部品」の型をそのまま使い、部品を 1 つ足す。
- **境界**: 文章の中身（版・ライセンス・題・ボタンの文言）は `crates/areka` の `version_info.rs` だけが知る。`areka-reactor` は受けた文字列を描き、写すボタンの文字列をクリップボードへ置くだけで、版もライセンスも知らない。
- **依存の向き**: `version_info`（純粋・文字列だけ）→ `info_frame`（枠と動作）→ `ReactorDesk`／`runtime_guide` → `areka-reactor` の公開の口 → `reactor_thread/text_window`。`menu.rs` は `text_window` の読み口（今の窓の取っ手）だけを読む。逆向きの参照は作らない。
- **steering との合い方**: `areka-reactor` は描くことだけを持つ（structure.md）。メッセージボックスを出さず、失敗は `error!` で返す。依存を足さない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| UI | WinUI3（Windows App Runtime 2.6.4 以上）の `Microsoft.UI.Xaml.Window`・`Grid`・`StackPanel`・`ScrollViewer`・`TextBlock`・`Button` | 文章の窓 | 自前の束縛（windows-bindgen 0.103・指示書 `areka-reactor.txt`）で呼ぶ。`IWindowNative` は写してある `extras.winmd` に在る |
| UI | `Windows.ApplicationModel.DataTransfer.Clipboard`・`DataPackage` | 報告の情報を写す | 既定のメタデータ（`--in default`）。reactor のスレッドは STA |
| 土台 | `windows-reactor` `=0.101.0`（変えない） | XAML の `Application` とメッセージループ | 上流は `DispatcherShutdownMode::OnExplicitShutdown` を立てる。文章の窓を閉じてもループは終わらない（上流に頼る所として `tech.md` へ足す） |
| 埋め込み | `include_str!`・`env!("CARGO_PKG_VERSION")`・`std::env::consts::ARCH` | 版・CPU・ライセンスの文 | 依存の追加なし。exe は約 170KB 増える |

## File Structure Plan

### Directory Structure
```
crates/areka-reactor/src/
├── api.rs                         # TextWindowDescription・CopyButton を足す
├── lib.rs                         # 2 つの型を pub use に足す
├── bridge.rs                      # Job::ShowTextWindow を足す
├── foundation.rs                  # Foundation::show_text_window を足す
├── foundation_tests.rs            # 起動中に溜まる・使えないときは送らない、を固定
├── lib_tests.rs                   # 新しい型を Send・所有の検査に足す
├── bindings.rs                    # 生成物（作り直す）
└── reactor_thread/
    ├── mod.rs                     # mod text_window・Stage に text を足す・run_job の腕
    ├── text_window.rs             # 新規: 文章の窓（作る・前へ出す・閉じる・写す・記録）
    ├── text_window_tests.rs       # 新規: 窓の控えの移り変わり（純粋）を固定
    ├── menu.rs                    # 最前面の処理と前面の控えから文章の窓を外す
    ├── menu_tests.rs              # 外す判定を固定
    └── host.rs                    # theme_from_registry を pub(super) にする（色の読みを共有）

crates/areka/src/menu/
├── mod.rs                         # Frame::Readme → Frame::Info・登記・readme_item を info_frame へ移す
├── info_frame.rs                  # 新規: 「情報」の枠・子 2 つ・「バージョン情報」の動作と分かれ道
├── info_frame_tests.rs            # 新規: 枠の中身・分かれ道を固定
├── version_info.rs                # 新規: 窓に出す文章の組み立て（純粋）
├── version_info_tests.rs          # 新規: 報告の 1 行・上の部分・題・全文の一致を固定
├── captions.rs                    # FRAME_CAPTIONS の行・INFO_CHILD_CAPTIONS を足す
├── plan.rs                        # group_of の腕の名前
└── runtime_guide.rs               # add_guide の借りる枠の名前・open_guide を切り出す
```

### Modified Files（すべて既存のファイル・新しいファイルは上の 6 つだけ）

**areka-reactor**
- `crates/areka-reactor/src/api.rs` — `TextWindowDescription`・`CopyButton` を足す。
- `crates/areka-reactor/src/lib.rs` — 2 つの型を `pub use` に足す。
- `crates/areka-reactor/src/bridge.rs` — `Job::ShowTextWindow(TextWindowDescription)`。
- `crates/areka-reactor/src/foundation.rs` — `show_text_window`（`send_if_open` に乗る）。
- `crates/areka-reactor/src/foundation_tests.rs` — 起動中・使える・使えない・止まったでの送り方。
- `crates/areka-reactor/src/lib_tests.rs` — `api_types_are_send_and_owned`・`bridge_types_are_send_and_owned` に新しい型。
- `crates/areka-reactor/src/reactor_thread/mod.rs` — `mod text_window;`・`Stage` の先頭に `text: TextWindowPart`（最初に落ちる）・`run_job` の `Job::ShowTextWindow` の腕。
- `crates/areka-reactor/src/reactor_thread/menu.rs` — `thread_popups` が文章の窓を数えない・`hold_foreground` が文章の窓を控える相手として扱う。
- `crates/areka-reactor/src/reactor_thread/menu_tests.rs` — 上の判定。
- `crates/areka-reactor/src/reactor_thread/host.rs` — `theme_from_registry` を `pub(super)` にする（中身は変えない）。
- `crates/areka-reactor/src/bindings.rs`（生成物）・`crates/tool-bindings/src/areka-reactor.txt` — 文章の窓とクリップボードの名前を足す（下の「束縛に足す名前」）。

**areka（本体）**
- `crates/areka/src/menu/mod.rs` — `Frame::Readme` を `Frame::Info`（注釈「⑪ 情報」）に替える・`ORDER`・`wire_menu` が `Frame::Info` に `info_frame::info_item` を登記する・`readme_item`／`open_readme` を `info_frame.rs` へ移す・`mod info_frame; mod version_info;`・冒頭の `//!` の「説明書・終了」を「情報・終了」に直す。
- `crates/areka/src/menu/captions.rs` — `FRAME_CAPTIONS` の行を `(Some("inforootbutton.caption"), Frame::Info, "情報")` に替え、子の名前の表 `INFO_CHILD_CAPTIONS` を足す。
- `crates/areka/src/menu/plan.rs` — `group_of` の `Frame::Readme => 2` を `Frame::Info => 2`。
- `crates/areka/src/menu/runtime_guide.rs` — `add_guide` が借りる枠を `Frame::Info`・`guide_action` の中身を `open_guide` に移す（働きは変えない）。
- 枠の名前を引くテスト 18 個（名前の置き換えだけ）: `crates/areka/src/menu/{captions_tests, ghost_frame_tests, install_frame_tests, mod_registry_tests, mod_wiring_tests, plan_tests, reactor_show_poll_tests, reactor_show_tests, runtime_guide_tests, shell_frame_tests, tray_open_tests, trigger_flow_tests, trigger_origin_tests, trigger_show_tests, update_frame_tests}.rs`・`crates/areka/src/session_tests/{ghost_session_restart_tests, ghost_session_switch_tests}.rs`・`crates/areka/src/reactor/icon_actions_tests.rs`（1 行）。「説明書」が最上位に在ることを確かめるテスト（`mod_wiring_tests` の `the_readme_item_follows_the_file_at_snapshot_time` ほか）は「情報」の子を見る形に直す。
- `crates/areka/src/reactor/env.rs`・`env_tests.rs`・`trial.rs`・`trial_tests.rs` — 確かめの走りの筋書き `info` を足す（新しいファイルは置かない・`reactor/mod.rs` は触らない）。
- `crates/areka/tests/reactor_real_run.rs` — 筋書き `info` の実機の試験 2 本。

**そのほか**
- `crates/areka-kanade/src/schedule/resources.rs` — `ALLOWED_RESOURCE_IDS` に 2 名（26 名）・注釈の数と内訳・凍結のテストの数と文。
- `doc/ukadoc-coverage/ledger/shiori.toml` — `inforootbutton.caption`・`firststaffbutton.caption`（持ち主 `version-info-menu`）・`callghostrootbutton.caption`（持ち主 `ghost-call`）の 3 行を `implemented` に。`doc/ukadoc-coverage/report/` は `cargo run -p ukadoc-survey -- report` と `report-summary` で作り直す（手で直さない）。
- `dist/README.txt` — 172 行目（最上位の並び）・193 行目（「説明書」の説明を「情報」の説明に）・559 行目（ライセンスの節）。2026-12-24 より前に着地させる。
- `doc/testing.md` — 土台の実機の試験の節に筋書き `info` の 1 行。
- `.kiro/steering/tech.md`・`.kiro/steering/structure.md` — 上流に頼る所（`OnExplicitShutdown`）・筋書き `info`・`areka-reactor` の部品の一覧と境界の文・`menu/` の module の一覧。
- `.kiro/specs/version-info-menu/research.md` — 実機の測りの記録（要件 8.4）。

### 束縛に足す名前（`areka-reactor.txt`）
- 窓: `Microsoft.UI.Xaml.Window` の生成・`IWindow::{put_Content, put_Title, Activate, Close, add_Closed}`・`IWindowNative::get_WindowHandle`（`extras.winmd`）・`IsIconic`・`SW_RESTORE`。
- 色: `IFrameworkElement::put_RequestedTheme`・`Microsoft.UI.Xaml.Controls.Border`（`put_Child`・`put_Background`）・`Microsoft.UI.Xaml.Media.SolidColorBrush`・`IWindow2::get_AppWindow`・`Microsoft.UI.Windowing.AppWindow::get_TitleBar`・`IAppWindowTitleBar3::put_PreferredTheme`・`TitleBarTheme`。
- 部品: `Microsoft.UI.Xaml.Controls.{StackPanel, ScrollViewer, TextBlock, Button}` の生成・`ITextBlock::{put_Text, put_IsTextSelectionEnabled, put_TextWrapping}`・`IContentControl::put_Content`・`IButtonBase::add_Click`・`Grid` の行（`RowDefinition`・`GridLength`・`Grid::SetRow`）・`IUIElement::{add_PreviewKeyDown, Focus}`・`KeyRoutedEventArgs::get_Key`・`Windows.System.VirtualKey::{Escape}`・余白（`put_Padding`・`put_Spacing`）。
- 写す: `Windows.ApplicationModel.DataTransfer.DataPackage`（生成・`SetText`）・`Clipboard::{SetContent, Flush}`。
- 正確な名前の綴りは実装で生成器に通して決め、使わない名前の警告 0 を保つ。

## System Flows

### 「バージョン情報」を選んだとき

```mermaid
sequenceDiagram
    participant User
    participant Menu as menu plan
    participant Info as info_frame
    participant Desk as ReactorDesk
    participant F as Foundation
    participant R as reactor thread
    participant W as text_window
    User->>Menu: choose version info
    Menu->>Info: action after menu closed
    Info->>Desk: read state
    alt Usable or Starting
        Info->>F: show_text_window
        F->>R: Job ShowTextWindow
        R->>W: show
        alt no window
            W->>W: create and activate
        else window open
            W->>W: restore and activate
        end
    else RuntimeMissing or RuntimeTooOld
        Info->>Info: runtime guide
    else other unavailable or stopped or no desk
        Info->>Info: warn log only
    end
```

- 分かれ道は `info_frame::decide(state)` の純粋な関数が決める（要件 7.1・7.5・7.6・7.7）。どのメニュー（WinUI3／Win32）から選んだかは見ない。
- 「起動中」の仕事は線に溜まり、「使える」になった後の最初の `drain` で走る（要件 7.5）。起動が失敗すると溜まった仕事は走らず、起動の失敗は `reactor_start_failed` で記録される。選んだことは呼び手が `version_info_requested`（`state=starting`）で残す。

### 文章の窓の控えの移り変わり

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Open: show and create ok
    Empty --> Empty: show and create failed
    Open --> Open: show raises
    Open --> Closed: Closed event
    Closed --> Open: show drops old and creates
    Closed --> Empty: teardown
    Open --> Empty: teardown closes
```

- `Closed` の受け手の中では控えを落とさない（受け手を外す取り消しを走っている受け手の中で落とすと、走っている受け手が外れる＝`menu.rs` と同じ理由）。閉じた印だけを立て、古い控えは次の `show` か畳むときに落とす。
- 作る途中で失敗したら、作った `Window` を `Close` してから記録し、控えは `Empty` のまま。次の `show` でもう一度作る（要件 7.3）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 「説明書」の位置・単独の群に「情報」 | MenuFrames, InfoFrame | `Frame::Info`・`group_of` | — |
| 1.2 | 最上位に「説明書」を出さず 15 のまま | MenuFrames | `Frame::ORDER`（15） | — |
| 1.3 | 中は「説明書」「バージョン情報」の順 | InfoFrame | `info_item` | — |
| 1.4 | 見出しは常に選べる | InfoFrame | `MenuItem.enabled = true` | — |
| 1.5 | どのキャラクターでも同じ | InfoFrame | 供給関数はスコープを見ない | — |
| 1.6 | 通知領域の右クリックでも同じ | InfoFrame | 今の `tray_open` の写し | — |
| 1.7 | Win32 のメニューにも同じ | InfoFrame | 今の `plan`／`win32` | — |
| 2.1 | 移した「説明書」は今と同じに開く | InfoFrame | `open_readme`（移すだけ） | — |
| 2.2 | 説明書が無いときは子だけ灰色 | InfoFrame | 子の `enabled = readme::is_available` | — |
| 2.3 | `readmebutton.caption`・既定名「説明書」 | InfoFrame, Captions | `INFO_CHILD_CAPTIONS` | — |
| 3.1 | `inforootbutton.caption` を見出しに | Captions, KanadeAllowList | `FRAME_CAPTIONS`・許可表 | — |
| 3.2 | `firststaffbutton.caption` を項目名に | Captions, KanadeAllowList | 子の `caption_resource` | — |
| 3.3 | 空・無返事・失敗は既定名と記録 | Captions | 今の `interpret`・`caption_for` | — |
| 3.4 | `&` をアクセスキーとして扱う | Captions | 今の `caption_for`・`describe` | — |
| 3.5 | SHIORI 無しでも既定名で出す | Captions | 今の照会の道 | — |
| 4.1 | 描ける状態で選ぶと窓を 1 つ開く | InfoFrame, TextWindow | `show_text_window` | 選んだとき |
| 4.2 | 上の部分は版・CPU・本体のライセンス・URL だけ | VersionInfo | `header` | — |
| 4.3 | 下の部分は全文を字のまま・スクロール | VersionInfo, TextWindow | `body`・`ScrollViewer` | — |
| 4.4 | 版は `Cargo.toml` の版だけで決まる | VersionInfo | `env!("CARGO_PKG_VERSION")` | — |
| 4.5 | 全文は根の `THIRD-PARTY-NOTICES.md` と同じ | VersionInfo | `include_str!` | — |
| 4.6 | 隣のファイルを探さない | VersionInfo | `include_str!` | — |
| 4.7 | マウス・Ctrl＋A・Ctrl＋C で写せる | TextWindow | 選べる `TextBlock` | — |
| 4.8 | どのゴーストからでも同じ中身 | VersionInfo | 引数にゴーストを取らない | — |
| 4.9 | OS・ランタイム・ゴーストの情報を出さない | VersionInfo | `header` の組み立て | — |
| 4.10 | 題は固定「areka のバージョン情報」 | VersionInfo | `TITLE` | — |
| 4.11 | 写すボタンで報告の 1 行を写す | VersionInfo, TextWindow | `CopyButton`・`report_line` | — |
| 4.12 | 写したことを窓に出す | TextWindow | `CopyButton.done` | — |
| 4.13 | 写せないときは記録だけ | TextWindow | `reactor_text_window_copy_failed` | — |
| 5.1 | 窓は全体で 1 つ | TextWindow | 控え 1 つ | 移り変わり |
| 5.2 | 2 度目は戻して前へ出す | TextWindow | `restore_and_activate` | 選んだとき |
| 5.3 | 閉じるボタン・Alt＋F4・Esc で窓だけ閉じる | TextWindow | 既定の閉じ方・`PreviewKeyDown` | — |
| 5.4 | 閉鎖要求で窓だけ閉じる | TextWindow | WinUI の `Window` の既定の `WM_CLOSE` | — |
| 5.5 | 開いていてもゴーストは同じに動く | TextWindow | reactor のスレッド（主スレッドと別） | — |
| 5.6 | 開いたゴーストが終わっても窓は残る | TextWindow | 窓は席に結ばない | — |
| 5.7 | areka の終わりで窓を閉じる | ReactorThreadStage, TextWindow | `Stage` の先頭で落ちる `TextWindowPart` | 移り変わり |
| 5.8 | ゴーストの窓として数えない | TextWindow | wintf の ECS の外・`TrayIcons` に入らない | — |
| 5.9 | タスクバー・Alt＋Tab に出る | TextWindow | WinUI の `Window` の既定 | — |
| 5.10 | メニューで最前面にしない | MenuTopmostFilter | `thread_popups`・`hold_foreground` | — |
| 6.1 | 1 秒以内に版が読める | TextWindow | `open_ms` の記録・実機の測り | — |
| 6.2 | 窓の間もアニメーションを止めない | TextWindow | reactor のスレッドで描く | — |
| 6.3 | ホイール・バー・キーでスクロール | TextWindow | `ScrollViewer`・開いたとき本文に焦点 | — |
| 6.4 | まず 1 つの文章で出す | TextWindow | 本文の `TextBlock` 1 つ | — |
| 6.5 | 重ければ見出しごとの塊に分けて畳む | VersionInfo, TextWindow | 条件つきの形（下の「塊に分ける形」） | — |
| 7.1 | ランタイムが無いときは今の案内 | InfoFrame | `decide` → `runtime_guide::open_guide` | 選んだとき |
| 7.2 | 開けないときは記録だけ・止めない | TextWindow | `reactor_text_window_failed`・panic しない | 移り変わり |
| 7.3 | 開けなかった後にもう一度試す | TextWindow | 控えは `Empty` のまま | 移り変わり |
| 7.4 | 開いた・前へ出した・閉じたを記録 | TextWindow | `reactor_text_window_{opened,raised,closed}` | — |
| 7.5 | 起動中は準備ができしだい開く | Foundation, InfoFrame | `send_if_open`（起動中は溜める） | 選んだとき |
| 7.6 | 起動失敗・途中で止まったは記録だけ | InfoFrame | `decide` → `version_info_unavailable` | 選んだとき |
| 7.7 | 選んだ時点の土台の状態で決める | InfoFrame | `decide(state)` | 選んだとき |
| 8.1 | 説明書の 3 か所 | Docs | `dist/README.txt` | — |
| 8.2 | 台帳の 3 行 | Docs | `shiori.toml` | — |
| 8.3 | zip は今のまま | （変えない） | `tools/package.ps1` を触らない | — |
| 8.4 | 実機の測りの記録 | RealRunInfo | 筋書き `info`・`research.md` の記録 | — |
| 8.5 | 決定論のテストで固定 | 各テスト | 下の Testing Strategy | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| VersionInfo | areka `menu/version_info.rs` | 窓に出す文章を組む純粋な関数 | 4.2〜4.6, 4.8〜4.11, 6.5 | `areka-reactor` の型 (P0) | Service |
| InfoFrame | areka `menu/info_frame.rs` | 「情報」の枠・子 2 つ・分かれ道 | 1.1, 1.3〜1.7, 2.1, 2.2, 4.1, 7.1, 7.5〜7.7 | VersionInfo (P0)・ReactorDesk (P0)・runtime_guide (P1)・`areka_session::readme` (P0) | Service |
| MenuFrames / Captions | areka `menu/{mod,captions,plan,runtime_guide}.rs` | 枠の置き換えと項目名の表 | 1.1, 1.2, 2.3, 3.1〜3.5 | kanade の許可表 (P0) | State |
| KanadeAllowList | `areka-kanade` `schedule/resources.rs` | 照会してよい名前に 2 名 | 3.1, 3.2 | — | State |
| TextWindowApi | `areka-reactor` `api.rs`・`foundation.rs`・`bridge.rs` | 文章の窓を開く公開の口 | 4.1, 5.1, 5.2, 7.5 | reactor のスレッド (P0) | Service |
| TextWindow | `areka-reactor` `reactor_thread/text_window.rs` | 窓を作る・前へ出す・閉じる・写す・記録 | 4.3, 4.7, 4.12, 4.13, 5.1〜5.9, 6.1〜6.4, 7.2〜7.4 | 自前の束縛 (P0)・上流の `Application` (P0) | State |
| ReactorThreadStage | `areka-reactor` `reactor_thread/mod.rs` | 仕事の振り分けと畳む順 | 5.7 | TextWindow (P0) | State |
| MenuTopmostFilter | `areka-reactor` `reactor_thread/menu.rs` | メニューの最前面の処理から窓を外す | 5.10 | TextWindow の読み口 (P0) | — |
| RealRunInfo | areka `reactor/{env,trial}.rs`・`tests/reactor_real_run.rs` | 実機で窓を開いて測る筋書き | 8.4 | InfoFrame (P0) | Batch |
| Docs | `dist/README.txt`・台帳・steering | 説明と台帳 | 8.1〜8.3 | — | — |

### areka（本体）

#### VersionInfo

| Field | Detail |
|-------|--------|
| Intent | 窓の題・上の部分・報告の 1 行・ボタンの文言・全文を組んで `TextWindowDescription` を返す |
| Requirements | 4.2, 4.3, 4.4, 4.5, 4.6, 4.8, 4.9, 4.10, 4.11, 6.5 |

**Responsibilities & Constraints**
- 入力はコンパイル時の定数だけ（版・CPU・2 つのライセンスの文）。ゴースト・席・OS の状態を引数に取らない（4.8・4.9）。
- 版は `env!("CARGO_PKG_VERSION")`（`crates/areka` は `version.workspace = true`）。CPU は `std::env::consts::ARCH` を `x86_64 → x64`・`aarch64 → ARM64` に写し、ほかの値はそのまま出す。
- 本体のライセンスは `include_str!("../../../../LICENSE-MIT")`、第三者のライセンスは `include_str!("../../../../THIRD-PARTY-NOTICES.md")`（どちらもリポジトリの根・作業木の改行は `eol=lf`）。根のファイルは `--target` なしの `cargo about generate` で作るので、zip のファイル（3 つの target に絞る）に載るクレートをすべて含む（4.5）。

**Contracts**: Service [x]

```rust
pub(crate) const TITLE: &str = "areka のバージョン情報";
pub(crate) const REPOSITORY_URL: &str = "https://github.com/ekicyou/areka";

/// `x86_64` → `x64`、`aarch64` → `ARM64`、ほかはそのまま。
pub(crate) fn arch_label(arch: &str) -> &str;
/// 例: `areka 0.4.0 (x64)`
pub(crate) fn report_line(version: &str, arch: &str) -> String;
/// 報告の 1 行・空行・URL・空行・本体のライセンスの全文。
pub(crate) fn header(version: &str, arch: &str, license: &str) -> String;
/// 本番の値で窓の記述を組む。
pub(crate) fn description() -> areka_reactor::TextWindowDescription;
```
- 上の部分の形:
  ```
  areka 0.4.0 (x64)
  https://github.com/ekicyou/areka

  MIT License
  …（LICENSE-MIT の全文）
  ```
- 写すボタン: 文言「報告の情報を写す」・写す文字列は `report_line`・写した後の表示「写しました」。

#### InfoFrame

| Field | Detail |
|-------|--------|
| Intent | 「情報」サブメニューを作り、「バージョン情報」の動作を土台の状態で振り分ける |
| Requirements | 1.1, 1.3, 1.4, 1.5, 1.6, 1.7, 2.1, 2.2, 4.1, 7.1, 7.5, 7.6, 7.7 |

**Responsibilities & Constraints**
- `info_item` は `ItemBody::Submenu` を返す。見出しは `enabled: true`・名前は `FRAME_CAPTIONS` の `Frame::Info` の行。子は上から「説明書」（今の `readme_item` を移した物・`enabled = readme::is_available(world, ctx.seat)`）と「バージョン情報」（`enabled: true`）。スコープを見ないので、どのキャラクターでも通知領域でも同じ中身になる（1.5・1.6）。
- 「バージョン情報」の動作は、選んだ時点に `ReactorDesk` の状態を読み、`decide` の答えで動く（7.7）。

**Contracts**: Service [x]

```rust
pub(crate) fn info_item(world: &World, ctx: &MenuContext) -> MenuItem;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum VersionInfoStep {
    /// 窓を開く（起動中は準備ができしだい）。
    Show,
    /// ランタイムの案内（RuntimeMissing・RuntimeTooOld）。
    Guide(UnavailableReason),
    /// 記録だけ（StartFailed・EndedWhileRunning・Stopped・土台の机が無い）。
    Skip(SkipReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SkipReason {
    Unavailable(UnavailableReason),
    Stopped,
    NoReactorDesk,
}

/// `None` は土台の机が無い。
pub(crate) fn decide(state: Option<&FoundationState>) -> VersionInfoStep;

/// 「バージョン情報」の動作の本体（筋書き `info` からも呼ぶ）。
pub(crate) fn show_version_info(world: &mut World);
```
- `Show` → `ReactorDesk::foundation().show_text_window(version_info::description())`。`info!(event = "version_info_requested", state)`。
- `Guide(reason)` → `runtime_guide::open_guide(reason)` を呼ぶ（今の案内の項目と同じダイアログ・7.1）。
- `Skip(reason)` → `warn!(event = "version_info_unavailable", reason)`。メッセージボックスも案内も出さない（7.6）。`Stopped` は終わりの途中なので `debug!`。

**Implementation Notes**
- `runtime_guide::guide_action` の閉包の中身（専用のスレッドを起こして尋ねる）を `open_guide(reason: UnavailableReason)` に移し、`guide_action` はそれを呼ぶだけにする。`show_version_info` は `MenuContext` を受けずに案内を出せ、筋書き `info` からも同じ関数を呼べる。

#### MenuFrames / Captions

**Contracts**: State [x]
- `Frame::Readme` を `Frame::Info` に名前を替える（中身が「情報」になったため）。`ORDER` の 13 番目・`group_of` の群 2 は変えない（1.1・1.2）。
- `FRAME_CAPTIONS` の行: `(Some("inforootbutton.caption"), Frame::Info, "情報")`。
- 子の名前の表を足す:
  ```rust
  /// 「情報」の子の項目名（リソース名, 既定名）。並びは子の並びと同じ。
  pub(crate) const INFO_CHILD_CAPTIONS: [(&str, &str); 2] = [
      ("readmebutton.caption", "説明書"),
      ("firststaffbutton.caption", "バージョン情報"),
  ];
  ```
  `info_frame` はこの表から子の `label`・`caption_resource` を取る。照会・既定名・`&` の扱い・記録は今の道（`query_ids` が子をたどる・`caption_for`）をそのまま通る（2.3・3.3〜3.5）。
- `runtime_guide::add_guide` が先頭の案内の項目に借りる枠を `Frame::Info` にする（働きは変わらない）。

#### KanadeAllowList

- `ALLOWED_RESOURCE_IDS` に `inforootbutton.caption`・`firststaffbutton.caption` を ukadoc の URL の注釈つきで足す（26 名）。冒頭の注釈の数と内訳、凍結のテストの数と文を直す。

### areka-reactor

#### TextWindowApi

| Field | Detail |
|-------|--------|
| Intent | 呼び手が題と文章を渡し、reactor のスレッドに文章の窓を開かせる |
| Requirements | 4.1, 5.1, 5.2, 7.5 |

**Contracts**: Service [x]

```rust
/// 文章の窓の記述。土台は文字列の意味を知らない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextWindowDescription {
    /// 窓の題。
    pub title: String,
    /// 上の部分の文章（選んで写せる）。
    pub header: String,
    /// 上の部分のボタン。
    pub copy: CopyButton,
    /// 下の部分の文章（スクロールして読む・選んで写せる）。
    pub body: String,
}

/// 押すと決まった文字列をクリップボードへ写すボタン。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyButton {
    pub label: String,
    /// 写す文字列。
    pub text: String,
    /// 写せた後にボタンの隣へ出す文言。
    pub done: String,
}

impl Foundation {
    /// 文章の窓を開く。開いていれば最小化から戻して前へ出す（中身は替えない）。
    /// 結果は返さない。起動中は溜め、使えない・止まったときは送らない。
    pub fn show_text_window(&mut self, window: TextWindowDescription);
}
```
- 線: `Job::ShowTextWindow(TextWindowDescription)`。`send_if_open` を通る（`set_icon` と同じ）。帳簿は変えない。
- 前提: 主スレッドから呼ぶ。後条件: 「起動中」「使える」なら 1 件の仕事が線に載る。不変条件: 文章の窓は reactor 全体で高々 1 つ。
- 本文は呼ぶたびに約 170KB を写す。選ぶのは利用者の操作 1 回ごとなので、共有の型（`Arc<str>`）にはしない。

#### TextWindow

| Field | Detail |
|-------|--------|
| Intent | WinUI の `Window` で文章の窓を作り、前へ出し、閉じ、写し、記録する |
| Requirements | 4.3, 4.7, 4.12, 4.13, 5.1〜5.9, 6.1〜6.4, 7.2, 7.3, 7.4 |

**Responsibilities & Constraints**
- 状態はこのファイルの thread_local の控え 1 つ（`Empty`／`Open`／`Closed`）。WinUI の呼び出し（`Activate`・`Close`・`ShowWindow`）の間は控えを借りない（受け手が同期で走るため）。
- どの失敗も `windows_core::Result` で受け、`unwrap`・`expect` を使わない。作る途中の失敗は、作った `Window` を `Close` してから `error!` を 1 件残す。
- 窓の形:
  - `Microsoft.UI.Xaml.Window`（上流の型でなく自前の束縛で作る）。題は `title`。大きさと位置は OS の既定（覚えない）。タスクバーのボタンと Alt＋Tab は WinUI の既定で出る（5.9）。
  - 中身は `Grid`（2 行: `Auto`・`*`）。1 行目は `StackPanel`＝上の部分の `TextBlock`（選べる・折り返す）と、横に並ぶ写すボタンと結果の `TextBlock`。2 行目は `ScrollViewer` の中に本文の `TextBlock`（選べる・折り返す）を 1 つ（4.3・6.4）。
  - 色は開くときに `host::theme_from_registry` の答え（ライト／ダーク）を読み、3 か所へ同じ色を当てる。⑴ 根の要素の `RequestedTheme`。⑵ 根を `Border` にし、その `Background` に色ごとの `SolidColorBrush`（ライトは白・ダークは黒に近い色）。XAML の窓の背景は要素の色でなくアプリの起動時の色に従うので、根の背景を当てないと、areka の動いている途中でライト／ダークを切り替えた後に開いた窓で字と背景が同じ色になる。⑶ 題の帯は `IWindow2::AppWindow` → `TitleBar` → `IAppWindowTitleBar3::put_PreferredTheme`。開いている間の切り替えは追わない（次に開くときに読み直す）。
  - 開いて最初に読み込まれたとき、本文の `TextBlock` に焦点を置く（矢印・Page Up／Page Down・Home／End がすぐ `ScrollViewer` に届く・6.3）。
  - Esc は根の要素の `PreviewKeyDown` で受けて `Window.Close()`。閉じるボタン・Alt＋F4・この窓だけへの `WM_CLOSE` は WinUI の `Window` の既定で窓だけが閉じる（5.3・5.4）。土台の窓と違い、閉鎖要求を `Notice` に回さない。
- 写す: ボタンの `Click` で `DataPackage` に `text` を入れ `Clipboard::SetContent`・`Clipboard::Flush`（areka が終わっても残る）。成功で結果の `TextBlock` に `done` を出し `debug!`、失敗で `error!(event = "reactor_text_window_copy_failed", error)` だけを残す（4.12・4.13）。
- 前へ出す: `IWindowNative::get_WindowHandle` の取っ手が最小化なら `ShowWindow(SW_RESTORE)`、続けて `Window.Activate()`（上流の `restore_and_activate` と同じ呼び出し）。前面を取れたかを記録に載せる（5.2）。
- 閉じた: `Closed` の受け手で閉じた印を立て、`info!` を残す。控えの物は次の `show` か畳むときに落とす。
- 畳む: `TextWindowPart`（`Stage` の先頭の欄）が落ちるとき、開いていれば控えを取り出してから `Window.Close()` を呼ぶ。待たない（5.7）。
- ゴーストの席・wintf の ECS・通知領域のアイコンの表に何も足さないので、ゴーストの窓として数えられない（5.8）。主スレッドと別のスレッドで描くので、キャラクターの描画を止めない（5.5・6.2）。

**Contracts**: State [x]

```rust
/// 控えの移り変わり（純粋・兄弟テストで固定）。
enum Slot { Empty, Open, Closed }
enum ShowAction { Create, Raise, DropThenCreate }
impl Slot {
    fn on_show(&self) -> ShowAction;
}

/// 畳む順に入る印。落ちると開いている窓を閉じる。
pub(super) struct TextWindowPart { /* thread 固定の印 */ }
impl TextWindowPart {
    pub(super) fn new() -> Self;
    pub(super) fn show(&self, window: &TextWindowDescription);
}
impl Drop for TextWindowPart { fn drop(&mut self); }

/// メニューが最前面の処理から外す・前面の控えに使う、開いている窓の取っ手。
pub(super) fn open_hwnd() -> Option<HWND>;
```

**記録**（`logging.md` の形・前置きは `[text_window::…]`）

| event | レベル | 項目 | 要件 |
|---|---|---|---|
| `reactor_text_window_opened` | info | `open_ms`（reactor のスレッドが仕事を受けてから根の要素が読み込まれるまで＝内訳）・`body_bytes` | 6.1, 7.4 |
| `reactor_text_window_raised` | info | `was_minimized`・`foreground_taken` | 5.2, 7.4 |
| `reactor_text_window_closed` | info | — | 7.4 |
| `reactor_text_window_failed` | error | `step`（`create`・`content`・`activate`・`raise`）・`error` | 7.2 |
| `reactor_text_window_copied` | debug | — | 4.12 |
| `reactor_text_window_copy_failed` | error | `error` | 4.13 |

**Implementation Notes**
- 上流は XAML の `Application` に `DispatcherShutdownMode::OnExplicitShutdown` を立てる（`windows-reactor` 0.101.0 の `native/app/mod.rs`）。このため最後の `Window` を閉じてもメッセージループは終わらない。これを「上流に頼る所」として `tech.md` の版上げの確かめに足す。
- 自前の `Window` は上流の窓の表に入らないので、上流の「窓もアイコンも無ければ終わる」判定に影響しない（上流はアイコンを毎回宣言している）。
- 危うさ: 約 167KB・4,253 行を 1 つの `TextBlock` に入れたときの開く時間と描かれ方は実機でしか分からない。下の「塊に分ける形」へ切り替える判断を実機の測りで決める。

#### 塊に分ける形（要件 6.5・条件つき）
- 実機の測りで、選んでから版が読めるまでが 1 秒を超える、またはスクロールが止まる・描かれない範囲が出るときだけ作る（6.5）。
- そのときは `TextWindowDescription.body` を `Vec<TextSection>` に替える。`TextSection { heading: String, text: String }`。`version_info` は全文を `about.hbs` の見出し（行頭の `## `・104 個）で区切り、`text_window` は塊ごとに `Expander`（初めは畳む）の中へ選べる `TextBlock` を 1 つ置く。束縛に `Expander` を足す。
- 切り替えは同じ spec の中で口と使い手を一緒に直す（外の使い手はまだ居ない）。

#### ReactorThreadStage

**Contracts**: State [x]
- `Stage { text: TextWindowPart, menu: MenuPart, host: XamlHost }`。欄の順が落ちる順で、文章の窓が最初に閉じる。`close_stage` の順（アイコン → `drop_stage` → `request_exit`）は変えない（5.7）。
- `run_job` に `Job::ShowTextWindow(window)` の腕を足し、`STAGE` を借りた中で `stage.text.show(&window)` を呼ぶ。`show` は `STAGE` を借りに行かない（受け手から `STAGE` を借りる道を作らない）。土台の窓が無い（`STAGE` が空）ときは `reactor_text_window_failed`（`step = "create"`・`detail = "the host window is gone"`）を残す。

#### MenuTopmostFilter

- `thread_popups(host)` は、土台の窓に加えて `text_window::open_hwnd()` の窓を数えない。メニューを開くたびに文章の窓が `HWND_TOPMOST` にされることと、記録の矩形が文章の窓になることを防ぐ（5.10）。
- `hold_foreground` の「今の前面が reactor のスレッドの窓なら控えない」から文章の窓を除く。通知領域のアイコンの右クリックの前に前面だった文章の窓へ、メニューを閉じた後に前面を戻す（重なりの順を開く前のままにする・5.10）。
- 判定は純粋な関数（例: `is_menu_window(hwnd, host, text)`）に分け、`menu_tests.rs` で固定する。

### 確かめの走り

#### RealRunInfo

**Contracts**: Batch [x]
- 起こし方: `AREKA_REACTOR_TRIAL=info:0,0`（綴りは今の `名前:x,y`・点は使わない）。`env.rs` の `TrialScenario` に `Info` を足す。
- 中身: `trial.rs` が、土台が「使える」になった後に `info_frame::show_version_info` を 1 回呼び、1 秒後にもう 1 回呼ぶ（2 回目は前へ出す道）。メニューの状態機械には入れない。
- `reactor_real_run.rs` に試験を 2 本足す（排他テストの机・`AREKA_REACTOR_REAL_RUN`）:
  1. 開く・前へ出す・閉鎖要求: `reactor_text_window_opened`（`open_ms` を証拠に残す）と `raised` を待つ → 題「areka のバージョン情報」の窓へ `PostMessageW(WM_CLOSE)` → `reactor_text_window_closed` が出て、areka が動き続け、土台の窓が残る。
  2. 開いたまま終わる: 窓が開いた後に `real-run-kit` の `close` で areka を閉じる → 終了コード 0・プロセスが残らない・`STOP_LIMIT` の中で終わる。
- スクロールの様子と 1 秒の上限は、同じ筋書きで開いた窓を目で見て測る（画面の操作で確かめる）。結果は日付つきで `research.md` の測りの記録へ書く（8.4）。

## Error Handling

### Error Strategy
- reactor のスレッドの失敗はすべて `Result` で受け、`error!` を 1 件残して控えを `Empty` に戻す。panic を起こす呼び出し（`unwrap`・`expect`・`RefCell` の重ねた借り）を作らない（7.2）。
- 呼び手の側は、土台が使えないときを `decide` で振り分ける。案内が要るのはランタイムが無い・古いときだけで、それ以外は `warn!` だけ（7.1・7.6）。メッセージボックスを新しく作らない。

### Error Categories and Responses

| 起きること | 受ける所 | 応じ方 |
|---|---|---|
| ランタイムが無い・古い | `decide` | 今の案内のダイアログ（7.1） |
| 起動に失敗・途中で終わった・机が無い | `decide` | `version_info_unavailable` を `warn!`（7.6） |
| 止まった（areka の終わりの途中） | `decide` | `version_info_unavailable` を `debug!` |
| 起動中に選んだ | `Foundation::send_if_open` | 線に溜めて準備ができしだい開く（7.5） |
| `Window` を作れない・中身を置けない・`Activate` に失敗 | `text_window` | 作った窓を閉じ、`reactor_text_window_failed`・次に選んだらもう一度（7.2・7.3） |
| 前へ出すのに失敗 | `text_window` | `reactor_text_window_failed`（`step = "raise"`）・窓は開いたまま |
| クリップボードが他のアプリに掴まれている | `text_window` | `reactor_text_window_copy_failed`・結果の表示は出さない（4.13） |
| 土台の窓が無い（畳んだ後に仕事が届いた） | `run_job` | `reactor_text_window_failed` |

### Monitoring
- 実機の試験は上の記録の行を字面で読む。要件 6.1 の「選んでから版が読めるまで」は、主スレッドの `version_info_requested` の記録の時刻から `reactor_text_window_opened` の記録の時刻までの差で読む（メニューが閉じた後の主スレッドの時間と線を渡る待ちを含む）。`open_ms` はそのうち reactor のスレッドの分の内訳。最初の絵が出るまでの残りは目で見る確かめで補い、1 秒の判定は両方を合わせて測りの記録へ書く（8.4）。

## Testing Strategy

### 決定論のテスト（要件 8.5）
- `menu/plan_tests.rs`・`captions_tests.rs`: 最上位の並びが 15 で 13 番目が `Frame::Info`・群 2 が単独・最上位に「説明書」が無い（1.1・1.2）。
- `menu/info_frame_tests.rs`: 子の並び「説明書」→「バージョン情報」・見出しは常に選べる・説明書が無いと子だけ灰色・スコープ 0 と 1 で同じ中身（1.3〜1.5・2.2）。`decide` の全ての腕（`Starting`・`Usable` → `Show`、`RuntimeMissing`・`RuntimeTooOld` → `Guide`、`StartFailed`・`EndedWhileRunning`・`Stopped`・`None` → `Skip`）（7.1・7.5〜7.7）。
- `menu/captions_tests.rs`: 「情報」の見出しと子の項目名が値・空・失敗のそれぞれで決まる・`&` が通る・`INFO_CHILD_CAPTIONS` の名前が kanade の許可表に在る（2.3・3.1〜3.5）。
- `menu/version_info_tests.rs`: `arch_label` の写し・`report_line` が `areka {版} ({CPU})`・`header` の並び（1 行目が報告の行・URL・本体のライセンスの全文）と、OS・ランタイムの語を含まない・題が固定・`body` が根の `THIRD-PARTY-NOTICES.md` を読み直した中身と同じ・CR を含まない（4.2〜4.6・4.9〜4.11）。
- `areka-kanade` の凍結のテスト: 許可表が 26 名。
- `areka-reactor` の `foundation_tests.rs`: `show_text_window` が「起動中」で溜まり「使える」の後に送られる・「使えない」「止まった」で線に載らない（7.5）。
- `reactor_thread/text_window_tests.rs`: `Slot::on_show` の 3 つの答え（5.1・5.2・7.3）。
- `reactor_thread/menu_tests.rs`: 文章の窓をメニューの窓に数えない・前面の控えの相手にする（5.10）。
- `lib_tests.rs`: 新しい型が `Send + 'static`。

### 実機の試験（排他テストの机・`AREKA_REACTOR_REAL_RUN`）
- 筋書き `info` の 2 本（上の RealRunInfo）。開く・前へ出す・閉鎖要求で窓だけ閉じる・開いたまま終わる（4.1・5.2・5.4・5.7・7.4）。
- 目で見る確かめ（記録へ残す）: areka の動いている途中で Windows のライト／ダークを切り替えてから開いても字と背景と題の帯が読める色になる・1 秒以内に版が読める・ホイール／バー／キーでスクロールできる・選んで Ctrl＋A／Ctrl＋C で写せる・写すボタンで 1 行が写り「写しました」が出る・Esc／Alt＋F4 で閉じる・メニューを開いても文章の窓が最前面にならない・タスクバーと Alt＋Tab に出る（4.7・4.11・4.12・5.3・5.9・5.10・6.1・6.3）。

### Performance
- 上限: 選んでから 1 秒以内に上の部分の版が読める（6.1）。記録の時刻の差（上の Monitoring）と目で見た時間の両方を測りの記録へ残す。

### 形を決める早い測り（タスクの順）
- 本文の形（1 つの `TextBlock`・読むだけの `TextBox`・「塊に分ける形」）は、口の使い手とテストを固める前に決める。タスクの順は「束縛と窓の骨組み（本文の部品 1 つ）→ 実機で本物の約 167KB を入れて測る → 決めた形で `version_info`・口・テストを作る」とする。
- 測る項目: 選んでから版が読めるまでの時間・最後の行まで描かれるか・ホイールとキー（矢印・Page Up／Page Down・Home／End）でスクロールできるか・マウスと Ctrl＋A／Ctrl＋C で選んで写せるか。
- 結果は日付つきで `research.md` の測りの記録へ書き、`tasks.md` には選んだ形だけを載せる（条件つきのタスクを残さない）。「塊に分ける形」の節は、測りで要ると決まったときだけ使う。

## Integration & Migration Notes
- `dist/README.txt` の 3 か所は 2026-12-24（`user-manual-book` の開始）より前に着地させる。間に合わないときは行を書かず、書く中身を `user-manual-book` の brief へ渡す（同じウェーブの約束）。
- 網羅台帳の 3 行を書き換えた後、`cargo run -p ukadoc-survey -- report`・`report-summary`・`check` を通す。
- `areka-reactor.txt` を直した後、`cargo run -p tool-bindings` で束縛を作り直し、`cargo run -p tool-bindings -- --check` と x64／arm64 の `cargo check` を通す。
